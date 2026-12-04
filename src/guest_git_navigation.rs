//! A linked commit may be outside the currently loaded history page.
use super::*;
pub(super) struct Pending {
    hash: String,
    receiver: Receiver<Reply>,
    deadline: Instant,
}
fn commit_id(hash: &str) -> bool {
    ((7..=40).contains(&hash.len()) || hash.len() == 64)
        && hash.bytes().all(|b| matches!(b,b'0'..=b'9'|b'a'..=b'f'))
}
impl Controller {
    pub fn navigate_commit(
        &mut self,
        scope: Scope,
        hash: &str,
        now: Instant,
        send: impl FnOnce(Value) -> Result<Receiver<Reply>, String>,
    ) -> bool {
        if self.view.scope != Some(scope)
            || !commit_id(hash)
            || self
                .pending
                .as_ref()
                .is_some_and(|p| matches!(p.action, Action::Commit))
        {
            return false;
        }
        if self.link_pending.as_ref().is_some_and(|p| p.hash == hash) {
            return true;
        }
        self.link_pending = None;
        self.view.link_pending = false;
        let receiver =
            match send(json!({"op":"scm.commitFiles","projectId":scope.project,"commit":hash})) {
                Ok(receiver) => receiver,
                Err(_) => {
                    self.view.link_notice = Some(Notice::Busy);
                    return false;
                }
            };
        self.clear_files();
        self.link_pending = Some(Pending {
            hash: hash.into(),
            receiver,
            deadline: now + Duration::from_secs(25),
        });
        self.view.link_pending = true;
        self.view.link_notice = None;
        true
    }
    pub(super) fn poll_navigation(&mut self, now: Instant) -> bool {
        let Some(pending) = &self.link_pending else {
            return false;
        };
        let reply = match pending.receiver.try_recv() {
            Ok(value) => Some(value),
            Err(TryRecvError::Empty) if now < pending.deadline => return false,
            Err(_) => None,
        };
        let pending = self.link_pending.take().unwrap();
        self.view.link_pending = false;
        self.view.link_notice = match reply {
            Some(Ok(value)) => {
                let full = value["commit"]
                    .as_str()
                    .filter(|id| {
                        matches!(id.len(), 40 | 64)
                            && commit_id(id)
                            && id.starts_with(&pending.hash)
                    })
                    .map(str::to_owned);
                if let Some(full) = full
                    && let Some(files) = CommitFiles::parse(value, &full)
                {
                    let in_page = self
                        .view
                        .history
                        .as_ref()
                        .is_some_and(|h| h.items.iter().any(|c| c.id == full));
                    self.view.outside = (!in_page).then(|| HistoryCommit {
                        id: full.clone(),
                        subject: String::new(),
                        author: String::new(),
                        message: String::new(),
                        timestamp: None,
                        references: Vec::new(),
                        parent_ids: Vec::new(),
                        outside: true,
                    });
                    self.view.selected_commit = Some(full);
                    self.view.files = Some(std::sync::Arc::new(files));
                    self.view.rebuild_history_display();
                    None
                } else {
                    Some(Notice::Invalid)
                }
            }
            Some(Err(GuestRpcError::Host(error))) => {
                Some(Notice::Host(guest_text::task_title(&error, "", 200)))
            }
            _ => Some(Notice::Unavailable),
        };
        true
    }
}
impl Snapshot {
    pub fn history_for_display(&self) -> Option<std::sync::Arc<History>> {
        self.display_history
            .clone()
            .or_else(|| self.history.clone())
    }
    pub(super) fn rebuild_history_display(&mut self) {
        self.display_history = None;
        let Some(outside) = &self.outside else {
            return;
        };
        if self
            .history
            .as_ref()
            .is_some_and(|h| h.items.iter().any(|c| c.id == outside.id))
        {
            return;
        }
        let mut history = self.history.as_deref().cloned().unwrap_or(History {
            items: Vec::new(),
            has_more: false,
            limit: 50,
            current_ref: None,
            remote_ref: None,
            base_ref: None,
            graph: Vec::new(),
        });
        history.items.insert(0, outside.clone());
        history.graph = graph::build(&history);
        self.display_history = Some(std::sync::Arc::new(history));
    }
}
