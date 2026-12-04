//! Native Claude Code stream-json chat. The external CLI owns authentication.
use crate::i18n::tr;
use eframe::egui;
use serde_json::{Value, json};
use std::{
    collections::{HashSet, VecDeque},
    path::PathBuf,
    time::{Duration, Instant},
};
mod history;
mod questions;
mod transport;
const TEXT_LIMIT: usize = 128 * 1024;
#[derive(Clone)]
struct Approval {
    instance_id: u64,
    id: String,
    tool: String,
    input: Value,
}
struct Connection {
    transport: transport::Transport,
    history: Option<Result<history::Reader, String>>,
}
pub struct Chat {
    pub(crate) profile: Option<crate::session_profile::NativeLaunch>,
    pub(crate) require_profile: bool,
    pub(crate) retry_profile: bool,
    pub pane: u64,
    pub project: u64,
    pub saved_session: Option<String>,
    pub(crate) cwd: PathBuf,
    transport: Option<transport::Transport>,
    connecting: Option<crate::native_connection::Pending<Connection>>,
    session: String,
    resume: String,
    pub options: crate::native_chat_options::Options,
    pub defaults: Option<Value>,
    pub options_commit: bool,
    #[cfg(test)]
    test_outgoing: Option<std::sync::mpsc::SyncSender<Value>>,
    review_epoch: u64,
    pub(crate) task_completion: crate::task_completion::Watch,
    composer_id: u64,
    composer: String,
    first_row: usize,
    earlier: VecDeque<(String, String)>,
    history_reader: Option<history::Reader>,
    history_page: Option<crate::native_connection::Pending<history::Page>>,
    history_notice: String,
    oldest_message_group: Option<String>,
    pub(crate) gallery: crate::chat::images::Gallery,
    transcript: VecDeque<(String, String)>,
    approvals: VecDeque<Approval>,
    questions: Option<questions::Questions>,
    seen: HashSet<String>,
    ready: bool,
    active: bool,
    interrupting: bool,
    initializing: Option<Instant>,
    stream_id: Option<String>,
    stream_row: Option<usize>,
    usage_limit: Option<ClaudeLimit>,
    quota_turn_error: Option<String>,
    pub(crate) error: String,
    pub(crate) status: String,
}
#[derive(Clone, Copy)]
struct ClaudeLimit {
    reset_at: Option<i64>, // Unix seconds from the provider.
}

impl ClaudeLimit {
    fn from_info(info: &Value) -> Self {
        let seconds = |v: &Value| {
            v.as_i64()
                .filter(|s| *s > 0 && chrono::DateTime::from_timestamp(*s, 0).is_some())
        };
        let windows = &info["unifiedWindows"];
        let reset_at = ["five_hour", "seven_day"]
            .iter()
            .map(|key| &windows[*key])
            .filter(|w| w["utilization"].as_f64().is_some_and(|u| u >= 1.0))
            .filter_map(|w| seconds(&w["resetsAt"]))
            .chain(seconds(&info["resetsAt"]))
            .max();
        Self { reset_at }
    }

    fn current(self, now: i64) -> bool {
        self.reset_at.is_none_or(|reset| reset > now)
    }
}
pub fn valid_uuid(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| {
            if [8, 13, 18, 23].contains(&i) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
}
pub(crate) fn uuid() -> Result<String, String> {
    let mut b = [0; 16];
    getrandom::fill(&mut b).map_err(|_| "Cannot create session identifier")?;
    b[6] = (b[6] & 15) | 64;
    b[8] = (b[8] & 63) | 128;
    let s = b.iter().map(|b| format!("{b:02x}")).collect::<String>();
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &s[..8],
        &s[8..12],
        &s[12..16],
        &s[16..20],
        &s[20..]
    ))
}
fn bounded(text: &str) -> String {
    if text.len() <= TEXT_LIMIT {
        return text.into();
    }
    let mut end = TEXT_LIMIT;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}\n[display truncated]", &text[..end])
}
fn image_message_text(parts: &[Value]) -> String {
    let mut text = String::new();
    for part in parts
        .iter()
        .filter(|p| p["type"] == "text")
        .filter_map(|p| p["text"].as_str())
    {
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(part);
        if text.len() >= TEXT_LIMIT {
            break;
        }
    }
    bounded(&text)
}
impl Chat {
    #[cfg(feature = "visual-test")]
    pub fn fixture(project: u64, cwd: PathBuf) -> Self {
        let mut chat = Self::new(project, cwd, None);
        chat.status = "Approval required".into();
        chat.push(
            "You",
            "Crée un fichier exemple.txt contenant Bonjour Québec.",
        );
        chat.push(
            "Claude",
            "Je vais créer le fichier demandé. Voici l’action à approuver.",
        );
        chat.approvals.push_back(Approval {
            instance_id: crate::chat::next_input_id(),
            id: "fixture-only".into(),
            tool: "Write".into(),
            input: json!({"file_path":"exemple.txt","content":"Bonjour Québec"}),
        });
        if std::env::args().any(|arg| arg == "--claude-questions-fixture") {
            chat.approvals.clear();
            chat.questions = questions::Questions::parse(
                "fixture-question",
                &json!({"questions":[{
                    "header":"Format", "question":"Quels formats voulez-vous?", "multiSelect":true,
                    "options":[{"label":"PDF","description":"Document à partager"},{"label":"HTML","description":"Page consultable"}]
                }]}),
            );
        }
        chat
    }
    pub fn new(project: u64, cwd: PathBuf, saved: Option<String>) -> Self {
        Self {
            profile: None,
            require_profile: false,
            retry_profile: false,
            pane: 0,
            project,
            cwd,
            resume: saved.clone().unwrap_or_default(),
            saved_session: saved,
            transport: None,
            connecting: None,
            session: String::new(),
            options: Default::default(),
            defaults: None,
            options_commit: false,
            #[cfg(test)]
            test_outgoing: None,
            review_epoch: crate::chat::next_input_id(),
            task_completion: Default::default(),
            composer_id: crate::chat::next_input_id(),
            composer: String::new(),
            first_row: 0,
            earlier: Default::default(),
            history_reader: None,
            history_page: None,
            history_notice: String::new(),
            oldest_message_group: None,
            gallery: Default::default(),
            transcript: VecDeque::new(),
            approvals: VecDeque::new(),
            questions: None,
            seen: HashSet::new(),
            ready: false,
            usage_limit: None,
            quota_turn_error: None,
            active: false,
            interrupting: false,
            initializing: None,
            stream_id: None,
            stream_row: None,
            error: String::new(),
            status: "Not connected".into(),
        }
    }
    pub fn append_composer(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        if !self.composer.is_empty() && !self.composer.ends_with('\n') {
            self.composer.push('\n');
        }
        self.composer.push_str(text);
    }
    fn commit_options(&mut self) {
        self.options.normalize();
        if self.options.valid_for("claude") {
            self.options_commit = true;
            if self.error == tr("Invalid model or effort") {
                self.error.clear();
            }
        } else {
            self.options_commit = false;
            self.error = tr("Invalid model or effort").into();
        }
    }
    pub fn busy(&self) -> bool {
        self.connecting.is_some()
            || self.transport.is_some()
            || self.active
            || self.initializing.is_some()
    }
    pub fn waiting_for_user(&self) -> bool {
        !self.approvals.is_empty() || self.questions.is_some()
    }
    pub fn working(&self) -> bool {
        !self.waiting_for_user() && (self.active || self.initializing.is_some())
    }
    pub fn starting(&self) -> bool {
        self.connecting.is_some()
    }
    pub fn process_id(&self) -> Option<u32> {
        self.transport.as_ref().map(|t| t.child_id())
    }

