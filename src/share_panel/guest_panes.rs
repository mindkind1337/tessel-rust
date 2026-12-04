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
        Some(View {
            scope,
            panes,
            selected,
            output,
            missing_project_identity,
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

    pub(crate) fn navigate_guest_pane_commit(&mut self, output: &Output, hash: &str) -> bool {
        self.poll_guest_scope();
        if self.guest_sub_view != GuestSubView::Panes
            || self.guest_panes_view().and_then(|v| v.output).as_ref() != Some(output)
            || !output
                .candidates()
                .iter()
                .any(|r| &output.text[r.clone()] == hash)
        {
            return false;
        }
        self.navigate_guest_commit(output.scope, hash)
    }
}
