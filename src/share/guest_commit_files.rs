//! Read a commit's first-parent file list without disclosing unshared paths.
use super::*;

fn oid(value: &str) -> bool {
    matches!(value.len(), 40 | 64) && value.bytes().all(|b| b.is_ascii_hexdigit())
}

// Only literal hexadecimal IDs may become revision arguments. The caller has
// already validated the shared root; use its hardened runner and never return
// Git's ambiguity diagnostics (they can enumerate unrelated object IDs).
fn resolve_short(git: &mut dyn GitRun, prefix: &[String], hash: &str) -> Result<String> {
    resolve_object(git, prefix, hash)?.ok_or_else(|| "Commit not available.".into())
}

// A completed object probe can say "missing"; a failed/truncated probe cannot.
fn resolve_object(git: &mut dyn GitRun, prefix: &[String], hash: &str) -> Result<Option<String>> {
    let revision = format!("--disambiguate={hash}");
    let bytes =
        capture(git, prefix, &["rev-parse", &revision]).map_err(|_| "Commit not available.")?;
    let text = std::str::from_utf8(&bytes).map_err(|_| "Commit not available.")?;
    let ids: Vec<_> = text.split_whitespace().collect();
    if ids.iter().any(|id| !oid(id) || !id.starts_with(hash)) {
        return Err("Commit not available.".into());
    }
    let [id] = ids.as_slice() else {
        return Ok(None);
    };
    let kind =
        capture(git, prefix, &["cat-file", "-t", id]).map_err(|_| "Commit not available.")?;
    match kind.as_slice() {
        b"commit\n" => Ok(Some((*id).to_owned())),
        b"blob\n" | b"tree\n" | b"tag\n" => Ok(None),
        _ => Err("Commit not available.".into()),
    }
}

fn capture(git: &mut dyn GitRun, prefix: &[String], tail: &[&str]) -> Result<Vec<u8>> {
    let mut args = prefix.to_vec();
    args.extend(tail.iter().map(|s| s.to_string()));
    let out = git.run(&borrow(&args), None)?;
    if out.truncated {
        return Err("Incomplete commit file list.".into());
    }
    Ok(out.bytes)
}

// Historical directories can have disappeared. Resolve their first surviving
// ancestor, then check the real path as well as the requested name.
fn visible_path(root: &Path, project: &str, raw: &str, hide: bool) -> Option<(String, String)> {
    let rel = raw.strip_prefix(project)?;
    let allowed = |p: &str| {
        safe_relative(p) && !private_path(Path::new(p)) && !(hide && secret_name_path(Path::new(p)))
    };
    if !allowed(rel) {
        return None;
    }
    let mut ancestor = root.join(rel);
    let mut missing = Vec::new();
    while let Err(e) = std::fs::symlink_metadata(&ancestor) {
        if e.kind() != std::io::ErrorKind::NotFound || ancestor == root {
            return None;
        }
        missing.push(ancestor.file_name()?.to_os_string());
        ancestor.pop();
    }
    let mut real = ancestor.canonicalize().ok()?;
    for part in missing.into_iter().rev() {
        real.push(part);
    }
    let real = real.strip_prefix(root).ok()?.to_str()?.replace('\\', "/");
    allowed(&real).then(|| (rel.to_string(), real))
}