    pub fn gpui_snapshot(&self) -> crate::chat::NativeChatViewSnapshot {
        let approval = self
            .approvals
            .front()
            .map(|a| crate::chat::NativeChatApprovalView {
                instance_id: a.instance_id,
                title: a.tool.clone(),
                details_json: serde_json::to_string_pretty(&a.input).unwrap_or_default(),
                can_accept: true,
            });
        let (questions, questions_can_submit) = match &self.questions {
            Some(q) => (q.views(), q.can_submit()),
            None => (Vec::new(), false),
        };
        let thread_id = self
            .saved_session
            .clone()
            .or_else(|| (!self.session.is_empty()).then(|| self.session.clone()));
        crate::chat::NativeChatViewSnapshot {
            commit_root: None,
            commit_hashes: Default::default(),
            provider: "claude",
            cwd_display: self.cwd.display().to_string(),
            thread_id,
            resume_draft: self.resume.clone(),
            connected: self.transport.is_some() || self.connecting.is_some(),
            ready: self.ready,
            working: self.working(),
            can_interrupt: self.can_interrupt_from_composer(),
            can_load_older: self.history_reader.is_some(),
            status: self.status.clone(),
            error: [self.error.as_str(), self.history_notice.as_str()]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join("\n"),
            model: self.options.model.clone(),
            effort: self.options.effort.clone(),
            composer_id: self.composer_id,
            composer: self.composer.clone(),
            messages: self
                .earlier
                .iter()
                .chain(&self.transcript)
                .cloned()
                .collect(),
            images: self.gallery.chips(self.earlier.len(), self.first_row),
            image_viewer: self.gallery.viewer.clone(),
            approval,
            questions,
            questions_can_submit,
        }
    }

    pub(crate) fn review_identity(&self) -> Option<u64> {
        (self.ready
            && !self.session.is_empty()
            && self.error.is_empty()
            && (!self.require_profile || self.profile.is_some()))
        .then_some(self.review_epoch)
    }

    fn clear_usage_limit(&mut self) {
        self.usage_limit = None;
        if self
            .quota_turn_error
            .take()
            .is_some_and(|previous| previous == self.error)
            && self.ready
            && !self.active
            && self.status == "Failed"
        {
            self.error.clear();
            self.status = "Ready".into();
        }
    }

    fn expire_usage_limit(&mut self, now: i64) -> bool {
        if self.usage_limit.is_some_and(|limit| !limit.current(now)) {
            self.clear_usage_limit();
            true
        } else {
            false
        }
    }

    pub(crate) fn task_limit_notice(&self, french: bool) -> Option<String> {
        let now = chrono::Local::now();
        let limit = self
            .usage_limit
            .filter(|limit| !self.active && limit.current(now.timestamp()))?;
        let reset = limit
            .reset_at
            .and_then(|at| {
                let date = chrono::DateTime::from_timestamp(at, 0)?.with_timezone(&chrono::Local);
                crate::task_card_timing::when(
                    &date,
                    &now,
                    crate::regional_date::preferred_locale(french),
                )
            })
            .unwrap_or_default();
        Some(crate::chat::task_limit_label(&reset, french))
    }

