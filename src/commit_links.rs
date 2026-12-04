use crate::side_panels_model::CommitNode;
use std::{
    collections::{BTreeMap, HashMap},
    ops::Range,
    path::{Path, PathBuf},
    sync::{LazyLock, mpsc},
    time::{Duration, Instant},
};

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

fn resolve(root: &Path, hash: &str) -> Option<CommitNode> {
    if !local_root(root)
        || !(7..=40).contains(&hash.len())
        || !hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    {
        return None;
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
    .ok()?;
    if result.truncated {
        return None;
    }
    let text = String::from_utf8_lossy(&result.bytes);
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

type Key = (PathBuf, String);
#[derive(Default)]
pub struct Cache {
    pending: HashMap<Key, mpsc::Receiver<Option<CommitNode>>>,
    entries: HashMap<Key, (Instant, Option<CommitNode>)>,
}

impl Cache {
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        self.pending.retain(|key, rx| {
            let node = match rx.try_recv() {
                Ok(node) => node,
                Err(mpsc::TryRecvError::Empty) => return true,
                Err(mpsc::TryRecvError::Disconnected) => None,
            };
            if self.entries.len() >= 1024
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
        changed
    }

    pub fn scan(&mut self, root: &Path, text: &str, out: &mut BTreeMap<String, String>) {
        for range in candidates(text) {
            let hash = &text[range];
            let key = (root.to_owned(), hash.to_owned());
            if let Some((at, node)) = self.entries.get(&key)
                && (node.is_some() || at.elapsed() < Duration::from_secs(60))
            {
                if let Some(node) = node {
                    out.insert(hash.into(), node.hash.clone());
                }
                continue;
            }
            if self.pending.len() >= 4 || self.pending.contains_key(&key) {
                continue;
            }
            let (tx, rx) = mpsc::channel();
            self.pending.insert(key.clone(), rx);
            std::thread::spawn(move || {
                let _ = tx.send(resolve(&key.0, &key.1));
            });
        }
    }

    pub fn confirmed(&self, root: &Path, hash: &str, full: &str) -> Option<&CommitNode> {
        self.entries
            .get(&(root.to_owned(), hash.into()))?
            .1
            .as_ref()
            .filter(|node| node.hash == full)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