pub(super) fn load(
    git: &mut dyn GitRun,
    prefix: &[String],
    root: &Path,
    hide: bool,
    req: &Value,
    sticky: &impl Fn(&[String]) -> Result<Vec<bool>>,
) -> Result<Value> {
    let hash = req
        .get("commit")
        .and_then(Value::as_str)
        .filter(|s| {
            oid(s) || (7..40).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_hexdigit())
        })
        .ok_or("Invalid commit ID.")?;
    let project = project_prefix(git, prefix).map_err(|e| bounded_err(root, &e))?;
    if req.get("resolveOnly").and_then(Value::as_bool) == Some(true) {
        let commit = resolve_object(git, prefix, hash)?;
        return Ok(json!({"resolved":true,"requested":hash,"commit":commit}));
    }
    let resolved = (hash.len() < 40)
        .then(|| resolve_short(git, prefix, hash))
        .transpose()?;
    let hash = resolved.as_deref().unwrap_or(hash);
    let parents = capture(
        git,
        prefix,
        &["rev-list", "--parents", "-n", "1", hash, "--"],
    )
    .map_err(|e| bounded_err(root, &e))?;
    let parents = std::str::from_utf8(&parents).map_err(|_| "Invalid commit parents.")?;
    let ids: Vec<_> = parents.split_whitespace().collect();
    if ids.first().copied() != Some(hash) || ids.iter().any(|p| !oid(p)) {
        return Err("Invalid commit parents.".into());
    }
    let parent = ids.get(1).copied();
    let base = [
        "diff-tree",
        "-r",
        "-z",
        "-M",
        "--no-commit-id",
        "--no-ext-diff",
        "--no-textconv",
        "--no-relative",
    ];
    let read = |git: &mut dyn GitRun, flag| {
        let mut args = base.to_vec();
        args.push(flag);
        if let Some(parent) = parent {
            args.push(parent);
        } else {
            args.push("--root");
        }
        args.extend([hash, "--"]);
        capture(git, prefix, &args).map_err(|e| bounded_err(root, &e))
    };
    let names = read(git, "--name-status")?;
    let stats = read(git, "--numstat")?;
    if (!names.is_empty() && !names.ends_with(&[0]))
        || (!stats.is_empty() && !stats.ends_with(&[0]))
    {
        return Err("Incomplete commit file list.".into());
    }
    let text = std::str::from_utf8(&names).map_err(|_| "Unsupported commit path encoding.")?;
    let stats = crate::git::parse_numstat_paths(&stats, Some);
    let canonical = root
        .canonicalize()
        .map_err(|_| "Shared root unavailable.")?;
    let mut fields = text.split_terminator('\0');
    let mut rows = Vec::new();
    let mut paths = Vec::new();
    let mut hidden = 0;
    let mut processed = 0;
    let mut truncated = false;
    while let Some(status) = fields.next() {
        processed += 1;
        if processed > 5000 {
            truncated = true;
            break;
        }
        let rename = status.starts_with(['R', 'C']);
        if !(matches!(status, "A" | "D" | "M" | "T" | "U")
            || rename && status[1..].parse::<u8>().is_ok_and(|n| n <= 100))
        {
            return Err("Invalid commit change type.".into());
        }
        let first = fields.next().ok_or("Incomplete commit path.")?;
        let (old, raw) = if rename {
            (Some(first), fields.next().ok_or("Incomplete rename path.")?)
        } else {
            (None, first)
        };
        let Some((path, real)) = visible_path(&canonical, &project, raw, hide) else {
            hidden += 1;
            continue;
        };
        let origin = old.map(|p| visible_path(&canonical, &project, p, hide));
        if matches!(origin, Some(None)) {
            hidden += 1;
            continue;
        }
        let start = paths.len();
        paths.extend([path.clone(), real]);
        let (added, removed) = stats.get(raw).copied().unwrap_or_default();
        let mut row = json!({"status":&status[..1],"path":path,"added":added,"removed":removed});
        if let Some(Some((old, real))) = origin {
            row["oldPath"] = json!(old);
            paths.extend([old, real]);
        }
        rows.push((row, start..paths.len()));
    }
    let blocked = check_paths(&paths, sticky)?;
    if blocked.len() != paths.len() {
        return Err("Incomplete commit path scope.".into());
    }
    let entries: Vec<_> = rows
        .into_iter()
        .filter_map(|(row, range)| {
            if blocked[range].iter().any(|b| *b) {
                hidden += 1;
                None
            } else {
                Some(row)
            }
        })
        .collect();
    Ok(
        json!({"entries":entries,"commit":hash,"parent":parent,"hidden":hidden,"truncated":truncated}),
    )
}

