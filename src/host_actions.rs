//! Host metadata mutations only. Never reads credentials or opens a connection.
use crate::ssh_profile::{Profile, Source};
use crate::workspace::{Host, Result, Store, Workspace};

use crate::ssh_profile::MAX_SAVED_HOSTS as MAX_HOSTS;

pub fn persist(
    state: &mut Workspace,
    store: &Store,
    change: impl FnOnce(&mut Vec<Host>) -> Result<bool>,
) -> Result<bool> {
    let mut next = state.clone();
    let changed = change(&mut next.hosts)?;
    if changed {
        // Remember removals and renamed endpoints, so passive discovery cannot resurrect them.
        for old in &state.hosts {
            if !next.hosts.iter().any(|host| host.alias == old.alias) {
                next.removed_ssh_aliases.retain(|alias| alias != &old.alias);
                next.removed_ssh_aliases.push(old.alias.clone());
            }
        }
        next.removed_ssh_aliases
            .retain(|alias| !next.hosts.iter().any(|host| &host.alias == alias));
        let excess = next.removed_ssh_aliases.len().saturating_sub(200);
        next.removed_ssh_aliases.drain(..excess);
        // Persist before publishing UI state; failed writes leave the original intact.
        store.save(&next)?;
        state.hosts = next.hosts;
        state.removed_ssh_aliases = next.removed_ssh_aliases;
    }
    Ok(changed)
}

/// Passive sync respects removals; explicit Import re-adopts them only after a successful save.
pub fn sync_config(
    state: &mut Workspace,
    store: &Store,
    profiles: &[Profile],
    re_adopt: bool,
) -> Result<usize> {
    let mut next = state.clone();
    if re_adopt {
        next.removed_ssh_aliases.clear();
    }
    let mut added = 0;
    for profile in profiles {
        if next.removed_ssh_aliases.contains(&profile.config_host) {
            continue;
        }
        if let Some(host) = next
            .hosts
            .iter_mut()
            .find(|h| h.alias == profile.config_host)
        {
            if let Some(saved) = host
                .profile
                .as_mut()
                .filter(|p| p.source == Source::SshConfig)
            {
                let label = saved.label.clone();
                **saved = profile.clone();
                saved.label = label;
            }
            continue;
        }
        if next.hosts.len() >= MAX_HOSTS {
            break;
        }
        save(
            &mut next.hosts,
            None,
            Host {
                alias: profile.config_host.clone(),
                profile: Some(Box::new(profile.clone())),
                ..Default::default()
            },
        )?;
        added += 1;
    }
    if next.hosts != state.hosts || next.removed_ssh_aliases != state.removed_ssh_aliases {
        store.save(&next)?;
        state.hosts = next.hosts;
        state.removed_ssh_aliases = next.removed_ssh_aliases;
    }
    Ok(added)
}

fn validate(host: &Host) -> Result<()> {
    host.connection_args()?;
    if host.folder.len() > 8192
        || host.folder.chars().any(char::is_control)
        || host.folder.split(['/', '\\']).any(|part| part == "..")
    {
        return Err(
            "Remote folder is invalid (length, control characters or parent traversal).".into(),
        );
    }
    Ok(())
}

/// The expected snapshot prevents a stale editor from changing another row.
pub fn save(
    hosts: &mut Vec<Host>,
    original: Option<(usize, &Host)>,
    mut replacement: Host,
) -> Result<bool> {
    if let Some(profile) = replacement.profile.take() {
        replacement.profile = Some(Box::new(
            profile.checked().map_err(|e| e.code().to_owned())?,
        ));
    }
    validate(&replacement)?;
    let index = if let Some((index, expected)) = original {
        if hosts.get(index) != Some(expected) {
            return Err("This SSH host changed; reopen its settings.".into());
        }
        replacement.target_id.clone_from(&expected.target_id);
        if expected == &replacement {
            return Ok(false);
        }
        Some(index)
    } else {
        if hosts.len() >= MAX_HOSTS {
            return Err("SSH host list is full.".into());
        }
        None
    };
    if let Some(index) = index {
        let old = &hosts[index];
        replacement.target_id = Some(
            if old.target_id.is_none()
                && hosts
                    .iter()
                    .enumerate()
                    .any(|(i, h)| i != index && h.same_target(old))
            {
                crate::claude::uuid()?
            } else {
                old.identity().into_owned()
            },
        );
        hosts[index] = replacement;
    } else {
        replacement.target_id = Some(crate::claude::uuid()?);
        hosts.push(replacement);
    }
    Ok(true)
}

