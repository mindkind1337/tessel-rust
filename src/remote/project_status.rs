use super::{Host, clean, transport_args};
use crate::{
    agent_model_process::{self, Limits},
    scm_changes_panel::{ParsedGitStatus, STATUS_ENTRIES_MAX, parse_porcelain_v2_status},
};
use std::time::Duration;

pub(super) fn setup(root: &str) -> Result<String, String> {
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

const STATUS: &str = "git rev-parse --show-prefix || exit 3\nexec git -c core.fsmonitor=false --literal-pathspecs status --porcelain=v2 -z --branch --untracked-files=all -- .\n";

fn script(root: &str) -> Result<String, String> {
    Ok(setup(root)? + STATUS)
}

fn index_script(root: &str, paths: &[String], unstage: bool) -> Result<String, String> {
    if paths.is_empty() || paths.len() > 5000 {
        return Err("Select between one and 5,000 files.".into());
    }
    let mut input = setup(root)?;
    input.push_str("set --");
    for path in paths {
        if !clean(path)
            || path
                .split('/')
                .any(|p| matches!(p, "" | "." | "..") || p.eq_ignore_ascii_case(".git"))
        {
            return Err("Invalid path in remote Git selection.".into());
        }
        input.push(' ');
        input.push_str(&crate::launch::posix_quote(path));
        if input.len() > 1024 * 1024 {
            return Err("Selected Git paths exceed the input limit.".into());
        }
    }
    input.push_str(
        r#"
for name do
    part="./$name"
    [ ! -d "$part" ] || exit 2
    while [ "$part" != "." ]; do
        [ ! -L "$part" ] || exit 2
        part=${part%/*}
    done
done
printf '%s\0' "$@" | git -c core.fsmonitor=false --literal-pathspecs "#,
    );
    input.push_str(if unstage { "reset -q" } else { "add" });
    input.push_str(" --pathspec-from-file=- --pathspec-file-nul >/dev/null || exit 4\n");
    input.push_str(STATUS);
    Ok(input)
}

pub(crate) fn change_index(
    host: Host,
    root: &str,
    paths: &[String],
    unstage: bool,
) -> Result<ParsedGitStatus, String> {
    let script = index_script(root, paths, unstage)?;
    let reply = capture(tokio::process::Command::new("ssh"), host, &script).map_err(|_| {
        "Could not confirm the remote index change. Refresh Git status before retrying.".to_owned()
    })?;
    parse(&reply)
}

fn commit_script(root: &str, message: &str) -> Result<String, String> {
    let cleaned = message.replace(['\r', '\0'], "");
    // sourceControl.js trims first, then takes 20,000 UTF-16 units.
    let message = String::from_utf16_lossy(
        &cleaned
            .trim()
            .encode_utf16()
            .take(20_000)
            .collect::<Vec<_>>(),
    );
    if message.is_empty() {
        return Err("Enter a commit message.".into());
    }
    Ok(setup(root)?
        + r#"git diff --cached --quiet --no-ext-diff --no-textconv
case $? in 0) exit 10;; 1) :;; *) exit 11;; esac
printf '%s' "#
        + &crate::launch::posix_quote(&message)
        + r#" | git commit -F - >/dev/null || exit 12
exec git rev-parse --verify HEAD
"#)
}

pub(crate) fn commit(host: Host, root: &str, message: &str) -> Result<String, String> {
    commit_with(tokio::process::Command::new("ssh"), host, root, message)
}
fn commit_with(
    mut ssh: tokio::process::Command,
    host: Host,
    root: &str,
    message: &str,
) -> Result<String, String> {
    let input = commit_script(root, message)?;
    ssh.args(transport_args(&host, false)?);
    let unknown = "Could not confirm the remote commit. Check Git history before retrying.";
    let output = agent_model_process::run(
        ssh,
        Some(&input),
        Limits {
            timeout: Duration::from_secs(180),
            output: 2 * 1024 * 1024,
        },
    )
    .map_err(|_| unknown)?;
    match output.code {
        Some(10) => Err("Stage at least one file to commit.".into()),
        Some(12) => Err(format!(
            "Git refused the remote commit. {}",
            output.stderr.trim().chars().take(2048).collect::<String>()
        )),
        Some(0)
            if matches!(output.stdout.trim().len(), 40 | 64)
                && output.stdout.trim().bytes().all(|b| b.is_ascii_hexdigit()) =>
        {
            Ok(output.stdout.trim().to_owned())
        }
        _ => Err(unknown.into()),
    }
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

pub(super) fn capture(
    mut ssh: tokio::process::Command,
    host: Host,
    input: &str,
) -> Result<String, String> {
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
    #[test]
    fn remote_commit_message_uses_the_reference_length_and_cleanup() {
        let text = format!("  {}\r\0😀discard ", "é".repeat(19_998));
        let script = commit_script("/repo", &text).unwrap();
        assert!(script.contains(&format!("{}😀' | git commit", "é".repeat(19_998))));
        assert!(!script.contains("discard"));
        assert!(commit_script("/repo", " \r\0 ").is_err());
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "requires WSL sshd and Windows OpenSSH"]
    fn remote_commit_over_ssh_records_only_the_index_and_preserves_git_hooks() {
        let (_server, _local, config) = crate::ssh_reconnect::openssh_tests::isolated_server();
        let client = || {
            let mut cmd = tokio::process::Command::new("ssh");
            cmd.arg("-F").arg(&config);
            cmd
        };
        let host = Host {
            alias: "fixture".into(),
            ..Default::default()
        };
        let call = |script: &str| capture(client(), host.clone(), script).unwrap();
        let root = call(
            r#"set -eu
cd "$HOME"
git init -q repo
cd repo
git config user.name Test
git config user.email test@example.invalid
git config commit.gpgsign false
printf index > tracked
git add tracked
printf worktree > tracked
printf untouched > other
mkdir hooks
git config core.hooksPath hooks
printf '#!/bin/sh\necho fixture-refusal >&2\nexit 1\n' > hooks/commit-msg
chmod +x hooks/commit-msg
pwd -P
"#,
        );
        let root = root.trim_end();
        let commit = |msg| commit_with(client(), host.clone(), root, msg);
        let message = "--amend\n\nDétails 'tels quels' $(literal)";
        let error = commit(message).unwrap_err();
        assert!(error.contains("fixture-refusal"));
        let run = |cmd: &str| call(&(setup(root).unwrap() + cmd));
        assert_eq!(run("git ls-files"), "tracked\n");
        run("chmod -x hooks/commit-msg");
        let sha = commit(message).unwrap();
        assert_eq!(run("git rev-parse HEAD").trim(), sha);
        assert_eq!(run("git log -1 --format=%B").trim(), message);
        assert_eq!(run("git show HEAD:tracked"), "index");
        assert_eq!(run("cat tracked"), "worktree");
        assert_eq!(run("git ls-tree --name-only HEAD"), "tracked\n");
        assert!(commit(message).unwrap_err().contains("Stage at least"));
        assert_eq!(run("git rev-list --count HEAD").trim(), "1");
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "requires WSL sshd and Windows OpenSSH"]
    fn remote_index_over_ssh_before_and_after_first_commit_preserves_working_bytes() {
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
        let root = call(
            r#"set -eu
cd "$HOME"
git init -q repo
cd repo
mkdir project
cd project
printf base > "a [1]'s"
printf other > "a 1's"
printf outside > ../outside
pwd -P
"#,
        )
        .unwrap();
        let root = root.trim_end();
        let run = |args: &str| call(&(setup(root).unwrap() + args));
        let index = |names: &[&str], unstage| {
            let names = names.iter().map(|s| s.to_string()).collect::<Vec<_>>();
            let reply = call(&index_script(root, &names, unstage)?)?;
            parse(&reply)
        };
        let name = "a [1]'s";
        let staged = index(&[name], false).unwrap();
        assert_eq!(
            staged
                .entries
                .iter()
                .filter(|e| e.area == ScmArea::Staged)
                .count(),
            1
        );
        assert!(
            staged
                .entries
                .iter()
                .any(|e| e.area == ScmArea::Staged && e.path == name)
        );
        let empty = index(&[name], true).unwrap();
        assert!(empty.entries.iter().all(|e| e.area == ScmArea::Untracked));
        assert_eq!(run(r#"cat "a [1]'s""#).unwrap(), "base");
        index(&[name], false).unwrap();
        run(r#"git -c user.email=test@example.invalid -c user.name=Fixture -c commit.gpgsign=false commit -qm initial && mv "a [1]'s" renamed"#).unwrap();
        let renamed = index(&[name, "renamed"], false).unwrap();
        assert!(
            renamed
                .entries
                .iter()
                .any(|e| e.path == "renamed" && e.old_path.as_deref() == Some(name))
        );
        run("printf worktree > renamed").unwrap();
        let reset = index(&[name, "renamed"], true).unwrap();
        assert!(!reset.entries.iter().any(|e| e.area == ScmArea::Staged));
        assert_eq!(run("cat renamed").unwrap(), "worktree");
        run("mkdir folder && touch folder/other && ln -s .. alias").unwrap();
        assert!(index(&["renamed", "folder"], false).is_err());
        assert!(index(&["alias/outside"], false).is_err());
        assert!(index(&["../outside"], false).is_err());
        assert!(run("git diff --cached --name-only").unwrap().is_empty());
    }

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
