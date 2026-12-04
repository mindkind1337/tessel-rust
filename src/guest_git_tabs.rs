use super::*;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TabKey {
    pub scope: Scope,
    pub commit: String,
    pub path: String,
}
impl TabKey {
    pub fn title(&self) -> String {
        format!(
            "{} ({})",
            self.path.rsplit('/').next().unwrap_or(&self.path),
            &self.commit[..7]
        )
    }
}
#[derive(Clone, Debug)]
pub struct ComparisonTab {
    pub key: TabKey,
    pub result: std::sync::Arc<comparison::Comparison>,
}
impl Controller {
    pub fn open_comparison_tab(&mut self, scope: Scope) -> bool {
        if self.view.scope != Some(scope) {
            return false;
        }
        let (Some(commit), Some(path), Some(result)) = (
            &self.view.selected_commit,
            &self.view.comparison.path,
            &self.view.comparison.result,
        ) else {
            return false;
        };
        let key = TabKey {
            scope,
            commit: commit.clone(),
            path: path.clone(),
        };
        if !self.view.tabs.iter().any(|tab| tab.key == key) {
            if self.view.tabs.len() >= 24 {
                self.view.comparison.notice = Some(Notice::TabLimit);
                return false;
            }
            self.view.tabs.push(ComparisonTab {
                key: key.clone(),
                result: result.clone(),
            });
        }
        self.view.active_tab = Some(key);
        true
    }
    pub fn select_comparison_tab(&mut self, key: &TabKey) -> bool {
        if self.view.scope != Some(key.scope) || !self.view.tabs.iter().any(|t| &t.key == key) {
            return false;
        }
        self.view.active_tab = Some(key.clone());
        true
    }
    pub fn deactivate_comparison_tab(&mut self) {
        self.view.active_tab = None;
    }
    pub fn close_comparison_tab(&mut self, key: &TabKey) {
        self.view.tabs.retain(|tab| &tab.key != key);
        if self.view.active_tab.as_ref() == Some(key) {
            self.view.active_tab = self.view.tabs.last().map(|t| t.key.clone());
        }
    }
}
impl Snapshot {
    pub fn active_comparison_tab(&self) -> Option<&ComparisonTab> {
        self.tabs
            .iter()
            .find(|t| Some(&t.key) == self.active_tab.as_ref())
    }
}
