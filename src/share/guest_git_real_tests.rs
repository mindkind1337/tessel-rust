//! Real Git boundaries with an empty synthetic home/config and disposable repositories.
use super::*;
use std::{path::PathBuf, process::Command};
struct RealGit {
    root: PathBuf,
    home: PathBuf,
}
impl GitRun for RealGit {
    fn run(&mut self, args: &[&str], _input: Option<&[u8]>) -> Result<Capture> {
        let mut command = Command::new("git");
        command.env_clear();
        for key in ["PATH", "SystemRoot", "WINDIR", "COMSPEC", "PATHEXT"] {
            if let Some(value) = std::env::var_os(key) {
                command.env(key, value);
            }
        }
        command
            .env("HOME", &self.home)
            .env("USERPROFILE", &self.home)
            .env("APPDATA", &self.home)
            .env("LOCALAPPDATA", &self.home)
            .env("TEMP", &self.home)
            .env("TMP", &self.home)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", self.home.join("empty-config"))
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_OPTIONAL_LOCKS", "0");
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        let output = command
            .args(args)
            .current_dir(&self.root)
            .output()
            .map_err(|e| e.to_string())?;
        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr).into_owned());
        }
        Ok(Capture {
            bytes: output.stdout,
            truncated: false,
        })
    }
}
struct Repo {
    _dir: tempfile::TempDir,
    git: RealGit,
    hooks: PathBuf,
}
impl Repo {
    fn new() -> Self {
        let dir = tempfile::Builder::new()
            .prefix("guest-git-real-")
            .tempdir_in(std::env::current_dir().unwrap())
            .unwrap();
        let root = dir.path().join("repo");
        let home = dir.path().join("home");
        let hooks = dir.path().join("empty-hooks");
        for path in [&root, &home, &hooks] {
            std::fs::create_dir_all(path).unwrap();
        }
        std::fs::write(home.join("empty-config"), b"").unwrap();
        let mut git = RealGit { root, home };
        git.run(&["init", "-q", "--template", hooks.to_str().unwrap()], None)
            .unwrap();
        git.run(&["config", "user.name", "Synthetic Guest Test"], None)
            .unwrap();
        git.run(&["config", "user.email", "guest@example.invalid"], None)
            .unwrap();
        Self {
            _dir: dir,
            git,
            hooks,
        }
    }
    fn command(&mut self, args: &[&str]) -> Vec<u8> {
        self.git.run(args, None).unwrap().bytes
    }
    fn write(&self, path: &str, content: &str) {
        let path = self.git.root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }
    fn request(&mut self, op: &str, req: Value) -> Result<Value> {
        let root = self.git.root.clone();
        dispatch_with(
            &mut self.git,
            &root,
            true,
            true,
            op,
            &req,
            &self.hooks,
            &mut || Ok(()),
        )
    }
    fn baseline(&mut self) {
        self.command(&["add", "--all"]);
        self.command(&[
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-q",
            "--no-gpg-sign",
            "-m",
            "baseline",
        ]);
    }
}
#[test]
fn real_guest_discard_never_recurses_into_host_submodules() {
    let mut source = Repo::new();
    source.write("note.txt", "committed");
    source.baseline();
    let mut parent = Repo::new();
    let source_path = source.git.root.to_string_lossy().into_owned();
    parent.command(&[
        "-c",
        "protocol.file.allow=always",
        "submodule",
        "add",
        "--",
        &source_path,
        "sub",
    ]);
    parent.baseline();
    parent.command(&["config", "submodule.recurse", "true"]);
    parent.write("sub/note.txt", "local edits");
    // Positive control: host configuration genuinely expands ordinary checkout.
    parent.command(&["checkout", "--", "sub"]);
    assert_eq!(
        std::fs::read_to_string(parent.git.root.join("sub/note.txt")).unwrap(),
        "committed"
    );
    parent.write("sub/note.txt", "local edits");
    let head_before = parent.command(&["-C", "sub", "rev-parse", "HEAD"]);
    parent
        .request("scm.discard", json!({"path":"sub"}))
        .unwrap();
    assert_eq!(
        std::fs::read_to_string(parent.git.root.join("sub/note.txt")).unwrap(),
        "local edits"
    );
    assert_eq!(
        parent.command(&["-C", "sub", "rev-parse", "HEAD"]),
        head_before
    );
}