/// Read the selected change, deriving its original name from Git rather than
/// trusting an oldPath supplied by the guest. Missing sides are empty only for
/// an addition/deletion, never because a Git read failed.
pub(super) fn versions(
    git: &mut dyn GitRun,
    prefix: &[String],
    root: &Path,
    hide: bool,
    req: &Value,
    sticky: &impl Fn(&[String]) -> Result<Vec<bool>>,
) -> Result<Value> {
    if req["area"].as_str() != Some("commit") {
        return Err("This version reader requires a commit.".into());
    }
    let path = req["path"]
        .as_str()
        .filter(|p| safe_relative(p))
        .ok_or("Invalid commit path.")?;
    let page = load(git, prefix, root, hide, req, sticky)?;
    let row = page["entries"]
        .as_array()
        .and_then(|rows| rows.iter().find(|r| r["path"].as_str() == Some(path)))
        .ok_or("Commit file is not shared.")?;
    let old = row["oldPath"].as_str().unwrap_or(path);
    if req
        .get("oldPath")
        .is_some_and(|p| !p.is_null() && p.as_str() != Some(old))
    {
        return Err("Commit origin does not match.".into());
    }
    let hash = page["commit"].as_str().ok_or("Invalid commit ID.")?;
    let parent = page["parent"].as_str();
    let project = project_prefix(git, prefix).map_err(|e| bounded_err(root, &e))?;
    let read = |git: &mut dyn GitRun, revision: &str, name: &str| -> Result<Vec<u8>> {
        let object = format!("{revision}:{project}{name}");
        let kind = capture(git, prefix, &["cat-file", "-t", &object])
            .map_err(|e| bounded_err(root, &e))?;
        if kind != b"blob\n" {
            return Err("Commit entry is not a file.".into());
        }
        let bytes = capture(git, prefix, &["cat-file", "blob", &object])
            .map_err(|e| bounded_err(root, &e))?;
        if bytes.len() > 2 * 1024 * 1024 {
            return Err("Commit file is too large.".into());
        }
        Ok(bytes)
    };
    let original = if let Some(parent) = parent.filter(|_| row["status"] != "A") {
        read(git, parent, old)?
    } else {
        Vec::new()
    };
    let exists = row["status"] != "D";
    let modified = if exists {
        read(git, hash, path)?
    } else {
        Vec::new()
    };
    // Check privacy again after the object reads (ignore settings and aliases
    // can change while Git is running). The dispatch rechecks guest authority.
    let canonical = root
        .canonicalize()
        .map_err(|_| "Shared root unavailable.")?;
    let mut paths = Vec::new();
    for name in [path, old] {
        let (relative, real) =
            visible_path(&canonical, &project, &format!("{project}{name}"), hide)
                .ok_or("Commit file is not shared.")?;
        paths.extend([relative, real]);
    }
    if check_paths(&paths, sticky)?.iter().any(|hidden| *hidden) {
        return Err("Commit file is not shared.".into());
    }
    if original.contains(&0) || modified.contains(&0) {
        return Ok(json!({"binary":true,"rel":path,"commit":hash,"exists":exists}));
    }
    let original = String::from_utf8(original).map_err(|_| "Unsupported commit text encoding.")?;
    let modified = String::from_utf8(modified).map_err(|_| "Unsupported commit text encoding.")?;
    Ok(json!({"original":original,"modified":modified,"rel":path,"commit":hash,"exists":exists}))
}

