use crate::side_panels_model::CommitNode;
use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    ops::Range,
    path::{Path, PathBuf},
    sync::{LazyLock, mpsc},
    time::{Duration, Instant},
};

/// The connection and directory that own a reference. Remote paths never become local paths.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Root {
    Local(PathBuf),
    Ssh {
        host: Box<crate::workspace::Host>,
        path: String,
    },
}
impl std::hash::Hash for Root {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::mem::discriminant(self).hash(state);
        match self {
            Self::Local(path) => path.hash(state),
            Self::Ssh { host, path } => {
                host.connection_key().hash(state);
                path.hash(state);
            }
        }
    }
}
impl Root {
    pub fn local_path(&self) -> Option<&Path> {
        match self {
            Self::Local(path) => Some(path),
            Self::Ssh { .. } => None,
        }
    }
}

const MAX_REFS: usize = 40;
static HEX: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new("[0-9a-f]+").unwrap());

fn word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn joined(b: u8) -> bool {
    word(b) || b"/\\#-@=?&".contains(&b)
}

/// Byte offsets for Rust text widgets, with the reference's 20,000 UTF-16 unit scan limit.
pub fn candidates(text: &str) -> Vec<Range<usize>> {
    let end = if text.len() <= 20_000 {
        text.len()
    } else {
        let mut units = 0;
        text.char_indices()
            .find_map(|(i, c)| {
                units += c.len_utf16();
                (units > 20_000).then_some(i)
            })
            .unwrap_or(text.len())
    };
    let text = &text[..end];
    let bytes = text.as_bytes();
    HEX.find_iter(text)
        .filter_map(|item| {
            let hash = item.as_str();
            let i = item.start();
            let end = item.end();
            let before = i.checked_sub(1).map(|n| bytes[n]);
            let after = bytes.get(end).copied();
            if !(7..=40).contains(&hash.len())
                || !hash.bytes().any(|b| b.is_ascii_digit())
                || !hash.bytes().any(|b| b.is_ascii_lowercase())
                || before.is_some_and(joined)
                || after.is_some_and(joined)
            {
                return None;
            }
            if before == Some(b'.') {
                let dots = bytes[..i]
                    .iter()
                    .rev()
                    .take(4)
                    .take_while(|b| **b == b'.')
                    .count();
                if !(2..=3).contains(&dots)
                    || i <= dots
                    || !matches!(bytes[i-dots-1], b'0'..=b'9' | b'a'..=b'f')
                {
                    return None;
                }
            }
            if after == Some(b'.') && bytes.get(end + 1).is_some_and(|b| word(*b)) {
                return None;
            }
            Some(i..end)
        })
        .take(MAX_REFS)
        .collect()
}

pub fn local_root(path: &Path) -> bool {
    let name = dunce::simplified(path).to_string_lossy();
    path.is_absolute() && !name.starts_with("//") && !name.starts_with(r"\\")
}

fn resolve(root: &Path, hash: &str) -> Result<Option<CommitNode>, ()> {
    if !local_root(root)
        || !(7..=40).contains(&hash.len())
        || !hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    {
        return Err(());
    }
    let result = crate::git::run_bytes_with_timeout(
        root,
        &[
            "--no-pager",
            "show",
            "-s",
            "--no-show-signature",
            "--no-color",
            "--format=%H%x00%h%x00%P%x00%aN%x00%ad%x00%s",
            "--date=short",
            &format!("{hash}^{{commit}}"),
            "--",
        ],
        None,
        Duration::from_secs(15),
    )
    .map_err(|_| ())?;
    if result.truncated {
        return Err(());
    }
    Ok(parse_commit(&String::from_utf8_lossy(&result.bytes), hash))
}

pub(crate) fn parse_commit(text: &str, hash: &str) -> Option<CommitNode> {
    let fields: Vec<_> = text.trim_end_matches(['\r', '\n']).split('\0').collect();
    let [id, short, parents, author, date, subject] = fields.as_slice() else {
        return None;
    };
    if !matches!(id.len(), 40 | 64)
        || !id.starts_with(hash)
        || !id.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return None;
    }
    let subject: String = subject.chars().take(300).collect();
    Some(CommitNode {
        hash: id.to_string(),
        short_hash: short.to_string(),
        parents: parents.split_whitespace().map(str::to_owned).collect(),
        author: author.chars().take(200).collect(),
        date_short: date.to_string(),
        message: subject.clone(),
        subject,
        refs: Vec::new(),
    })
}

