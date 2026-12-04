//! Bounded, lexical commit reference detection shared by local and guest views.
use std::{ops::Range, sync::LazyLock};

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
