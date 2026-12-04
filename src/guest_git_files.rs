//! Commit-file replies are tied to the selected commit and current session.
use super::*;

pub(super) struct Pending {
    hash: String,
    receiver: Receiver<Reply>,
    deadline: Instant,
}
#[derive(Clone, Debug, serde::Deserialize)]
pub struct CommitFiles {
    pub commit: String,
    pub entries: Vec<CommitFile>,
    pub hidden: u64,
    pub truncated: bool,
}
#[derive(Clone, Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitFile {
    pub status: String,
    pub path: String,
    pub old_path: Option<String>,
    pub added: Option<u32>,
    pub removed: Option<u32>,
}
impl CommitFile {
    pub fn label(&self) -> String {
        let path = if let Some(old) = &self.old_path {
            format!("{old} → {}", self.path)
        } else {
            self.path.clone()
        };
        format!(
            "{}  {}  +{} −{}",
            self.status,
            guest_text::task_title(&path, "", 32768),
            self.added.map_or_else(|| "—".into(), |n| n.to_string()),
            self.removed.map_or_else(|| "—".into(), |n| n.to_string())
        )
    }
}
fn relative(path: &str) -> bool {
    !path.is_empty()
        && path.len() <= 32768
        && !path.starts_with('/')
        && !path.contains(['\\', ':', '\0'])
        && path.split('/').all(|p| !matches!(p, "" | "." | ".."))
}
impl CommitFiles {
    pub(super) fn parse(value: Value, hash: &str) -> Option<Self> {
        let page: Self = serde_json::from_value(value).ok()?;
        if page.commit != hash || page.entries.len() > 5000 || page.hidden > 1_000_000 {
            return None;
        }
        let mut seen = std::collections::HashSet::new();
        for row in &page.entries {
            if !matches!(row.status.as_str(), "A" | "M" | "D" | "T" | "R" | "C" | "U")
                || !relative(&row.path)
                || !seen.insert(&row.path)
                || row.old_path.as_deref().is_some_and(|p| !relative(p))
                || matches!(row.status.as_str(), "R" | "C") != row.old_path.is_some()
            {
                return None;
            }
        }
        Some(page)
    }
}
impl Controller {
    pub(super) fn clear_files(&mut self) {
        self.clear_comparison();
        self.file_pending = None;
        self.view.files = None;
        self.view.files_notice = None;
        self.view.files_pending = false;
    }
    pub fn start_files(
        &mut self,
        scope: Scope,
        now: Instant,
        send: impl FnOnce(Value) -> Result<Receiver<Reply>, String>,
    ) -> bool {
        if self.view.scope != Some(scope) || self.busy() {
            return false;
        }
        let Some(hash) = self.view.selected_commit.clone() else {
            return false;
        };
        match send(json!({"op":"scm.commitFiles","projectId":scope.project,"commit":hash})) {
            Ok(receiver) => {
                self.file_pending = Some(Pending {
                    hash,
                    receiver,
                    deadline: now + Duration::from_secs(25),
                });
                self.view.files_pending = true;
                self.view.files_notice = None;
                true
            }
            Err(_) => {
                self.view.files_notice = Some(Notice::Busy);
                false
            }
        }
    }
    pub(super) fn poll_files(&mut self, now: Instant) -> bool {
        let Some(pending) = &self.file_pending else {
            return false;
        };
        let result = match pending.receiver.try_recv() {
            Ok(value) => Some(value),
            Err(TryRecvError::Empty) if now < pending.deadline => return false,
            Err(_) => None,
        };
        let pending = self.file_pending.take().unwrap();
        self.view.files_pending = false;
        if self.view.selected_commit.as_deref() != Some(pending.hash.as_str()) {
            return true;
        }
        self.view.files_notice = match result {
            Some(Ok(value)) => match CommitFiles::parse(value, &pending.hash) {
                Some(page) => {
                    self.view.files = Some(std::sync::Arc::new(page));
                    None
                }
                None => Some(Notice::Invalid),
            },
            Some(Err(GuestRpcError::Host(error))) => {
                Some(Notice::Host(guest_text::task_title(&error, "", 200)))
            }
            _ => Some(Notice::Unavailable),
        };
        true
    }
}