pub struct Activation {
    pub pane: u64,
    pub root: Root,
    pub hash: String,
    pub copy: bool,
    pub started: Instant,
}

type Key = (Root, String);
// Keep only outcome categories: transport errors can contain private connection details.
type Resolution = Result<Option<CommitNode>, ()>;
const CACHE_LIMIT: usize = 2000;
#[derive(Default)]
pub struct Cache {
    queue: VecDeque<Key>,
    pending: HashMap<Key, mpsc::Receiver<Resolution>>,
    entries: HashMap<Key, (Instant, Resolution)>,
}

impl Cache {
    #[cfg(test)]
    pub(crate) fn insert_for_test(&mut self, root: Root, hash: String, node: CommitNode) {
        self.entries
            .insert((root, hash), (Instant::now(), Ok(Some(node))));
    }

    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        self.pending.retain(|key, rx| {
            let node = match rx.try_recv() {
                Ok(node) => node,
                Err(mpsc::TryRecvError::Empty) => return true,
                Err(mpsc::TryRecvError::Disconnected) => Err(()),
            };
            if self.entries.len() >= CACHE_LIMIT
                && let Some(oldest) = self
                    .entries
                    .iter()
                    .min_by_key(|(_, entry)| entry.0)
                    .map(|(k, _)| k.clone())
            {
                self.entries.remove(&oldest);
            }
            self.entries.insert(key.clone(), (Instant::now(), node));
            changed = true;
            false
        });
        self.start_requests();
        changed
    }

    /// Reading a snapshot must never initiate a Git or SSH operation.
    pub fn scan(&self, root: &Root, text: &str, out: &mut BTreeMap<String, String>) {
        for range in candidates(text) {
            let hash = &text[range];
            if let Some(node) = self.resolved(root, hash) {
                out.insert(hash.into(), node.hash.clone());
            }
        }
    }

    pub fn resolved(&self, root: &Root, hash: &str) -> Option<&CommitNode> {
        self.entries
            .get(&(root.clone(), hash.into()))?
            .1
            .as_ref()
            .ok()?
            .as_ref()
    }

    pub fn settled(&self, root: &Root, hash: &str) -> bool {
        self.entries
            .get(&(root.clone(), hash.into()))
            .is_some_and(|(at, result)| match result {
                Ok(Some(_)) => true,
                Ok(None) => at.elapsed() < Duration::from_secs(60),
                Err(()) => at.elapsed() < Duration::from_secs(10),
            })
    }

    pub fn request(&mut self, root: &Root, hash: &str) -> bool {
        let spans = candidates(hash);
        if !matches!(spans.as_slice(), [range] if range.start == 0 && range.end == hash.len()) {
            return false;
        }
        let key = (root.clone(), hash.into());
        if self.settled(root, hash) || self.pending.contains_key(&key) || self.queue.contains(&key)
        {
            return true;
        }
        if self.queue.len() >= 64 {
            return false;
        }
        self.queue.push_back(key);
        self.start_requests();
        true
    }

    fn start_requests(&mut self) {
        while self.pending.len() < 4 {
            let Some(key) = self.queue.pop_front() else {
                break;
            };
            let (tx, rx) = mpsc::channel();
            self.pending.insert(key.clone(), rx);
            std::thread::spawn(move || {
                let node = match key.0 {
                    Root::Local(path) => resolve(&path, &key.1),
                    Root::Ssh { host, path } => {
                        crate::remote::project_history::resolve_commit(*host, &path, &key.1)
                            .map_err(|_| ())
                    }
                };
                let _ = tx.send(node);
            });
        }
    }

    pub fn confirmed(&self, root: &Root, hash: &str, full: &str) -> Option<&CommitNode> {
        self.entries
            .get(&(root.to_owned(), hash.into()))?
            .1
            .as_ref()
            .ok()?
            .as_ref()
            .filter(|node| node.hash == full)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn commit_links_failed_and_missing_lookups_have_distinct_retry_windows() {
        let root = Root::Local(std::env::temp_dir());
        let mut cache = Cache::default();
        for (hash, outcome, age, settled) in [
            ("abc1234", Err(()), 9, true),
            ("abc1235", Err(()), 11, false),
            ("abc1236", Ok(None), 59, true),
            ("abc1237", Ok(None), 61, false),
        ] {
            cache.entries.insert(
                (root.clone(), hash.into()),
                (Instant::now() - Duration::from_secs(age), outcome),
            );
            assert_eq!(cache.settled(&root, hash), settled, "{hash}");
            assert!(cache.resolved(&root, hash).is_none());
        }
    }

    #[test]
    fn commit_links_disconnected_worker_is_retryable_without_cached_error_details() {
        let root = Root::Local(std::env::temp_dir());
        let mut cache = Cache::default();
        let key = (root.clone(), "abc1234".into());
        let (tx, rx) = mpsc::channel();
        cache.pending.insert(key.clone(), rx);
        drop(tx);
        assert!(cache.poll());
        assert!(matches!(cache.entries[&key].1, Err(())));
        assert!(cache.settled(&root, "abc1234"));
        cache.entries.get_mut(&key).unwrap().0 -= Duration::from_secs(11);
        assert!(!cache.settled(&root, "abc1234"));
    }

    #[test]
    fn commit_links_hover_queue_coalesces_and_stays_bounded() {
        let root = Root::Local(std::env::temp_dir());
        let mut cache = Cache::default();
        let mut senders = Vec::new();
        for n in 0..4 {
            let (tx, rx) = mpsc::channel();
            senders.push(tx);
            cache
                .pending
                .insert((root.clone(), format!("def{n:04x}")), rx);
        }
        for n in 0..64 {
            let hash = format!("abc{n:04x}");
            assert!(cache.request(&root, &hash));
            assert!(cache.request(&root, &hash));
        }
        assert_eq!(cache.queue.len(), 64);
        assert_eq!(cache.pending.len(), 4);
        assert!(!cache.request(&root, "abc1234"));
        assert!(!cache.request(&root, "HEAD;id"));
    }

    #[test]
    fn commit_links_snapshot_scans_never_start_git_or_ssh() {
        let cache = Cache::default();
        for root in [
            Root::Local(std::env::temp_dir()),
            Root::Ssh {
                host: Box::new(crate::workspace::Host {
                    alias: "fixture.invalid".into(),
                    ..Default::default()
                }),
                path: "/repo".into(),
            },
        ] {
            let mut found = BTreeMap::new();
            cache.scan(&root, "abc1234 def5678", &mut found);
            assert!(found.is_empty());
            assert!(cache.pending.is_empty());
            assert!(cache.queue.is_empty());
        }
    }

    #[test]
    fn git_commit_links_match_reference_words_ranges_and_unicode_offsets() {
        for text in [
            "deadbeef and defaced",
            "1234567 items",
            "abc123",
            "ABC1234",
            "Abc1234",
            "0xabc1234",
            "color #a1b2c3d4",
            "123e4567-e89b-12d3-a456-426614174000",
            "src/abc1234/x.js",
            "https://github.com/o/r/commit/abc1234",
            "abc1234.js",
            "user@abc1234",
            "v1.2-3-gabc1234",
            "x.abc1234",
            "?sha=abc1234&x",
            "abc1234_def",
        ] {
            assert!(candidates(text).is_empty(), "{text}");
        }
        for text in ["abc1234..def5678", "😀 abc1234...def5678."] {
            assert_eq!(
                candidates(text)
                    .into_iter()
                    .map(|r| &text[r])
                    .collect::<Vec<_>>(),
                ["abc1234", "def5678"]
            );
        }
        assert_eq!(candidates(&"abc1234 ".repeat(45)).len(), 40);
        assert!(candidates(&("😀".repeat(10000) + " abc1234")).is_empty());
    }
}
