use super::{Host, clean, transport_args};
use crate::{
    agent_model_process::{self, Limits},
    scm_changes_panel::{ParsedGitStatus, STATUS_ENTRIES_MAX, parse_porcelain_v2_status},
};
use std::time::Duration;

fn script(root: &str) -> Result<String, String> {
    if !root.starts_with('/') || !clean(root) {
        return Err("Invalid remote project root.".into());
    }
    Ok(format!(
        r#"dir={}
CDPATH=
export GIT_TERMINAL_PROMPT=0 GIT_OPTIONAL_LOCKS=0 GIT_NO_LAZY_FETCH=1
cd -P "$dir" && [ "$(pwd -P)" = "$dir" ] || exit 2
git rev-parse --show-prefix || exit 3
exec git -c core.fsmonitor=false --literal-pathspecs status --porcelain=v2 -z --branch --untracked-files=all -- .
"#,
        crate::launch::posix_quote(root)
    ))
}

fn parse(reply: &str) -> Result<ParsedGitStatus, String> {
    let (prefix, records) = reply
        .split_once('\n')
        .ok_or("Incomplete remote Git status.")?;
    if !records.starts_with("# branch.oid ")
        || !records.ends_with('\0')
        || reply.contains('\u{fffd}')
    {
        return Err("Incomplete or unsupported remote Git status.".into());
    }
    let mut status = parse_porcelain_v2_status(records.as_bytes(), STATUS_ENTRIES_MAX);
    for entry in &mut status.entries {
        for path in std::iter::once(&mut entry.path).chain(entry.old_path.as_mut()) {
            let relative = path
                .strip_prefix(prefix)
                .filter(|p| p.split('/').all(|part| !matches!(part, "" | "." | "..")))
                .ok_or("A remote Git path crosses the project boundary.")?;
            *path = relative.to_owned();
        }
    }
    Ok(status)
}

pub(crate) fn load(host: Host, root: &str) -> Result<ParsedGitStatus, String> {
    run(tokio::process::Command::new("ssh"), host, root)
}

pub(crate) fn run(
    mut ssh: tokio::process::Command,
    host: Host,
    root: &str,
) -> Result<ParsedGitStatus, String> {
    ssh.args(transport_args(&host, false)?);
    let output = agent_model_process::run(
        ssh,
        Some(&script(root)?),
        Limits {
            timeout: Duration::from_secs(25),
            output: 2 * 1024 * 1024,
        },
    )
    .map_err(|e| format!("Remote Git status request failed ({e:?})."))?;
    if output.code != Some(0) {
        return Err("Could not read Git status in this remote project.".into());
    }
    parse(&output.stdout)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn remote_status_script_reads_only_the_selected_subdirectory() {
        use std::{fs, process::Command};
        let temp = tempfile::tempdir().unwrap();
        let project = temp.path().join("nested's [files]");
        fs::create_dir(&project).unwrap();
        fs::write(temp.path().join("outside"), "outside").unwrap();
        fs::write(project.join("staged.txt"), "one").unwrap();
        let git = |args: &[&str]| {
            assert!(
                Command::new("git")
                    .args(args)
                    .current_dir(&project)
                    .output()
                    .unwrap()
                    .status
                    .success()
            )
        };
        git(&["init", "-q", ".."]);
        git(&["add", "staged.txt"]);
        fs::write(project.join("staged.txt"), "two").unwrap();
        fs::write(project.join("new file"), "new").unwrap();
        let sh = super::super::test_shell();
        let root = Command::new(&sh)
            .args(["-c", "pwd -P"])
            .current_dir(&project)
            .output()
            .unwrap();
        let root = String::from_utf8(root.stdout).unwrap();
        let output = Command::new(&sh)
            .args(["-c", &script(root.trim_end()).unwrap()])
            .output()
            .unwrap();
        assert!(output.status.success());
        let parsed = parse(std::str::from_utf8(&output.stdout).unwrap()).unwrap();
        use crate::scm_changes_panel::ScmArea;
        assert_eq!(parsed.entries.len(), 3);
        for (area, path) in [
            (ScmArea::Staged, "staged.txt"),
            (ScmArea::Unstaged, "staged.txt"),
            (ScmArea::Untracked, "new file"),
        ] {
            assert!(
                parsed
                    .entries
                    .iter()
                    .any(|e| e.area == area && e.path == path)
            );
        }
    }

    #[test]
    fn remote_status_scopes_nested_paths_and_rejects_partial_replies() {
        let data = "sub/\n# branch.oid (initial)\0# branch.head main\0? sub/new [1].rs\0";
        let status = parse(data).unwrap();
        assert_eq!(status.branch.as_deref(), Some("main"));
        assert_eq!(status.entries[0].path, "new [1].rs");
        assert!(parse(data.trim_end_matches('\0')).is_err());
        assert!(parse(&data.replace("? sub/", "? elsewhere/")).is_err());
        assert!(script("/repo/../elsewhere").is_err());
    }
}
