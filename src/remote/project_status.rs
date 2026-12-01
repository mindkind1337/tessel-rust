use super::{Host, clean, transport_args};
use crate::{
    agent_model_process::{self, Limits},
    scm_changes_panel::{ParsedGitStatus, STATUS_ENTRIES_MAX, parse_porcelain_v2_status},
};
use std::time::Duration;

fn setup(root: &str) -> Result<String, String> {
    if !root.starts_with('/') || !clean(root) {
        return Err("Invalid remote project root.".into());
    }
    Ok(format!(
        r#"dir={}
CDPATH=
export GIT_TERMINAL_PROMPT=0 GIT_OPTIONAL_LOCKS=0 GIT_NO_LAZY_FETCH=1
cd -P "$dir" && [ "$(pwd -P)" = "$dir" ] || exit 2
"#,
        crate::launch::posix_quote(root)
    ))
}

fn script(root: &str) -> Result<String, String> {
    Ok(setup(root)?
        + "git rev-parse --show-prefix || exit 3\nexec git -c core.fsmonitor=false --literal-pathspecs status --porcelain=v2 -z --branch --untracked-files=all -- .\n")
}

fn diff_script(
    root: &str,
    area: crate::scm_changes_panel::ScmArea,
    path: &str,
    old: Option<&str>,
) -> Result<String, String> {
    use crate::scm_changes_panel::ScmArea;
    let mut script = setup(root)?;
    for name in std::iter::once(path).chain(old) {
        if !clean(name) || name.split('/').any(|p| matches!(p, "" | "." | "..")) {
            return Err("Invalid remote Git file path.".into());
        }
    }
    let quote = crate::launch::posix_quote;
    if area == ScmArea::Untracked {
        let (parent, leaf) = path.rsplit_once('/').unwrap_or(("", path));
        let dir = if parent.is_empty() {
            root.to_owned()
        } else {
            format!("{}/{parent}", root.trim_end_matches('/'))
        };
        script.push_str(&format!("parent={}\nfile={}\n", quote(&dir), quote(leaf)));
        script.push_str(
            r#"cd -P "$parent" && [ "$(pwd -P)" = "$parent" ] || exit 2
[ -L "$file" ] || [ -f "$file" ] || exit 2
git --no-pager diff --no-index --no-color --no-ext-diff --no-textconv -- /dev/null "./$file"
rc=$?
[ "$rc" -eq 1 ] || exit "$rc"
"#,
        );
    } else {
        script.push_str("exec git -c core.fsmonitor=false --no-pager --literal-pathspecs diff --no-color --no-ext-diff --no-textconv --find-renames ");
        if area == ScmArea::Staged {
            script.push_str("--cached ");
        }
        script.push_str("-- ");
        if let Some(old) = old {
            script.push_str(&quote(old));
            script.push(' ');
        }
        script.push_str(&quote(path));
        script.push('\n');
    }
    Ok(script)
}

pub(crate) fn diff(
    host: Host,
    root: &str,
    area: crate::scm_changes_panel::ScmArea,
    path: &str,
    old: Option<&str>,
) -> Result<String, String> {
    capture(
        tokio::process::Command::new("ssh"),
        host,
        &diff_script(root, area, path, old)?,
    )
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
    ssh: tokio::process::Command,
    host: Host,
    root: &str,
) -> Result<ParsedGitStatus, String> {
    parse(&capture(ssh, host, &script(root)?)?)
}

fn capture(mut ssh: tokio::process::Command, host: Host, input: &str) -> Result<String, String> {
    ssh.args(transport_args(&host, false)?);
    let output = agent_model_process::run(
        ssh,
        Some(input),
        Limits {
            timeout: Duration::from_secs(25),
            output: 2 * 1024 * 1024,
        },
    )
    .map_err(|e| format!("Remote Git request failed ({e:?})."))?;
    if output.code != Some(0) {
        return Err("Could not read Git data in this remote project.".into());
    }
    Ok(output.stdout)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(windows)]
    #[test]
    #[ignore = "requires WSL sshd and Windows OpenSSH"]
    fn remote_diff_over_ssh_compares_index_worktree_new_binary_and_rename() {
        use crate::scm_changes_panel::ScmArea;
        let (_server, _local, config) = crate::ssh_reconnect::openssh_tests::isolated_server();
        let call = |input: &str| {
            let mut ssh = tokio::process::Command::new("ssh");
            ssh.arg("-F").arg(&config);
            capture(
                ssh,
                Host {
                    alias: "fixture".into(),
                    ..Default::default()
                },
                input,
            )
        };
        let root = call(r#"set -eu
cd "$HOME"
git init -q repo
cd repo
printf 'base\n' > "old file"
git add -- "old file"
git -c user.email=test@example.invalid -c user.name=Fixture -c commit.gpgsign=false commit -qm initial
git mv -- "old file" "new [file]"
printf 'index\n' >> "new [file]"
git add -- "new [file]"
printf 'worktree\n' >> "new [file]"
printf 'untracked\n' > "quote's.txt"
printf '\000binary' > binary
pwd -P
"#).unwrap();
        let patch = |area, path, old| {
            call(&diff_script(root.trim_end(), area, path, old).unwrap()).unwrap()
        };
        let staged = patch(ScmArea::Staged, "new [file]", Some("old file"));
        assert!(
            staged.contains("+index")
                && staged.contains("old file")
                && !staged.contains("+worktree")
        );
        let work = patch(ScmArea::Unstaged, "new [file]", None);
        assert!(work.contains("+worktree") && !work.contains("+index"));
        assert!(patch(ScmArea::Untracked, "quote's.txt", None).contains("+untracked"));
        assert!(patch(ScmArea::Untracked, "binary", None).contains("Binary files"));
        assert!(diff_script(root.trim_end(), ScmArea::Staged, "../outside", None).is_err());
    }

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
