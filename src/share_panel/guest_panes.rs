//! Plain-text guest pane snapshots. Every action revalidates the pane's project and session.
use super::*;
use crate::guest_task_board::Scope;
use std::sync::Arc;

use crate::commit_candidates as scanner;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Output {
    pub scope: Scope,
    pub pane: u64,
    pub text: Arc<str>,
}

impl Output {
    pub fn candidates(&self) -> Vec<std::ops::Range<usize>> {
        scanner::candidates(&self.text)
    }
}

#[derive(Clone, Debug)]
pub(crate) struct View {
    pub scope: Scope,
    pub panes: Vec<(u64, String)>,
    pub selected: Option<u64>,
    pub output: Option<Output>,
    pub missing_project_identity: bool,
    pub links: std::collections::BTreeMap<String, crate::guest_git::lookup::State>,
}

impl SharePanel {
    pub(crate) fn guest_panes_view(&self) -> Option<View> {
        let session = self.guest_session.as_ref()?;
        let g = session.snapshot();
        if !matches!(g.phase, GuestPhase::Joined { .. }) {
            return None;
        }
        let project = self.guest_selected_project?;
        if !g.projects.iter().any(|(id, _)| *id == project) {
            return None;
        }
        let scope = Scope {
            session: session.generation(),
            project,
        };
        let panes: Vec<_> = g
            .panes
            .iter()
            .filter(|p| p.1 == project)
            .map(|p| (p.0, p.2.clone()))
            .collect();
        let selected = self
            .guest_selected_pane
            .filter(|id| panes.iter().any(|p| p.0 == *id));
        let missing_project_identity = g
            .last_pane_output
            .as_ref()
            .is_some_and(|p| Some(p.0) == selected && p.3.is_none());
        let output = g
            .last_pane_output
            .as_ref()
            .filter(|p| Some(p.0) == selected && p.3 == Some(project))
            .map(|p| Output {
                scope,
                pane: p.0,
                text: Arc::from(p.2.as_str()),
            });
        let links = output
            .as_ref()
            .map(|o| {
                o.candidates()
                    .into_iter()
                    .map(|r| {
                        let hash = &o.text[r];
                        (
                            hash.to_owned(),
                            self.guest_commit_links.state(scope, hash, Instant::now()),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        Some(View {
            scope,
            panes,
            selected,
            output,
            missing_project_identity,
            links,
        })
    }

    pub(crate) fn select_guest_pane(&mut self, scope: Scope, pane: Option<u64>) {
        self.poll_guest_scope();
        let Some(view) = self.guest_panes_view().filter(|v| v.scope == scope) else {
            return;
        };
        if pane.is_some_and(|id| !view.panes.iter().any(|p| p.0 == id)) {
            return;
        }
        self.follow_host = false;
        self.guest_sub_view = GuestSubView::Panes;
        if let Some(id) = pane {
            self.guest_selected_pane = Some(id);
            if let Some(session) = &self.guest_session {
                session.send_async(json!({"op": "term.output", "paneId": id}));
            }
        }
    }

    fn valid_pane_commit(&self, output: &Output, hash: &str) -> bool {
        self.guest_sub_view == GuestSubView::Panes
            && self.guest_panes_view().and_then(|v| v.output).as_ref() == Some(output)
            && output
                .candidates()
                .iter()
                .any(|r| &output.text[r.clone()] == hash)
    }
    pub(crate) fn navigate_guest_pane_commit(&mut self, output: &Output, hash: &str) -> bool {
        self.resolve_guest_pane_commit(output, hash, Some(false))
    }
    pub(crate) fn resolve_guest_pane_commit(
        &mut self,
        output: &Output,
        hash: &str,
        intent: Option<bool>,
    ) -> bool {
        self.poll_guest_scope();
        if !self.valid_pane_commit(output, hash) {
            return false;
        }
        if intent.is_some() {
            self.guest_commit_intent = None;
            self.guest_commit_copy = None;
        }
        if !self
            .guest_commit_links
            .request(output.scope, hash, Instant::now())
        {
            return false;
        }
        if let Some(copy) = intent {
            self.guest_commit_intent = Some((output.clone(), hash.into(), copy));
        }
        self.poll_guest_commit_links();
        true
    }
    pub(super) fn poll_guest_commit_links(&mut self) -> bool {
        use crate::guest_git::lookup::State;
        let mut changed = if let Some(session) = &self.guest_session {
            self.guest_commit_links
                .poll(Instant::now(), |v| session.request(v))
        } else {
            false
        };
        if let Some((output, hash, copy)) = self.guest_commit_intent.take() {
            if !self.valid_pane_commit(&output, &hash) {
                return true;
            }
            match self
                .guest_commit_links
                .state(output.scope, &hash, Instant::now())
            {
                State::Found(id) => {
                    if copy {
                        self.guest_commit_copy = Some((output, id));
                    } else {
                        self.navigate_guest_commit(output.scope, &id);
                    }
                    changed = true;
                }
                State::Unknown | State::Pending => {
                    self.guest_commit_intent = Some((output, hash, copy))
                }
                _ => changed = true,
            }
        }
        changed
    }
    pub(crate) fn take_guest_commit_copy(&mut self) -> Option<String> {
        self.poll_guest_scope();
        let (output, hash) = self.guest_commit_copy.take()?;
        (self.guest_sub_view == GuestSubView::Panes
            && self.guest_panes_view().and_then(|v| v.output).as_ref() == Some(&output))
        .then_some(hash)
    }
}
