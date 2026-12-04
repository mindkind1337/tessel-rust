//! Committed branch changes against the resolved comparison base.
//! Every diff uses verified object IDs, never mutable branch expressions.
use super::{history_refs, run_git_safe};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

pub const FILE_LIMIT: usize = 5000;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    pub path: String,
    pub old_path: Option<String>,
    pub status: String,
    pub added: Option<u64>,
    pub removed: Option<u64>,
    pub binary: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub root: PathBuf,
    pub base: String,
    pub base_ref: String,
    pub base_oid: String,
    pub head: String,
    pub merge_base: String,
    pub ahead: u64,
    pub behind: u64,
    pub on_base: bool,
    pub files: Vec<File>,
    pub files_truncated: bool,
}
fn oid(text: &str) -> Result<String, String> {
    let text = text.trim();
    if matches!(text.len(), 40 | 64) && text.bytes().all(|b| matches!(b,b'0'..=b'9'|b'a'..=b'f')) {
        Ok(text.into())
    } else {
        Err("Invalid comparison revision.".into())
    }
}
fn path(value: &str) -> bool {
    !value.is_empty()
        && !value.contains(['\0', '\u{fffd}'])
        && !value.starts_with(['/', '\\'])
        && !value
            .split(['/', '\\'])
            .any(|p| matches!(p, "" | "." | "..") || p.eq_ignore_ascii_case(".git"))
        && !(value.as_bytes().get(1) == Some(&b':'))
}
fn records(raw: &str) -> Result<Vec<&str>, String> {
    if raw.is_empty() {
        return Ok(vec![]);
    }
    Ok(raw
        .strip_suffix('\0')
        .ok_or("Incomplete comparison file records.")?
        .split('\0')
        .collect())
}
/// NUL records preserve whitespace, tabs and newlines in paths. Invalid records
/// fail explicitly rather than turning a partial branch into a clean branch.
pub fn parse_files(names: &str, stats: &str) -> Result<(Vec<File>, bool), String> {
    let stat_records = records(stats)?;
    let mut stats_iter = stat_records.into_iter();
    let mut counts = HashMap::new();
    while let Some(record) = stats_iter.next() {
        let mut fields = record.splitn(3, '\t');
        let added = fields.next().ok_or("Missing addition count.")?;
        let removed = fields.next().ok_or("Missing deletion count.")?;
        let mut name = fields.next().ok_or("Missing numstat path.")?;
        if name.is_empty() {
            let old = stats_iter.next().ok_or("Missing rename source.")?;
            if !path(old) {
                return Err("Invalid rename source.".into());
            }
            name = stats_iter.next().ok_or("Missing rename destination.")?;
        }
        if !path(name) {
            return Err("Invalid comparison path.".into());
        }
        let binary = added == "-" && removed == "-";
        let (added, removed) = if binary {
            (None, None)
        } else {
            (
                Some(
                    added
                        .parse::<u64>()
                        .map_err(|_| "Invalid addition count.")?,
                ),
                Some(
                    removed
                        .parse::<u64>()
                        .map_err(|_| "Invalid deletion count.")?,
                ),
            )
        };
        if counts.insert(name, (added, removed, binary)).is_some() {
            return Err("Duplicate comparison count.".into());
        }
    }
    let mut records = records(names)?.into_iter();
    let mut files = Vec::new();
    let mut total = 0;
    let mut seen = std::collections::HashSet::new();
    while let Some(status) = records.next() {
        let rename = status.starts_with(['R', 'C']);
        if !(matches!(status, "A" | "D" | "M" | "T" | "U")
            || rename && status[1..].parse::<u8>().is_ok_and(|n| n <= 100))
        {
            return Err("Invalid comparison change kind.".into());
        }
        let mut next_path = || {
            records
                .next()
                .filter(|p| path(p))
                .ok_or("Invalid comparison file path.")
        };
        let old_path = if rename {
            Some(next_path()?.to_owned())
        } else {
            None
        };
        let name = next_path()?;
        if !seen.insert(name) {
            return Err("Duplicate comparison path.".into());
        }
        total += 1;
        if files.len() == FILE_LIMIT {
            continue;
        }
        let (added, removed, binary) = counts.get(name).copied().unwrap_or_default();
        files.push(File {
            path: name.into(),
            old_path,
            status: status[..1].into(),
            added,
            removed,
            binary,
        });
    }
    Ok((files, total > FILE_LIMIT))
}
pub fn load(cwd: &Path) -> Result<Option<Snapshot>, String> {
    load_while(cwd, || true)
}
pub(crate) fn load_while(
    cwd: &Path,
    active: impl Fn() -> bool,
) -> Result<Option<Snapshot>, String> {
    let checked_run = |root: &Path, args: &[&str]| {
        if !active() {
            return Err("Branch comparison cancelled.".into());
        }
        run_git_safe(root, args)
    };
    let top = checked_run(cwd, &["rev-parse", "--show-toplevel"])?;
    let root = PathBuf::from(top.trim_end_matches(['\r', '\n']));
    if !root.is_absolute() {
        return Err("Invalid comparison repository root.".into());
    }
    let run = |args: &[&str]| checked_run(&root, args);
    let current = run(&["symbolic-ref", "--quiet", "HEAD"])
        .unwrap_or_default()
        .trim()
        .to_owned();
    let upstream = if history_refs::valid_ref(&current) {
        run(&["for-each-ref", "--format=%(upstream)", &current])?
            .trim()
            .to_owned()
    } else {
        String::new()
    };
    let Some(base_ref) = history_refs::resolve_base(&current, &upstream, run) else {
        return Ok(None);
    };
    let base_oid = oid(&run(&[
        "rev-parse",
        "--verify",
        "--quiet",
        &format!("{base_ref}^{{commit}}"),
    ])?)?;
    let head = oid(&run(&[
        "rev-parse",
        "--verify",
        "--quiet",
        "HEAD^{commit}",
    ])?)?;
    let merge_base = oid(&run(&["merge-base", &head, &base_oid])
        .map_err(|_| "Branch comparison unavailable: no common base.")?)?;
    let counts = run(&[
        "rev-list",
        "--left-right",
        "--count",
        &format!("{base_oid}...{head}"),
        "--",
    ])?;
    let counts: Vec<_> = counts.split_whitespace().collect();
    let [behind, ahead] = counts.as_slice() else {
        return Err("Invalid comparison commit counts.".into());
    };
    let behind = behind.parse().map_err(|_| "Invalid behind count.")?;
    let ahead = ahead.parse().map_err(|_| "Invalid ahead count.")?;
    let base = base_ref
        .strip_prefix("refs/remotes/")
        .or_else(|| base_ref.strip_prefix("refs/heads/"))
        .unwrap_or(&base_ref)
        .to_owned();
    let on_base = current.strip_prefix("refs/heads/").is_some_and(|branch| {
        base.split_once('/').map_or(base.as_str(), |(_, name)| name) == branch
    });
    let (files, files_truncated) = if on_base {
        (Vec::new(), false)
    } else {
        let names = run(&[
            "diff",
            "-z",
            "--name-status",
            "-M",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            &merge_base,
            &head,
            "--",
        ])?;
        let stats = run(&[
            "diff",
            "-z",
            "--numstat",
            "-M",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            &merge_base,
            &head,
            "--",
        ])
        .unwrap_or_default();
        // Numstat is optional in Vue: keep the file list, with unknown counts,
        // when statistics are unavailable or the capture is incomplete.
        let stats = if stats.is_empty() || stats.ends_with('\0') {
            stats
        } else {
            String::new()
        };
        parse_files(&names, &stats)?
    };
    Ok(Some(Snapshot {
        root,
        base,
        base_ref,
        base_oid,
        head,
        merge_base,
        ahead,
        behind,
        on_base,
        files,
        files_truncated,
    }))
}

pub fn patch(snapshot: &Snapshot, file: &File) -> Result<String, String> {
    if !snapshot.files.contains(file)
        || !path(&file.path)
        || file.old_path.as_deref().is_some_and(|p| !path(p))
    {
        return Err("Choose a file from this branch comparison.".into());
    }
    let head = oid(&snapshot.head)?;
    let base = oid(&snapshot.merge_base)?;
    let mut args = vec![
        "--literal-pathspecs",
        "diff",
        "-M",
        "--no-color",
        "--no-ext-diff",
        "--no-textconv",
        &base,
        &head,
        "--",
    ];
    if let Some(old) = &file.old_path {
        args.push(old);
    }
    args.push(&file.path);
    run_git_safe(&snapshot.root, &args)
}