    pub(crate) fn can_take_task(&self, epoch: u64) -> bool {
        self.review_identity() == Some(epoch)
            && !self
                .usage_limit
                .is_some_and(|l| l.current(chrono::Utc::now().timestamp()))
            && !(self.active
                || self.interrupting
                || !self.approvals.is_empty()
                || self.questions.is_some()
                || !self.composer.is_empty())
    }

    pub(crate) fn begin_existing_task_turn(
        &mut self,
        prompt: &str,
        epoch: u64,
    ) -> Result<crate::initial_turn::Phase, String> {
        let phase = self.begin_review_turn(prompt, epoch)?;
        if phase == crate::initial_turn::Phase::Submitted {
            self.task_completion.arm();
        }
        Ok(phase)
    }

    pub(crate) fn begin_review_turn(
        &mut self,
        prompt: &str,
        epoch: u64,
    ) -> Result<crate::initial_turn::Phase, String> {
        use crate::initial_turn::Phase;
        crate::initial_turn::validate_prompt(prompt)?;
        if self.review_identity() != Some(epoch) {
            return Ok(Phase::Cancelled);
        }
        if self.active
            || self.interrupting
            || !self.approvals.is_empty()
            || self.questions.is_some()
            || !self.composer.is_empty()
        {
            return Ok(Phase::Pending);
        }
        if !self
            .options
            .effective(self.defaults.as_ref())
            .valid_for("claude")
        {
            return Err("Invalid agent model or effort.".into());
        }
        self.begin_text_as(prompt, "Tessel")?;
        Ok(Phase::Submitted)
    }

    pub fn gpui_connect(&mut self) {
        if self.transport.is_none()
            && self.connecting.is_none()
            && let Err(e) = self.connect()
        {
            self.error = e;
        }
    }

    pub fn gpui_stop(&mut self) {
        self.stop();
    }

    pub fn gpui_new_conversation(&mut self) {
        if self.transport.is_none() && self.connecting.is_none() {
            self.composer_id = crate::chat::next_input_id();
            self.saved_session = None;
            self.resume.clear();
            self.clear_messages();
        }
    }

    fn clear_messages(&mut self) {
        self.transcript.clear();
        self.earlier.clear();
        self.gallery = Default::default();
        self.first_row = 0;
        self.history_reader = None;
        self.history_page = None;
        self.history_notice.clear();
        self.oldest_message_group = None;
    }

    pub(crate) fn load_older(&mut self) {
        let Some(reader) = self.history_reader.take() else {
            return;
        };
        match crate::native_connection::Pending::start(move || reader.page()) {
            Ok(job) => self.history_page = Some(job),
            Err(error) => self.history_notice = error,
        }
    }

    fn poll_history(&mut self) -> bool {
        let Some(result) = self
            .history_page
            .as_ref()
            .and_then(crate::native_connection::Pending::poll)
        else {
            return false;
        };
        self.history_page = None;
        match result {
            Err(error) => self.history_notice = error,
            Ok(page) => {
                let mut bytes: usize = self.earlier.iter().map(|m| m.1.len()).sum();
                for message in page.newest_first {
                    bytes += message.text.len();
                    if self.earlier.len() >= 2000 || bytes > 4 * 1024 * 1024 {
                        self.history_notice = tr("Saved history display limit reached.").into();
                        return true;
                    }
                    if message.group.is_some()
                        && message.group == self.oldest_message_group
                        && let Some((role, front)) = self.earlier.front_mut()
                        && *role == message.role
                    {
                        let separator = if role == "Thinking" { "\n" } else { "\n\n" };
                        *front = bounded(&format!("{}{separator}{front}", message.text));
                        continue;
                    }
                    self.oldest_message_group = message.group;
                    let mut text = message.text;
                    let skipped = self.gallery.record_blocks(
                        crate::chat::images::Row::History(self.earlier.len()),
                        &message.images,
                    );
                    if skipped > 0 {
                        text.push_str(&format!(" +{skipped} {}", tr("additional images")));
                    }
                    self.earlier.push_front((message.role.into(), text));
                }
                if page.reader.has_older() {
                    self.history_reader = Some(page.reader);
                }
            }
        }
        true
    }

    pub(crate) fn can_interrupt_from_composer(&self) -> bool {
        self.active && !self.interrupting && !self.waiting_for_user()
    }