#[test]
fn real_guest_git_never_runs_hooks_fsmonitor_or_signing_program() {
    let mut repo = Repo::new();
    repo.write("visible.txt", "before");
    repo.baseline();
    for hook in [
        "pre-commit",
        "prepare-commit-msg",
        "commit-msg",
        "post-commit",
        "post-index-change",
        "reference-transaction",
    ] {
        repo.write(
            &format!(".git/hooks/{hook}"),
            "#!/bin/sh\nprintf called > marker-hook\nexit 0\n",
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(
                repo.git.root.join(format!(".git/hooks/{hook}")),
                std::fs::Permissions::from_mode(0o755),
            )
            .unwrap();
        }
    }
    repo.write(
        ".git/helper",
        "#!/bin/sh\nprintf called > marker-helper\nexit 1\n",
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(
            repo.git.root.join(".git/helper"),
            std::fs::Permissions::from_mode(0o755),
        )
        .unwrap();
    }
    repo.command(&["config", "core.fsmonitor", ".git/helper"]);
    repo.command(&["config", "gpg.program", ".git/helper"]);
    repo.command(&["config", "commit.gpgsign", "true"]);
    repo.write("visible.txt", "after");
    repo.request("scm.status", json!({})).unwrap();
    repo.request("scm.stage", json!({"path":"visible.txt"}))
        .unwrap();
    repo.request("scm.commit", json!({"message":"guest change"}))
        .unwrap();
    assert!(!repo.git.root.join("marker-hook").exists());
    assert!(!repo.git.root.join("marker-helper").exists());
    let commit = repo.command(&["cat-file", "commit", "HEAD"]);
    assert!(!String::from_utf8_lossy(&commit).contains("gpgsig"));
}
#[test]
fn real_guest_git_hides_private_diff_and_refuses_filtered_stage() {
    let mut repo = Repo::new();
    repo.write("visible.txt", "before");
    repo.write(".env", "PRIVATE_BEFORE");
    repo.baseline();
    repo.write("visible.txt", "after");
    repo.write(".env", "PRIVATE_AFTER");
    let status = repo.request("scm.status", json!({})).unwrap();
    assert!(status["status"].as_str().unwrap().contains("visible.txt"));
    assert!(!status.to_string().contains(".env"));
    let diff = repo.request("scm.diff", json!({})).unwrap();
    assert!(diff["diff"].as_str().unwrap().contains("after"));
    assert!(!diff.to_string().contains("PRIVATE_"));
    assert!(repo.request("scm.diff", json!({"path":".env"})).is_err());
    repo.write(".gitattributes", "*.dat filter=Crypt\n");
    repo.write("payload.dat", "plaintext");
    repo.command(&[
        "config",
        "filter.Crypt.clean",
        "sh -c 'printf called > marker-filter; cat'",
    ]);
    assert!(
        repo.request("scm.stage", json!({"path":"payload.dat"}))
            .is_err()
    );
    assert!(!repo.git.root.join("marker-filter").exists());
    assert!(
        repo.command(&["diff", "--cached", "--name-only"])
            .is_empty()
    );
}
#[test]
fn real_guest_git_subproject_status_diff_and_commit_stay_in_scope() {
    let mut repo = Repo::new();
    repo.write("project/visible.txt", "before");
    repo.write("outside.txt", "outside before");
    repo.baseline();
    repo.write("project/visible.txt", "after");
    repo.write("outside.txt", "outside after");
    repo.command(&["add", "outside.txt"]);
    let top = repo.git.root.clone();
    repo.git.root = top.join("project");
    let status = repo.request("scm.status", json!({})).unwrap();
    assert!(status["status"].as_str().unwrap().contains("visible.txt"));
    assert!(!status.to_string().contains("outside"));
    let diff = repo
        .request("scm.diff", json!({"path":"visible.txt"}))
        .unwrap();
    assert!(diff["diff"].as_str().unwrap().contains("after"));
    assert!(!diff.to_string().contains("outside"));
    repo.request("scm.stage", json!({"path":"visible.txt"}))
        .unwrap();
    assert!(
        repo.request(
            "scm.commit",
            json!({"message":"must refuse outside staged work"})
        )
        .is_err()
    );
    for magic in [":/", "*", "../outside.txt"] {
        assert!(repo.request("scm.stage", json!({"path":magic})).is_err());
    }
}
#[test]
fn real_git_config_origin_format_is_nul_paired() {
    let mut repo = Repo::new();
    repo.write(
        "included.conf",
        "[filter \"CaseSensitive\"]\n clean = cat\n",
    );
    repo.command(&["config", "include.path", "../included.conf"]);
    let config = repo.command(&["config", "--includes", "-z", "--show-origin", "--list"]);
    let records: Vec<_> = config
        .split(|&b| b == 0)
        .filter(|s| !s.is_empty())
        .collect();
    assert_eq!(records.len() % 2, 0);
    assert!(
        records
            .as_chunks::<2>()
            .0
            .iter()
            .any(|pair| pair[0].starts_with(b"file:")
                && pair[1].starts_with(b"filter.CaseSensitive.clean\n"))
    );
}

