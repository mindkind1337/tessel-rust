//! Immutable local commit changes, preserving Git's NUL-framed path records.
use super::{CommitChangedFile, run_git_safe};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

pub fn repository_root(cwd: &Path) -> Result<PathBuf, String> {
    let raw = run_git_safe(cwd, &["rev-parse", "--show-toplevel"])?;
    let root = PathBuf::from(raw.strip_suffix('\n').unwrap_or(&raw));
    if !root.is_absolute() {
        return Err("Invalid Git repository root.".into());
    }
    dunce::canonicalize(root).map_err(|error| error.to_string())
}

fn oid(value: &str) -> bool {
    matches!(value.len(), 40 | 64) && value.bytes().all(|b| b.is_ascii_hexdigit())
}
fn path(value: &str) -> bool {
    !value.is_empty()
        && !value.contains(['\0', '\u{fffd}'])
        && !value.starts_with('/')
        && !value.split('/').any(|p| matches!(p, "" | "." | ".."))
        // Git can store Unix backslash/colon names. On Windows these must not
        // become drive-relative paths or alternate separators in document paths.
        && (!cfg!(windows)
            || (!value.starts_with('\\')
                && value.as_bytes().get(1) != Some(&b':')
                && !value.split('\\').any(|p| matches!(p, "" | "." | ".."))))
}
fn records(raw: &str) -> Result<Vec<&str>, String> {
    if raw.is_empty() {
        return Ok(vec![]);
    }
    Ok(raw
        .strip_suffix('\0')
        .ok_or("Incomplete commit file records.")?
        .split('\0')
        .collect())
}

pub fn parse(names: &str, stats: &str) -> Result<Vec<CommitChangedFile>, String> {
    let mut counts = HashMap::new();
    let stat_records = records(stats)?;
    let mut stat_records = stat_records.into_iter();
    while let Some(record) = stat_records.next() {
        let mut fields = record.splitn(3, '\t');
        let added = fields.next().ok_or("Missing additions.")?;
        let removed = fields.next().ok_or("Missing deletions.")?;
        let mut name = fields.next().ok_or("Missing statistics path.")?;
        if name.is_empty() {
            stat_records
                .next()
                .filter(|p| path(p))
                .ok_or("Invalid rename source.")?;
            name = stat_records.next().ok_or("Missing rename destination.")?;
        }
        if !path(name) {
            return Err("Invalid commit path.".into());
        }
        let values = if added == "-" && removed == "-" {
            (None, None)
        } else {
            (
                Some(added.parse::<u32>().map_err(|_| "Invalid additions.")?),
                Some(removed.parse::<u32>().map_err(|_| "Invalid deletions.")?),
            )
        };
        if counts.insert(name, values).is_some() {
            return Err("Duplicate commit statistics.".into());
        }
    }
    let mut result = Vec::new();
    let name_records = records(names)?;
    let mut fields = name_records.into_iter();
    while let Some(status) = fields.next() {
        let rename = status.starts_with(['R', 'C']);
        if !(matches!(status, "A" | "D" | "M" | "T" | "U")
            || rename && status[1..].parse::<u8>().is_ok_and(|n| n <= 100))
        {
            return Err("Invalid commit change type.".into());
        }
        let mut next_path = || {
            fields
                .next()
                .filter(|p| path(p))
                .ok_or("Invalid commit path.")
        };
        let old_path = if rename {
            Some(next_path()?.to_owned())
        } else {
            None
        };
        let name = next_path()?;
        let (added, removed) = counts.remove(name).ok_or("Missing commit statistics.")?;
        result.push(CommitChangedFile {
            added,
            removed,
            old_path,
            status: status[..1].to_owned(),
            path: name.into(),
        });
    }
    if !counts.is_empty() {
        return Err("Unmatched commit statistics.".into());
    }
    Ok(result)
}

fn range(root: &Path, hash: &str) -> Result<Vec<String>, String> {
    if !oid(hash) {
        return Err("Invalid Git commit.".into());
    }
    let raw = run_git_safe(root, &["rev-list", "--parents", "-n1", hash, "--"])?;
    let ids: Vec<_> = raw.split_whitespace().collect();
    if ids.first().is_none_or(|id| !id.eq_ignore_ascii_case(hash)) || ids.iter().any(|id| !oid(id))
    {
        return Err("Invalid Git commit identity.".into());
    }
    Ok(if let Some(parent) = ids.get(1) {
        vec![(*parent).into(), ids[0].into()]
    } else {
        vec!["--root".into(), ids[0].into()]
    })
}
fn diff(root: &Path, range: &[String], mode: &str, paths: &[&str]) -> Result<String, String> {
    let mut args = vec![
        "--literal-pathspecs",
        "diff-tree",
        "-r",
        "-M",
        "--no-commit-id",
        "--no-color",
        "--no-ext-diff",
        "--no-textconv",
        mode,
    ];
    if mode != "-p" {
        args.push("-z");
    }
    args.extend(range.iter().map(String::as_str));
    args.push("--");
    args.extend_from_slice(paths);
    run_git_safe(root, &args)
}
pub fn load(root: &Path, hash: &str) -> Result<Vec<CommitChangedFile>, String> {
    let root = repository_root(root)?;
    let root = root.as_path();
    let range = range(root, hash)?;
    parse(
        &diff(root, &range, "--name-status", &[])?,
        &diff(root, &range, "--numstat", &[])?,
    )
}
pub fn patch(root: &Path, hash: &str, file: &CommitChangedFile) -> Result<String, String> {
    let root = repository_root(root)?;
    let root = root.as_path();
    let range = range(root, hash)?;
    let paths: Vec<_> = file
        .old_path
        .iter()
        .map(String::as_str)
        .chain(std::iter::once(file.path.as_str()))
        .collect();
    if paths.iter().any(|p| !path(p)) {
        return Err("Invalid commit path.".into());
    }
    diff(root, &range, "-p", &paths)
}