fn check_paths(
    paths: &[String],
    sticky: &impl Fn(&[String]) -> Result<Vec<bool>>,
) -> Result<Vec<bool>> {
    let mut result = Vec::with_capacity(paths.len());
    let mut start = 0;
    while start < paths.len() {
        let mut end = start;
        let mut bytes = 0;
        while end < paths.len() && end - start < 1000 && bytes + paths[end].len() <= 512 * 1024 {
            bytes += paths[end].len();
            end += 1;
        }
        if end == start {
            return Err("Commit path exceeds privacy check limit.".into());
        }
        let flags = sticky(&paths[start..end])?;
        if flags.len() != end - start {
            return Err("Incomplete commit path scope.".into());
        }
        result.extend(flags);
        start = end;
    }
    Ok(result)
}
#[cfg(test)]
mod tests {
    use super::*;
    struct Resolution {
        bytes: Vec<u8>,
        truncated: bool,
        fail: bool,
    }
    impl GitRun for Resolution {
        fn run(&mut self, args: &[&str], _input: Option<&[u8]>) -> Result<Capture> {
            if args.get(1) == Some(&"cat-file") {
                assert_eq!(
                    args,
                    [
                        "safe-prefix",
                        "cat-file",
                        "-t",
                        format!("abc1234{}", "0".repeat(33)).as_str()
                    ]
                );
                return Ok(Capture {
                    bytes: b"commit\n".to_vec(),
                    truncated: false,
                });
            }
            assert_eq!(args, ["safe-prefix", "rev-parse", "--disambiguate=abc1234"]);
            if self.fail {
                return Err("private host path and ambiguous objects".into());
            }
            Ok(Capture {
                bytes: self.bytes.clone(),
                truncated: self.truncated,
            })
        }
    }
    #[test]
    fn guest_commit_files_short_resolution_requires_one_matching_full_id() {
        let id = format!("abc1234{}", "0".repeat(33));
        let prefix = vec!["safe-prefix".into()];
        let mut git = Resolution {
            bytes: format!("{id}\n").into_bytes(),
            truncated: false,
            fail: false,
        };
        assert_eq!(resolve_short(&mut git, &prefix, "abc1234").unwrap(), id);
        for bytes in [
            Vec::new(),
            b"HEAD\n".to_vec(),
            format!("{id}\n{id}\n").into_bytes(),
            format!("{}\n", "b".repeat(40)).into_bytes(),
            vec![0xff],
        ] {
            git.bytes = bytes;
            assert_eq!(
                resolve_short(&mut git, &prefix, "abc1234").unwrap_err(),
                "Commit not available."
            );
        }
        git.bytes = id.into_bytes();
        git.truncated = true;
        assert_eq!(
            resolve_short(&mut git, &prefix, "abc1234").unwrap_err(),
            "Commit not available."
        );
        git.truncated = false;
        git.fail = true;
        assert_eq!(
            resolve_short(&mut git, &prefix, "abc1234").unwrap_err(),
            "Commit not available."
        );
    }
    #[test]
    fn guest_commit_files_resolution_only_keeps_missing_separate_from_failures() {
        let prefix = vec!["safe-prefix".into()];
        let mut git = Resolution {
            bytes: vec![],
            truncated: false,
            fail: false,
        };
        assert_eq!(resolve_object(&mut git, &prefix, "abc1234").unwrap(), None);
        git.fail = true;
        assert_eq!(
            resolve_object(&mut git, &prefix, "abc1234").unwrap_err(),
            "Commit not available."
        );
        git.fail = false;
        git.truncated = true;
        assert!(resolve_object(&mut git, &prefix, "abc1234").is_err());
        git.truncated = false;
        git.bytes = b"malformed host output".to_vec();
        assert!(resolve_object(&mut git, &prefix, "abc1234").is_err());
    }
    #[test]
    fn guest_commit_files_privacy_batches_preserve_every_path_and_flag() {
        let paths: Vec<_> = (0..20001).map(|i| format!("file-{i}")).collect();
        let result = check_paths(&paths, &|batch| {
            assert!(batch.len() <= 1000);
            assert!(batch.iter().map(String::len).sum::<usize>() <= 512 * 1024);
            Ok(batch.iter().map(|p| p.ends_with("1000")).collect())
        })
        .unwrap();
        assert_eq!(result.len(), paths.len());
        assert!(result[1000]);
        assert!(result[11000]);
        assert!(!result[1001]);
        assert!(check_paths(&paths, &|_| Ok(vec![])).is_err());
    }
}
