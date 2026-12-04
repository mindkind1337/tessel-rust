//! One comparison worker; newer selections replace queued work and reject stale replies.
use crate::{
    git_result::Owner,
    side_panels_model::branch_compare::{self, Snapshot},
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver, TryRecvError},
};

type Result = std::result::Result<Option<Snapshot>, String>;
struct Pending {
    generation: u64,
    cancel: Arc<AtomicBool>,
    reply: Receiver<Result>,
}
#[derive(Default)]
pub struct State {
    selection: Option<(Owner, u64)>,
    generation: u64,
    queued: bool,
    pending: Option<Pending>,
    pub result: Option<Result>,
}
impl Drop for State {
    fn drop(&mut self) {
        if let Some(pending) = &self.pending {
            pending.cancel.store(true, Ordering::Relaxed);
        }
    }
}
impl State {
    pub fn select(&mut self, owner: Option<Owner>, revision: u64) {
        let selection = owner.map(|owner| (owner, revision));
        if self.selection == selection {
            return;
        }
        self.selection = selection;
        self.generation = self.generation.wrapping_add(1);
        self.queued = self.selection.is_some();
        self.result = None;
        if let Some(pending) = &self.pending {
            pending.cancel.store(true, Ordering::Relaxed);
        }
    }
    pub fn poll(&mut self) -> bool {
        self.poll_with(|owner, cancel| {
            let (sender, receiver) = mpsc::channel();
            std::thread::spawn(move || {
                let result =
                    branch_compare::load_while(&owner.root, || !cancel.load(Ordering::Relaxed));
                let _ = sender.send(result);
            });
            receiver
        })
    }
    fn poll_with(
        &mut self,
        mut start: impl FnMut(Owner, Arc<AtomicBool>) -> Receiver<Result>,
    ) -> bool {
        let mut changed = false;
        if let Some(pending) = &self.pending {
            let result = match pending.reply.try_recv() {
                Ok(result) => result,
                Err(TryRecvError::Empty) => return false,
                Err(TryRecvError::Disconnected) => Err("Branch comparison worker stopped.".into()),
            };
            if pending.generation == self.generation {
                self.result = Some(result);
                changed = true;
            }
            self.pending = None;
        }
        if self.queued {
            self.queued = false;
            if let Some((owner, _)) = &self.selection {
                let cancel = Arc::new(AtomicBool::new(false));
                self.pending = Some(Pending {
                    generation: self.generation,
                    reply: start(owner.clone(), cancel.clone()),
                    cancel,
                });
                changed = true;
            }
        }
        changed
    }
    pub fn summary(&self, french: bool) -> Option<String> {
        self.selection.as_ref()?;
        Some(match &self.result {
            None => if french {
                "Comparaison de branche…"
            } else {
                "Comparing branch…"
            }
            .into(),
            Some(Err(error)) => format!(
                "{}: {error}",
                if french {
                    "Comparaison indisponible"
                } else {
                    "Comparison unavailable"
                }
            ),
            Some(Ok(None)) => return None,
            Some(Ok(Some(snapshot))) => format!(
                "Base {} · ↑{} ↓{} · {}{} {}",
                snapshot.base,
                snapshot.ahead,
                snapshot.behind,
                snapshot.files.len(),
                if snapshot.files_truncated { "+" } else { "" },
                if french {
                    "fichier(s) commité(s)"
                } else {
                    "committed file(s)"
                }
            ),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn owner(id: u64, root: &str) -> Owner {
        Owner {
            project: id,
            root: root.into(),
        }
    }
    #[test]
    fn selection_changes_coalesce_and_returning_to_original_rejects_old_result() {
        let mut state = State::default();
        state.select(Some(owner(1, "first")), 0);
        let (sender, receiver) = mpsc::channel();
        let mut receiver = Some(receiver);
        let mut cancellation = None;
        state.poll_with(|_, cancel| {
            cancellation = Some(cancel);
            receiver.take().unwrap()
        });
        state.select(Some(owner(2, "second")), 0);
        state.select(Some(owner(1, "first")), 0);
        assert!(cancellation.unwrap().load(Ordering::Relaxed));
        assert!(!state.poll_with(|_, _| panic!("old worker is still running")));
        sender.send(Err("stale".into())).unwrap();
        let (new_sender, new_receiver) = mpsc::channel();
        let mut new_receiver = Some(new_receiver);
        state.poll_with(|next, _| {
            assert_eq!(next, owner(1, "first"));
            new_receiver.take().unwrap()
        });
        assert!(state.result.is_none());
        new_sender.send(Ok(None)).unwrap();
        assert!(state.poll_with(|_, _| panic!("no repeated query")));
        assert!(matches!(state.result, Some(Ok(None))));
        assert!(state.summary(false).is_none());
    }
    #[test]
    fn refresh_path_change_and_deselection_invalidate_completed_and_pending_data() {
        let mut state = State::default();
        state.select(Some(owner(1, "first")), 0);
        assert_eq!(state.summary(false).as_deref(), Some("Comparing branch…"));
        let (sender, receiver) = mpsc::channel();
        drop(sender);
        let mut receiver = Some(receiver);
        state.poll_with(|_, _| receiver.take().unwrap());
        state.poll_with(|_, _| panic!("no retry loop"));
        assert!(state.summary(true).unwrap().contains("worker stopped"));
        state.select(Some(owner(1, "first")), 1);
        assert!(state.result.is_none());
        state.select(Some(owner(1, "worktree")), 1);
        state.poll_with(|next, _| {
            assert_eq!(next.root, std::path::PathBuf::from("worktree"));
            let (_, receiver) = mpsc::channel();
            receiver
        });
        state.select(None, 1);
        state.poll_with(|_, _| panic!("deselected"));
        assert!(state.result.is_none() && state.summary(false).is_none());
    }
}
