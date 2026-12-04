//! One selected historical comparison; stale replies never attach to another selection.
use super::*;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};
static WORKERS: AtomicUsize = AtomicUsize::new(0);
#[derive(Debug)]
pub struct Comparison {
    pub binary: bool,
    pub(crate) patch: crate::saved_version_diff::Patch,
    pub(crate) aligned: Option<crate::saved_version_diff::Aligned>,
}
#[derive(Clone, Debug, Default)]
pub struct View {
    pub path: Option<String>,
    pub pending: bool,
    pub notice: Option<Notice>,
    pub result: Option<Arc<Comparison>>,
}
pub(super) struct Pending {
    reply: Receiver<Result<Comparison, Notice>>,
    deadline: Instant,
    cancelled: Arc<AtomicBool>,
}
impl Drop for Pending {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }
}
struct Worker;
impl Drop for Worker {
    fn drop(&mut self) {
        WORKERS.fetch_sub(1, Ordering::SeqCst);
    }
}
fn decode(value: Value, hash: &str, path: &str) -> Result<Comparison, Notice> {
    if value["commit"].as_str() != Some(hash)
        || value["rel"].as_str() != Some(path)
        || !value["exists"].is_boolean()
    {
        return Err(Notice::Invalid);
    }
    if value["binary"] == true {
        return Ok(Comparison {
            binary: true,
            patch: crate::saved_version_diff::Patch::new(String::new()),
            aligned: None,
        });
    }
    let text = |key: &str| {
        value[key]
            .as_str()
            .filter(|s| s.len() <= 2 * 1024 * 1024 && !s.contains('\0'))
            .ok_or(Notice::Invalid)
    };
    let old = text("original")?;
    let new = text("modified")?;
    let (patch, aligned) = crate::saved_version_diff::comparison(path, old, new);
    Ok(Comparison {
        binary: false,
        patch,
        aligned: Some(aligned),
    })
}
impl Controller {
    pub(super) fn clear_comparison(&mut self) {
        self.comparison_navigation = None;
        self.navigation_ready = false;
        self.comparison_pending = None;
        self.view.comparison = View::default();
    }
    pub fn start_comparison(
        &mut self,
        scope: Scope,
        path: &str,
        now: Instant,
        send: impl FnOnce(Value) -> Result<Receiver<Reply>, String>,
    ) -> bool {
        if self.view.scope != Some(scope)
            || !self.view.files.as_ref().is_some_and(|f| {
                Some(f.commit.as_str()) == self.view.selected_commit.as_deref()
                    && f.entries.iter().any(|e| e.path == path)
            })
        {
            return false;
        }
        self.clear_comparison();
        self.view.comparison.path = Some(path.to_string());
        if WORKERS
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |n| {
                (n < 2).then_some(n + 1)
            })
            .is_err()
        {
            self.view.comparison.notice = Some(Notice::Busy);
            return false;
        }
        let worker = Worker;
        let hash = self.view.selected_commit.clone().unwrap();
        let reply = match send(
            json!({"op":"scm.versions","area":"commit","projectId":scope.project,"commit":hash,"path":path}),
        ) {
            Ok(reply) => reply,
            Err(_) => {
                self.view.comparison.notice = Some(Notice::Busy);
                return false;
            }
        };
        let path = path.to_string();
        let (tx, rx) = std::sync::mpsc::channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        self.comparison_pending = Some(Pending {
            reply: rx,
            deadline: now + Duration::from_secs(30),
            cancelled: cancelled.clone(),
        });
        self.view.comparison.pending = true;
        std::thread::spawn(move || {
            let _worker = worker;
            let deadline = Instant::now() + Duration::from_secs(25);
            let response = loop {
                if cancelled.load(Ordering::SeqCst) {
                    return;
                }
                match reply.recv_timeout(Duration::from_millis(100)) {
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout)
                        if Instant::now() < deadline =>
                    {
                        continue;
                    }
                    other => break other,
                }
            };
            let result = match response {
                Ok(Ok(value)) => decode(value, &hash, &path),
                Ok(Err(GuestRpcError::Host(error))) => {
                    Err(Notice::Host(guest_text::task_title(&error, "", 200)))
                }
                _ => Err(Notice::Unavailable),
            };
            let _ = tx.send(result);
        });
        true
    }
    pub(super) fn poll_comparison(&mut self, now: Instant) -> bool {
        let Some(pending) = &self.comparison_pending else {
            return false;
        };
        let result = match pending.reply.try_recv() {
            Ok(value) => value,
            Err(TryRecvError::Empty) if now < pending.deadline => return false,
            Err(_) => Err(Notice::Unavailable),
        };
        self.comparison_pending = None;
        self.view.comparison.pending = false;
        match result {
            Ok(value) => self.view.comparison.result = Some(Arc::new(value)),
            Err(notice) => self.view.comparison.notice = Some(notice),
        }
        if let Some(preview) = self.comparison_navigation.take()
            && self.view.comparison.result.is_some()
            && let Some(scope) = self.view.scope
        {
            self.navigation_ready = self.open_comparison_tab_mode(scope, preview);
        }
        true
    }
}
