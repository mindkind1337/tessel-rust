//! The built-in limit and reset expressions mirror Vue's common agentStateRules.
use regex::{Regex, RegexBuilder};
use serde::Deserialize;
use std::sync::LazyLock;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Rule {
    kind: String,
    regex: String,
    #[serde(default)]
    ignore_case: bool,
    #[serde(default)]
    prefix: String,
}

struct Rules {
    hits: Vec<Regex>,
    resets: Vec<(Regex, String)>,
}

static RULES: LazyLock<Rules> = LazyLock::new(|| {
    let source: Vec<Rule> =
        serde_json::from_str(include_str!("terminal_limit_rules.json")).unwrap();
    let mut rules = Rules {
        hits: Vec::new(),
        resets: Vec::new(),
    };
    for rule in source {
        let regex = RegexBuilder::new(&rule.regex)
            .case_insensitive(rule.ignore_case)
            .build()
            .unwrap();
        match rule.kind.as_str() {
            "limit" => rules.hits.push(regex),
            "limit-reset" => rules.resets.push((regex, rule.prefix)),
            _ => unreachable!(),
        }
    }
    rules
});

#[derive(Debug, PartialEq)]
pub(crate) struct Observation {
    pub label: String,
    pub zone: Option<chrono_tz::Tz>,
}

pub fn observe(parser: &mut vt100::Parser) -> Option<Observation> {
    let offset = parser.screen().scrollback();
    parser.set_scrollback(0);
    let cols = parser.screen().size().1;
    let mut lines: Vec<_> = parser.screen().rows(0, cols).collect();
    parser.set_scrollback(offset);
    while lines.last().is_some_and(|line| line.trim().is_empty()) {
        lines.pop();
    }
    let text = lines[lines.len().saturating_sub(10)..].join("\n");
    if !RULES.hits.iter().any(|r| r.is_match(&text)) {
        return None;
    }
    for (regex, prefix) in &RULES.resets {
        if let Some(m) = regex.captures(&text) {
            let when = m[1]
                .trim_end_matches(|c: char| c.is_whitespace() || c == ',')
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            let suffix = text[m.get(0)?.end()..].trim_start();
            let zone = suffix
                .strip_prefix('(')
                .and_then(|s| s.split_once(')'))
                .map(|(zone, _)| zone)
                .filter(|s| s.len() <= 46 && s.contains('/'))
                .and_then(|s| s.parse().ok());
            return Some(Observation {
                label: format!("{prefix}{when}"),
                zone,
            });
        }
    }
    Some(Observation {
        label: String::new(),
        zone: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn terminal_limit_phrases_and_reset_formats() {
        for (line, expected) in [
            (
                "5-hour limit reached · resets 3pm (America/Toronto)",
                Some("3pm"),
            ),
            (
                "Subscription quota exhausted. Your usage window resets at 2026-10-19T15:13:21Z.",
                Some("2026-10-19T15:13:21Z"),
            ),
            (
                "You’ve hit your limit · resets Oct 17, 11pm",
                Some("Oct 17, 11pm"),
            ),
            (
                "Quota exceeded: try again in 2 days 3 hours",
                Some("in 2 days 3 hours"),
            ),
            ("RESOURCE_EXHAUSTED", Some("")),
            ("resource_exhausted", None),
            ("Checking remaining usage quota", None),
        ] {
            let mut parser = vt100::Parser::new(30, 100, 100);
            parser.process(line.as_bytes());
            assert_eq!(
                observe(&mut parser)
                    .as_ref()
                    .map(|seen| seen.label.as_str()),
                expected,
                "{line}"
            );
        }
    }
    #[test]
    fn terminal_limit_preserves_scrollback_and_ignores_stale_rows() {
        let mut parser = vt100::Parser::new(15, 80, 100);
        parser.process(b"Quota exceeded\r\n");
        for _ in 0..20 {
            parser.process(b"ordinary output\r\n");
        }
        parser.set_scrollback(6);
        let offset = parser.screen().scrollback();
        assert_eq!(observe(&mut parser), None);
        assert_eq!(parser.screen().scrollback(), offset);
        parser.set_scrollback(0);
        parser.process(b"Quota exceeded\r\n");
        assert_eq!(
            observe(&mut parser)
                .as_ref()
                .map(|seen| seen.label.as_str()),
            Some("")
        );
    }
}