#[test]
fn real_guest_git_refuses_empty_and_missing_mutable_includes() {
    let mut repo = Repo::new();
    repo.write("visible.txt", "data");
    repo.baseline();
    repo.command(&["config", "include.path", "../included.conf"]);
    for content in [
        None,
        Some(""),
        Some("[filter \"NewDriver\"]\n clean = cat\n"),
    ] {
        if let Some(content) = content {
            repo.write("included.conf", content);
        }
        assert!(repo.request("scm.status", json!({})).is_err());
    }
}
#[test]
fn real_guest_git_refuses_config_editable_in_another_shared_project() {
    let mut repo = Repo::new();
    let other = repo._dir.path().join("other-project");
    std::fs::create_dir(&other).unwrap();
    let include = other
        .join("future.conf")
        .to_string_lossy()
        .replace('\\', "/");
    repo.command(&["config", "include.path", &include]);
    let root = repo.git.root.clone();
    let roots = vec![root.clone(), other];
    let result = dispatch_with_roots(
        &mut repo.git,
        &root,
        &roots,
        None,
        true,
        true,
        "scm.status",
        &json!({}),
        &repo.hooks,
        &mut || Ok(()),
    );
    assert!(result.is_err());
}

#[test]
fn real_guest_file_history_is_scoped_paged_and_redacted() {
    let mut repo = Repo::new();
    repo.write("visible[1].txt", "first");
    repo.write("visible1.txt", "other");
    repo.write(".env", "private");
    repo.baseline();
    repo.write("visible1.txt", "unrelated");
    repo.command(&["commit", "-qam", "unrelated"]);
    repo.write("visible[1].txt", "second");
    repo.command(&[
        "commit",
        "-qam",
        "contact person@example.org or other%40example.org",
    ]);
    repo.write("visible[1].txt", "unsaved");
    let query = |limit| json!({"path":"visible[1].txt","limit":limit});
    let page = repo.request("scm.fileHistory", query(1)).unwrap();
    assert_eq!(page["items"].as_array().unwrap().len(), 1);
    assert_eq!(page["hasMore"], true);
    assert_eq!(page["uncommitted"], true);
    assert_eq!(page["rel"], "visible[1].txt");
    assert!(page["items"][0]["time"].as_i64().unwrap() > 1_000_000_000_000);
    assert!(!page.to_string().contains("example."));
    let all = repo.request("scm.fileHistory", query(50)).unwrap();
    assert_eq!(all["hasMore"], false);
    assert_eq!(all["items"].as_array().unwrap().len(), 2);
    assert_eq!(all["items"][1]["message"], "baseline");
    assert!(repo.request("scm.fileHistory", query(201)).is_err());
    repo.command(&["config", "log.follow", "true"]);
    repo.command(&["mv", "visible[1].txt", "renamed.txt"]);
    repo.command(&["commit", "-qm", "renamed"]);
    let renamed = repo
        .request("scm.fileHistory", json!({"path":"renamed.txt"}))
        .unwrap();
    assert_eq!(renamed["items"].as_array().unwrap().len(), 3);
    assert_eq!(renamed["items"][2]["message"], "baseline");
    assert_eq!(renamed["items"][0]["message"], "renamed");
    for path in [".env", ".git/config", "../outside", ""] {
        assert!(
            repo.request("scm.fileHistory", json!({"path":path}))
                .is_err()
        );
    }
}

