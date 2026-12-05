//! Project history transport: serialized local reads or the selected saved SSH connection.
use super::{
    Host,
    project_status::{capture, setup},
};
use crate::side_panels_model::{
    COMMIT_PROBE_LIMIT, CommitChangedFile, CommitHistoryRow, CommitNode, commit_info, history_refs,
};
use std::{
    collections::VecDeque,
    sync::mpsc::{self, Receiver, TryRecvError},
};

fn repo(root: &str) -> Result<String, String> {
    Ok(setup(root)? + "top=$(git rev-parse --show-toplevel) && cd -P \"$top\" || exit 2\n")
}
fn log_script(root: &str, base: Option<&str>) -> Result<String, String> {
    let base = history_refs::base_ref(base)?;
    let mut script = repo(root)?
        + r#"head=$(git rev-parse --verify --quiet HEAD) || exit 0
current=$(git symbolic-ref --quiet HEAD) || current=
upstream=
if [ -n "$current" ]; then
    upstream=$(git for-each-ref --format='%(upstream)' "$current") || exit 2
fi
"#;
    if let Some(base) = base {
        script.push_str(&format!("base={}\n", crate::launch::posix_quote(&base)));
    } else {
        script.push_str(history_refs::RESOLVE_BASE_SH);
    }
    script.push_str(
        r#"printf 'tessel-history-v2\0%s\0%s\0%s\0%s\0' "$head" "$current" "$upstream" "$base"
"#,
    );
    script.push_str(&format!("exec git --no-pager log --no-show-signature --no-color --decorate=full --topo-order -n{COMMIT_PROBE_LIMIT} --date=short -z --format='%H%x00%h%x00%P%x00%an%x00%ad%x00%D%x00%s%x00%B' \"$head\" --\n"));
    Ok(script)
}

fn resolve_script(root: &str, hash: &str) -> Result<String, String> {
    if !(7..=40).contains(&hash.len())
        || !hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    {
        return Err("Invalid Git reference.".into());
    }
    Ok(repo(root)?
        + &format!(
            "exec git --no-pager show -s --no-show-signature --no-color --format='%H%x00%h%x00%P%x00%aN%x00%ad%x00%s' --date=short '{hash}^{{commit}}' --\n"
        ))
}

pub(crate) fn resolve_commit(
    host: Host,
    root: &str,
    hash: &str,
) -> Result<Option<CommitNode>, String> {
    let raw = capture(
        tokio::process::Command::new("ssh"),
        host,
        &resolve_script(root, hash)?,
    )?;
    Ok(crate::commit_links::parse_commit(&raw, hash))
}

