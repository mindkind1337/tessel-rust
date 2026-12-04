//! Read a commit's first-parent file list without disclosing unshared paths.
use super::*;

fn oid(value: &str) -> bool {
    matches!(value.len(), 40 | 64) && value.bytes().all(|b| b.is_ascii_hexdigit())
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
        .filter(|s| oid(s))
        .ok_or("Invalid commit ID.")?;
    let project = project_prefix(git, prefix).map_err(|e| bounded_err(root, &e))?;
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