/// Removing saved metadata does not close or modify already running sessions.
pub fn remove(hosts: &mut Vec<Host>, index: usize, expected: &Host) -> Result<()> {
    if hosts.get(index) != Some(expected) {
        return Err("This SSH host changed; reopen its settings.".into());
    }
    hosts.remove(index);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn host(alias: &str, folder: &str) -> Host {
        Host {
            alias: alias.into(),
            folder: folder.into(),
            ..Default::default()
        }
    }

    fn imported(alias: &str) -> Profile {
        Profile {
            config_host: alias.to_owned(),
            host: alias.to_owned(),
            label: alias.to_owned(),
            source: Source::SshConfig,
            ..Default::default()
        }
    }

    #[test]
    fn import_refreshes_only_config_profiles_and_preserves_the_store_on_error() {
        let dir = tempfile::tempdir().unwrap();
        let (store, mut state) = Store::open(dir.path()).unwrap();
        state.hosts.push(host("manual", "/custom"));
        let mut profile = imported("lab");
        profile.host = "first.example".into();
        assert_eq!(
            sync_config(
                &mut state,
                &store,
                &[imported("manual"), profile.clone()],
                false
            )
            .unwrap(),
            1
        );
        let id = state.hosts[1].target_id.clone();
        profile.host = "second.example".into();
        profile.port = 2222;
        assert_eq!(
            sync_config(&mut state, &store, std::slice::from_ref(&profile), false).unwrap(),
            0
        );
        assert_eq!(state.hosts[1].target_id, id);
        assert_eq!(state.hosts[1].profile.as_deref(), Some(&profile));
        assert_eq!(state.hosts[1].connection_args().unwrap(), ["--", "lab"]);
        assert_eq!(state.hosts[0], host("manual", "/custom"));
        let before = state.hosts.clone();
        assert!(
            sync_config(
                &mut state,
                &store,
                &[imported("valid"), imported("-bad")],
                true
            )
            .is_err()
        );
        assert_eq!(state.hosts, before);
        drop(store);
        let (_store, restored) = Store::open(dir.path()).unwrap();
        assert_eq!(restored.hosts, before);
    }

    #[test]
    fn ssh_target_ownership_survives_edits_restore_and_reuse_of_the_old_endpoint() {
        let dir = tempfile::tempdir().unwrap();
        let (store, mut state) = Store::open(dir.path()).unwrap();
        let original = host("lab", "/before");
        let launch = crate::launch::Launch::ssh(original.clone());
        state.hosts.push(original.clone());
        persist(&mut state, &store, |list| {
            save(list, Some((0, &original)), host("renamed", "/after"))
        })
        .unwrap();
        persist(&mut state, &store, |list| {
            save(list, None, original.clone())
        })
        .unwrap();
        drop(store);
        let (store, reopened) = Store::open(dir.path()).unwrap();
        assert!(launch.belongs_to_ssh_target(&reopened.hosts[0]));
        assert!(!launch.belongs_to_ssh_target(&reopened.hosts[1]));
        let first_new = reopened.hosts[1].clone();
        let new_launch = crate::launch::Launch::ssh(first_new.clone());
        persist(&mut state, &store, |list| {
            save(list, Some((1, &first_new)), host("fresh", "/updated"))
        })
        .unwrap();
        assert!(new_launch.belongs_to_ssh_target(&state.hosts[1]));
        assert!(!launch.belongs_to_ssh_target(&state.hosts[1]));
    }

    #[test]
    fn structured_ssh_profiles_persist_without_sharing_connections_or_losing_legacy_keys() {
        let dir = tempfile::tempdir().unwrap();
        let (store, mut state) = Store::open(dir.path()).unwrap();
        let legacy = host("server", "/srv");
        assert_eq!(legacy.connection_key(), "server");
        let make = |port, user: &str| Host {
            alias: "server".into(),
            folder: "/srv".into(),
            profile: Some(
                crate::ssh_profile::Profile {
                    host: "server".into(),
                    port,
                    username: user.into(),
                    ..Default::default()
                }
                .checked()
                .unwrap()
                .into(),
            ),
            ..Default::default()
        };
        let first = make(2222, "deploy");
        let second = make(2223, "deploy");
        let third = make(2222, "admin");
        for h in [first.clone(), second.clone(), third] {
            persist(&mut state, &store, |hosts| save(hosts, None, h)).unwrap();
        }
        assert_ne!(first.connection_key(), second.connection_key());
        assert!(crate::workspace::validate_connection_key(&first.connection_key()).is_ok());
        assert!(crate::workspace::validate_host(&first.connection_key()).is_err());
        let before = state.hosts.clone();
        let mut bad = first.clone();
        bad.alias = "different".into();
        assert!(persist(&mut state, &store, |hosts| save(hosts, None, bad)).is_err());
        assert_eq!(state.hosts, before);
        let original = state.hosts[0].clone();
        let mut renamed = original.clone();
        renamed.profile.as_mut().unwrap().label = "New name".into();
        assert_eq!(renamed.connection_key(), original.connection_key());
        persist(&mut state, &store, |hosts| {
            save(hosts, Some((0, &original)), renamed)
        })
        .unwrap();
        assert!(state.hosts[0].same_target(&original));
        drop(store);
        let (_, restored) = Store::open(dir.path()).unwrap();
        assert_eq!(restored.hosts, state.hosts);
        let old: Host = serde_json::from_str(r#"{"alias":"server","folder":"/srv"}"#).unwrap();
        assert!(old.profile.is_none());
        assert_eq!(old.connection_args().unwrap(), ["--", "server"]);
    }

    #[test]
    fn structured_ssh_profile_unicode_alias_can_be_removed_and_restored() {
        let dir = tempfile::tempdir().unwrap();
        let (store, mut state) = Store::open(dir.path()).unwrap();
        let alias = "\u{00e9}quipe.example";
        let host = Host {
            alias: alias.into(),
            profile: Some(
                crate::ssh_profile::Profile {
                    host: alias.into(),
                    ..Default::default()
                }
                .checked()
                .unwrap()
                .into(),
            ),
            ..Default::default()
        };
        persist(&mut state, &store, |hosts| save(hosts, None, host)).unwrap();
        let saved = state.hosts[0].clone();
        persist(&mut state, &store, |hosts| {
            remove(hosts, 0, &saved)?;
            Ok(true)
        })
        .unwrap();
        drop(store);
        let (_, restored) = Store::open(dir.path()).unwrap();
        assert_eq!(restored.removed_ssh_aliases, [alias]);
    }

    #[test]
    fn duplicate_targets_keep_distinct_ids_through_edit_and_remove() {
        let mut hosts = Vec::new();
        let first = host("fixture", "/srv/app");
        assert!(save(&mut hosts, None, first.clone()).unwrap());
        let first = hosts[0].clone();
        assert!(save(&mut hosts, None, first.clone()).unwrap());
        let copy = hosts[1].clone();
        assert!(!first.same_target(&copy));
        remove(&mut hosts, 1, &copy).unwrap();
        assert!(!save(&mut hosts, Some((0, &first)), first.clone()).unwrap());
        let second = host("fixture", "/srv/other");
        assert!(save(&mut hosts, None, second.clone()).unwrap());
        let second = hosts[1].clone();
        assert!(save(&mut hosts, Some((0, &first)), second.clone()).unwrap());
        assert_eq!(hosts[0].target_id, first.target_id);
        assert!(!hosts[0].same_target(&second));
        let first = hosts[0].clone();
        assert!(save(&mut hosts, Some((1, &first)), host("wrong", "")).is_err());
        assert!(remove(&mut hosts, 1, &first).is_err());
        assert!(save(&mut hosts, Some((0, &first)), host("edited", "/srv/app")).unwrap());
        assert!(remove(&mut hosts, 0, &first).is_err());
        remove(&mut hosts, 1, &second).unwrap();
        assert_eq!(hosts.len(), 1);
        assert!(hosts[0].same_target(&first));
        assert_eq!(
            (&*hosts[0].alias, &*hosts[0].folder),
            ("edited", "/srv/app")
        );
        assert!(remove(&mut hosts, usize::MAX, &second).is_err());
    }

    #[test]
    fn ssh_import_fills_the_last_slot_and_older_oversize_lists_stay_editable() {
        let dir = tempfile::tempdir().unwrap();
        let (store, mut state) = Store::open(dir.path()).unwrap();
        state.hosts = (0..499).map(|i| host(&format!("host-{i}"), "")).collect();
        let aliases = [imported("last"), imported("extra")];
        assert_eq!(sync_config(&mut state, &store, &aliases, true).unwrap(), 1);
        assert_eq!(state.hosts.len(), 500);
        assert_eq!(state.hosts[499].alias, "last");
        state.hosts.push(host("legacy", ""));
        store.save(&state).unwrap();
        drop(store);
        let (store, mut reopened) = Store::open(dir.path()).unwrap();
        let original = reopened.hosts[500].clone();
        persist(&mut reopened, &store, |hosts| {
            save(hosts, Some((500, &original)), host("renamed", ""))
        })
        .unwrap();
        assert_eq!(reopened.hosts.len(), 501);
        assert_eq!(reopened.hosts[500].alias, "renamed");
        assert!(save(&mut reopened.hosts, None, host("another", "")).is_err());
    }

    #[test]
    fn invalid_or_full_updates_never_mutate_the_list() {
        let mut hosts = vec![host("original", "")];
        let original = hosts.clone();
        for replacement in [
            host("-oProxyCommand=bad", ""),
            host("fixture", "bad\npath"),
            host("fixture", "/srv/../private"),
            host("fixture", r"folder\..\private"),
            host("fixture", &"x".repeat(8193)),
        ] {
            assert!(save(&mut hosts, None, replacement).is_err());
            assert_eq!(hosts, original);
        }
        hosts = (0..MAX_HOSTS)
            .map(|i| host(&format!("host{i}"), ""))
            .collect();
        assert!(save(&mut hosts, None, host("extra", "")).is_err());
        let expected = hosts[0].clone();
        assert!(
            save(
                &mut hosts,
                Some((0, &expected)),
                host("edited", "path with spaces")
            )
            .unwrap()
        );
        assert_eq!(hosts.len(), MAX_HOSTS);
    }
    #[test]
    fn passive_sync_remembers_removed_and_renamed_aliases_across_restart() {
        let dir = tempfile::tempdir().unwrap();
        let (store, mut state) = Store::open(dir.path()).unwrap();
        let aliases = vec![imported("lab"), imported("office")];
        assert_eq!(sync_config(&mut state, &store, &aliases, false).unwrap(), 2);
        let lab = state.hosts[0].clone();
        persist(&mut state, &store, |hosts| {
            remove(hosts, 0, &lab)?;
            Ok(true)
        })
        .unwrap();
        let office = state.hosts[0].clone();
        persist(&mut state, &store, |hosts| {
            save(hosts, Some((0, &office)), host("edited", "/manual"))
        })
        .unwrap();
        assert_eq!(state.removed_ssh_aliases, ["lab", "office"]);
        drop(store);
        let (store, mut restored) = Store::open(dir.path()).unwrap();
        assert_eq!(
            sync_config(&mut restored, &store, &aliases, false).unwrap(),
            0
        );
        assert_eq!(restored.hosts.len(), 1);
        assert_eq!(restored.hosts[0].folder, "/manual");
        assert_eq!(
            sync_config(&mut restored, &store, &aliases, true).unwrap(),
            2
        );
        assert!(restored.removed_ssh_aliases.is_empty());
        assert_eq!(restored.hosts[0].folder, "/manual");
    }

    #[test]
    fn failed_readoption_retains_removals_and_manual_add_can_restore_an_alias() {
        let dir = tempfile::tempdir().unwrap();
        let (store, mut state) = Store::open(dir.path()).unwrap();
        state.removed_ssh_aliases = vec!["lab".into()];
        std::fs::create_dir(dir.path().join("workspace.json")).unwrap();
        assert!(sync_config(&mut state, &store, &[imported("lab")], true).is_err());
        assert!(state.hosts.is_empty());
        assert_eq!(state.removed_ssh_aliases, ["lab"]);
        std::fs::remove_dir(dir.path().join("workspace.json")).unwrap();
        persist(&mut state, &store, |hosts| {
            save(hosts, None, host("lab", "/manual"))
        })
        .unwrap();
        assert!(state.removed_ssh_aliases.is_empty());
        assert_eq!(
            sync_config(&mut state, &store, &[imported("lab")], false).unwrap(),
            0
        );
        assert_eq!(state.hosts[0].folder, "/manual");
    }

    #[test]
    fn failed_persistence_does_not_publish_a_changed_host_list() {
        let dir = tempfile::tempdir().unwrap();
        let (store, mut state) = Store::open(dir.path()).unwrap();
        std::fs::create_dir(dir.path().join("workspace.json")).unwrap();
        assert!(
            persist(&mut state, &store, |hosts| save(
                hosts,
                None,
                host("fixture", "")
            ))
            .is_err()
        );
        assert!(state.hosts.is_empty());
        std::fs::remove_dir(dir.path().join("workspace.json")).unwrap();
        assert!(
            persist(&mut state, &store, |hosts| save(
                hosts,
                None,
                host("fixture", "")
            ))
            .unwrap()
        );
        drop(store);
        let (_, loaded) = Store::open(dir.path()).unwrap();
        assert_eq!(loaded.hosts, state.hosts);
    }
}
