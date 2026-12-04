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

type Result = std::result::Result<Option<Arc<Snapshot>>, String>;
struct Pending {
    generation: u64,
    cancel: Arc<AtomicBool>,
    reply: Receiver<Result>,
}
#[derive(Clone)]
pub struct Open {
    pub owner: Owner,
    pub generation: u64,
    pub snapshot: Arc<Snapshot>,
    pub file: branch_compare::File,
    pub pinned: bool,
}
struct PatchPending {
    request: Open,
    reply: Receiver<std::result::Result<String, String>>,
}
pub struct Opened {
    pub request: Open,
    pub result: std::result::Result<String, String>,
}
#[derive(Default)]
pub struct State {
    fold_owner: Option<Owner>,
    collapsed: bool,
    collapsed_dirs: std::collections::HashSet<String>,
    files: Option<crate::scm_changes_panel::CommittedFiles>,
    patch_pending: Option<PatchPending>,
    patch_queued: Option<Open>,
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
        if let Some((owner, _)) = &selection
            && self.fold_owner.as_ref() != Some(owner)
        {
            self.fold_owner = Some(owner.clone());
            self.collapsed = false;
            self.collapsed_dirs.clear();
        }
        self.selection = selection;
        self.generation = self.generation.wrapping_add(1);
        self.queued = self.selection.is_some();
        self.result = None;
        self.files = None;
        self.patch_queued = None;
        if let Some(pending) = &self.pending {
            pending.cancel.store(true, Ordering::Relaxed);
        }
    }
    pub fn poll(&mut self) -> bool {
        self.poll_with(|owner, cancel| {
            let (sender, receiver) = mpsc::channel();
            std::thread::spawn(move || {
                let result =
                    branch_compare::load_while(&owner.root, || !cancel.load(Ordering::Relaxed))
                        .map(|s| s.map(Arc::new));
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
                self.files = result
                    .as_ref()
                    .ok()
                    .and_then(|s| s.as_ref())
                    .filter(|s| !s.on_base && !s.files.is_empty())
                    .map(|s| crate::scm_changes_panel::CommittedFiles {
                        collapsed_dirs: Arc::new(self.collapsed_dirs.clone()),
                        generation: self.generation,
                        files: Arc::new(
                            s.files
                                .iter()
                                .map(|f| crate::scm_changes_panel::CommittedFile {
                                    path: f.path.clone(),
                                    old_path: f.old_path.clone(),
                                    status: f.status.clone(),
                                    added: f.added,
                                    removed: f.removed,
                                    binary: f.binary,
                                })
                                .collect(),
                        ),
                        truncated: s.files_truncated,
                        collapsed: self.collapsed,
                    });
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
    pub fn files(&self) -> Option<crate::scm_changes_panel::CommittedFiles> {
        self.files.clone()
    }
    pub fn toggle_files(&mut self, generation: u64) {
        if generation == self.generation
            && let Some(files) = &mut self.files
        {
            files.collapsed = !files.collapsed;
            self.collapsed = files.collapsed;
        }
    }
    pub fn loading(&self) -> bool {
        self.selection.is_some() && self.result.is_none()
    }
    pub fn toggle_directory(&mut self, generation: u64, key: &str) {
        if generation != self.generation {
            return;
        }
        let Some(files) = &mut self.files else {
            return;
        };
        let mut unfolded = files.clone();
        unfolded.collapsed_dirs = Default::default();
        if !unfolded.rows(crate::scm_changes_panel::ScmViewMode::Tree, "").iter().any(|row| matches!(row, crate::scm_changes_panel::CommittedRow::Directory { key: row_key, .. } if row_key == key)) { return; }
        if !self.collapsed_dirs.remove(key) {
            self.collapsed_dirs.insert(key.into());
        }
        files.collapsed_dirs = Arc::new(self.collapsed_dirs.clone());
    }
    pub fn open_file(&mut self, generation: u64, path: &str, pinned: bool) -> bool {
        if generation != self.generation {
            return false;
        }
        let Some((owner, _)) = &self.selection else {
            return false;
        };
        let Some(Ok(Some(snapshot))) = &self.result else {
            return false;
        };
        if snapshot.on_base {
            return false;
        }
        let Some(file) = snapshot.files.iter().find(|f| f.path == path) else {
            return false;
        };
        self.patch_queued = Some(Open {
            owner: owner.clone(),
            generation,
            snapshot: snapshot.clone(),
            file: file.clone(),
            pinned,
        });
        true
    }
    pub fn poll_patch(&mut self) -> Option<Opened> {
        self.poll_patch_with(|request| {
            let (sender, receiver) = mpsc::channel();
            std::thread::spawn(move || {
                let _ = sender.send(branch_compare::patch(&request.snapshot, &request.file));
            });
            receiver
        })
    }
    fn poll_patch_with(
        &mut self,
        mut start: impl FnMut(Open) -> Receiver<std::result::Result<String, String>>,
    ) -> Option<Opened> {
        let mut opened = None;
        if let Some(pending) = &self.patch_pending {
            let result = match pending.reply.try_recv() {
                Err(TryRecvError::Empty) => return None,
                Err(TryRecvError::Disconnected) => Err("Branch difference worker stopped.".into()),
                Ok(result) => result,
            };
            // A newer click supersedes even an otherwise valid result.
            if self.patch_queued.is_none() && pending.request.generation == self.generation {
                opened = Some(Opened {
                    request: pending.request.clone(),
                    result,
                });
            }
            self.patch_pending = None;
        }
        if let Some(request) = self.patch_queued.take()
            && request.generation == self.generation
        {
            self.patch_pending = Some(PatchPending {
                reply: start(request.clone()),
                request,
            });
        }
        opened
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
    fn comparison_fixture() -> Arc<Snapshot> {
        Arc::new(Snapshot {
            root: "first".into(),
            base: "origin/main".into(),
            base_ref: "refs/remotes/origin/main".into(),
            base_oid: "a".repeat(40),
            head: "b".repeat(40),
            merge_base: "a".repeat(40),
            ahead: 1,
            behind: 0,
            on_base: false,
            files_truncated: false,
            files: ["one", "two"]
                .into_iter()
                .map(|name| branch_compare::File {
                    path: name.into(),
                    old_path: None,
                    status: "A".into(),
                    added: Some(1),
                    removed: Some(0),
                    binary: false,
                })
                .collect(),
        })
    }
    #[test]
    fn branch_patch_rejects_forged_stale_clicks_and_superseded_or_late_replies() {
        let mut state = State::default();
        state.select(Some(owner(1, "first")), 0);
        state.result = Some(Ok(Some(comparison_fixture())));
        let generation = state.generation;
        assert!(!state.open_file(generation, "../outside", false));
        assert!(!state.open_file(generation + 1, "one", false));
        assert!(state.open_file(generation, "one", false));
        let (sender, receiver) = mpsc::channel();
        let mut receiver = Some(receiver);
        assert!(
            state
                .poll_patch_with(|request| {
                    assert_eq!(request.file.path, "one");
                    receiver.take().unwrap()
                })
                .is_none()
        );
        assert!(state.open_file(generation, "two", true));
        assert!(
            state
                .poll_patch_with(|_| panic!("only one active patch worker"))
                .is_none()
        );
        sender.send(Ok("old patch".into())).unwrap();
        let (sender2, receiver2) = mpsc::channel();
        let mut receiver2 = Some(receiver2);
        assert!(
            state
                .poll_patch_with(|request| {
                    assert_eq!(request.file.path, "two");
                    assert!(request.pinned);
                    receiver2.take().unwrap()
                })
                .is_none()
        );
        state.select(Some(owner(2, "second")), 0);
        state.select(Some(owner(1, "first")), 0);
        assert!(!state.open_file(generation, "one", false));
        sender2.send(Ok("late patch".into())).unwrap();
        assert!(
            state
                .poll_patch_with(|_| panic!("old queued work discarded"))
                .is_none()
        );
    }
    #[test]
    fn branch_patch_failure_is_reported_once_and_keeps_snapshot_identity() {
        let mut state = State::default();
        state.select(Some(owner(1, "first")), 0);
        state.result = Some(Ok(Some(comparison_fixture())));
        assert!(state.open_file(state.generation, "two", true));
        state.poll_patch_with(|_| {
            let (_, receiver) = mpsc::channel();
            receiver
        });
        let opened = state
            .poll_patch_with(|_| panic!("no automatic retries"))
            .unwrap();
        assert!(opened.result.unwrap_err().contains("worker stopped"));
        assert_eq!(opened.request.owner, owner(1, "first"));
        assert_eq!(opened.request.snapshot.head, "b".repeat(40));
        assert!(opened.request.pinned);
        assert!(
            state
                .poll_patch_with(|_| panic!("one result only"))
                .is_none()
        );
    }
    #[test]
    fn committed_directory_folds_survive_refresh_but_not_owner_changes() {
        let mut state = State::default();
        state.select(Some(owner(1, "first")), 0);
        let mut snapshot = (*comparison_fixture()).clone();
        snapshot.files[0].path = "src/keep/a.rs".into();
        snapshot.files[1].path = "src/other/b.rs".into();
        let (sender, receiver) = mpsc::channel();
        let mut receiver = Some(receiver);
        state.poll_with(|_, _| receiver.take().unwrap());
        sender.send(Ok(Some(Arc::new(snapshot)))).unwrap();
        state.poll_with(|_, _| panic!("no second load"));
        state.toggle_directory(state.generation, "dir::branch::src");
        // Filtering may expose a compacted child of a collapsed unfiltered parent.
        state.toggle_directory(state.generation, "dir::branch::src/keep");
        assert!(state.collapsed_dirs.contains("dir::branch::src/keep"));
        state.toggle_directory(state.generation, "forged");
        assert_eq!(state.collapsed_dirs.len(), 2);
        state.select(None, 1);
        state.select(Some(owner(1, "first")), 1);
        assert_eq!(state.collapsed_dirs.len(), 2);
        state.select(Some(owner(1, "worktree")), 1);
        assert!(state.collapsed_dirs.is_empty());
    }
}