    pub fn gpui_interrupt(&mut self) {
        if self.active {
            self.task_completion.cancel();
            self.interrupting = true;
            if let Some(questions) = self.questions.take() {
                self.deny(&questions.id);
            }
            for approval in self.approvals.drain(..).collect::<Vec<_>>() {
                self.deny(&approval.id);
            }
            if let Err(e) = self.send(json!({"type":"control_request","request_id":"tessel-interrupt","request":{"subtype":"interrupt"}})) {
                self.error = e;
                self.stop();
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn ready_sender_for_test(&mut self) -> std::sync::mpsc::Receiver<Value> {
        let (tx, rx) = std::sync::mpsc::sync_channel(4);
        self.test_outgoing = Some(tx);
        self.ready = true;
        self.session = "synthetic-session".into();
        rx
    }

    pub(crate) fn composer_state(&self) -> (u64, &str) {
        (self.composer_id, &self.composer)
    }

    pub fn gpui_set_composer(&mut self, text: String) {
        self.composer = text;
    }

    pub fn gpui_send_message(&mut self) {
        if let Err(e) = self.begin() {
            self.error = e;
        } else {
            self.composer_id = crate::chat::next_input_id();
        }
    }

    pub fn gpui_set_model(&mut self, model: String) {
        if self.transport.is_none() && self.connecting.is_none() {
            self.options.model = model;
            self.commit_options();
        }
    }

    pub fn gpui_set_effort(&mut self, effort: String) {
        if self.transport.is_none() && self.connecting.is_none() {
            self.options.effort = effort;
            self.commit_options();
        }
    }

    pub fn gpui_set_resume(&mut self, resume: String) {
        if self.transport.is_none() && self.connecting.is_none() {
            self.resume = resume;
        }
    }

    pub(crate) fn approval_instance_id(&self) -> Option<u64> {
        self.approvals.front().map(|a| a.instance_id)
    }

    pub(crate) fn question_instance_id(&self) -> Option<u64> {
        self.questions.as_ref().map(|q| q.instance_id())
    }

    pub(crate) fn question_state(&self, index: usize) -> Option<(u64, &str)> {
        let q = self.questions.as_ref()?;
        Some((q.instance_id(), q.text(index)?))
    }

    pub fn gpui_respond_approval(&mut self, allow: bool) {
        if let Some(front) = self.approvals.front().cloned() {
            if self.transport.is_some() {
                self.respond(&front.id, allow);
            } else {
                self.approvals.pop_front();
            }
        }
    }

    pub fn gpui_select_question_option(&mut self, q_idx: usize, opt_idx: usize) {
        if let Some(q) = &mut self.questions {
            q.select_option(q_idx, opt_idx);
        }
    }

    pub fn gpui_set_question_text(&mut self, q_idx: usize, text: String) {
        if let Some(q) = &mut self.questions {
            q.set_text(q_idx, text);
        }
    }

    pub fn gpui_submit_questions(&mut self, skip: bool) {
        let Some(q) = &self.questions else {
            return;
        };
        let payload = if skip {
            Some(json!({"behavior":"deny","message":"The owner skipped these questions."}))
        } else {
            q.build_answer()
        };
        let Some(answer) = payload else {
            return;
        };
        let id = q.id.clone();
        self.questions = None;
        if self.transport.is_some()
            && let Err(e) = self.answer(&id, answer)
        {
            self.error = e;
            self.stop();
        }
    }

    #[cfg(test)]
    pub fn process_protocol_frame_for_test(&mut self, value: Value) {
        if value["type"] == "control_request" {
            self.active = true;
        }
        self.frame(value);
    }
    fn record_images(&mut self, row: usize, parts: &[Value]) {
        let skipped = self.gallery.record_claude(self.first_row + row, parts);
        if skipped > 0 {
            let text = &mut self.transcript[row].1;
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str(&format!("+{skipped} {}", tr("additional images")));
        }
    }
    fn push(&mut self, role: &str, text: &str) {
        let displayed = if role == "Claude" {
            bounded(text)
        } else {
            text.to_owned()
        };
        self.transcript.push_back((role.into(), displayed));
        while self.transcript.len() > 500
            || self.transcript.iter().map(|r| r.1.len()).sum::<usize>() > 2 * 1024 * 1024
        {
            self.transcript.pop_front();
            self.gallery.forget(self.first_row);
            self.first_row += 1;
            self.stream_row = self.stream_row.and_then(|i| i.checked_sub(1));
        }
    }
    fn send(&self, value: Value) -> Result<(), String> {
        #[cfg(test)]
        if let Some(tx) = &self.test_outgoing {
            return tx
                .try_send(value)
                .map_err(|_| "Synthetic transport unavailable".to_owned());
        }
        self.transport
            .as_ref()
            .ok_or("Claude is not connected")?
            .send(value)
    }
    fn connect(&mut self) -> Result<(), String> {
        if self.require_profile && self.profile.is_none() {
            self.retry_profile = true;
            return Err("The original account is not ready; retry after account recovery.".into());
        }
        if self.transport.is_some() || self.connecting.is_some() {
            return Err("Stop the current connection first".into());
        }
        if !self.resume.is_empty() && !valid_uuid(&self.resume) {
            return Err("Resume ID must be a UUID".into());
        }
        let options = self.options.effective(self.defaults.as_ref());
        if !options.valid_for("claude") {
            return Err(format!(
                "{}: {} / {}",
                tr("Invalid model or effort"),
                options.model.chars().take(160).collect::<String>(),
                options.effort.chars().take(20).collect::<String>()
            ));
        }
        self.commit_options();
        let resume = !self.resume.is_empty();
        self.session = if resume { self.resume.clone() } else { uuid()? };
        let profile = self.profile.clone();
        let cwd = self.cwd.clone();
        let session = self.session.clone();
        self.connecting = Some(crate::native_connection::Pending::start_cancellable(
            move |cancellation| {
                if let Some(profile) = &profile
                    && resume
                {
                    profile.validate_resume("claude", &cwd, &session)?;
                }
                let history = profile.as_ref().filter(|_| resume).map(|p| {
                    p.open_claude_history(&cwd, &session)
                        .and_then(|file| history::Reader::new(file, session.clone()))
                });
                cancellation.check()?;
                let transport = transport::Transport::start(
                    &cwd,
                    &session,
                    resume,
                    &options.model,
                    &options.effort,
                    profile.as_ref(),
                    &cancellation,
                )?;
                Ok(Connection { transport, history })
            },
        )?);
        self.ready = false;
        self.active = false;
        self.interrupting = false;
        self.seen.clear();
        self.approvals.clear();
        self.questions = None;
        self.error.clear();
        self.status = "Connecting".into();
        // Protocol timeout starts only after validation and spawn complete.
        self.initializing = None;

        Ok(())
    }
    fn stop(&mut self) {
        self.review_epoch = crate::chat::next_input_id();
        self.task_completion.cancel();
        self.connecting = None;
        self.transport.take();
        self.ready = false;
        self.active = false;
        self.interrupting = false;
        self.initializing = None;
        self.approvals.clear();
        self.questions = None;
        self.stream_id = None;
        self.stream_row = None;
        self.status = "Stopped".into();
        if let Some(id) = &self.saved_session {
            self.resume = id.clone();
        }
    }
    fn answer(&self, id: &str, body: Value) -> Result<(), String> {
        self.send(json!({"type":"control_response","response":{"subtype":"success","request_id":id,"response":body}}))
    }
    fn deny(&self, id: &str) {
        let _=self.answer(id,json!({"behavior":"deny","message":"This request is unsupported, stale or was declined in Tessel Rust."}));
    }
    fn respond(&mut self, id: &str, allow: bool) {
        let Some(index) = self.approvals.iter().position(|p| p.id == id) else {
            return;
        };
        let approval = self.approvals.remove(index).unwrap();
        let body = if allow && self.active {
            json!({"behavior":"allow","updatedInput":approval.input})
        } else {
            json!({"behavior":"deny","message":"The owner declined this request."})
        };
        if let Err(e) = self.answer(id, body) {
            self.error = e;
            self.stop();
        }
    }
    fn begin(&mut self) -> Result<(), String> {
        let text = std::mem::take(&mut self.composer);
        match self.begin_text_as(&text, "You") {
            Ok(()) => Ok(()),
            Err(error) => {
                self.composer = text;
                Err(error)
            }
        }
    }
    fn begin_text_as(&mut self, text: &str, role: &str) -> Result<(), String> {
        if !self.ready || self.active {
            return Err("Claude is not ready for another message".into());
        }
        if crate::chat::message_is_blank(text) {
            return Err(tr("Message is empty.").into());
        }
        if !crate::chat::message_fits(text) {
            return Err(tr(crate::chat::MESSAGE_TOO_LONG).into());
        }
        self.send(json!({"type":"user","uuid":uuid()?,"session_id":self.session,"parent_tool_use_id":null,"message":{"role":"user","content":[{"type":"text","text":text}]}}))?;
        self.task_completion.cancel();
        self.clear_usage_limit();
        self.push(role, text);
        self.active = true;
        self.interrupting = false;
        self.stream_row = None;
        self.stream_id = None;
        self.seen.clear();
        self.error.clear();
        self.status = "Working".into();
        Ok(())
    }
    #[cfg(test)]
    pub(crate) fn task_frame_for_test(&mut self, value: Value) {
        self.frame(value);
    }

    fn frame(&mut self, value: Value) {
        if let Some(id) = value["session_id"].as_str()
            && !id.is_empty()
            && id != self.session
        {
            self.error = "Claude returned another session; connection stopped".into();
            self.stop();
            return;
        }
        match value["type"].as_str().unwrap_or("") {
            "rate_limit_event" => {
                let info = &value["rate_limit_info"];
                match info["status"].as_str() {
                    Some("rejected") => self.usage_limit = Some(ClaudeLimit::from_info(info)),
                    Some("allowed" | "allowed_warning") => self.clear_usage_limit(),
                    _ => {}
                }
            }
            "control_response" => {
                let response = &value["response"];
                if response["request_id"] == "tessel-init" && self.initializing.is_some() {
                    self.initializing = None;
                    let account = &response["response"]["account"];
                    if response["subtype"] != "success" {
                        self.error =
                            "Claude initialization failed; check its CLI installation and sign-in"
                                .into();
                        self.stop();
                    } else if account["tokenSource"] == "none"
                        && (account["apiKeySource"].is_null()
                            || account["apiKeySource"] == "none"
                            || account["apiKeySource"] == "")
                    {
                        self.error = "Sign in using the Claude CLI, then reconnect".into();
                        self.stop();
                    } else {
                        self.ready = true;
                        self.status = "Ready".into();
                    }
                }
            }
            "control_request" => {
                let Some(id) = value["request_id"]
                    .as_str()
                    .filter(|id| !id.is_empty() && id.len() <= 200)
                else {
                    return;
                };
                let request = &value["request"];
                if request["subtype"] != "can_use_tool" {
                    let _=self.send(json!({"type":"control_response","response":{"subtype":"error","request_id":id,"error":"Unsupported native host request"}}));
                    return;
                }

                let valid = self.active
                    && !self.interrupting
                    && request["subtype"] == "can_use_tool"
                    && request["tool_name"]
                        .as_str()
                        .is_some_and(|t| !t.is_empty() && t.len() <= 200)
                    && request["input"].is_object()
                    && request["input"].to_string().len() <= 65536
                    && self.approvals.len() < 8
                    && self.seen.len() < 1024;
                if !valid {
                    self.deny(id);
                    return;
                }
                if !self.seen.insert(id.into()) {
                    return;
                }
                if request["tool_name"] == "AskUserQuestion" {
                    if self.questions.is_none() {
                        self.questions = questions::Questions::parse(id, &request["input"]);
                        if self.questions.is_some() {
                            return;
                        }
                    }
                    self.deny(id);
                    return;
                }
                self.approvals.push_back(Approval {
                    instance_id: crate::chat::next_input_id(),
                    id: id.into(),
                    tool: request["tool_name"].as_str().unwrap().into(),
                    input: request["input"].clone(),
                });
            }
            "system" if value["subtype"] == "init" => {
                if value["permissionMode"]
                    .as_str()
                    .is_some_and(|mode| mode != "default")
                {
                    self.error = "Claude returned an unexpected permission mode".into();
                    self.stop();
                }
            }
            "control_cancel_request" => {
                if let Some(id) = value["request_id"].as_str() {
                    self.approvals.retain(|p| p.id != id);
                    if self.questions.as_ref().is_some_and(|q| q.id == id) {
                        self.questions = None;
                    }
                }
            }
            "stream_event" if self.active => {
                let event = &value["event"];
                if event["type"] == "message_start" {
                    self.task_completion.message("");
                    self.stream_id = event["message"]["id"].as_str().map(str::to_owned);
                    self.push("Claude", "");
                    self.stream_row = Some(self.transcript.len() - 1);
                } else if event["type"] == "content_block_delta"
                    && event["delta"]["type"] == "text_delta"
                    && let Some(text) = event["delta"]["text"].as_str()
                {
                    if self.stream_row.is_none() {
                        self.push("Claude", "");
                        self.stream_row = Some(self.transcript.len() - 1);
                    }
                    if let Some(row) = self.stream_row.and_then(|i| self.transcript.get_mut(i))
                        && row.1.len() < TEXT_LIMIT
                    {
                        row.1.push_str(text);
                        row.1 = bounded(&row.1);
                    }
                }
            }
            "user" if self.active => {
                let content = &value["message"]["content"];
                if let Some(parts) = content.as_array() {
                    if parts.iter().any(|p| p["type"] == "image") {
                        self.push("You", &image_message_text(parts));
                        self.record_images(self.transcript.len() - 1, parts);
                    }
                    for tool in parts.iter().filter(|p| p["type"] == "tool_result") {
                        if let Some(blocks) = tool["content"].as_array()
                            && blocks.iter().any(|p| p["type"] == "image")
                        {
                            self.push("Tool", &image_message_text(blocks));
                            self.record_images(self.transcript.len() - 1, blocks);
                        }
                    }
                }
            }
            "assistant" if self.active => {
                if value["error"] == "rate_limit" && self.usage_limit.is_none() {
                    self.usage_limit = Some(ClaudeLimit { reset_at: None });
                }
                self.saved_session = Some(self.session.clone());
                let text = value["message"]["content"]
                    .as_array()
                    .map(|blocks| {
                        blocks
                            .iter()
                            .filter(|b| b["type"] == "text")
                            .filter_map(|b| b["text"].as_str())
                            .collect::<Vec<_>>()
                            .join("\n")
                    })
                    .unwrap_or_default();
                let text_only = value["message"]["content"]
                    .as_array()
                    .is_some_and(|blocks| {
                        blocks.iter().all(|b| {
                            matches!(
                                b["type"].as_str(),
                                Some("text" | "thinking" | "redacted_thinking")
                            )
                        })
                    });
                self.task_completion
                    .message(if text_only { &text } else { "" });
                let content = &value["message"]["content"];
                let has_images = content
                    .as_array()
                    .is_some_and(|a| a.iter().any(|p| p["type"] == "image"));
                if !text.is_empty() || has_images {
                    let row = if value["message"]["id"].as_str() == self.stream_id.as_deref()
                        && let Some(index) = self.stream_row
                        && let Some(row) = self.transcript.get_mut(index)
                    {
                        row.1 = bounded(&text);
                        index
                    } else {
                        self.push("Claude", &text);
                        self.transcript.len() - 1
                    };
                    if has_images {
                        self.record_images(row, content.as_array().unwrap());
                    }
                }
                self.stream_row = None;
                self.stream_id = None;
            }
            "result" if self.active => {
                if value["is_error"] == false && value["subtype"] == "success" {
                    self.usage_limit = None;
                }
                self.task_completion.finish(
                    !self.interrupting
                        && value["is_error"] == false
                        && value["subtype"] == "success",
                );
                self.saved_session = Some(self.session.clone());
                self.active = false;
                self.interrupting = false;
                self.approvals.clear();
                self.questions = None;
                self.stream_row = None;
                self.stream_id = None;
                if value["is_error"] != false || value["subtype"] != "success" {
                    self.error = bounded(
                        &value["errors"]
                            .as_array()
                            .map(|a| {
                                a.iter()
                                    .filter_map(Value::as_str)
                                    .collect::<Vec<_>>()
                                    .join("\n")
                            })
                            .unwrap_or_else(|| "Claude reported a failed turn".into()),
                    );
                    self.quota_turn_error = self.usage_limit.map(|_| self.error.clone());
                    self.status = "Failed".into();
                } else {
                    self.quota_turn_error = None;
                    self.status = "Ready".into();
                }
            }
            _ => {}
        }
    }
    pub fn poll(&mut self) -> bool {
        let gallery_changed = self.gallery.poll();
        let mut changed = self.poll_history()
            | gallery_changed
            | self.expire_usage_limit(chrono::Utc::now().timestamp());
        if let Some(result) = self
            .connecting
            .as_ref()
            .and_then(crate::native_connection::Pending::poll)
        {
            changed = true;
            self.connecting = None;
            match result {
                Ok(connection) => {
                    self.clear_messages();
                    if let Some(history) = connection.history {
                        match history {
                            Ok(reader) => {
                                self.history_reader = Some(reader);
                                self.load_older();
                            }
                            Err(error) => self.history_notice = error,
                        }
                    }
                    self.transport = Some(connection.transport);
                    self.initializing = Some(Instant::now());
                    if let Err(error) = self.send(json!({"type":"control_request","request_id":"tessel-init","request":{"subtype":"initialize"}})) { self.error = error; self.stop(); }
                }
                Err(error) => {
                    self.error = error;
                    self.stop();
                }
            }
        }

        for _ in 0..64 {
            let Some(transport) = &self.transport else {
                break;
            };
            let Ok(frame) = transport.reader.try_recv() else {
                break;
            };
            changed = true;
            match frame {
                Ok(value) => {
                    let completed = value["type"] == "result";
                    self.frame(value);
                    if completed {
                        break;
                    }
                }
                Err(error) => {
                    if self.error.is_empty() {
                        self.error = error;
                    }
                    self.stop();
                    break;
                }
            }
        }
        if self
            .initializing
            .is_some_and(|t| t.elapsed() > Duration::from_secs(30))
        {
            changed = true;
            self.error = "Claude initialization timed out".into();
            self.stop();
        }
        changed
    }
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        commit_root: Option<&crate::commit_links::Root>,
        commits: &mut crate::commit_links::Cache,
    ) -> Option<crate::chat::citations::Target> {
        let mut clicked = None;
        ui.heading(tr("Native Claude chat"));
        ui.label(tr("Uses your installed Claude CLI sign-in and permission controls. Project hooks, customizations and external MCP servers are disabled in this native connection."));
        ui.horizontal_wrapped(|ui| {
            ui.add_enabled_ui(
                self.transport.is_none() && self.connecting.is_none(),
                |ui| {
                    ui.label(tr("Model"));
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut self.options.model)
                                .desired_width(140.0),
                        )
                        .lost_focus()
                    {
                        self.commit_options();
                    }
                    egui::ComboBox::from_id_salt("claude-effort")
                        .selected_text(if self.options.effort.is_empty() {
                            tr("Default")
                        } else {
                            &self.options.effort
                        })
                        .show_ui(ui, |ui| {
                            for effort in ["", "low", "medium", "high", "xhigh", "max"] {
                                if ui
                                    .selectable_value(
                                        &mut self.options.effort,
                                        effort.into(),
                                        if effort.is_empty() {
                                            tr("Default")
                                        } else {
                                            effort
                                        },
                                    )
                                    .changed()
                                {
                                    self.commit_options();
                                }
                            }
                        });
                    ui.label(tr("Resume ID"));
                    ui.add(egui::TextEdit::singleline(&mut self.resume).desired_width(220.0));
                    if ui.button(tr("Connect")).clicked()
                        && let Err(e) = self.connect()
                    {
                        self.error = e;
                    }
                    if ui.button(tr("New conversation")).clicked() {
                        self.gpui_new_conversation();
                    }
                },
            );
            if (self.transport.is_some() || self.connecting.is_some())
                && ui.button(tr("Stop")).clicked()
            {
                self.stop();
            }
        });
        ui.label(tr(&self.status));
        if !self.error.is_empty() {
            ui.colored_label(egui::Color32::LIGHT_RED, &self.error);
        }
        let jump_waiting = ui.is_enabled()
            && (!self.approvals.is_empty() || self.questions.is_some())
            && ui.input_mut(|i| i.consume_key(egui::Modifiers::ALT, egui::Key::A));
        if let Some(approval) = self.approvals.front().cloned() {
            let card = ui.group(|ui| {
                ui.strong(format!("{}: {}", tr("Approval required"), approval.tool));
                egui::ScrollArea::vertical()
                    .id_salt("claude-approval")
                    .max_height(170.0)
                    .show(ui, |ui| {
                        ui.add(
                            egui::Label::new(
                                serde_json::to_string_pretty(&approval.input).unwrap_or_default(),
                            )
                            .selectable(true),
                        );
                    });
                ui.horizontal(|ui| {
                    let allow = ui.button(tr("Allow once"));
                    if jump_waiting {
                        allow.request_focus();
                    }
                    if allow.clicked() {
                        self.respond(&approval.id, true);
                    }
                    if ui.button(tr("Deny")).clicked() {
                        self.respond(&approval.id, false);
                    }
                });
            });
            if jump_waiting {
                card.response.scroll_to_me(Some(egui::Align::Center));
            }
        }
        if let Some(questions) = &mut self.questions {
            let card = ui.scope(|ui| questions.show(ui));
            if jump_waiting && self.approvals.is_empty() {
                card.response.scroll_to_me(Some(egui::Align::Center));
            }
            if let Some(answer) = card.inner {
                let id = questions.id.clone();
                self.questions = None;
                if let Err(error) = self.answer(&id, answer) {
                    self.error = error;
                    self.stop();
                }
            }
        }
        if !self.history_notice.is_empty() {
            ui.label(&self.history_notice);
        }
        if self.history_reader.is_some() && ui.button(tr("Load older messages")).clicked() {
            self.load_older();
        }
        let images = self.gallery.chips(self.earlier.len(), self.first_row);
        let mut action = None;
        let jump_id = ui.make_persistent_id(("jump-latest", self.composer_id));
        let scroll = egui::ScrollArea::vertical()
            .id_salt(("claude-chat", self.project))
            .stick_to_bottom(true)
            .max_height((ui.available_height() - 100.0).max(80.0))
            .show(ui, |ui| {
                for (row, (role, text)) in self.earlier.iter().chain(&self.transcript).enumerate() {
                    if let Some(chips) = images.get(&row)
                        && let Some(click) = crate::chat::images::show_chips(ui, chips)
                    {
                        action = Some(click);
                    }
                    crate::chat::citations::show_message(
                        ui,
                        role,
                        tr(role),
                        text,
                        &mut clicked,
                        commit_root,
                        commits,
                    );
                    ui.separator();
                }
                crate::chat::citations::apply_latest(ui, jump_id);
            });
        if let Some(action) = action {
            self.gallery.apply(action);
        }
        self.gallery.show(ui.ctx());
        crate::chat::citations::latest_control(ui, &scroll, jump_id);
        let can_interrupt = self.can_interrupt_from_composer();
        let keys = ui
            .add_enabled_ui(self.ready, |ui| {
                crate::chat::composer::edit(ui, self.composer_id, &mut self.composer, can_interrupt)
            })
            .inner;
        let send = ui.add_enabled(self.ready && !self.active, egui::Button::new(tr("Send")));
        let interrupt = self.active && ui.button(tr("Interrupt")).clicked();
        if interrupt || keys.interrupt {
            self.gpui_interrupt();
        } else if (send.clicked() || (self.ready && !self.active && keys.submit))
            && let Err(e) = self.begin()
        {
            self.error = e;
        }
        if self.active || self.initializing.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(50));
        }
        clicked
    }
}
impl crate::initial_turn::Native for Chat {
    fn begin_task_turn(
        &mut self,
        prompt: &str,
        connection_attempted: bool,
    ) -> Result<crate::initial_turn::Phase, String> {
        use crate::initial_turn::Phase;
        crate::initial_turn::validate_prompt(prompt)?;
        if !self.error.is_empty() {
            return Err(self.error.clone());
        }
        if self.active
            || self.interrupting
            || !self.transcript.is_empty()
            || !self.resume.is_empty()
        {
            return Ok(Phase::Cancelled);
        }
        if self.require_profile && self.profile.is_none() {
            return if connection_attempted {
                Err(
                    "Task account became unavailable before its first turn; it was not retried."
                        .into(),
                )
            } else {
                Ok(Phase::Pending)
            };
        }
        if !self.ready {
            if self.busy() {
                return Ok(Phase::Connecting);
            }
            if connection_attempted {
                return Err(
                    "Task connection stopped before its first turn; it was not retried.".into(),
                );
            }
            self.connect()?;
            return Ok(Phase::Connecting);
        }
        if self.session.is_empty() {
            return Err("Task session identity is missing.".into());
        }
        if !self
            .options
            .effective(self.defaults.as_ref())
            .valid_for("claude")
        {
            return Err("Invalid model or effort for the task's first turn.".into());
        }
        self.begin_text_as(prompt, "You")?;
        self.task_completion.arm();
        Ok(Phase::Submitted)
    }
}