#[test]
fn real_guest_file_history_stops_before_private_and_outside_renames() {
    let mut repo = Repo::new();
    repo.write("unshared.txt", "outside origin");
    repo.write(" project/.env", "private origin");
    repo.baseline();
    repo.command(&["mv", "unshared.txt", " project/from-outside"]);
    repo.command(&["mv", " project/.env", " project/from-private"]);
    repo.command(&["commit", "-qm", "hidden origin details"]);
    repo.write(" project/from-outside", "visible edit");
    repo.write(" project/from-private", "visible edit too");
    repo.command(&["commit", "-qam", "public change"]);
    repo.git.root = repo.git.root.join(" project");
    for path in ["from-outside", "from-private"] {
        let page = repo
            .request("scm.fileHistory", json!({"path":path,"limit":1}))
            .unwrap();
        assert_eq!(page["items"].as_array().unwrap().len(), 1);
        assert_eq!(page["items"][0]["message"], "public change");
        assert_eq!(page["hasMore"], false);
    }
}

#[test]
fn guest_history_sticky_rename_boundary_discards_the_rename_record() {
    let dir = tempfile::tempdir().unwrap();
    let bytes = b"\0latest\0\nM\0folder/new.txt\0\0boundary\0\nR100\0folder/old.txt\0folder/new.txt\0\0older\0\nA\0folder/old.txt\0";
    let retained =
        visible_history_records(bytes, "folder/", "new.txt", dir.path(), true, &|names| {
            assert_eq!(names, ["old.txt"]);
            Ok(vec![true])
        })
        .unwrap();
    assert_eq!(retained, ["latest"]);
}

