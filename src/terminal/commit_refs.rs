//! Commit references mapped to viewport cells, independently of ANSI styles.
use super::host_viewport::Viewport;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Segment {
    pub hash: String,
    pub row: u16,
    pub start: u16,
    pub end: u16,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Links {
    pub root: Option<crate::commit_links::Root>,
    pub hashes: BTreeMap<String, String>,
    pub segments: Vec<Segment>,
}

pub fn candidates(viewport: &Viewport<'_>, mut skip_first: bool) -> Vec<Segment> {
    let (rows, cols) = viewport.size();
    let mut out: Vec<Segment> = Vec::new();
    let mut text = String::new();
    let mut cells = Vec::new();
    for row in 0..rows {
        for col in 0..cols {
            let Some(cell) = viewport.cell(row, col) else {
                continue;
            };
            if cell.is_wide_continuation() {
                continue;
            }
            let value = cell.contents();
            let value = if value.is_empty() { " " } else { &value };
            let start = text.len();
            text.push_str(value);
            cells.push((start..text.len(), row, col));
        }
        if viewport.row_wrapped(row) {
            continue;
        }
        if skip_first {
            text.clear();
            cells.clear();
            skip_first = false;
            continue;
        }
        for range in crate::commit_links::candidates(&text) {
            // The final cell can still be waiting for a wrap; its suffix is not yet known.
            if row + 1 == rows && range.end == text.len() {
                continue;
            }
            let hash = text[range.clone()].to_owned();
            for (bytes, r, col) in &cells {
                if bytes.start < range.end && bytes.end > range.start {
                    if let Some(last) = out.last_mut()
                        && last.hash == hash
                        && last.row == *r
                        && last.end == *col
                    {
                        last.end += 1;
                    } else {
                        out.push(Segment {
                            hash: hash.clone(),
                            row: *r,
                            start: *col,
                            end: col + 1,
                        });
                    }
                }
            }
        }
        text.clear();
        cells.clear();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terminal::host_viewport::ScrollState;
    #[test]
    fn terminal_commit_links_preserve_wrapping_ansi_and_wide_cell_offsets() {
        let mut parser = vt100::Parser::new(5, 12, 0);
        parser.process(
            "界 e\u{301} \x1b[31mabc1234def567\x1b[0m end\r\nabc1234\r\ndef5678".as_bytes(),
        );
        let viewport = Viewport::new(None, parser.screen(), &ScrollState::new());
        assert_eq!(
            candidates(&viewport, false),
            vec![
                Segment {
                    hash: "abc1234def567".into(),
                    row: 0,
                    start: 5,
                    end: 12
                },
                Segment {
                    hash: "abc1234def567".into(),
                    row: 1,
                    start: 0,
                    end: 6
                },
                Segment {
                    hash: "abc1234".into(),
                    row: 2,
                    start: 0,
                    end: 7
                },
                Segment {
                    hash: "def5678".into(),
                    row: 3,
                    start: 0,
                    end: 7
                },
            ]
        );
    }
    #[test]
    fn terminal_commit_links_reject_paths() {
        let mut parser = vt100::Parser::new(3, 30, 0);
        parser.process(b"/abc1234\r\nhttps://site/def5678");
        let viewport = Viewport::new(None, parser.screen(), &ScrollState::new());
        assert!(candidates(&viewport, false).is_empty());
    }
}
