//! Immutable commit metadata shared by local and SSH history hover requests.
use super::{commit_files, run_git_safe};
use std::path::Path;

pub type Cache = std::collections::BTreeMap<String, Option<Result<Info, String>>>;

pub const FORMAT: &str = "--format=format:%H%x00%an%x00%ae%x00%at%x00%B%x00";

pub fn valid_hash(hash: &str) -> bool {
    matches!(hash.len(), 40 | 64) && hash.bytes().all(|b| b.is_ascii_hexdigit())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Info {
    pub hash: String,
    pub github_repo: Option<String>,
    pub author: String,
    pub email: String,
    pub timestamp: i64,
    pub message: String,
    pub files: usize,
    pub added: u64,
    pub removed: u64,
}

impl Info {
    /// Consume exactly five NUL-framed fields. The remainder is a separate payload.
    pub fn parse<'a>(raw: &'a str, expected: &str) -> Result<(Self, &'a str), String> {
        if !valid_hash(expected) {
            return Err("Invalid Git commit.".into());
        }
        let mut fields = raw.splitn(6, '\0');
        let mut next = || fields.next().ok_or("Incomplete commit metadata.");
        let hash = next()?;
        if hash != expected {
            return Err("Commit metadata identity mismatch.".into());
        }
        let author = next()?.to_owned();
        let email = next()?.to_owned();
        let timestamp = next()?
            .parse::<i64>()
            .map_err(|_| "Invalid commit timestamp.")?;
        if chrono::DateTime::from_timestamp(timestamp, 0).is_none() {
            return Err("Invalid commit timestamp.".into());
        }
        let message = next()?.trim_end().to_owned();
        let remainder = next()?;
        Ok((
            Self {
                hash: hash.into(),
                github_repo: None,
                author,
                email,
                timestamp,
                message,
                files: 0,
                added: 0,
                removed: 0,
            },
            remainder,
        ))
    }

    /// `show --numstat -z` has the same merge semantics as Vue's `show --shortstat`.
    /// Keep binary files in the file count, and consume both names of renames.
    pub fn with_numstat(mut self, raw: &str) -> Result<Self, String> {
        if raw.is_empty() {
            return Ok(self);
        }
        let mut fields = raw
            .strip_suffix('\0')
            .ok_or("Incomplete commit statistics.")?
            .split('\0');
        while let Some(record) = fields.next() {
            let mut parts = record.splitn(3, '\t');
            let added = parts.next().ok_or("Missing additions.")?;
            let removed = parts.next().ok_or("Missing deletions.")?;
            let path = parts.next().ok_or("Missing statistics path.")?;
            if path.is_empty() {
                for _ in 0..2 {
                    fields
                        .next()
                        .filter(|s| !s.is_empty())
                        .ok_or("Incomplete rename statistics.")?;
                }
            }
            self.files += 1;
            if added == "-" && removed == "-" {
                continue;
            }
            self.added = self
                .added
                .checked_add(added.parse::<u64>().map_err(|_| "Invalid additions.")?)
                .ok_or("Statistics overflow.")?;
            self.removed = self
                .removed
                .checked_add(removed.parse::<u64>().map_err(|_| "Invalid deletions.")?)
                .ok_or("Statistics overflow.")?;
        }
        Ok(self)
    }

    pub fn summary(&self, french: bool) -> String {
        let date = chrono::DateTime::from_timestamp(self.timestamp, 0)
            .map(|d| d.to_rfc3339())
            .unwrap_or_default();
        let files = match (french, self.files == 1) {
            (true, true) => "fichier modifié",
            (true, false) => "fichiers modifiés",
            (false, true) => "file changed",
            (false, false) => "files changed",
        };
        format!(
            "{} <{}> · {}\n{}\n\n{} {} · +{} / −{}",
            self.author,
            self.email,
            date,
            self.message,
            self.files,
            files,
            self.added,
            self.removed
        )
    }
}

pub fn load(root: &Path, hash: &str) -> Result<Info, String> {
    if !valid_hash(hash) {
        return Err("Invalid Git commit.".into());
    }
    let root = commit_files::repository_root(root)?;
    let root = root.as_path();
    let raw = run_git_safe(
        root,
        &[
            "show",
            "-s",
            "--no-show-signature",
            "--no-color",
            FORMAT,
            hash,
            "--",
        ],
    )?;
    let (info, remainder) = Info::parse(&raw, hash)?;
    if !remainder.is_empty() {
        return Err("Unexpected commit metadata payload.".into());
    }
    let mut info = info;
    info.github_repo = run_git_safe(root, &["remote", "get-url", "origin"])
        .ok()
        .and_then(|url| github_repository(&url));
    info.with_numstat(&run_git_safe(
        root,
        &[
            "show",
            "--format=",
            "--numstat",
            "-z",
            "--no-show-signature",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            hash,
            "--",
        ],
    )?)
}

pub fn github_repository(remote: &str) -> Option<String> {
    let remote = remote.trim();
    let path = if let Some(path) = remote.strip_prefix("git@github.com:") {
        path.to_owned()
    } else {
        let url = url::Url::parse(remote).ok()?;
        if !matches!(url.scheme(), "https" | "http" | "ssh" | "git")
            || !url
                .host_str()
                .is_some_and(|host| host.eq_ignore_ascii_case("github.com"))
            || url.query().is_some()
            || url.fragment().is_some()
        {
            return None;
        }
        url.path().strip_prefix('/')?.to_owned()
    };
    let path = path.trim_end_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let (owner, repo) = path.split_once('/')?;
    if ![owner, repo].iter().all(|p| {
        !p.is_empty()
            && *p != "."
            && *p != ".."
            && p.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    }) {
        return None;
    }
    Some(format!("https://github.com/{owner}/{repo}"))
}