#[test]
fn real_guest_project_history_pages_metadata_and_remote_refs_without_emails() {
    let mut repo = Repo::new();
    assert_eq!(
        repo.request("scm.history", json!({})).unwrap()["items"],
        json!([])
    );
    repo.write("visible.txt", "one");
    repo.baseline();
    let initial = String::from_utf8(repo.command(&["rev-parse", "HEAD"]))
        .unwrap()
        .trim()
        .to_string();
    repo.command(&["branch", "-M", "main"]);
    repo.command(&["update-ref", "refs/remotes/origin/main", &initial]);
    repo.command(&["update-ref", "refs/remotes/origin/base", &initial]);
    repo.command(&[
        "config",
        "remote.origin.url",
        "https://example.invalid/repo",
    ]);
    repo.command(&[
        "config",
        "remote.origin.fetch",
        "+refs/heads/*:refs/remotes/origin/*",
    ]);
    repo.command(&["config", "branch.main.remote", "origin"]);
    repo.command(&["config", "branch.main.merge", "refs/heads/main"]);
    repo.write("visible.txt", "two");
    repo.command(&["add", "visible.txt"]);
    repo.command(&[
        "-c",
        "commit.gpgsign=false",
        "commit",
        "-q",
        "-m",
        "Contact hidden@example.invalid",
        "-m",
        "Signed-off-by: Person <hidden@example.invalid>",
    ]);
    repo.command(&["tag", "v1"]);
    let first = repo
        .request("scm.history", json!({"limit":1,"base":"origin/base"}))
        .unwrap();
    assert_eq!(first["items"].as_array().unwrap().len(), 1);
    assert_eq!(first["hasMore"], true);
    assert_eq!(first["currentRef"]["id"], "refs/heads/main");
    assert_eq!(first["remoteRef"]["revision"], initial);
    assert_eq!(first["baseRef"]["id"], "refs/remotes/origin/base");
    assert_eq!(first["mergeBase"], initial);
    assert!(!first.to_string().contains("@example.invalid"));
    assert!(first["items"][0]["authorEmail"].is_null());
    assert_eq!(first["items"][0]["parentIds"][0], initial);
    assert!(
        first["items"][0]["references"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["id"] == "refs/tags/v1")
    );
    let full = repo.request("scm.history", json!({"limit":50})).unwrap();
    assert_eq!(full["items"].as_array().unwrap().len(), 2);
    assert_eq!(full["hasMore"], false);
    let root = repo.git.root.clone();
    let observer = dispatch_with(
        &mut repo.git,
        &root,
        false,
        true,
        "scm.history",
        &json!({}),
        &repo.hooks,
        &mut || Ok(()),
    )
    .unwrap();
    assert_eq!(observer["items"], full["items"]);

    for req in [
        json!({"limit":0}),
        json!({"limit":201}),
        json!({"limit":1.5}),
        json!({"base":"--output=x"}),
        json!({"base":"HEAD~1"}),
    ] {
        assert!(repo.request("scm.history", req).is_err());
    }
    repo.command(&["checkout", "--detach", "-q"]);
    assert_eq!(
        repo.request("scm.history", json!({})).unwrap()["currentRef"]["category"],
        "commits"
    );
}

#[test]
fn real_guest_project_history_confines_subfolder_and_disables_hooks() {
    let mut repo = Repo::new();
    repo.write("shared/visible.txt", "one");
    repo.baseline();
    repo.write("outside.txt", "private sibling");
    repo.command(&["add", "outside.txt"]);
    repo.command(&[
        "-c",
        "commit.gpgsign=false",
        "commit",
        "-q",
        "-m",
        "OUTSIDE_ONLY",
    ]);
    repo.write(".git/hook", "#!/bin/sh\nprintf called > marker-history\n");
    repo.command(&["config", "core.fsmonitor", ".git/hook"]);
    repo.git.root = repo.git.root.join("shared");
    let page = repo.request("scm.history", json!({})).unwrap();
    assert_eq!(page["items"].as_array().unwrap().len(), 1);
    assert_eq!(page["items"][0]["subject"], "baseline");
    assert!(!page.to_string().contains("OUTSIDE_ONLY"));
    assert!(
        !repo
            .git
            .root
            .parent()
            .unwrap()
            .join("marker-history")
            .exists()
    );
}