#[cfg(test)]
mod tests;

pub fn smoke(model_turn: bool) -> Result<(), Box<dyn std::error::Error>> {
    let directory = tempfile::tempdir()?;
    let mut chat = Chat::new(1, directory.path().to_owned(), None);
    chat.connect()?;
    let deadline = Instant::now() + Duration::from_secs(if model_turn { 120 } else { 35 });
    let mut sent = false;
    while Instant::now() < deadline {
        chat.poll();
        if chat.ready {
            if model_turn {
                if !sent {
                    chat.composer = "This is a synthetic native transport acceptance test. Do not use any tools or access files. Reply with exactly TESSEL_RUST_NATIVE_OK.".into();
                    chat.begin()?;
                    sent = true;
                } else if !chat.active {
                    if !chat.error.is_empty() {
                        let lower = chat.error.to_ascii_lowercase();
                        let categories: Vec<&str> = [
                            "auth",
                            "login",
                            "token",
                            "rate",
                            "limit",
                            "usage",
                            "permission",
                            "billing",
                            "credit",
                            "network",
                            "fetch",
                            "model",
                            "session",
                            "api",
                            "oauth",
                            "expired",
                            "401",
                            "403",
                            "429",
                            "overloaded",
                            "invalid",
                            "not found",
                        ]
                        .into_iter()
                        .filter(|word| lower.contains(word))
                        .collect();
                        return Err(format!("Claude model turn failed (diagnostic categories: {}); provider details withheld", categories.join(", ")).into());
                    }
                    if !chat.transcript.iter().any(|(role, text)| {
                        role == "Claude" && text.trim() == "TESSEL_RUST_NATIVE_OK"
                    }) {
                        return Err("Claude model turn returned an unexpected test response".into());
                    }
                    chat.stop();
                    println!("Claude native synthetic model turn passed; no tools approved");
                    return Ok(());
                }
                for approval in chat.approvals.drain(..).collect::<Vec<_>>() {
                    chat.deny(&approval.id);
                }
                if let Some(question) = chat.questions.take() {
                    chat.deny(&question.id);
                }
            } else {
                chat.stop();
                println!("Claude native initialization passed; no prompt or model turn sent");
                return Ok(());
            }
        }
        if !chat.error.is_empty() {
            let category = if chat.error.contains("session") {
                "session mismatch"
            } else if chat.error.contains("Sign in") {
                "sign-in required"
            } else if chat.error.contains("closed") {
                "process closed"
            } else if chat.error.contains("permission mode") {
                "permission mode rejected"
            } else {
                "initialization or transport failure"
            };
            return Err(format!(
                "Claude native acceptance failed ({category}); no provider details logged"
            )
            .into());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Err("Claude native initialization timed out".into())
}
