//! Reference display rules follow Vue's shared/gitHistoryGraph.js (MIT, Lovecast 2026).
use super::{History, HistoryCommit};

#[derive(Clone, Debug, serde::Deserialize)]
pub struct HistoryRef {
    pub id: String,
    pub name: String,
    pub revision: String,
    pub category: String,
}
impl HistoryRef {
    pub(super) fn valid(&self) -> bool {
        if !matches!(self.revision.len(), 40 | 64)
            || !self.revision.bytes().all(|b| b.is_ascii_hexdigit())
            || self.id.len() > 200
            || self.id.chars().any(|c| c.is_control() || c.is_whitespace())
        {
            return false;
        }
        let prefix = match self.category.as_str() {
            "branches" => "refs/heads/",
            "remote branches" => "refs/remotes/",
            "tags" => "refs/tags/",
            "commits" => return self.id == self.revision && self.name == self.revision[..7],
            _ => return false,
        };
        !self.name.is_empty() && self.id.strip_prefix(prefix) == Some(self.name.as_str())
    }
    pub fn label(&self, french: bool) -> String {
        let kind = match (self.category.as_str(), french) {
            ("tags", _) => "Tag",
            ("remote branches", true) => "Distante",
            ("remote branches", false) => "Remote",
            ("branches", true) => "Branche",
            ("branches", false) => "Branch",
            _ => "Commit",
        };
        format!(
            "{kind}: {}",
            crate::share::guest_text::task_title(&self.name, "", 200)
        )
    }
}
impl History {
    pub fn display_refs<'a>(&self, commit: &'a HistoryCommit) -> Vec<&'a HistoryRef> {
        let refs = &commit.references;
        let local = |name: &str| {
            refs.iter()
                .any(|r| r.category == "branches" && r.name == name)
        };
        let remote_branch = |r: &HistoryRef| {
            if r.category != "remote branches" || r.name.matches('/').count() != 1 {
                return None;
            }
            r.name.split_once('/').map(|(_, name)| name.to_owned())
        };
        let mut visible: Vec<_> = refs
            .iter()
            .filter(|r| {
                if self.base_ref.as_ref().is_some_and(|base| base.id == r.id) {
                    return true;
                }
                let Some(branch) = remote_branch(r) else {
                    return true;
                };
                !local(&branch)
                    || refs
                        .iter()
                        .filter(|other| remote_branch(other).as_deref() == Some(&branch))
                        .count()
                        != 1
            })
            .collect();
        visible.sort_by_key(|r| {
            [&self.current_ref, &self.remote_ref, &self.base_ref]
                .iter()
                .position(|special| special.as_ref().is_some_and(|s| s.id == r.id))
                .unwrap_or(3)
        });
        let mut seen = std::collections::HashSet::new();
        visible.retain(|r| seen.insert(r.id.as_str()));
        visible
    }
}