fn head(repo: &mut Repo) -> String {
    String::from_utf8(repo.command(&["rev-parse", "HEAD"]))
        .unwrap()
        .trim()
        .to_string()
}
#[test]
fn real_guest_commit_files_handles_root_commit_counts_and_private_paths() {
    let mut repo = Repo::new();
    repo.write("visible.txt", "one\ntwo\n");
    repo.write(".env", "SYNTHETIC=private");
    repo.baseline();
    let hash = head(&mut repo);
    let page = repo
        .request("scm.commitFiles", json!({"commit":hash}))
        .unwrap();
    assert_eq!(page["entries"].as_array().unwrap().len(), 1);
    assert_eq!(page["entries"][0]["path"], "visible.txt");
    assert_eq!(page["entries"][0]["added"], 2);
    assert_eq!(page["entries"][0]["removed"], 0);
    assert_eq!(page["hidden"], 1);
    assert!(page["parent"].is_null());
    assert!(!page.to_string().contains(".env"));
    for invalid in ["HEAD", "--all", "abc1234", "HEAD:path", "../../private"] {
        assert!(
            repo.request("scm.commitFiles", json!({"commit":invalid}))
                .is_err()
        );
    }
}
#[test]
fn real_guest_commit_files_resolves_abbreviations_without_disclosing_unshared_paths() {
    let mut repo = Repo::new();
    repo.write("shared/visible.txt", "visible\n");
    repo.write("shared/.env", "SYNTHETIC=private\n");
    repo.write("outside.txt", "outside\n");
    repo.baseline();
    let id = head(&mut repo);
    repo.git.root = repo.git.root.join("shared");
    let full = repo
        .request("scm.commitFiles", json!({"commit":id}))
        .unwrap();
    for length in [7, 12, 39] {
        let short = repo
            .request("scm.commitFiles", json!({"commit":&id[..length]}))
            .unwrap();
        assert_eq!(short, full);
        assert_eq!(short["commit"], id);
        assert_eq!(short["entries"][0]["path"], "visible.txt");
        assert!(!short.to_string().contains("outside.txt"));
        assert!(!short.to_string().contains(".env"));
        assert!(short.get("author").is_none() && short.get("message").is_none());
        let resolved = repo
            .request(
                "scm.commitFiles",
                json!({"commit":&id[..length],"resolveOnly":true}),
            )
            .unwrap();
        assert_eq!(
            resolved,
            json!({"resolved":true,"requested":&id[..length],"commit":id})
        );
    }
    let versions = repo
        .request(
            "scm.versions",
            json!({"commit":&id[..7],"area":"commit","path":"visible.txt"}),
        )
        .unwrap();
    assert_eq!(versions["commit"], id);
    assert_eq!(versions["modified"], "visible\n");
    assert!(
        repo.request(
            "scm.versions",
            json!({"commit":&id[..7],"area":"commit","path":".env"})
        )
        .is_err()
    );
}
#[test]
fn real_guest_commit_files_rejects_tag_blob_tree_and_revision_expressions() {
    let mut repo = Repo::new();
    repo.write("visible.txt", "text\n");
    repo.baseline();
    repo.command(&[
        "-c",
        "tag.gpgsign=false",
        "tag",
        "-a",
        "annotated",
        "-m",
        "tag fixture",
    ]);
    for object in ["HEAD:visible.txt", "HEAD^{tree}", "refs/tags/annotated"] {
        let id = String::from_utf8(repo.command(&["rev-parse", object])).unwrap();
        let resolved = repo
            .request(
                "scm.commitFiles",
                json!({"commit":&id[..7],"resolveOnly":true}),
            )
            .unwrap();
        assert_eq!(
            resolved,
            json!({"resolved":true,"requested":&id[..7],"commit":null})
        );
        assert!(
            repo.request("scm.commitFiles", json!({"commit":&id[..7]}))
                .is_err(),
            "{object}"
        );
    }
    let missing = "0".repeat(40);
    assert_eq!(
        repo.request(
            "scm.commitFiles",
            json!({"commit":missing,"resolveOnly":true})
        )
        .unwrap(),
        json!({"resolved":true,"requested":missing,"commit":null})
    );
    let id = head(&mut repo);
    for value in [
        format!("{}^", &id[..7]),
        format!("{}:visible.txt", &id[..7]),
        id[..6].to_string(),
        "--all".into(),
        "HEAD".into(),
        "x".repeat(40),
        "a".repeat(41),
    ] {
        assert!(
            repo.request("scm.commitFiles", json!({"commit":value}))
                .is_err()
        );
    }
}
#[test]
fn real_guest_commit_files_hexadecimal_branch_cannot_shadow_an_object_prefix() {
    let mut repo = Repo::new();
    repo.write("visible.txt", "first\n");
    repo.baseline();
    let first = head(&mut repo);
    repo.write("visible.txt", "second\n");
    repo.baseline();
    let second = head(&mut repo);
    assert_ne!(first, second);
    repo.command(&["branch", &first[..7], &second]);
    let page = repo
        .request("scm.commitFiles", json!({"commit":&first[..7]}))
        .unwrap();
    assert_eq!(page["commit"], first);
    assert!(page["parent"].is_null());
    let content = repo
        .request(
            "scm.versions",
            json!({"area":"commit","path":"visible.txt","commit":&first[..7]}),
        )
        .unwrap();
    assert_eq!(content["modified"], "first\n");
}
#[test]
fn real_guest_commit_files_checks_both_rename_paths_and_deleted_directories() {
    let mut repo = Repo::new();
    repo.write("shared/old.txt", "same content\n");
    repo.write("outside.txt", "outside content\n");
    repo.baseline();
    repo.command(&["mv", "shared/old.txt", "shared/new.txt"]);
    repo.baseline();
    let rename = head(&mut repo);
    let root = repo.git.root.clone();
    repo.git.root = root.join("shared");
    let page = repo
        .request("scm.commitFiles", json!({"commit":rename}))
        .unwrap();
    assert_eq!(page["entries"][0]["status"], "R");
    assert_eq!(page["entries"][0]["oldPath"], "old.txt");
    assert_eq!(page["entries"][0]["path"], "new.txt");
    repo.git.root = root.clone();
    repo.command(&["mv", "outside.txt", "shared/imported.txt"]);
    repo.baseline();
    let imported = head(&mut repo);
    repo.git.root = root.join("shared");
    let page = repo
        .request("scm.commitFiles", json!({"commit":imported}))
        .unwrap();
    assert_eq!(page["entries"], json!([]));
    assert_eq!(page["hidden"], 1);
    assert!(!page.to_string().contains("outside.txt"));
    repo.git.root = root.clone();
    repo.write("shared/deleted/old.txt", "old\n");
    repo.baseline();
    repo.command(&["rm", "-r", "shared/deleted"]);
    repo.baseline();
    let deleted = head(&mut repo);
    repo.git.root = root.join("shared");
    let page = repo
        .request("scm.commitFiles", json!({"commit":deleted}))
        .unwrap();
    assert_eq!(page["entries"][0]["path"], "deleted/old.txt");
    assert_eq!(page["entries"][0]["status"], "D");
}
#[test]
fn real_guest_commit_files_hides_aliases_to_private_directories() {
    let mut repo = Repo::new();
    repo.write("alias/key.txt", "synthetic\n");
    repo.baseline();
    let hash = head(&mut repo);
    std::fs::rename(repo.git.root.join("alias"), repo.git.root.join(".ssh")).unwrap();
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let out = Command::new("cmd")
            .args(["/D", "/C", "mklink", "/J"])
            .arg(repo.git.root.join("alias"))
            .arg(repo.git.root.join(".ssh"))
            .creation_flags(0x08000000)
            .output()
            .unwrap();
        assert!(out.status.success());
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(repo.git.root.join(".ssh"), repo.git.root.join("alias")).unwrap();
    let page = repo
        .request("scm.commitFiles", json!({"commit":hash}))
        .unwrap();
    assert_eq!(page["entries"], json!([]));
    assert_eq!(page["hidden"], 1);
    assert!(!page.to_string().contains("key.txt"));
}

