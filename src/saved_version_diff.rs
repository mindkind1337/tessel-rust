pub(crate) fn text_diff(name: &str, old: &str, current: &str) -> String {
    similar::TextDiff::configure()
        .timeout(std::time::Duration::from_millis(500))
        .diff_lines(old, current)
        .unified_diff()
        .header(&format!("a/{name}"), &format!("b/{name}"))
        .to_string()
}

/// Index lines once on the comparison worker so each renderer only lays out the visible rows.
#[derive(Debug)]
pub(crate) struct Patch {
    text: String,
    starts: Vec<usize>,
}
impl Patch {
    pub fn new(text: String) -> Self {
        let mut offset = 0;
        let starts = text
            .split_inclusive('\n')
            .map(|line| {
                let start = offset;
                offset += line.len();
                start
            })
            .collect();
        Self { text, starts }
    }
    pub fn line_count(&self) -> usize {
        self.starts.len()
    }
    pub fn line(&self, index: usize) -> &str {
        self.text[self.starts[index]
            ..self
                .starts
                .get(index + 1)
                .copied()
                .unwrap_or(self.text.len())]
            .trim_end_matches(['\r', '\n'])
    }
}

/// Each diff operation describes a block of aligned rows. No per-row strings
/// are copied; rendering indexes only the visible rows in the two source texts.
#[derive(Debug)]
pub(crate) struct Aligned {
    old: Patch,
    new: Patch,
    spans: Vec<Span>,
    rows: usize,
    pub columns: [usize; 2],
}
#[derive(Debug)]
struct Span {
    start: usize,
    old: std::ops::Range<usize>,
    new: std::ops::Range<usize>,
    changed: bool,
}
pub(crate) struct AlignedLine<'a> {
    pub old: Option<(usize, &'a str)>,
    pub new: Option<(usize, &'a str)>,
    pub changed: bool,
}
impl Aligned {
    pub fn line_count(&self) -> usize {
        self.rows
    }
    pub fn line(&self, row: usize) -> AlignedLine<'_> {
        let index = self
            .spans
            .partition_point(|s| s.start <= row)
            .saturating_sub(1);
        let Span {
            start,
            old,
            new,
            changed,
        } = &self.spans[index];
        let offset = row - start;
        AlignedLine {
            old: (offset < old.len())
                .then(|| (old.start + offset + 1, self.old.line(old.start + offset))),
            new: (offset < new.len())
                .then(|| (new.start + offset + 1, self.new.line(new.start + offset))),
            changed: *changed,
        }
    }
}
pub(crate) fn comparison(name: &str, old: &str, new: &str) -> (Patch, Aligned) {
    let diff = similar::TextDiff::configure()
        .timeout(std::time::Duration::from_millis(500))
        .diff_lines(old, new);
    let mut rows = 0;
    let spans = diff
        .ops()
        .iter()
        .map(|op| {
            let a = op.old_range();
            let b = op.new_range();
            let start = rows;
            rows += a.len().max(b.len());
            Span {
                start,
                old: a,
                new: b,
                changed: op.tag() != similar::DiffTag::Equal,
            }
        })
        .collect();
    let patch = diff
        .unified_diff()
        .header(&format!("a/{name}"), &format!("b/{name}"))
        .to_string();
    let source = |text: &str, lines: &[&str]| {
        let mut offset = 0;
        let starts = lines
            .iter()
            .map(|line| {
                let start = offset;
                offset += line.len();
                start
            })
            .collect();
        Patch {
            text: text.to_string(),
            starts,
        }
    };
    let width = |lines: &[&str]| {
        lines
            .iter()
            .map(|line| {
                line.chars()
                    .map(|c| {
                        if c == '\t' {
                            4
                        } else if c as u32 > 255 {
                            2
                        } else {
                            1
                        }
                    })
                    .sum()
            })
            .max()
            .unwrap_or(0)
    };
    (
        Patch::new(patch),
        Aligned {
            old: source(old, diff.old_slices()),
            new: source(new, diff.new_slices()),
            spans,
            rows,
            columns: [width(diff.old_slices()), width(diff.new_slices())],
        },
    )
}

#[cfg(test)]
mod aligned_tests {
    use super::*;
    #[test]
    fn aligned_comparison_pairs_replacements_and_retains_line_numbers() {
        let (_, split) = comparison("fixture", "a\nb\nc\n", "a\nx\ny\nc\n");
        assert_eq!(split.line_count(), 4);
        assert_eq!(split.line(0).old, Some((1, "a")));
        assert!(!split.line(0).changed);
        assert_eq!(split.line(1).old, Some((2, "b")));
        assert_eq!(split.line(1).new, Some((2, "x")));
        assert!(split.line(1).changed);
        assert_eq!(split.line(2).old, None);
        assert_eq!(split.line(2).new, Some((3, "y")));
        assert_eq!(split.line(3).old, Some((3, "c")));
        assert_eq!(split.line(3).new, Some((4, "c")));
    }
    #[test]
    fn aligned_comparison_handles_empty_deleted_and_identical_files() {
        let (patch, empty) = comparison("fixture", "", "");
        assert_eq!(empty.line_count(), 0);
        assert_eq!(patch.line_count(), 0);
        let (_, removed) = comparison("fixture", "one\ntwo", "");
        assert_eq!(removed.line_count(), 2);
        assert_eq!(removed.line(1).old, Some((2, "two")));
        assert_eq!(removed.line(1).new, None);
        let (patch, same) = comparison("fixture", "one\ntwo", "one\ntwo");
        assert_eq!(patch.line_count(), 0);
        assert_eq!(same.line_count(), 2);
        assert!(!same.line(1).changed);
        assert_eq!(same.line(1).new, Some((2, "two")));
    }
    #[test]
    fn aligned_comparison_uses_diff_tokenization_for_mixed_line_endings() {
        let (_, split) = comparison("fixture", "a\rb\r\nc\nlast", "a\rx\r\nc\nlast");
        assert_eq!(split.line_count(), 4);
        assert_eq!(split.line(1).old, Some((2, "b")));
        assert_eq!(split.line(1).new, Some((2, "x")));
        assert_eq!(split.line(3).new, Some((4, "last")));
    }
}