fn rows(raw: &str) -> Result<Vec<CommitHistoryRow>, String> {
    if raw.is_empty() {
        return Ok(Vec::new());
    }
    let mut header = raw.splitn(6, '\0');
    if header.next() != Some("tessel-history-v2") {
        return Err("Invalid remote history framing.".into());
    }
    let head = header.next().ok_or("Missing history HEAD.")?.to_owned();
    let current = header.next().ok_or("Missing history branch.")?.to_owned();
    let upstream = header.next().ok_or("Missing history upstream.")?.to_owned();
    let base = header.next().ok_or("Missing history base.")?.to_owned();
    if !valid_hash(&head)
        || (!current.is_empty() && !history_refs::valid_ref(&current))
        || (!upstream.is_empty() && !history_refs::valid_ref(&upstream))
        || (!base.is_empty() && !history_refs::valid_ref(&base))
    {
        return Err("Invalid remote history context.".into());
    }
    let raw = header.next().ok_or("Missing history records.")?;
    let mut fields = raw
        .strip_suffix('\0')
        .ok_or("Incomplete remote Git history.")?
        .split('\0');
    let mut nodes = Vec::new();
    while let Some(hash) = fields.next() {
        let mut next = || fields.next().ok_or("Incomplete remote Git history.");
        let short_hash = next()?;
        let parents: Vec<String> = next()?.split_whitespace().map(str::to_owned).collect();
        if !valid_hash(hash)
            || !hash.starts_with(short_hash)
            || short_hash.is_empty()
            || parents.iter().any(|p| !valid_hash(p))
        {
            return Err("Invalid remote Git history.".into());
        }
        nodes.push(CommitNode {
            hash: hash.into(),
            short_hash: short_hash.into(),
            parents,
            author: next()?.into(),
            date_short: next()?.into(),
            refs: next()?
                .split(", ")
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect(),
            subject: next()?.into(),
            message: next()?.trim_end().into(),
        });
    }
    Ok(history_refs::build(
        &nodes,
        &history_refs::Context {
            head,
            current,
            upstream,
            base: (!base.is_empty()).then_some(base),
        },
    ))
}
fn valid_hash(hash: &str) -> bool {
    matches!(hash.len(), 40 | 64) && hash.bytes().all(|b| b.is_ascii_hexdigit())
}
fn tree_script(root: &str, hash: &str, file: Option<&CommitChangedFile>) -> Result<String, String> {
    if !valid_hash(hash) {
        return Err("Invalid Git commit.".into());
    }
    let mut input = repo(root)?;
    input.push_str(&format!("ids=$(git rev-list --parents -n1 {hash}) || exit 2\nset -- $ids\n[ \"$1\" = {hash} ] || exit 2\nif [ $# -gt 1 ]; then set -- \"$2\" \"$1\"; else set -- --root \"$1\"; fi\n"));
    let diff = "git --no-pager --literal-pathspecs diff-tree -r -M --no-commit-id --no-color --no-ext-diff --no-textconv ";
    input.push_str(diff);
    match file {
        None => {
            input.push_str("--name-status -z \"$@\" -- || exit 2\nprintf '\\0'\nexec ");
            input.push_str(diff);
            input.push_str("--numstat -z \"$@\" --\n");
        }
        Some(file) => {
            input.push_str("-p \"$@\" --");
            for path in file.old_path.iter().chain(std::iter::once(&file.path)) {
                if !valid_path(path) {
                    return Err("Invalid path in commit.".into());
                }
                input.push(' ');
                input.push_str(&crate::launch::posix_quote(path));
            }
            input.push('\n');
        }
    }
    Ok(input)
}
fn info_script(root: &str, hash: &str) -> Result<String, String> {
    if !valid_hash(hash) {
        return Err("Invalid Git commit.".into());
    }
    Ok(repo(root)?
        + &format!(
            "git --no-pager show -s --no-show-signature --no-color '{}' {hash} -- || exit 2\ngit remote get-url origin 2>/dev/null || :\nprintf '\\0'\nexec git --no-pager show --format= --numstat -z --no-show-signature --no-color --no-ext-diff --no-textconv {hash} --\n",
            commit_info::FORMAT
        ))
}
fn info(raw: &str, hash: &str) -> Result<commit_info::Info, String> {
    let (mut info, remainder) = commit_info::Info::parse(raw, hash)?;
    let (origin, statistics) = remainder
        .split_once('\0')
        .ok_or("Missing commit origin framing.")?;
    info.github_repo = commit_info::github_repository(origin);
    info.with_numstat(statistics)
}
fn valid_path(path: &str) -> bool {
    !path.contains(['\0', '\u{fffd}']) && path.split('/').all(|p| !matches!(p, "" | "." | ".."))
}
fn files(raw: &str) -> Result<Vec<CommitChangedFile>, String> {
    let mut rows = Vec::new();
    if raw == "\0" {
        return Ok(rows);
    }
    let (names, stats) = raw
        .split_once("\0\0")
        .ok_or("Incomplete commit file list.")?;
    let stats = crate::git::parse_numstat_paths(stats.as_bytes(), |p| valid_path(p).then_some(p));
    let mut fields = names.split('\0');
    while let Some(status) = fields.next() {
        let rename = status.starts_with(['R', 'C']);
        if !(matches!(status, "A" | "D" | "M" | "T" | "U")
            || rename && status[1..].parse::<u8>().is_ok_and(|v| v <= 100))
        {
            return Err("Invalid Git change type.".into());
        }
        let mut path = || {
            fields
                .next()
                .filter(|p| valid_path(p))
                .map(str::to_owned)
                .ok_or("Invalid path in commit.")
        };
        let old_path = if rename { Some(path()?) } else { None };
        let path = path()?;
        let (added, removed) = stats.get(&path).copied().unwrap_or_default();
        rows.push(CommitChangedFile {
            added,
            removed,
            status: status.to_owned(),
            old_path,
            path,
        });
    }
    Ok(rows)
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Request {
    Log { base: Option<String> },
    Files(String),
    Info(String),
}
pub(crate) enum Reply {
    Log(Vec<CommitHistoryRow>),
    Files(String, Vec<CommitChangedFile>),
    Info(commit_info::Info),
}
impl Request {
    fn load(&self, ssh: tokio::process::Command, host: Host, root: &str) -> Result<Reply, String> {
        match self {
            Self::Log { base } => {
                let out = capture(ssh, host, &log_script(root, base.as_deref())?)?;
                Ok(Reply::Log(rows(&out)?))
            }
            Self::Info(hash) => Ok(Reply::Info(info(
                &capture(ssh, host, &info_script(root, hash)?)?,
                hash,
            )?)),
            Self::Files(hash) => Ok(Reply::Files(
                hash.clone(),
                files(&capture(ssh, host, &tree_script(root, hash, None)?)?)?,
            )),
        }
    }
}
pub(crate) fn patch(
    host: Host,
    root: &str,
    hash: &str,
    file: &CommitChangedFile,
) -> Result<String, String> {
    capture(
        tokio::process::Command::new("ssh"),
        host,
        &tree_script(root, hash, Some(file))?,
    )
}
/// A source captured only when queued work starts. Project/checkout changes reset
/// the worker epoch before polling, so an old reply cannot enter a new panel.
#[derive(Clone)]
pub(crate) enum Source {
    Local(std::path::PathBuf),
    Ssh(Box<Host>, String),
}
impl Source {
    fn load(self, request: &Request) -> Result<Reply, String> {
        match self {
            Self::Ssh(host, root) => {
                request.load(tokio::process::Command::new("ssh"), *host, &root)
            }
            Self::Local(root) => match request {
                Request::Log { base } => {
                    crate::side_panels_model::load_git_commit_history_with_base(
                        &root,
                        COMMIT_PROBE_LIMIT,
                        base.as_deref(),
                    )
                    .map(Reply::Log)
                }
                Request::Info(hash) => commit_info::load(&root, hash).map(Reply::Info),
                Request::Files(hash) if valid_hash(hash) => {
                    crate::side_panels_model::load_commit_files(&root, hash)
                        .map(|files| Reply::Files(hash.clone(), files))
                }
                Request::Files(_) => Err("Invalid Git commit.".into()),
            },
        }
    }
}
struct Pending {
    epoch: u64,
    request: Request,
    reply: Receiver<Result<Reply, String>>,
}
#[derive(Default)]
pub(crate) struct Worker {
    epoch: u64,
    queue: VecDeque<Request>,
    pending: Option<Pending>,
}
impl Worker {
    pub fn reset(&mut self) {
        self.epoch = self.epoch.wrapping_add(1);
        self.queue.clear();
    }
    pub fn request(&mut self, request: Request) {
        if self
            .pending
            .as_ref()
            .is_some_and(|p| p.epoch == self.epoch && p.request == request)
            || self.queue.contains(&request)
        {
            return;
        }
        self.queue.push_back(request);
    }
    #[cfg(test)]
    pub fn poll(&mut self, source: Option<(&Host, &str)>) -> Option<Result<Reply, String>> {
        self.poll_source(source.map(|(h, r)| Source::Ssh(Box::new(h.clone()), r.into())))
            .map(|(_, result)| result)
    }
    pub fn poll_source(
        &mut self,
        source: Option<Source>,
    ) -> Option<(Request, Result<Reply, String>)> {
        let mut result = None;
        if let Some(p) = &self.pending {
            let value = match p.reply.try_recv() {
                Err(TryRecvError::Empty) => return None,
                Err(TryRecvError::Disconnected) => Err("History worker stopped.".into()),
                Ok(value) => value,
            };
            if p.epoch == self.epoch {
                result = Some((p.request.clone(), value));
            }
            self.pending = None;
        }
        if let Some(source) = source
            && let Some(request) = self.queue.pop_front()
        {
            let (tx, rx) = mpsc::channel();
            self.pending = Some(Pending {
                epoch: self.epoch,
                request: request.clone(),
                reply: rx,
            });
            std::thread::spawn(move || {
                let _ = tx.send(source.load(&request));
            });
        }
        result
    }
    pub fn loading(&self) -> bool {
        self.queue.iter().any(|r| matches!(r, Request::Log { .. }))
            || self
                .pending
                .as_ref()
                .is_some_and(|p| p.epoch == self.epoch && matches!(p.request, Request::Log { .. }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_history_local_requests_report_empty_files_and_failures() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("repo");
        std::fs::create_dir(&root).unwrap();
        let source = Source::Local(root.clone());
        let mut worker = Worker::default();
        let wait = |worker: &mut Worker| {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
            loop {
                if let Some(reply) = worker.poll_source(Some(source.clone())) {
                    break reply;
                }
                assert!(std::time::Instant::now() < deadline);
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        };
        worker.request(Request::Log { base: None });
        assert!(worker.loading());
        let (request, result) = wait(&mut worker);
        assert_eq!(request, Request::Log { base: None });
        assert!(result.is_err());
        assert!(!worker.loading());
        crate::git::run(&root, &["init", "-q"], None).unwrap();
        worker.request(Request::Log { base: None });
        assert!(matches!(wait(&mut worker).1, Ok(Reply::Log(rows)) if rows.is_empty()));
        std::fs::write(root.join("file.txt"), "synthetic\n").unwrap();
        crate::git::run(&root, &["add", "file.txt"], None).unwrap();
        crate::git::run(
            &root,
            &[
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@example.invalid",
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=/nonexistent",
                "commit",
                "-qm",
                "fixture",
            ],
            None,
        )
        .unwrap();
        let hash = crate::git::run(&root, &["rev-parse", "HEAD"], None)
            .unwrap()
            .trim()
            .to_owned();
        worker.request(Request::Files(hash.clone()));
        let (request, result) = wait(&mut worker);
        assert_eq!(request, Request::Files(hash.clone()));
        assert!(
            matches!(result, Ok(Reply::Files(id, files)) if id == hash && files[0].path == "file.txt")
        );
        let missing = "f".repeat(40);
        worker.request(Request::Files(missing.clone()));
        let (request, result) = wait(&mut worker);
        assert_eq!(request, Request::Files(missing));
        assert!(result.is_err());
        assert!(
            source
                .clone()
                .load(&Request::Files("--all".into()))
                .is_err()
        );
        worker.request(Request::Info(hash.clone()));
        worker.request(Request::Info(hash.clone()));
        assert_eq!(worker.queue.len(), 1);
        let (request, reply) = wait(&mut worker);
        assert_eq!(request, Request::Info(hash.clone()));
        let Ok(Reply::Info(details)) = reply else {
            panic!("Expected commit details")
        };
        assert_eq!(details.hash, hash);
        assert_eq!(details.email, "fixture@example.invalid");
        assert_eq!(details.files, 1);
        assert_eq!(details.added, 1);
        assert_eq!(details.removed, 0);
        assert!(source.load(&Request::Info("--all".into())).is_err());
    }

    #[test]
    fn history_info_remote_framing_rejects_wrong_identity_and_incomplete_payloads() {
        let hash = "a".repeat(40);
        let metadata =
            format!("{hash}\0Fixture\0fixture@example.invalid\x001700000000\0Subject\n\nBody\n\0");
        let raw = format!("{metadata}https://token@github.com/fixture/repo.git\n\x002\t1\tfile\0");
        let details = info(&raw, &hash).unwrap();
        assert_eq!(details.timestamp, 1700000000);
        assert_eq!(
            details.github_repo.as_deref(),
            Some("https://github.com/fixture/repo")
        );
        assert_eq!((details.files, details.added, details.removed), (1, 2, 1));
        assert_eq!(details.message, "Subject\n\nBody");
        assert!(info(&raw, &"b".repeat(40)).is_err());
        assert!(info(&format!("{metadata}2\t1\tfile"), &hash).is_err());
        assert!(info(&raw.replace("1700000000", "9223372036854775807"), &hash).is_err());
        assert!(info_script("/repo", "--all").is_err());
        assert!(info_script("/repo", "a;touch sentinel").is_err());
        let script = info_script("/repo", &hash).unwrap();
        assert!(script.contains("--no-ext-diff --no-textconv"));
        assert!(script.contains(commit_info::FORMAT));
        let (tx, rx) = mpsc::channel();
        let mut worker = Worker {
            pending: Some(Pending {
                epoch: 0,
                request: Request::Info(hash),
                reply: rx,
            }),
            ..Default::default()
        };
        worker.reset();
        tx.send(Ok(Reply::Info(details))).ok().unwrap();
        assert!(worker.poll_source(None).is_none());
    }

    #[test]
    fn project_history_errors_keep_request_identity_and_drop_old_epochs() {
        let mut worker = Worker::default();
        let request = Request::Files("a".repeat(40));
        let (tx, rx) = mpsc::channel();
        worker.pending = Some(Pending {
            epoch: worker.epoch,
            request: request.clone(),
            reply: rx,
        });
        tx.send(Err("file failure".into())).ok().unwrap();
        let (tag, result) = worker.poll_source(None).unwrap();
        assert_eq!(tag, request);
        assert!(matches!(result, Err(error) if error == "file failure"));
        let (tx, rx) = mpsc::channel();
        worker.pending = Some(Pending {
            epoch: worker.epoch,
            request,
            reply: rx,
        });
        worker.reset();
        worker.request(Request::Log { base: None });
        tx.send(Err("previous project".into())).ok().unwrap();
        assert!(worker.poll_source(None).is_none());
        assert!(worker.loading());
    }

    #[test]
    fn remote_history_context_is_framed_and_uses_full_ref_identities() {
        let head = "a".repeat(40);
        let parent = "b".repeat(40);
        let raw = format!(
            "tessel-history-v2\0{head}\0refs/heads/main\0refs/remotes/origin/main\0\0{head}\0aaaaaaa\0{parent}\0Author\x002026-12-04\0HEAD -> refs/heads/main, refs/heads/origin/main, tag: refs/tags/main\0Head\0Body\0{parent}\0bbbbbbb\0{}\0Author\x002026-12-03\0refs/remotes/origin/main\0Parent\0Body\0",
            "c".repeat(40)
        );
        let rows = rows(&raw).unwrap();
        assert_eq!(
            rows[0].graph.geometry.color,
            crate::git_history_graph::Color::Current
        );
        assert_eq!(
            rows[1].graph.geometry.color,
            crate::git_history_graph::Color::Remote
        );
        assert!(rows[0].graph.head);
        assert!(rows[0].node.refs.contains(&"tag: main".into()));
        assert!(log_script("/repo", Some("origin/main;touch sentinel")).is_err());
        assert!(
            log_script("/repo", None)
                .unwrap()
                .contains("--decorate=full")
        );
        assert!(super::rows(&raw.replace("refs/heads/main\0", "HEAD^\0")).is_err());
        assert!(super::rows(raw.trim_end_matches('\0')).is_err());
    }

    #[test]
    fn remote_commit_links_reject_expressions_and_shell_syntax() {
        for hash in [
            "HEAD",
            "--all",
            "abc1234;id",
            "abc1234^{tree}",
            "ABC1234",
            "abc1234'",
            "abc",
        ] {
            assert!(resolve_script("/repo", hash).is_err());
        }
        assert!(resolve_script("relative", "abc1234").is_err());
        let script = resolve_script("/repo's name", "abc1234").unwrap();
        assert!(script.contains("'abc1234^{commit}' --"));
        assert!(script.contains("--no-show-signature"));
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "requires WSL sshd and Windows OpenSSH"]
    fn remote_commit_links_resolve_other_branches_over_authenticated_ssh() {
        let (_server, _local, config) = crate::ssh_reconnect::openssh_tests::isolated_server();
        let ssh = || {
            let mut c = tokio::process::Command::new("ssh");
            c.arg("-F").arg(&config);
            c
        };
        let host = Host {
            alias: "fixture".into(),
            ..Default::default()
        };
        let run = |script: &str| capture(ssh(), host.clone(), script).unwrap();
        let root = run(
            "set -eu\ncd \"$HOME\"\ngit init -qb main repo\ncd repo\ngit config user.name Test\ngit config user.email test@example.invalid\ngit config commit.gpgsign false\ngit commit --allow-empty -qm main\ngit checkout -qb other\nprintf data > file.txt\ngit add file.txt\ngit commit -qm 'Other branch'\npwd -P\n",
        );
        let root = root.trim();
        let full = run(&(repo(root).unwrap() + "git rev-parse HEAD\n"))
            .trim()
            .to_owned();
        run(&(repo(root).unwrap() + "git checkout -q main\n"));
        let short = &full[..12];
        let raw = run(&resolve_script(root, short).unwrap());
        let node = crate::commit_links::parse_commit(&raw, short).unwrap();
        assert_eq!(node.hash, full);
        assert_eq!(node.subject, "Other branch");
        assert_eq!(node.author, "Test");
        assert!(crate::commit_links::parse_commit(&raw, "abcdef012345").is_none());
        let files = files(&run(&tree_script(root, &full, None).unwrap())).unwrap();
        assert_eq!(files[0].path, "file.txt");
        assert!(run(&tree_script(root, &full, Some(&files[0])).unwrap()).contains("+data"));
        let second = run("set -eu\ncd \"$HOME\"\ngit init -q second\ncd second\npwd -P\n");
        assert!(capture(ssh(), host, &resolve_script(second.trim(), short).unwrap()).is_err());
    }

    #[test]
    fn remote_history_drops_stale_replies_and_coalesces_work() {
        let mut worker = Worker::default();
        let (tx, rx) = mpsc::channel();
        worker.pending = Some(Pending {
            epoch: worker.epoch,
            request: Request::Log { base: None },
            reply: rx,
        });
        worker.request(Request::Log { base: None });
        assert!(worker.queue.is_empty());
        worker.reset();
        worker.request(Request::Log { base: None });
        worker.request(Request::Log { base: None });
        assert_eq!(worker.queue.len(), 1);
        tx.send(Err("previous project".into())).ok().unwrap();
        assert!(worker.poll(None).is_none());
        assert!(worker.loading());
        assert!(tree_script("/tmp", "HEAD", None).is_err());
        assert!(files("R100\0old\0\0").is_err());
        assert!(rows("truncated").is_err());
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "requires WSL sshd and Windows OpenSSH"]
    fn remote_history_over_ssh_renders_first_parent_files_refs_and_commit_patch() {
        let (_server, _local, config) = crate::ssh_reconnect::openssh_tests::isolated_server();
        let ssh = || {
            let mut c = tokio::process::Command::new("ssh");
            c.arg("-F").arg(&config);
            c
        };
        let host = Host {
            alias: "fixture".into(),
            ..Default::default()
        };
        let run = |script: &str| capture(ssh(), host.clone(), script).unwrap();
        let path = run(
            "set -eu\ncd \"$HOME\"\ngit init -qb main repo\ncd repo\nmkdir project\ngit config user.name Test\ngit config user.email test@example.invalid\ngit config commit.gpgsign false\npwd -P\n",
        );
        let root = format!("{}/project", path.trim_end());
        let log = || match (Request::Log { base: None })
            .load(ssh(), host.clone(), &root)
            .unwrap()
        {
            Reply::Log(rows) => rows,
            _ => unreachable!(),
        };
        let changed = |hash: &str| match Request::Files(hash.into())
            .load(ssh(), host.clone(), &root)
            .unwrap()
        {
            Reply::Files(_, f) => f,
            _ => unreachable!(),
        };
        assert!(log().is_empty());
        run(&(repo(&root).unwrap()
            + r#"set -eu
printf 'one\ntwo\n' > project/a
printf 'rename me\n' > 'old name'
git add --all && git commit -qm first
git update-ref refs/remotes/origin/main HEAD
git switch -qc feature
git mv -- 'old name' "new [name]'s"
printf 'three\n' >> project/a
git add -A && git commit -qm 'second' -m 'body line'
git switch -q main
printf base > main-only
git add -- main-only && git commit -qm parallel
git merge -q --no-ff feature -m merge
"#));
        let rows = log();
        assert_eq!(rows.len(), 4);
        let head = &rows[0];
        assert!(head.graph.geometry.merge);
        assert!(head.node.refs.iter().any(|r| r.contains("main")));
        let first = rows.iter().find(|r| r.node.subject == "first").unwrap();
        assert!(first.node.refs.contains(&"origin/main".into()));
        let details = |hash: &str| match Request::Info(hash.into())
            .load(ssh(), host.clone(), &root)
            .unwrap()
        {
            Reply::Info(info) => info,
            _ => panic!("Expected hover metadata"),
        };
        run(&(repo(&root).unwrap()
            + "git config remote.origin.url 'git@github.com:fixture/repo.git'\n"));
        let first_info = details(&first.node.hash);
        assert_eq!(
            first_info.github_repo.as_deref(),
            Some("https://github.com/fixture/repo")
        );
        assert_eq!(
            (first_info.files, first_info.added, first_info.removed),
            (2, 3, 0)
        );
        assert_eq!(first_info.email, "test@example.invalid");
        let second = rows.iter().find(|r| r.node.subject == "second").unwrap();
        let second_info = details(&second.node.hash);
        assert_eq!(second_info.message, "second\n\nbody line");
        assert_eq!(
            (second_info.files, second_info.added, second_info.removed),
            (2, 1, 0)
        );
        let merge_info = details(&head.node.hash);
        let reference = run(&(repo(&root).unwrap()
            + &format!("git show --format= --shortstat {} --\n", head.node.hash)));
        let count = |pattern| {
            regex::Regex::new(pattern)
                .unwrap()
                .captures(&reference)
                .map(|c| c[1].parse::<u64>().unwrap())
                .unwrap_or(0)
        };
        assert_eq!(
            (
                merge_info.files as u64,
                merge_info.added,
                merge_info.removed
            ),
            (
                count(r"(\d+) files? changed"),
                count(r"(\d+) insertions?\(\+\)"),
                count(r"(\d+) deletions?\(-\)")
            )
        );

        assert!(changed(&first.node.hash).iter().all(|f| f.status == "A"));
        assert_eq!(
            rows.iter()
                .find(|r| r.node.subject == "second")
                .unwrap()
                .node
                .message,
            "second\n\nbody line"
        );
        let files = changed(&head.node.hash);
        assert_eq!(files.len(), 2);
        let renamed = files
            .iter()
            .find(|f| f.old_path.as_deref() == Some("old name"))
            .unwrap();
        assert_eq!(renamed.path, "new [name]'s");
        let file = files.iter().find(|f| f.path == "project/a").unwrap();
        assert_eq!((file.added, file.removed), (Some(1), Some(0)));
        let patch = run(&tree_script(&root, &head.node.hash, Some(file)).unwrap());
        assert!(patch.contains("+three"));
        assert!(!patch.contains("main-only"));
        let patch = run(&tree_script(&root, &head.node.hash, Some(renamed)).unwrap());
        assert!(patch.contains("rename from old name"));
        run(&(repo(&root).unwrap()
            + r#"set -eu
git update-ref refs/remotes/origin/main HEAD^1
git update-ref refs/remotes/origin/base HEAD^2
git config remote.origin.url https://example.invalid/repo
git config remote.origin.fetch '+refs/heads/*:refs/remotes/origin/*'
git config branch.main.remote origin
git config branch.main.merge refs/heads/main
git branch origin/main
"#));
        let Reply::Log(colored) = (Request::Log {
            base: Some("origin/base".into()),
        })
        .load(ssh(), host.clone(), &root)
        .unwrap() else {
            panic!("history reply")
        };
        assert!(colored[0].graph.head);
        assert!(
            colored
                .iter()
                .flat_map(|r| &r.graph.output)
                .any(|l| l.color == crate::git_history_graph::Color::Remote)
        );
        assert!(
            colored
                .iter()
                .flat_map(|r| &r.graph.output)
                .any(|l| l.color == crate::git_history_graph::Color::Base)
        );
        run(&(repo(&root).unwrap()
            + "git symbolic-ref refs/remotes/origin/HEAD refs/remotes/origin/base\n"));
        let automatic = log();
        assert_eq!(
            automatic.iter().map(|r| &r.graph).collect::<Vec<_>>(),
            colored.iter().map(|r| &r.graph).collect::<Vec<_>>()
        );
        run(&(repo(&root).unwrap()
            + "git config branch.main.remote 'semi;colon'\ngit update-ref 'refs/remotes/semi;colon/master' HEAD^2\n"));
        let quoted_remote = log();
        assert!(
            quoted_remote
                .iter()
                .flat_map(|r| &r.graph.output)
                .any(|l| l.color == crate::git_history_graph::Color::Base)
        );
        let add_empty = |count| {
            run(&(repo(&root).unwrap()
                + &format!(
                    "set -eu\ni=0; while [ $i -lt {count} ]; do git commit --allow-empty -qm extra-$i; i=$((i+1)); done\n"
                )));
        };
        for (extra, label, visible) in [
            (45, "49", 49),
            (1, "50", 50),
            (1, "50+", 50),
            (1, "50+", 50),
        ] {
            add_empty(extra);
            let probe = log();
            assert!(probe.len() <= COMMIT_PROBE_LIMIT);
            let page = crate::side_panels_model::CommitHistoryPage::from_probe(probe);
            assert_eq!(page.count_label(), label);
            assert_eq!(page.rows.len(), visible);
        }
    }
}