#[test]
fn real_guest_commit_files_and_history_refuse_bare_repository_roots() {
    let mut repo = Repo::new();
    repo.write("visible.txt", "fixture");
    repo.baseline();
    let hash = head(&mut repo);
    let root = repo.git.root.clone();
    let bare = root.parent().unwrap().join("bare");
    repo.command(&[
        "clone",
        "--bare",
        "--no-hardlinks",
        root.to_str().unwrap(),
        bare.to_str().unwrap(),
    ]);
    for folder in [&bare, &bare.join("objects")] {
        repo.git.root = folder.to_path_buf();
        for op in ["scm.history", "scm.commitFiles", "scm.versions"] {
            let error = repo.request(op, json!({"commit":hash})).unwrap_err();
            assert_eq!(error, "Git metadata is not shared.");
        }
        assert_eq!(
            repo.request("scm.commitFiles", json!({"commit":hash,"resolveOnly":true}))
                .unwrap_err(),
            "Git metadata is not shared."
        );
    }
}

#[test]
fn real_guest_commit_versions_round_trip_add_modify_rename_delete() {
    let mut repo = Repo::new();
    repo.write("folder/a.txt", "before\n");
    repo.baseline();
    let first = head(&mut repo);
    let ask = |repo: &mut Repo, hash: &str, path: &str| {
        repo.request(
            "scm.versions",
            json!({"area":"commit","commit":hash,"path":path}),
        )
        .unwrap()
    };
    let added = ask(&mut repo, &first, "folder/a.txt");
    assert_eq!(added["original"], "");
    assert_eq!(added["modified"], "before\n");
    repo.write("folder/a.txt", "after\n");
    repo.baseline();
    let changed = head(&mut repo);
    let page = ask(&mut repo, &changed, "folder/a.txt");
    assert_eq!(page["original"], "before\n");
    assert_eq!(page["modified"], "after\n");
    repo.command(&["mv", "folder/a.txt", "folder/b.txt"]);
    repo.baseline();
    let renamed = head(&mut repo);
    let page = ask(&mut repo, &renamed, "folder/b.txt");
    assert_eq!(page["original"], "after\n");
    assert_eq!(page["modified"], "after\n");
    repo.command(&["rm", "-r", "folder"]);
    repo.baseline();
    let deleted = head(&mut repo);
    let page = ask(&mut repo, &deleted, "folder/b.txt");
    assert_eq!(page["original"], "after\n");
    assert_eq!(page["modified"], "");
    assert_eq!(page["exists"], false);
    // Historical text remains the original blob, independent of working tree.
    repo.write("folder/a.txt", "working tree\n");
    assert_eq!(
        ask(&mut repo, &first, "folder/a.txt")["modified"],
        "before\n"
    );
}

