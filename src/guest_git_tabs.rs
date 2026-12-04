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
    pub preview: bool,
}
impl Controller {
    pub fn toggle_comparison_layout(&mut self) {
        self.view.side_by_side = !self.view.side_by_side;
        self.layout_request = Some(self.view.side_by_side);
    }
    pub fn take_comparison_layout(&mut self) -> Option<bool> {
        self.layout_request.take()
    }
    pub fn set_comparison_layout(&mut self, side: bool) {
        self.view.side_by_side = side;
    }
    pub fn open_comparison_tab(&mut self, scope: Scope) -> bool {
        self.open_comparison_tab_mode(scope, false)
    }
    pub(super) fn open_comparison_tab_mode(&mut self, scope: Scope, preview: bool) -> bool {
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
        if let Some(tab) = self.view.tabs.iter_mut().find(|tab| tab.key == key) {
            tab.preview &= preview;
        } else {
            if preview && let Some(index) = self.view.tabs.iter().position(|tab| tab.preview) {
                self.view.tabs.remove(index);
            }
            if self.view.tabs.len() >= 24 {
                self.view.comparison.notice = Some(Notice::TabLimit);
                return false;
            }
            self.view.tabs.push(ComparisonTab {
                key: key.clone(),
                result: result.clone(),
                preview,
            });
        }
        self.view.active_tab = Some(key);
        self.view.comparison.notice = None;
        true
    }
    pub fn navigate_comparison(
        &mut self,
        scope: Scope,
        path: &str,
        pinned: bool,
        now: Instant,
        send: impl FnOnce(Value) -> Result<Receiver<Reply>, String>,
    ) -> bool {
        if self.view.scope == Some(scope) && self.view.comparison.path.as_deref() == Some(path) {
            if self.view.comparison.pending && self.comparison_navigation.is_some() {
                if pinned {
                    self.comparison_navigation = Some(false);
                }
                return true;
            }
            if self.view.comparison.result.is_some() {
                self.navigation_ready = self.open_comparison_tab_mode(scope, !pinned);
                return self.navigation_ready;
            }
        }
        if self.start_comparison(scope, path, now, send) {
            self.comparison_navigation = Some(!pinned);
            true
        } else {
            false
        }
    }
    pub fn take_comparison_navigation(&mut self) -> bool {
        std::mem::take(&mut self.navigation_ready)
    }
    pub fn pin_comparison_tab(&mut self, key: &TabKey) {
        if let Some(tab) = self.view.tabs.iter_mut().find(|tab| &tab.key == key) {
            tab.preview = false;
        }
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