#[test]
fn real_guest_commit_versions_confines_subproject_and_rejects_spoofed_origin() {
    let mut repo = Repo::new();
    repo.write("shared/a.txt", "visible\n");
    repo.write("private.txt", "outside\n");
    repo.write("shared/.env", "SYNTHETIC=private\n");
    repo.baseline();
    let hash = head(&mut repo);
    let root = repo.git.root.clone();
    repo.git.root = root.join("shared");
    let request = json!({"area":"commit","commit":hash,"path":"a.txt"});
    assert_eq!(
        repo.request("scm.versions", request.clone()).unwrap()["modified"],
        "visible\n"
    );
    for path in [
        "../private.txt",
        "private.txt",
        ".env",
        ".git/config",
        "",
        "a.txt:other",
    ] {
        let mut invalid = request.clone();
        invalid["path"] = json!(path);
        assert!(repo.request("scm.versions", invalid).is_err());
    }
    let mut invalid = request.clone();
    invalid["oldPath"] = json!("../private.txt");
    assert!(repo.request("scm.versions", invalid).is_err());
    let mut invalid = request;
    invalid["area"] = json!("unstaged");
    assert!(repo.request("scm.versions", invalid).is_err());
}

#[test]
fn real_guest_commit_versions_distinguishes_binary_oversize_and_invalid_encoding() {
    let mut repo = Repo::new();
    repo.write("binary.dat", "a\0b");
    repo.write("large.txt", &"x".repeat(2 * 1024 * 1024 + 1));
    std::fs::write(repo.git.root.join("invalid.txt"), [0xff, 0xfe]).unwrap();
    repo.baseline();
    let hash = head(&mut repo);
    let page = repo
        .request(
            "scm.versions",
            json!({"area":"commit","commit":hash,"path":"binary.dat"}),
        )
        .unwrap();
    assert_eq!(page["binary"], true);
    assert!(page.get("original").is_none());
    assert!(page.get("modified").is_none());
    for path in ["large.txt", "invalid.txt"] {
        assert!(
            repo.request(
                "scm.versions",
                json!({"area":"commit","commit":hash,"path":path})
            )
            .is_err()
        );
    }
}
