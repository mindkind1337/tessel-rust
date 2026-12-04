//! Native `egui` Live Share UI (`LiveShareDialog.vue`, `LiveShareAsk.vue`, `LiveSharePill.vue`,
//! `LiveSharePresence.vue`, and `liveshare/*` parity).

use crate::icons::{self, Icon};
use crate::share::{
    self, AskAnswer, ConnectedGuest, GuestConnectionState, GuestPhase, GuestSession, Host,
    HostCommand, HostSnapshot, Invitation, InviteLifetime, InviteSpec, InviteStatus, LiveShareAsk,
    MAX_INVITES, PaneGuestPresence, RightId, RightsPreset, ShareInvite, ShareRights, ShareSettings,
    SharedBrowserPage, SharedPaneSnapshot, SharedProject, TrustedPerson, clock_hhmm, initials,
    now_epoch_ms, short_code,
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use eframe::egui::{
    self, Align, Color32, CornerRadius, FontId, Frame, Id, Key, Layout, Margin, Order, Pos2, Rect,
    RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, Vec2,
};
use serde_json::json;
use std::{
    collections::{HashMap, HashSet},
    io::Write,
    net::{IpAddr, SocketAddr},
    path::Path,
    time::{Duration, Instant},
};

pub const DIALOG_MAX_WIDTH: f32 = 720.0_f32;
pub const ASK_MODAL_MAX_WIDTH: f32 = 560.0_f32;
pub const PILL_HEIGHT: f32 = crate::toolbar_fit::LIVE_SHARE_PILL_HEIGHT;
pub const PILL_POPOVER_WIDTH: f32 = 360.0_f32;
pub const ASK_ARM_DELAY: Duration = Duration::from_millis(900);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DialogTab {
    #[default]
    Share,
    Join,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HostSubTab {
    #[default]
    Overview,
    People,
    Invitations,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PeopleViewMode {
    #[default]
    List,
    Grid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PeopleFilter {
    #[default]
    All,
    InNow,
    Waiting,
    Offline,
    Trusted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GuestSubView {
    #[default]
    Panes,
    Files,
    Git,
    Tasks,
    Pages,
}

#[derive(Debug, Clone)]
pub struct InviteDraft {
    pub editing_id: Option<String>,
    pub open: bool,
    pub label: String,
    pub projects: Vec<u64>,
    pub include_later: bool,
    pub rights: ShareRights,
    pub lifetime: InviteLifetime,
    pub max_uses_text: String,
}

impl Default for InviteDraft {
    fn default() -> Self {
        Self {
            editing_id: None,
            open: false,
            label: String::new(),
            projects: Vec::new(),
            include_later: true,
            rights: ShareRights::view_only(),
            lifetime: InviteLifetime::OneDay,
            max_uses_text: String::new(),
        }
    }
}

impl InviteDraft {
    fn to_spec(&self, fallback_projects: &[u64]) -> InviteSpec {
        let projects = if self.projects.is_empty() {
            fallback_projects.to_vec()
        } else {
            self.projects.clone()
        };
        let max_uses = self
            .max_uses_text
            .trim()
            .parse::<u32>()
            .unwrap_or(0)
            .min(1000);
        InviteSpec {
            label: self.label.clone(),
            projects,
            include_later: self.include_later,
            rights: self.rights,
            lifetime: self.lifetime,
            max_uses,
        }
    }

    fn from_invite(inv: &ShareInvite) -> Self {
        Self {
            editing_id: Some(inv.id.clone()),
            open: true,
            label: inv.label.clone(),
            projects: inv.projects.clone(),
            include_later: inv.include_later,
            rights: inv.rights,
            lifetime: inv.lifetime,
            max_uses_text: if inv.max_uses > 0 {
                inv.max_uses.to_string()
            } else {
                String::new()
            },
        }
    }
}

#[derive(Debug, Clone)]
struct AskDraftState {
    key: String,
    projects_sig: Vec<u64>,
    opened_instant: Instant,
    opened_egui_time: f64,
    code_checked: bool,
    trust_next_time: bool,
    always_open: bool,
    trust_nudge: bool,
    selected_projects: Vec<u64>,
    rights: ShareRights,
}

/// Action returned to [`crate::app`] from toolbar/dialog interactions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShareUiAction {
    OpenDialog(DialogTab),
    CloseDialog,
}

pub struct SharePanel {
    pub(crate) history_store: Option<crate::share::HistoryStore>,
    host: Option<Host>,
    guest_session: Option<GuestSession>,
    guest_identity_hex: String,

    pub tab: DialogTab,
    pub host_sub_tab: HostSubTab,
    pub people_view: PeopleViewMode,
    pub people_filter: PeopleFilter,

    // Pre-share & host configuration
    pub host_name: String,
    pub bind_address: String,
    pub selected_projects: Vec<u64>,
    pub pre_share_invite: InviteDraft,
    pub settings: ShareSettings,
    pub trusted_people: Vec<TrustedPerson>,
    pub settings_learn_more_open: bool,
    pub confirm_stop_sharing: bool,

    // Invitations & People UI state
    pub invite_editor: Option<InviteDraft>,
    pub confirm_revoke_invite: Option<(String, bool)>,
    pub expanded_person_id: Option<String>,
    pub renaming_trust: Option<(String, String)>,
    pub copied_badge: Option<(String, Instant)>,

    // Guest Join UI state
    pub join_code: String,
    pub guest_name: String,
    pub follow_host: bool,
    pub guest_sub_view: GuestSubView,
    pub guest_selected_project: Option<u64>,
    pub guest_selected_pane: Option<u64>,
    pub guest_term_input: String,
    guest_file_editor: crate::guest_file_editor::Editor,
    guest_file_listing: crate::guest_file_listing::Listing,
    guest_preview: guest_preview::FilePreview,
    guest_download: guest_download::Download,
    guest_versions: guest_versions::Versions,
    guest_history: guest_history::Timeline,
    pub(crate) workspace_file_request: Option<crate::guest_file_editor::Key>,
    next_guest_file: Option<crate::guest_file_editor::Key>,
    guest_files_scope: Option<crate::guest_task_board::Scope>,
    confirm_guest_file_discard: bool,
    save_then_close: Option<(crate::guest_file_editor::Key, u8)>,
    pub guest_new_file_name: String,
    guest_git: crate::guest_git::Controller,
    guest_git_reveal: bool,
    guest_commit_links: crate::guest_git::lookup::Cache,
    guest_commit_intent: Option<(guest_panes::Output, String, bool)>,
    guest_commit_copy: Option<(guest_panes::Output, String)>,
    pub(crate) workspace_comparison_request: bool,
    confirm_guest_git_discard: bool,
    guest_task_board: crate::guest_task_board::Controller,

    // Toolbar pill popover & knock modal state
    pill_popover_open: bool,
    pill_popover_just_opened: bool,
    ask_draft: Option<AskDraftState>,

    pub error: String,
}

impl Default for SharePanel {
    fn default() -> Self {
        let default_user = std::env::var("USERNAME")
            .or_else(|_| std::env::var("USER"))
            .unwrap_or_else(|_| "Host".into());
        Self {
            history_store: None,
            host: None,
            guest_session: None,
            guest_identity_hex: String::new(),
            tab: DialogTab::Share,
            host_sub_tab: HostSubTab::Overview,
            people_view: PeopleViewMode::List,
            people_filter: PeopleFilter::All,
            host_name: default_user.clone(),
            bind_address: "127.0.0.1".into(),
            selected_projects: Vec::new(),
            pre_share_invite: InviteDraft::default(),
            settings: ShareSettings::default(),
            trusted_people: Vec::new(),
            settings_learn_more_open: false,
            confirm_stop_sharing: false,
            invite_editor: None,
            confirm_revoke_invite: None,
            expanded_person_id: None,
            renaming_trust: None,
            copied_badge: None,
            join_code: String::new(),
            guest_name: default_user,
            follow_host: true,
            guest_sub_view: GuestSubView::Panes,
            guest_selected_project: None,
            guest_selected_pane: None,
            guest_term_input: String::new(),
            guest_file_editor: Default::default(),
            guest_file_listing: Default::default(),
            guest_preview: Default::default(),
            guest_download: Default::default(),
            guest_versions: Default::default(),
            guest_history: Default::default(),
            workspace_file_request: None,
            next_guest_file: None,
            guest_files_scope: None,
            confirm_guest_file_discard: false,
            save_then_close: None,
            guest_new_file_name: String::new(),
            guest_git: Default::default(),
            guest_git_reveal: false,
            guest_commit_links: Default::default(),
            guest_commit_intent: None,
            guest_commit_copy: None,
            workspace_comparison_request: false,
            confirm_guest_git_discard: false,
            guest_task_board: Default::default(),
            pill_popover_open: false,
            pill_popover_just_opened: false,
            ask_draft: None,
            error: String::new(),
        }
    }
}

impl SharePanel {
    fn ensure_guest_identity_with(
        &mut self,
        fill: impl FnOnce(&mut [u8]) -> Result<(), String>,
    ) -> Result<String, String> {
        if self.guest_identity_hex.is_empty() {
            let mut bytes = zeroize::Zeroizing::new([0u8; 32]);
            fill(&mut bytes[..])?;
            self.guest_identity_hex = bytes.iter().map(|b| format!("{b:02x}")).collect();
        }
        Ok(self.guest_identity_hex.clone())
    }

    fn join_session(&mut self) {
        self.join_session_with(|bytes| {
            getrandom::fill(bytes)
                .map_err(|_| "Secure random generation failed; Live Share was not joined.".into())
        });
    }

    fn join_session_with(&mut self, fill: impl FnOnce(&mut [u8]) -> Result<(), String>) {
        let prepared = Invitation::decode(self.join_code.trim()).and_then(|invitation| {
            self.ensure_guest_identity_with(fill)
                .map(|identity| (invitation, identity))
        });
        match prepared {
            Ok((invitation, identity)) => {
                let session = GuestSession::connect(invitation, self.guest_name.clone(), identity);
                self.set_guest_session(session);
                self.join_code.clear();
                self.error.clear();
            }
            Err(error) => self.error = error,
        }
    }

    #[must_use]
    pub fn hosting(&self) -> bool {
        self.host.is_some()
    }

    #[must_use]
    pub fn joined_or_waiting(&self) -> bool {
        self.guest_session.as_ref().is_some_and(|g| {
            matches!(
                g.snapshot().phase,
                GuestPhase::Connecting
                    | GuestPhase::WaitingForHost { .. }
                    | GuestPhase::Joined { .. }
            )
        })
    }

    #[must_use]
    pub fn is_pill_popover_open(&self) -> bool {
        self.pill_popover_open
    }

    /// What the compact toolbar pill shows (`None` = no pill: not hosting, not in a session).
    #[must_use]
    pub fn pill_state(&self) -> Option<crate::toolbar_fit::LiveSharePillState> {
        use crate::toolbar_fit::LiveSharePillState;
        if let Some(host) = &self.host {
            let snap = host.snapshot();
            let joined = snap
                .guests
                .iter()
                .filter(|g| g.state == GuestConnectionState::Joined)
                .count();
            return Some(LiveSharePillState::Host {
                joined,
                waiting: snap.asks.len(),
            });
        }
        let gs = self.guest_session.as_ref()?.snapshot();
        match gs.phase {
            GuestPhase::Connecting => Some(LiveSharePillState::Guest {
                host: String::new(),
                reconnecting: true,
            }),
            GuestPhase::WaitingForHost { host_name, .. } => Some(LiveSharePillState::Guest {
                host: host_name,
                reconnecting: true,
            }),
            GuestPhase::Joined { host_name, .. } => Some(LiveSharePillState::Guest {
                host: host_name,
                reconnecting: false,
            }),
            GuestPhase::Ended { .. } => None,
        }
    }

    pub fn close_pill_popover(&mut self) {
        self.pill_popover_open = false;
        self.pill_popover_just_opened = false;
    }

    #[must_use]
    pub fn has_pending_ask(&self) -> bool {
        self.host
            .as_ref()
            .is_some_and(|h| !h.snapshot().asks.is_empty())
    }

    /// Injects an active [`Host`] directly (used by headless UI tests and programmatic starts).
    pub fn set_host(&mut self, host: Host) {
        let snap = host.snapshot();
        self.selected_projects = snap.shared_projects.iter().map(|p| p.id).collect();
        self.settings = snap.settings;
        self.trusted_people = snap.trusted;
        self.confirm_stop_sharing = false;
        self.host = Some(host);
    }

    /// Injects an active [`GuestSession`] directly.
    pub fn set_guest_session(&mut self, session: GuestSession) {
        self.guest_task_board.bind(None, false);
        self.guest_file_editor.bind(None, false);
        self.guest_file_listing.bind(None);
        self.guest_history.bind(None);
        self.guest_versions.bind(None);
        self.guest_preview = Default::default();
        self.guest_git.bind(None, false);
        self.confirm_guest_git_discard = false;
        self.next_guest_file = None;
        self.guest_files_scope = None;
        self.save_then_close = None;
        self.confirm_guest_file_discard = false;
        self.guest_selected_project = None;
        self.guest_session = Some(session);
        self.tab = DialogTab::Join;
    }

    pub fn guest_task_input(&self) -> Option<(crate::guest_task_board::Scope, &str)> {
        if matches!(self.guest_sub_view, GuestSubView::Files | GuestSubView::Git) {
            return None;
        }
        self.guest_task_board.input()
    }
    pub(crate) fn guest_pdf_mut(&mut self, id: u64) -> Option<&mut crate::pdf::PdfView> {
        self.guest_preview
            .pdf
            .as_mut()
            .filter(|(instance, _)| *instance == id)
            .map(|(_, pdf)| pdf.get_mut())
    }

    pub fn guest_requests_busy(&self) -> bool {
        self.guest_task_board.busy()
            || self.guest_file_editor.busy()
            || self.guest_file_listing.busy()
            || self
                .guest_preview
                .pdf
                .as_ref()
                .is_some_and(|(_, pdf)| pdf.borrow().is_rendering())
            || self.guest_preview.busy()
            || self.guest_download.busy()
            || self.guest_versions.busy()
            || self.guest_history.busy()
            || self.guest_git.busy()
            || self.guest_commit_links.busy()
    }
    pub fn guest_task_snapshot(&self) -> crate::guest_task_board::Snapshot {
        self.guest_task_board.snapshot()
    }
    fn current_guest_scope(&mut self) -> (Option<crate::guest_task_board::Scope>, bool) {
        let Some(session) = &self.guest_session else {
            self.guest_selected_project = None;
            return (None, false);
        };
        let g = session.snapshot();
        if !matches!(g.phase, GuestPhase::Joined { .. }) {
            self.guest_selected_project = None;
            return (None, false);
        }
        if self.follow_host {
            if let Some(id) = g.host_active_project
                && g.projects.iter().any(|(project, _)| *project == id)
            {
                self.guest_selected_project = Some(id);
            }
            if let Some(id) = g.host_active_pane
                && g.panes.iter().any(|(pane, _, _, _)| *pane == id)
            {
                self.guest_selected_pane = Some(id);
            }
        }
        if !g
            .projects
            .iter()
            .any(|(id, _)| Some(*id) == self.guest_selected_project)
        {
            self.guest_selected_project = g.projects.first().map(|(id, _)| *id);
        }
        (
            self.guest_selected_project
                .map(|project| crate::guest_task_board::Scope {
                    session: session.generation(),
                    project,
                }),
            g.rights.tasks,
        )
    }
    pub fn poll_guest_requests(&mut self) -> bool {
        let mut changed = self.poll_guest_scope();
        changed |= self.guest_task_board.poll(Instant::now());
        if self.guest_file_editor.poll(Instant::now()) {
            changed = true;
            self.finish_guest_save_then_close();
        }
        if self.guest_preview.poll() {
            changed = true;
            if !self.guest_preview.failed
                && let Some(key) = &self.guest_preview.key
            {
                self.guest_file_editor.remember_tab(key);
            }
        }
        if !self.guest_preview.busy()
            && !self.guest_file_editor.busy()
            && let Some(next) = self.next_guest_file.take()
        {
            changed |= self.open_guest_file(next);
        }
        let key = self
            .guest_file_editor
            .document
            .as_ref()
            .filter(|doc| Some(doc.key.scope) == self.guest_files_scope)
            .map(|doc| &doc.key);
        changed |= self.guest_download.poll();
        changed |= self.guest_versions.bind(key);
        changed |= self
            .guest_versions
            .poll(Instant::now(), self.guest_session.as_ref());
        changed |= self.guest_history.bind(key);
        changed |= self.guest_history.poll(Instant::now());
        if self.guest_sub_view == GuestSubView::Files
            && self.guest_files_scope.is_some()
            && self.guest_file_listing.take_initial()
        {
            changed |= self.list_guest_files(String::new());
        }
        changed |= self.guest_file_listing.poll(Instant::now());
        changed |= self.guest_git.poll(Instant::now());
        changed |= self.poll_guest_commit_links();
        let git = self.guest_git_snapshot();
        if self.guest_sub_view == GuestSubView::Git
            && git.selected_commit.is_some()
            && git.files.is_none()
            && !git.files_pending
            && !git.pending
            && !git.link_pending
            && git.files_notice.is_none()
            && let Some(scope) = git.scope
        {
            changed |= self.request_guest_commit_files(scope);
        }

        if self.guest_sub_view == GuestSubView::Git
            && git.history.is_none()
            && !git.pending
            && !git.link_pending
            && git.notice.is_none()
            && let Some(scope) = git.scope
        {
            changed |= self.request_guest_git(scope, crate::guest_git::Action::History(50));
        }

        if self.guest_task_board.take_reconcile()
            && let Some(scope) = self.guest_task_snapshot().scope
        {
            changed |= self.request_guest_task(scope, crate::guest_task_board::Action::Refresh);
        }
        changed
    }
    pub fn request_guest_task(
        &mut self,
        scope: crate::guest_task_board::Scope,
        action: crate::guest_task_board::Action,
    ) -> bool {
        self.poll_guest_scope();
        let Some(session) = &self.guest_session else {
            return false;
        };
        self.guest_task_board
            .start(scope, action, Instant::now(), |payload| {
                session.request(payload)
            })
    }
    fn poll_guest_scope(&mut self) -> bool {
        let (scope, writable) = self.current_guest_scope();
        let mut changed = self.guest_task_board.bind(scope, writable);
        let rights = self
            .guest_session
            .as_ref()
            .map(GuestSession::snapshot)
            .map(|g| g.rights)
            .unwrap_or_else(ShareRights::view_only);
        let file_writable = rights.edit
            && (rights.r#type
                || self.guest_file_editor.document.as_ref().is_none_or(|d| {
                    !share::is_agent_instruction_or_protected_file(Path::new(&d.key.path))
                }));
        changed |= self.guest_file_editor.bind(scope, file_writable);
        changed |= self.guest_file_listing.bind(scope);
        changed |= self.guest_git.bind(scope, rights.git);
        if self.guest_commit_links.bind(scope) {
            self.guest_commit_intent = None;
            self.guest_commit_copy = None;
            changed = true;
        }
        if self.guest_files_scope != scope {
            self.next_guest_file = None;
            self.save_then_close = None;
            self.guest_preview = Default::default();
            self.guest_download = Default::default();
            self.guest_history.bind(None);
            self.guest_versions.bind(None);
            self.confirm_guest_file_discard = false;
        }
        self.guest_files_scope = scope;
        changed
    }
    pub fn edit_guest_task_draft(
        &mut self,
        scope: crate::guest_task_board::Scope,
        text: String,
    ) -> bool {
        self.poll_guest_scope();
        self.guest_task_board.edit_draft(scope, text)
    }
    fn select_guest_project(&mut self, session: u64, project: u64) {
        if let Some(current) = &self.guest_session
            && current.generation() == session
            && current
                .snapshot()
                .projects
                .iter()
                .any(|(id, _)| *id == project)
        {
            self.follow_host = false;
            self.guest_selected_project = Some(project);
            self.poll_guest_requests();
        }
    }

    pub fn stop_hosting(&mut self) {
        if let Some(host) = &self.host {
            let snap = host.snapshot();
            self.trusted_people = snap.trusted;
            self.settings = snap.settings;
        }
        self.host = None;
        self.confirm_stop_sharing = false;
        self.invite_editor = None;
        self.confirm_revoke_invite = None;
        self.ask_draft = None;
        self.pill_popover_open = false;
    }

    /// Synchronizes workspace state into the active [`Host`] and drains inbound guest commands.
    pub fn sync_host_workspace(
        &mut self,
        all_projects: &[SharedProject],
        panes: Vec<SharedPaneSnapshot>,
        pages: Vec<SharedBrowserPage>,
        active_project: Option<u64>,
        active_pane: Option<u64>,
    ) -> Vec<HostCommand> {
        if self.selected_projects.is_empty()
            && let Some(id) = active_project.or_else(|| all_projects.first().map(|p| p.id))
        {
            self.selected_projects.push(id);
        }
        self.selected_projects
            .retain(|id| all_projects.iter().any(|p| p.id == *id));
        if self.selected_projects.is_empty()
            && let Some(first) = all_projects.first()
        {
            self.selected_projects.push(first.id);
        }

        let Some(host) = &self.host else {
            return Vec::new();
        };
        let shared: Vec<SharedProject> = all_projects
            .iter()
            .filter(|p| self.selected_projects.contains(&p.id))
            .cloned()
            .collect();
        host.sync_workspace_state(shared, panes, pages, active_project, active_pane);
        host.drain_commands()
    }

    pub fn publish_tasks(&self, cards: Vec<crate::share::SharedTask>) {
        if let Some(host) = &self.host {
            host.publish_tasks(cards);
        }
    }
    pub fn task_scope(&self) -> Option<(Vec<u8>, Vec<u64>)> {
        self.host.as_ref().map(crate::share::Host::task_scope)
    }
    pub fn complete_task(
        &self,
        command: crate::share::GuestTaskCommand,
        commit: impl FnOnce(
            u64,
            &str,
            &crate::share::GuestTaskOp,
        ) -> Result<(bool, Vec<crate::share::SharedTask>), String>,
    ) {
        if let Some(host) = &self.host {
            host.complete_task(command, commit);
        } else {
            command.reject();
        }
    }

    /// Returns a map of `project_id -> Vec<guest_initials>` for the left sidebar `.osb-live` badge.
    #[must_use]
    pub fn shared_projects_sidebar_map(&self) -> HashMap<u64, Vec<String>> {
        let mut map = HashMap::new();
        if let Some(host) = &self.host {
            let snap = host.snapshot();
            for proj in &snap.shared_projects {
                let avatars: Vec<String> = snap
                    .guests
                    .iter()
                    .filter(|g| {
                        g.state == GuestConnectionState::Joined && g.projects.contains(&proj.id)
                    })
                    .map(|g| initials(&g.name))
                    .collect();
                map.insert(proj.id, avatars);
            }
        }
        map
    }

    #[must_use]
    pub fn pane_presence(&self, pane_id: u64) -> Vec<PaneGuestPresence> {
        self.host
            .as_ref()
            .map(|h| h.pane_presence(pane_id))
            .unwrap_or_default()
    }

    fn start_hosting_with(&mut self, all_projects: &[SharedProject]) {
        let chosen: Vec<SharedProject> = all_projects
            .iter()
            .filter(|p| self.selected_projects.contains(&p.id))
            .cloned()
            .collect();
        if chosen.is_empty() {
            self.error = "Tick at least one project.".into();
            return;
        }
        let ip: IpAddr = match self.bind_address.trim().parse() {
            Ok(ip) => ip,
            Err(_) => {
                self.error = "Enter a valid local IP address (for example 127.0.0.1).".into();
                return;
            }
        };
        let chosen_ids: Vec<u64> = chosen.iter().map(|p| p.id).collect();
        let spec = self.pre_share_invite.to_spec(&chosen_ids);
        match Host::start_multi(
            chosen,
            self.host_name.clone(),
            spec,
            self.settings.clone(),
            self.trusted_people.clone(),
            SocketAddr::new(ip, 0),
            ip,
        ) {
            Ok(host) => {
                host.set_history(self.history_store.clone());
                self.host = Some(host);
                self.confirm_stop_sharing = false;
                self.error.clear();
            }
            Err(e) => self.error = e,
        }
    }

    fn mark_copied(&mut self, ctx: &egui::Context, key: impl Into<String>, text: String) {
        ctx.copy_text(text);
        self.copied_badge = Some((key.into(), Instant::now()));
    }

    fn is_copied(&self, key: &str) -> bool {
        self.copied_badge
            .as_ref()
            .is_some_and(|(k, at)| k == key && at.elapsed() <= Duration::from_millis(1600))
    }

    // -----------------------------------------------------------------------
    // 1. Toolbar Control (`LiveSharePill` + `360px` Quick-Manage Popover)
    // -----------------------------------------------------------------------

    pub fn show_toolbar_control(
        &mut self,
        ui: &mut Ui,
        all_projects: &[SharedProject],
        active_project: Option<u64>,
        french: bool,
    ) -> Option<ShareUiAction> {
        let mut ui_action = None;
        let host_snap = self.host.as_ref().map(Host::snapshot);
        let guest_snap = self.guest_session.as_ref().map(GuestSession::snapshot);
        let in_guest_session = guest_snap.as_ref().is_some_and(|g| {
            matches!(
                g.phase,
                GuestPhase::Connecting
                    | GuestPhase::WaitingForHost { .. }
                    | GuestPhase::Joined { .. }
            )
        });

        if host_snap.is_none() && !in_guest_session {
            self.pill_popover_open = false;
            let tip = if french {
                "Partager en direct"
            } else {
                "Live Share"
            };
            if share_icon_button(ui, Icon::ScreenShare, tip).clicked() {
                ui_action = Some(ShareUiAction::OpenDialog(DialogTab::Share));
            }
            return ui_action;
        }

        // Compact pill (`LiveSharePill.vue`, 20 px): the dot and the number of people (a guest:
        // the host's name); its words are in the tooltip and the popover.
        let Some(pill_state) = self.pill_state() else {
            return ui_action;
        };
        let pill_text = crate::toolbar_fit::live_share_pill_label(&pill_state, french);
        let pill_tip = crate::toolbar_fit::live_share_pill_tooltip(&pill_state, french);
        let waiting_count = match pill_state {
            crate::toolbar_fit::LiveSharePillState::Host { waiting, .. } => waiting,
            _ => 0,
        };
        let is_hosting_pill = host_snap.is_some();
        let show_follow_btn = matches!(
            guest_snap.as_ref().map(|g| &g.phase),
            Some(GuestPhase::Joined { .. })
        ) && !self.follow_host;

        let danger_red = Color32::from_rgb(0xef, 0x44, 0x44);
        let amber = Color32::from_rgb(0xf5, 0x9e, 0x0b);
        let accent = ui.visuals().selection.stroke.color;
        let dot_color = if is_hosting_pill {
            if crate::toolbar_fit::live_share_pill_dot_live(&pill_state) {
                danger_red
            } else {
                ui.visuals().weak_text_color()
            }
        } else {
            accent
        };

        let font = FontId::proportional(11.0_f32);
        let text_galley =
            ui.painter()
                .layout_no_wrap(pill_text.clone(), font.clone(), ui.visuals().text_color());
        let badge_extra = if waiting_count > 0 { 20.0_f32 } else { 0.0_f32 };
        // padding 0 7px 0 6px, dot 7px, gap 5px, max-width 160px
        let pill_w = (6.0_f32 + 7.0 + 5.0 + text_galley.size().x + badge_extra + 7.0)
            .ceil()
            .min(160.0);
        let (pill_rect, pill_resp) =
            ui.allocate_exact_size(Vec2::new(pill_w, PILL_HEIGHT), Sense::click());
        pill_resp.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), &pill_tip)
        });
        let pill_resp = pill_resp.on_hover_text(&pill_tip);

        let bg = if self.pill_popover_open || pill_resp.hovered() {
            dot_color.gamma_multiply(0.18_f32)
        } else {
            dot_color.gamma_multiply(0.11_f32)
        };
        ui.painter().rect(
            pill_rect,
            CornerRadius::same(10),
            bg,
            Stroke::new(1.0_f32, dot_color.gamma_multiply(0.55_f32)),
            StrokeKind::Inside,
        );
        ui.painter().circle_filled(
            Pos2::new(pill_rect.min.x + 9.5_f32, pill_rect.center().y),
            3.5_f32,
            dot_color,
        );
        ui.painter().galley(
            Pos2::new(
                pill_rect.min.x + 18.0_f32,
                pill_rect.center().y - text_galley.size().y * 0.5_f32,
            ),
            text_galley,
            ui.visuals().strong_text_color(),
        );

        if waiting_count > 0 {
            let badge_rect = Rect::from_center_size(
                Pos2::new(pill_rect.max.x - 12.0_f32, pill_rect.center().y),
                Vec2::new(15.0_f32, 14.0_f32),
            );
            ui.painter()
                .rect_filled(badge_rect, CornerRadius::same(7), amber);
            ui.painter().text(
                badge_rect.center(),
                egui::Align2::CENTER_CENTER,
                waiting_count.to_string(),
                FontId::proportional(10.0_f32),
                Color32::BLACK,
            );
        }

        if pill_resp.clicked() {
            self.pill_popover_open = !self.pill_popover_open;
            self.pill_popover_just_opened = self.pill_popover_open;
        }

        if show_follow_btn {
            let follow_lbl = if french {
                "Suivre l'hôte"
            } else {
                "Follow host"
            };
            if ui
                .add(egui::Button::new(RichText::new(follow_lbl).size(11.0_f32)))
                .clicked()
            {
                self.follow_host = true;
            }
        }

        if self.pill_popover_open {
            let just_opened = std::mem::take(&mut self.pill_popover_just_opened);
            let anchor = Pos2::new(
                (pill_rect.right() - PILL_POPOVER_WIDTH).max(8.0_f32),
                pill_rect.bottom() + 6.0_f32,
            );
            let ctx = ui.ctx().clone();
            let area = egui::Area::new(Id::new("live-share-pill-popover"))
                .order(Order::Foreground)
                .fixed_pos(anchor)
                .constrain(true)
                .show(&ctx, |ui| {
                    Frame::popup(ui.style())
                        .inner_margin(Margin::same(12))
                        .corner_radius(CornerRadius::same(10))
                        .show(ui, |ui| {
                            ui.set_width(PILL_POPOVER_WIDTH - 24.0_f32);
                            if let Some(snap) = &host_snap {
                                self.render_host_pill_popover(
                                    ui,
                                    snap,
                                    all_projects,
                                    active_project,
                                    french,
                                    &mut ui_action,
                                );
                            } else if let Some(gs) = &guest_snap {
                                self.render_guest_pill_popover(ui, gs, french, &mut ui_action);
                            }
                        });
                });

            let esc = ctx.input(|i| i.key_pressed(Key::Escape));
            let outside = !just_opened
                && ctx.input(|i| {
                    i.pointer.any_pressed()
                        && i.pointer.interact_pos().is_some_and(|pos| {
                            !area.response.rect.contains(pos) && !pill_rect.contains(pos)
                        })
                });
            if esc || outside {
                self.pill_popover_open = false;
            }
        }

        ui_action
    }

    fn render_host_pill_popover(
        &mut self,
        ui: &mut Ui,
        snap: &HostSnapshot,
        all_projects: &[SharedProject],
        active_project: Option<u64>,
        french: bool,
        ui_action: &mut Option<ShareUiAction>,
    ) {
        ui.horizontal(|ui| {
            ui.strong("Live Share");
            let since = clock_hhmm(snap.since_ms);
            if !since.is_empty() {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.weak(if french {
                        format!("Depuis {since}")
                    } else {
                        format!("Since {since}")
                    });
                });
            }
        });
        ui.add_space(6.0_f32);

        if !snap.asks.is_empty() {
            ui.horizontal(|ui| {
                let n = snap.asks.len();
                let wait_txt = if french {
                    format!("{n} en attente de votre accord")
                } else {
                    format!("{n} waiting for your answer")
                };
                ui.colored_label(Color32::from_rgb(0xf5, 0x9e, 0x0b), wait_txt);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let let_in = if french {
                        "Faire entrer…"
                    } else {
                        "Let in…"
                    };
                    if ui.small_button(let_in).clicked() {
                        self.pill_popover_open = false;
                        *ui_action = Some(ShareUiAction::OpenDialog(DialogTab::Share));
                    }
                });
            });
            ui.separator();
        }

        if let Some(inv) = snap.invites.first() {
            ui.horizontal(|ui| {
                ui.monospace(short_code(&inv.code));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let lbl = if self.is_copied("pill-code") {
                        if french { "Copié" } else { "Copied" }
                    } else if french {
                        "Copier le code d'invitation"
                    } else {
                        "Copy invite code"
                    };
                    if ui.small_button(lbl).clicked() {
                        self.mark_copied(ui.ctx(), "pill-code", inv.code.clone());
                    }
                });
            });
            ui.add_space(4.0_f32);
        }

        ui.weak(if french {
            "Projets partagés"
        } else {
            "Shared projects"
        });
        ui.horizontal_wrapped(|ui| {
            for proj in &snap.shared_projects {
                ui.label(
                    RichText::new(&proj.name)
                        .size(11.5_f32)
                        .background_color(ui.visuals().faint_bg_color),
                );
            }
            if let Some(active_id) = active_project
                && !self.selected_projects.contains(&active_id)
                && all_projects.iter().any(|p| p.id == active_id)
            {
                let share_this = if french {
                    "Partager ce projet"
                } else {
                    "Share this project"
                };
                if ui.small_button(share_this).clicked() {
                    self.selected_projects.push(active_id);
                }
            }
        });

        let joined: Vec<&ConnectedGuest> = snap
            .guests
            .iter()
            .filter(|g| g.state == GuestConnectionState::Joined)
            .collect();
        ui.add_space(4.0_f32);
        if joined.is_empty() {
            ui.weak(if french {
                "Personne n'est connecté pour l'instant."
            } else {
                "Nobody is in right now."
            });
        } else {
            for g in joined {
                ui.horizontal(|ui| {
                    ui.strong(&g.name);
                    ui.weak("·");
                    ui.weak(g.rights.chip_text(french));
                });
            }
        }

        ui.separator();
        ui.horizontal(|ui| {
            let manage_lbl = if french { "Gérer…" } else { "Manage…" };
            if ui.button(manage_lbl).clicked() {
                self.pill_popover_open = false;
                *ui_action = Some(ShareUiAction::OpenDialog(DialogTab::Share));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let stop_lbl = if french {
                    "Arrêter le partage"
                } else {
                    "Stop Live Share"
                };
                if ui
                    .add(egui::Button::new(
                        RichText::new(stop_lbl).color(ui.visuals().error_fg_color),
                    ))
                    .clicked()
                {
                    self.stop_hosting();
                }
            });
        });
    }

    fn render_guest_pill_popover(
        &mut self,
        ui: &mut Ui,
        gs: &share::GuestSnapshot,
        french: bool,
        ui_action: &mut Option<ShareUiAction>,
    ) {
        ui.strong("Live Share");
        ui.add_space(4.0_f32);
        ui.label(gs.rights.guest_sentence(french));
        ui.add_space(4.0_f32);
        let follow_lbl = if french {
            "Suivre l'écran de l'hôte"
        } else {
            "Follow host's screen"
        };
        ui.checkbox(&mut self.follow_host, follow_lbl);
        ui.separator();
        ui.horizontal(|ui| {
            let open_lbl = if french { "Ouvrir…" } else { "Manage…" };
            if ui.button(open_lbl).clicked() {
                self.pill_popover_open = false;
                *ui_action = Some(ShareUiAction::OpenDialog(DialogTab::Join));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let leave_lbl = if french { "Quitter" } else { "Leave" };
                if ui
                    .add(egui::Button::new(
                        RichText::new(leave_lbl).color(ui.visuals().error_fg_color),
                    ))
                    .clicked()
                {
                    if let Some(mut sess) = self.guest_session.take() {
                        sess.leave();
                    }
                    self.pill_popover_open = false;
                }
            });
        });
    }

    // -----------------------------------------------------------------------
    // 2. Pane Header Presence (`LiveSharePresence.vue` parity)
    // -----------------------------------------------------------------------

    pub fn paint_pane_presence(ui: &mut Ui, presence: &[PaneGuestPresence], french: bool) {
        if presence.is_empty() {
            return;
        }
        let typing: Vec<&PaneGuestPresence> = presence.iter().filter(|p| p.typing).collect();
        let watching: Vec<&PaneGuestPresence> = presence
            .iter()
            .filter(|p| p.watching && !p.typing)
            .collect();

        if !typing.is_empty() {
            let names: Vec<&str> = typing.iter().map(|p| p.name.as_str()).collect();
            let tip = if typing.len() == 1 {
                if french {
                    format!("{} est en train d'écrire", names[0])
                } else {
                    format!("{} is typing", names[0])
                }
            } else if french {
                format!("{} sont en train d'écrire", names.join(", "))
            } else {
                format!("{} are typing", names.join(", "))
            };
            let badge = format!(
                "⌨ {}",
                typing
                    .iter()
                    .take(2)
                    .map(|p| p.initials.as_str())
                    .collect::<Vec<_>>()
                    .join(" ")
            );
            let resp = ui.add(
                egui::Label::new(
                    RichText::new(badge)
                        .size(10.5_f32)
                        .color(ui.visuals().selection.stroke.color)
                        .strong(),
                )
                .sense(Sense::hover()),
            );
            resp.on_hover_text(tip);
        }

        if !watching.is_empty() {
            let names: Vec<&str> = watching.iter().map(|p| p.name.as_str()).collect();
            let tip = if watching.len() == 1 {
                if french {
                    format!("{} regarde ce panneau", names[0])
                } else {
                    format!("{} is watching this pane", names[0])
                }
            } else if french {
                format!("{} regardent ce panneau", names.join(", "))
            } else {
                format!("{} are watching this pane", names.join(", "))
            };
            let mut badge = watching
                .iter()
                .take(3)
                .map(|p| p.initials.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            if watching.len() > 3 {
                badge.push_str(&format!(" +{}", watching.len() - 3));
            }
            let resp = ui.add(
                egui::Label::new(
                    RichText::new(badge)
                        .size(10.5_f32)
                        .color(ui.visuals().weak_text_color()),
                )
                .sense(Sense::hover()),
            );
            resp.on_hover_text(tip);
        }
    }

    // -----------------------------------------------------------------------
    // 3. `560px` Knock Approval Modal (`LiveShareAsk.vue` parity)
    // -----------------------------------------------------------------------

    /// Renders the non-dismissible `560px` `LiveShareAsk` knock modal when a guest is waiting.
    /// Blocks `Escape` and backdrop clicks, enforces the `900ms` arming delay, and gates
    /// `"Trust next time"` on `"I checked it with them: it is the same"`.
    pub fn show_ask_modal(
        &mut self,
        ctx: &egui::Context,
        all_projects: &[SharedProject],
        french: bool,
    ) -> bool {
        let Some(snap) = self.host.as_ref().map(Host::snapshot) else {
            self.ask_draft = None;
            return false;
        };
        let Some(first_ask) = snap.asks.first().cloned() else {
            self.ask_draft = None;
            return false;
        };
        let more_waiting = snap.asks.len().saturating_sub(1);

        // Consume Escape so underlying modals/views cannot close while a knock is on screen!
        ctx.input_mut(|i| {
            let _ = i.consume_key(egui::Modifiers::NONE, Key::Escape);
        });

        let current_egui_time = ctx.input(|i| i.time);
        let offered_sig: Vec<u64> = match &first_ask {
            LiveShareAsk::Join {
                offered_projects, ..
            } => offered_projects.clone(),
            LiveShareAsk::Open { project_id, .. } => vec![*project_id],
            LiveShareAsk::Close { pane_id, .. } => vec![*pane_id],
        };

        let reset_draft = self
            .ask_draft
            .as_ref()
            .is_none_or(|d| d.key != first_ask.key() || d.projects_sig != offered_sig);
        if reset_draft {
            let (selected_projects, rights) = match &first_ask {
                LiveShareAsk::Join {
                    offered_projects,
                    offered_rights,
                    ..
                } => {
                    let valid: Vec<u64> = offered_projects
                        .iter()
                        .copied()
                        .filter(|id| snap.shared_projects.iter().any(|p| p.id == *id))
                        .collect();
                    let fallback = if valid.is_empty() {
                        snap.shared_projects.iter().map(|p| p.id).collect()
                    } else {
                        valid
                    };
                    (fallback, *offered_rights)
                }
                _ => (Vec::new(), ShareRights::view_only()),
            };
            self.ask_draft = Some(AskDraftState {
                key: first_ask.key().to_owned(),
                projects_sig: offered_sig,
                opened_instant: Instant::now(),
                opened_egui_time: current_egui_time,
                code_checked: false,
                trust_next_time: false,
                always_open: false,
                trust_nudge: false,
                selected_projects,
                rights,
            });
        }

        let mut answer_to_send: Option<AskAnswer> = None;
        let viewport_w = ctx.content_rect().width();

        egui::Modal::new(Id::new("live-share-ask-modal")).show(ctx, |ui| {
            ui.ctx().move_to_top(ui.layer_id());
            ui.set_width((viewport_w - 40.0_f32).clamp(280.0_f32, ASK_MODAL_MAX_WIDTH));
            let Some(draft) = self.ask_draft.as_mut() else {
                return;
            };

            let egui_elapsed_ok = (current_egui_time - draft.opened_egui_time) >= 0.9_f64;
            let wall_elapsed_ok = draft.opened_instant.elapsed() >= ASK_ARM_DELAY;
            let armed = egui_elapsed_ok || wall_elapsed_ok;
            if !armed {
                ctx.request_repaint_after(Duration::from_millis(50));
            }

            match &first_ask {
                LiveShareAsk::Join {
                    key,
                    name,
                    code,
                    invite_label,
                    trustable,
                    ..
                } => {
                    ui.horizontal(|ui| {
                        icons::paint(
                            ui.painter(),
                            Rect::from_min_size(ui.cursor().min, Vec2::splat(18.0_f32)),
                            Icon::ScreenShare,
                            ui.visuals().selection.stroke.color,
                        );
                        ui.add_space(22.0_f32);
                        ui.heading(if french {
                            format!("{name} veut rejoindre votre session")
                        } else {
                            format!("{name} wants to join")
                        });
                    });
                    if !invite_label.is_empty() {
                        ui.weak(if french {
                            format!("Via l'invitation : {invite_label}")
                        } else {
                            format!("Through invitation: {invite_label}")
                        });
                    }
                    ui.add_space(8.0_f32);

                    // 6-digit SAS verification callout
                    Frame::new()
                        .fill(ui.visuals().faint_bg_color)
                        .stroke(Stroke::new(
                            1.0_f32,
                            if draft.trust_nudge && !draft.code_checked {
                                Color32::from_rgb(0xf5, 0x9e, 0x0b)
                            } else {
                                ui.visuals().widgets.noninteractive.bg_stroke.color
                            },
                        ))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.strong(if french {
                                    "Code de vérification"
                                } else {
                                    "Verification code"
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(
                                        RichText::new(code)
                                            .monospace()
                                            .size(18.0_f32)
                                            .strong(),
                                    );
                                });
                            });
                            ui.weak(if french {
                                "Vérifiez avec cette personne que ses 6 chiffres sont identiques."
                            } else {
                                "Ask them to read their 6 digits aloud to make sure nobody is in between."
                            });
                            let check_lbl = if french {
                                "Je l'ai vérifié avec cette personne : c'est le même"
                            } else {
                                "I checked it with them: it is the same"
                            };
                            if ui.checkbox(&mut draft.code_checked, check_lbl).changed() {
                                if draft.code_checked {
                                    draft.trust_nudge = false;
                                } else {
                                    draft.trust_next_time = false;
                                }
                            }
                        });

                    ui.add_space(8.0_f32);
                    ui.strong(if french {
                        "Projets auxquels donner accès"
                    } else {
                        "Projects to let them into"
                    });
                    ui.horizontal_wrapped(|ui| {
                        for proj in &snap.shared_projects {
                            let proj_name = all_projects
                                .iter()
                                .find(|p| p.id == proj.id)
                                .map_or(proj.name.as_str(), |p| p.name.as_str());
                            let mut checked = draft.selected_projects.contains(&proj.id);
                            if ui.checkbox(&mut checked, proj_name).changed() {
                                if checked && !draft.selected_projects.contains(&proj.id) {
                                    draft.selected_projects.push(proj.id);
                                } else if !checked {
                                    draft.selected_projects.retain(|&id| id != proj.id);
                                }
                            }
                        }
                    });
                    if draft.selected_projects.is_empty() {
                        ui.colored_label(
                            ui.visuals().error_fg_color,
                            if french {
                                "Cochez au moins un projet."
                            } else {
                                "Tick at least one project."
                            },
                        );
                    }

                    ui.add_space(6.0_f32);
                    ScrollArea::vertical()
                        .id_salt("ask-rights-scroll")
                        .max_height(220.0_f32)
                        .show(ui, |ui| {
                            render_rights_grid(ui, &mut draft.rights, french);
                        });

                    if *trustable {
                        ui.add_space(6.0_f32);
                        let trust_lbl = if french {
                            "Faire confiance la prochaine fois (entrée sans frapper)"
                        } else {
                            "Trust next time (let them in without knocking)"
                        };
                        let mut want_trust = draft.trust_next_time;
                        let resp = ui.checkbox(&mut want_trust, trust_lbl);
                        if resp.changed() || resp.clicked() {
                            if draft.code_checked {
                                draft.trust_next_time = want_trust;
                                draft.trust_nudge = false;
                            } else {
                                draft.trust_next_time = false;
                                draft.trust_nudge = true;
                            }
                        }
                        if draft.trust_nudge && !draft.code_checked {
                            ui.colored_label(
                                Color32::from_rgb(0xf5, 0x9e, 0x0b),
                                if french {
                                    "Cochez d'abord « Je l'ai vérifié avec cette personne » ci-dessus."
                                } else {
                                    "Tick “I checked it with them” above first."
                                },
                            );
                        }
                    }

                    ui.separator();
                    ui.horizontal(|ui| {
                        if more_waiting > 0 {
                            ui.weak(if french {
                                format!("{more_waiting} autre(s) en attente après celle-ci")
                            } else {
                                format!("{more_waiting} more waiting after this one")
                            });
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let allow_lbl = if french { "Autoriser" } else { "Allow" };
                            let can_allow = armed && !draft.selected_projects.is_empty();
                            if ui
                                .add_enabled(can_allow, egui::Button::new(allow_lbl))
                                .clicked()
                            {
                                answer_to_send = Some(AskAnswer::Join {
                                    key: key.clone(),
                                    allow: true,
                                    projects: draft.selected_projects.clone(),
                                    rights: draft.rights,
                                    trust: draft.code_checked && draft.trust_next_time,
                                });
                            }
                            let deny_lbl = if french { "Refuser" } else { "Deny" };
                            if ui.button(deny_lbl).clicked() {
                                answer_to_send = Some(AskAnswer::Join {
                                    key: key.clone(),
                                    allow: false,
                                    projects: Vec::new(),
                                    rights: ShareRights::view_only(),
                                    trust: false,
                                });
                            }
                        });
                    });
                }
                LiveShareAsk::Open {
                    key,
                    name,
                    project_name,
                    agent_name,
                    ..
                } => {
                    let target = agent_name.as_deref().unwrap_or(if french {
                        "un terminal"
                    } else {
                        "a terminal"
                    });
                    ui.heading(if french {
                        format!("{name} veut ouvrir {target}")
                    } else {
                        format!("{name} wants to open {target}")
                    });
                    ui.label(if french {
                        format!("Dans le projet {project_name} sur votre ordinateur.")
                    } else {
                        format!("In project {project_name} on your computer.")
                    });
                    ui.add_space(6.0_f32);
                    let always_lbl = if french {
                        format!("Laisser {name} ouvrir des panneaux sans demander")
                    } else {
                        format!("Let {name} open panes without asking")
                    };
                    ui.checkbox(&mut draft.always_open, always_lbl);
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let allow_lbl = if french { "L'ouvrir" } else { "Open it" };
                            if ui
                                .add_enabled(armed, egui::Button::new(allow_lbl))
                                .clicked()
                            {
                                answer_to_send = Some(AskAnswer::Open {
                                    key: key.clone(),
                                    allow: true,
                                    always: draft.always_open,
                                });
                            }
                            let deny_lbl = if french { "Refuser" } else { "Deny" };
                            if ui.button(deny_lbl).clicked() {
                                answer_to_send = Some(AskAnswer::Open {
                                    key: key.clone(),
                                    allow: false,
                                    always: false,
                                });
                            }
                        });
                    });
                }
                LiveShareAsk::Close {
                    key,
                    name,
                    pane_name,
                    detail,
                    ..
                } => {
                    ui.heading(if french {
                        format!("{name} veut fermer {pane_name}")
                    } else {
                        format!("{name} wants to close {pane_name}")
                    });
                    ui.label(detail);
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let close_lbl = if french { "Le fermer" } else { "Close it" };
                            if ui
                                .add_enabled(
                                    armed,
                                    egui::Button::new(
                                        RichText::new(close_lbl)
                                            .color(ui.visuals().error_fg_color),
                                    ),
                                )
                                .clicked()
                            {
                                answer_to_send = Some(AskAnswer::Close {
                                    key: key.clone(),
                                    allow: true,
                                });
                            }
                            let keep_lbl = if french {
                                "Le garder ouvert"
                            } else {
                                "Keep it open"
                            };
                            if ui.button(keep_lbl).clicked() {
                                answer_to_send = Some(AskAnswer::Close {
                                    key: key.clone(),
                                    allow: false,
                                });
                            }
                        });
                    });
                }
            }
        });

        if let Some(ans) = answer_to_send {
            if let Some(host) = &self.host {
                host.answer_ask(ans);
            }
            self.ask_draft = None;
        }
        true
    }

    // -----------------------------------------------------------------------
    // 4. `720px` `LiveShareDialog` Modal (`LiveShareDialog.vue` parity)
    // -----------------------------------------------------------------------

    /// Renders the `720px` `LiveShareDialog` modal and returns `true` when it should close.
    pub fn show_dialog_modal(
        &mut self,
        ctx: &egui::Context,
        all_projects: &[SharedProject],
        french: bool,
    ) -> bool {
        let mut close_clicked = false;
        let viewport_w = ctx.content_rect().width();
        let max_scroll_h =
            (ctx.content_rect().height() * 0.86_f32 - 110.0_f32).clamp(220.0_f32, 620.0_f32);

        let pending_ask = self.has_pending_ask();
        let modal_resp = egui::Modal::new(Id::new("live-share-dialog")).show(ctx, |ui| {
            if pending_ask {
                ui.disable();
            }
            ui.set_width((viewport_w - 48.0_f32).clamp(300.0_f32, DIALOG_MAX_WIDTH));
            close_clicked = self.show_dialog_contents(ui, all_projects, french, max_scroll_h);
        });

        !pending_ask && (close_clicked || modal_resp.should_close())
    }

    pub fn show_dialog_contents(
        &mut self,
        ui: &mut Ui,
        all_projects: &[SharedProject],
        french: bool,
        max_scroll_h: f32,
    ) -> bool {
        if self.selected_projects.is_empty()
            && let Some(first) = all_projects.first()
        {
            self.selected_projects.push(first.id);
        }

        let mut close_requested = false;
        // Header: ScreenShare icon + "Live Share" + segmented Share | Join + Close ×
        ui.horizontal(|ui| {
            let icon_rect = Rect::from_min_size(ui.cursor().min, Vec2::splat(18.0_f32));
            icons::paint(
                ui.painter(),
                icon_rect,
                Icon::ScreenShare,
                ui.visuals().selection.stroke.color,
            );
            ui.add_space(22.0_f32);
            ui.heading("Live Share");
            ui.add_space(12.0_f32);

            let share_lbl = if self.hosting() {
                if french { "● Partager" } else { "● Share" }
            } else if french {
                "Partager"
            } else {
                "Share"
            };
            if ui
                .selectable_label(self.tab == DialogTab::Share, share_lbl)
                .clicked()
            {
                self.tab = DialogTab::Share;
            }

            let join_lbl = if self.joined_or_waiting() {
                if french { "● Rejoindre" } else { "● Join" }
            } else if french {
                "Rejoindre"
            } else {
                "Join"
            };
            if ui
                .selectable_label(self.tab == DialogTab::Join, join_lbl)
                .clicked()
            {
                self.tab = DialogTab::Join;
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let close_tip = if french { "Fermer" } else { "Close" };
                if share_icon_button(ui, Icon::Close, close_tip).clicked() {
                    close_requested = true;
                }
            });
        });
        ui.separator();

        // The centered modal measures its scroll area before remote rows arrive.
        // Let remote Files and Git details grow after that first frame.
        let scroll = ScrollArea::vertical();
        let scroll = if self.tab == DialogTab::Join
            && matches!(self.guest_sub_view, GuestSubView::Files | GuestSubView::Git)
        {
            scroll.min_scrolled_height(max_scroll_h)
        } else {
            scroll
        };
        scroll
            .id_salt("live-share-dialog-scroll")
            .max_height(max_scroll_h)
            .show(ui, |ui| {
                match self.tab {
                    DialogTab::Share => self.render_share_tab(ui, all_projects, french),
                    DialogTab::Join => self.render_join_tab(ui, french),
                }
                if !self.error.is_empty() {
                    ui.add_space(6.0_f32);
                    ui.colored_label(ui.visuals().error_fg_color, &self.error);
                }
            });

        close_requested
    }

    fn render_share_tab(&mut self, ui: &mut Ui, all_projects: &[SharedProject], french: bool) {
        let Some(snap) = self.host.as_ref().map(Host::snapshot) else {
            self.render_pre_share_view(ui, all_projects, french);
            return;
        };

        // `<LsStatus>` active banner
        self.render_status_banner(ui, &snap, french);
        ui.add_space(8.0_f32);

        // 4 Host Sub-Tabs (`Overview`, `People`, `Invitations`, `Settings`)
        let people_count = snap.guests.len() + snap.offline.len() + snap.trusted.len();
        let inv_count = snap.invites.len();
        ui.horizontal(|ui| {
            let ov_lbl = if french { "Aperçu" } else { "Overview" };
            if ui
                .selectable_label(self.host_sub_tab == HostSubTab::Overview, ov_lbl)
                .clicked()
            {
                self.host_sub_tab = HostSubTab::Overview;
            }

            let ppl_lbl = if french {
                format!("Personnes ({people_count})")
            } else {
                format!("People ({people_count})")
            };
            if ui
                .selectable_label(self.host_sub_tab == HostSubTab::People, ppl_lbl)
                .clicked()
            {
                self.host_sub_tab = HostSubTab::People;
            }

            let inv_lbl = format!("Invitations ({inv_count})");
            if ui
                .selectable_label(self.host_sub_tab == HostSubTab::Invitations, inv_lbl)
                .clicked()
            {
                self.host_sub_tab = HostSubTab::Invitations;
            }

            let set_lbl = if french { "Réglages" } else { "Settings" };
            if ui
                .selectable_label(self.host_sub_tab == HostSubTab::Settings, set_lbl)
                .clicked()
            {
                self.host_sub_tab = HostSubTab::Settings;
            }
        });
        ui.separator();

        match self.host_sub_tab {
            HostSubTab::Overview => self.render_host_overview(ui, &snap, all_projects, french),
            HostSubTab::People => self.render_host_people(ui, &snap, french),
            HostSubTab::Invitations => self.render_host_invitations(ui, &snap, french),
            HostSubTab::Settings => self.render_host_settings(ui, &snap, french),
        }
    }

    fn render_status_banner(&mut self, ui: &mut Ui, snap: &HostSnapshot, french: bool) {
        Frame::new()
            .fill(Color32::from_rgb(0xef, 0x44, 0x44).gamma_multiply(0.10_f32))
            .stroke(Stroke::new(
                1.0_f32,
                Color32::from_rgb(0xef, 0x44, 0x44).gamma_multiply(0.45_f32),
            ))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::same(10))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let n = snap.shared_projects.len();
                    let since = clock_hhmm(snap.since_ms);
                    let title = if french {
                        format!("Partage de {n} projet(s) depuis {since}")
                    } else {
                        format!("Sharing {n} project(s) since {since}")
                    };
                    ui.strong(title);
                    ui.weak("·");
                    ui.weak(if french {
                        "Reprend après redémarrage"
                    } else {
                        "Comes back after restarts"
                    });
                    if snap.settings.hide_ignored {
                        ui.weak("·");
                        ui.weak(if french {
                            "Fichiers secrets masqués"
                        } else {
                            "Secret files hidden"
                        });
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if !self.confirm_stop_sharing {
                            let stop_lbl = if french {
                                "Arrêter le partage"
                            } else {
                                "Stop sharing"
                            };
                            if ui
                                .add(egui::Button::new(
                                    RichText::new(stop_lbl).color(ui.visuals().error_fg_color),
                                ))
                                .clicked()
                            {
                                self.confirm_stop_sharing = true;
                            }
                        }
                    });
                });

                if self.confirm_stop_sharing {
                    ui.separator();
                    ui.strong(if french {
                        "Arrêter Live Share ?"
                    } else {
                        "Stop Live Share?"
                    });
                    ui.weak(if french {
                        "Tous les invités seront déconnectés immédiatement et les codes actuels cesseront de fonctionner."
                    } else {
                        "Everyone in the session is disconnected right away and current invitation codes stop working."
                    });
                    ui.horizontal(|ui| {
                        let keep_lbl = if french {
                            "Continuer le partage"
                        } else {
                            "Keep sharing"
                        };
                        if ui.button(keep_lbl).clicked() {
                            self.confirm_stop_sharing = false;
                        }
                        let stop_lbl = if french {
                            "Arrêter le partage"
                        } else {
                            "Stop sharing"
                        };
                        if ui
                            .add(egui::Button::new(
                                RichText::new(stop_lbl).color(ui.visuals().error_fg_color),
                            ))
                            .clicked()
                        {
                            self.stop_hosting();
                        }
                    });
                }
            });
    }

    fn render_pre_share_view(&mut self, ui: &mut Ui, all_projects: &[SharedProject], french: bool) {
        ui.label(if french {
            "Partagez vos projets directement sur votre réseau local via TLS avec certificat épinglé et code de vérification à 6 chiffres."
        } else {
            "Share your projects directly over TLS with a pinned certificate and 6-digit verification code."
        });
        ui.add_space(8.0_f32);

        if all_projects.is_empty() {
            ui.weak(if french {
                "Ouvrez d'abord un dossier de projet pour démarrer un partage."
            } else {
                "Open a project folder first to start sharing."
            });
            return;
        }

        ui.strong(if french {
            "Projets à partager"
        } else {
            "Projects to share"
        });
        ui.horizontal_wrapped(|ui| {
            for proj in all_projects {
                let mut on = self.selected_projects.contains(&proj.id);
                if ui.checkbox(&mut on, &proj.name).changed() {
                    if on && !self.selected_projects.contains(&proj.id) {
                        self.selected_projects.push(proj.id);
                    } else if !on {
                        self.selected_projects.retain(|&id| id != proj.id);
                    }
                }
            }
        });

        ui.add_space(6.0_f32);
        ui.horizontal(|ui| {
            ui.label(if french {
                "Votre nom (visible par les invités)"
            } else {
                "Your name (guests see it)"
            });
            ui.add(
                egui::TextEdit::singleline(&mut self.host_name)
                    .desired_width(180.0_f32)
                    .char_limit(40),
            );
            ui.label(if french { "IP locale" } else { "LAN IP" });
            ui.add(
                egui::TextEdit::singleline(&mut self.bind_address)
                    .desired_width(130.0_f32)
                    .char_limit(45),
            );
        });

        ui.add_space(8.0_f32);
        Frame::new()
            .fill(ui.visuals().faint_bg_color)
            .stroke(Stroke::new(
                1.0_f32,
                ui.visuals().widgets.noninteractive.bg_stroke.color,
            ))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::same(10))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.strong(if french {
                        "Première invitation"
                    } else {
                        "First invitation"
                    });
                    render_rights_chip(ui, self.pre_share_invite.rights, french);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let toggle_lbl = if self.pre_share_invite.open {
                            if french { "Masquer" } else { "Hide" }
                        } else if french {
                            "Personnaliser…"
                        } else {
                            "Customize…"
                        };
                        if ui.small_button(toggle_lbl).clicked() {
                            self.pre_share_invite.open = !self.pre_share_invite.open;
                        }
                    });
                });

                if self.pre_share_invite.open {
                    ui.separator();
                    render_invite_editor_fields(
                        ui,
                        &mut self.pre_share_invite,
                        all_projects,
                        french,
                    );
                }
            });

        ui.add_space(10.0_f32);
        let start_lbl = if french {
            "Démarrer le partage"
        } else {
            "Start sharing"
        };
        if ui
            .add_enabled(
                !self.selected_projects.is_empty(),
                egui::Button::new(RichText::new(start_lbl).strong()),
            )
            .clicked()
        {
            self.start_hosting_with(all_projects);
        }
    }

    fn render_host_overview(
        &mut self,
        ui: &mut Ui,
        snap: &HostSnapshot,
        all_projects: &[SharedProject],
        french: bool,
    ) {
        if !snap.asks.is_empty() {
            Frame::new()
                .fill(Color32::from_rgb(0xf5, 0x9e, 0x0b).gamma_multiply(0.12_f32))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0xf5, 0x9e, 0x0b)))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.strong(if french {
                        "En attente de votre réponse"
                    } else {
                        "Waiting for your answer"
                    });
                    for ask in &snap.asks {
                        if let LiveShareAsk::Join {
                            key, name, code, ..
                        } = ask
                        {
                            ui.horizontal(|ui| {
                                ui.strong(name);
                                ui.monospace(code);
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let refuse = if french { "Refuser" } else { "Refuse" };
                                    if ui.small_button(refuse).clicked()
                                        && let Some(host) = &self.host
                                    {
                                        host.answer_ask(AskAnswer::Join {
                                            key: key.clone(),
                                            allow: false,
                                            projects: Vec::new(),
                                            rights: ShareRights::view_only(),
                                            trust: false,
                                        });
                                    }
                                });
                            });
                        }
                    }
                });
            ui.add_space(8.0_f32);
        }

        ui.strong(if french {
            "Projets que vous partagez"
        } else {
            "Projects you share"
        });
        ui.horizontal_wrapped(|ui| {
            let lock_last = self.selected_projects.len() <= 1;
            for proj in all_projects {
                let mut on = self.selected_projects.contains(&proj.id);
                let can_toggle = !on || !lock_last;
                if ui
                    .add_enabled(can_toggle, egui::Checkbox::new(&mut on, &proj.name))
                    .changed()
                {
                    if on && !self.selected_projects.contains(&proj.id) {
                        self.selected_projects.push(proj.id);
                    } else if !on && self.selected_projects.len() > 1 {
                        self.selected_projects.retain(|&id| id != proj.id);
                    }
                }
            }
        });

        ui.add_space(8.0_f32);
        ui.strong(if french {
            "Codes d'invitation"
        } else {
            "Invitation codes"
        });
        for inv in &snap.invites {
            ui.horizontal(|ui| {
                ui.label(inv.display_name(french));
                render_rights_chip(ui, inv.rights, french);
                ui.monospace(short_code(&inv.code));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let msg_key = format!("ov-msg-{}", inv.id);
                    let msg_lbl = if self.is_copied(&msg_key) {
                        if french { "Copié" } else { "Copied" }
                    } else if french {
                        "Copier le message"
                    } else {
                        "Copy message"
                    };
                    if ui.small_button(msg_lbl).clicked() {
                        let msg = format_invite_message(&snap.host_name, &inv.code, french);
                        self.mark_copied(ui.ctx(), msg_key, msg);
                    }

                    let code_key = format!("ov-code-{}", inv.id);
                    let code_lbl = if self.is_copied(&code_key) {
                        if french { "Copié" } else { "Copied" }
                    } else if french {
                        "Copier le code"
                    } else {
                        "Copy code"
                    };
                    if ui.small_button(code_lbl).clicked() {
                        self.mark_copied(ui.ctx(), code_key, inv.code.clone());
                    }
                });
            });
        }

        ui.add_space(8.0_f32);
        ui.strong(if french {
            "Connectés maintenant"
        } else {
            "In now"
        });
        let joined: Vec<&ConnectedGuest> = snap
            .guests
            .iter()
            .filter(|g| g.state == GuestConnectionState::Joined)
            .collect();
        if joined.is_empty() {
            ui.weak(if french {
                "Aucun invité connecté."
            } else {
                "No guests connected yet."
            });
        } else {
            for g in joined {
                ui.horizontal(|ui| {
                    ui.strong(&g.name);
                    render_rights_chip(ui, g.rights, french);
                    if g.trusted {
                        ui.weak(if french {
                            "· De confiance"
                        } else {
                            "· Trusted"
                        });
                    }
                });
            }
        }

        if !snap.recent_actions.is_empty() {
            ui.add_space(8.0_f32);
            ui.strong(if french {
                "Actions récentes des invités"
            } else {
                "Recent guest actions"
            });
            for act in snap.recent_actions.iter().take(8) {
                ui.horizontal_wrapped(|ui| {
                    ui.weak(clock_hhmm(act.at_ms));
                    ui.label(if french {
                        &act.summary_fr
                    } else {
                        &act.summary_en
                    });
                    if act.flagged {
                        ui.colored_label(
                            Color32::from_rgb(0xef, 0x44, 0x44),
                            if french {
                                "Instructions d'agent"
                            } else {
                                "Agent instructions"
                            },
                        );
                    }
                });
            }
        }
    }

    fn render_host_people(&mut self, ui: &mut Ui, snap: &HostSnapshot, french: bool) {
        let in_now_n = snap
            .guests
            .iter()
            .filter(|g| g.state == GuestConnectionState::Joined)
            .count();
        let waiting_n = snap
            .guests
            .iter()
            .filter(|g| g.state == GuestConnectionState::Waiting)
            .count();
        let offline_n = snap.offline.len();
        let trusted_n = snap.trusted.len();
        let all_n = in_now_n + waiting_n + offline_n + trusted_n;

        ui.horizontal_wrapped(|ui| {
            for (flt, lbl_en, lbl_fr, cnt) in [
                (PeopleFilter::All, "All", "Tous", all_n),
                (PeopleFilter::InNow, "In now", "En ligne", in_now_n),
                (PeopleFilter::Waiting, "Waiting", "En attente", waiting_n),
                (PeopleFilter::Offline, "Offline", "Hors ligne", offline_n),
                (PeopleFilter::Trusted, "Trusted", "De confiance", trusted_n),
            ] {
                let txt = format!("{} ({cnt})", if french { lbl_fr } else { lbl_en });
                if ui
                    .selectable_label(self.people_filter == flt, txt)
                    .clicked()
                {
                    self.people_filter = flt;
                }
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let grid_lbl = if french { "Grille" } else { "Grid" };
                if ui
                    .selectable_label(self.people_view == PeopleViewMode::Grid, grid_lbl)
                    .clicked()
                {
                    self.people_view = PeopleViewMode::Grid;
                }
                let list_lbl = if french { "Liste" } else { "List" };
                if ui
                    .selectable_label(self.people_view == PeopleViewMode::List, list_lbl)
                    .clicked()
                {
                    self.people_view = PeopleViewMode::List;
                }
            });
        });
        ui.add_space(6.0_f32);

        if self.people_view == PeopleViewMode::Grid {
            self.render_people_access_grid(ui, snap, french);
            return;
        }

        if all_n == 0 {
            ui.weak(if french {
                "Personne n'a encore rejoint ou frappé."
            } else {
                "Nobody has joined or knocked yet."
            });
            return;
        }

        // Connected & waiting guests
        for g in &snap.guests {
            let show = match self.people_filter {
                PeopleFilter::All => true,
                PeopleFilter::InNow => g.state == GuestConnectionState::Joined,
                PeopleFilter::Waiting => g.state == GuestConnectionState::Waiting,
                PeopleFilter::Trusted => g.trusted,
                PeopleFilter::Offline => false,
            };
            if !show {
                continue;
            }
            let expanded = self.expanded_person_id.as_deref() == Some(g.id.as_str());
            Frame::new()
                .fill(ui.visuals().faint_bg_color)
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::same(8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if ui
                            .selectable_label(
                                expanded,
                                format!("{} · {}", initials(&g.name), g.name),
                            )
                            .clicked()
                        {
                            self.expanded_person_id =
                                if expanded { None } else { Some(g.id.clone()) };
                        }
                        render_rights_chip(ui, g.rights, french);
                        ui.monospace(&g.code);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let rem_lbl = if french { "Retirer" } else { "Remove" };
                            if ui.small_button(rem_lbl).clicked()
                                && let Some(host) = &self.host
                            {
                                host.remove_guest(&g.id, false);
                            }
                            if !g.trusted && g.identity_hex.is_some() {
                                let tr_lbl = if french { "Faire confiance" } else { "Trust" };
                                if ui.small_button(tr_lbl).clicked()
                                    && let Some(host) = &self.host
                                    && let Err(e) = host.trust_guest(&g.id)
                                {
                                    self.error = e;
                                }
                            } else if let Some(tid) = &g.trust_id {
                                let untr_lbl = if french {
                                    "Ne plus faire confiance"
                                } else {
                                    "Stop trusting"
                                };
                                if ui.small_button(untr_lbl).clicked()
                                    && let Some(host) = &self.host
                                {
                                    host.untrust(tid);
                                }
                            }
                        });
                    });

                    if expanded {
                        ui.separator();
                        ui.horizontal_wrapped(|ui| {
                            for proj in &snap.shared_projects {
                                let mut has_proj = g.projects.contains(&proj.id);
                                let can_unchk = !has_proj || g.projects.len() > 1;
                                if ui
                                    .add_enabled(
                                        can_unchk,
                                        egui::Checkbox::new(&mut has_proj, &proj.name),
                                    )
                                    .changed()
                                    && let Some(host) = &self.host
                                {
                                    host.set_subject_project(&g.id, proj.id, has_proj);
                                }
                            }
                        });
                        let mut rts = g.rights;
                        if render_rights_grid(ui, &mut rts, french)
                            && let Some(host) = &self.host
                        {
                            host.set_subject_rights(&g.id, rts);
                        }
                    }
                });
            ui.add_space(4.0_f32);
        }

        // Trusted people not currently connected
        if matches!(
            self.people_filter,
            PeopleFilter::All | PeopleFilter::Trusted
        ) {
            for tp in &snap.trusted {
                if snap
                    .guests
                    .iter()
                    .any(|g| g.trust_id.as_deref() == Some(tp.id.as_str()))
                {
                    continue;
                }
                Frame::new()
                    .fill(ui.visuals().faint_bg_color)
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::same(8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.strong(&tp.name);
                            ui.weak(if french { "De confiance" } else { "Trusted" });
                            render_rights_chip(ui, tp.rights, french);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let untr_lbl = if french {
                                    "Ne plus faire confiance"
                                } else {
                                    "Stop trusting"
                                };
                                if ui.small_button(untr_lbl).clicked()
                                    && let Some(host) = &self.host
                                {
                                    host.untrust(&tp.id);
                                }
                                let ren_lbl = if french { "Renommer" } else { "Rename" };
                                if ui.small_button(ren_lbl).clicked() {
                                    self.renaming_trust = Some((tp.id.clone(), tp.name.clone()));
                                }
                            });
                        });
                        if let Some((rid, draft_name)) = &mut self.renaming_trust
                            && rid == &tp.id
                        {
                            let mut commit = false;
                            let mut cancel = false;
                            ui.horizontal(|ui| {
                                ui.text_edit_singleline(draft_name);
                                if ui.small_button("OK").clicked() {
                                    commit = true;
                                }
                                if ui
                                    .small_button(if french { "Annuler" } else { "Cancel" })
                                    .clicked()
                                {
                                    cancel = true;
                                }
                            });
                            if commit {
                                if let Some(host) = &self.host {
                                    host.rename_trusted(&tp.id, draft_name);
                                }
                                self.renaming_trust = None;
                            } else if cancel {
                                self.renaming_trust = None;
                            }
                        }
                    });
                ui.add_space(4.0_f32);
            }
        }

        // Offline people
        if matches!(
            self.people_filter,
            PeopleFilter::All | PeopleFilter::Offline
        ) {
            for off in &snap.offline {
                ui.horizontal(|ui| {
                    ui.weak(&off.name);
                    ui.weak("·");
                    ui.weak(if french { "Hors ligne" } else { "Offline" });
                    render_rights_chip(ui, off.rights, french);
                });
            }
        }
    }

    fn render_people_access_grid(&mut self, ui: &mut Ui, snap: &HostSnapshot, french: bool) {
        egui::Grid::new("live-share-people-matrix")
            .striped(true)
            .spacing([8.0_f32, 6.0_f32])
            .show(ui, |ui| {
                ui.strong(if french { "Personne" } else { "Person" });
                for rid in RightId::ALL {
                    ui.strong(rid.short_label(french));
                }
                ui.end_row();

                for g in &snap.guests {
                    ui.label(&g.name);
                    for rid in RightId::ALL {
                        let mut on = g.rights.get(rid);
                        if ui.checkbox(&mut on, "").changed()
                            && let Some(host) = &self.host
                        {
                            let mut next = g.rights;
                            next.set(rid, on);
                            host.set_subject_rights(&g.id, next);
                        }
                    }
                    ui.end_row();
                }

                for off in &snap.offline {
                    ui.weak(&off.name);
                    for rid in RightId::ALL {
                        let mut on = off.rights.get(rid);
                        if ui.checkbox(&mut on, "").changed()
                            && let Some(host) = &self.host
                        {
                            let mut next = off.rights;
                            next.set(rid, on);
                            host.set_subject_rights(&off.id, next);
                        }
                    }
                    ui.end_row();
                }
            });
    }

    fn render_host_invitations(&mut self, ui: &mut Ui, snap: &HostSnapshot, french: bool) {
        ui.horizontal(|ui| {
            let new_lbl = if french {
                "Nouvelle invitation"
            } else {
                "New invitation"
            };
            if ui
                .add_enabled(
                    snap.invites.len() < MAX_INVITES && self.invite_editor.is_none(),
                    egui::Button::new(new_lbl),
                )
                .clicked()
            {
                self.invite_editor = Some(InviteDraft {
                    open: true,
                    projects: snap.shared_projects.iter().map(|p| p.id).collect(),
                    ..InviteDraft::default()
                });
            }
            ui.weak(format!("{}/{MAX_INVITES}", snap.invites.len()));
        });
        ui.add_space(6.0_f32);

        if let Some(mut editor) = self.invite_editor.take() {
            let mut keep_open = true;
            Frame::new()
                .fill(ui.visuals().faint_bg_color)
                .stroke(Stroke::new(1.0_f32, ui.visuals().selection.stroke.color))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    render_invite_editor_fields(ui, &mut editor, &snap.shared_projects, french);
                    ui.separator();
                    ui.horizontal(|ui| {
                        let save_lbl = if editor.editing_id.is_some() {
                            if french { "Enregistrer" } else { "Save" }
                        } else if french {
                            "Créer l'invitation"
                        } else {
                            "Create invitation"
                        };
                        if ui.button(save_lbl).clicked() {
                            let fallback: Vec<u64> =
                                snap.shared_projects.iter().map(|p| p.id).collect();
                            let spec = editor.to_spec(&fallback);
                            if let Some(host) = &self.host {
                                let res = if let Some(id) = &editor.editing_id {
                                    host.update_invite(id, spec)
                                } else {
                                    host.create_invite(spec).map(|_| ())
                                };
                                match res {
                                    Ok(()) => keep_open = false,
                                    Err(e) => self.error = e,
                                }
                            }
                        }
                        if ui
                            .button(if french { "Annuler" } else { "Cancel" })
                            .clicked()
                        {
                            keep_open = false;
                        }
                    });
                });
            if keep_open {
                self.invite_editor = Some(editor);
            }
            ui.add_space(8.0_f32);
        }

        let now_ms = now_epoch_ms();
        for inv in &snap.invites {
            let status = inv.status(now_ms);
            Frame::new()
                .fill(ui.visuals().faint_bg_color)
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.strong(inv.display_name(french));
                        let badge_color = match status {
                            InviteStatus::Live => Color32::from_rgb(0x10, 0xb9, 0x81),
                            InviteStatus::UsedUp | InviteStatus::Expired => {
                                ui.visuals().weak_text_color()
                            }
                            InviteStatus::Blocked => ui.visuals().error_fg_color,
                        };
                        ui.colored_label(badge_color, status.badge_label(french));
                        render_rights_chip(ui, inv.rights, french);
                        ui.weak("·");
                        ui.weak(inv.expiry_summary(now_ms, french));
                        ui.weak("·");
                        ui.weak(inv.uses_summary(french));
                    });

                    ui.horizontal_wrapped(|ui| {
                        ui.monospace(short_code(&inv.code));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let rev_lbl = if french { "Révoquer" } else { "Revoke" };
                            if ui
                                .add(egui::Button::new(
                                    RichText::new(rev_lbl)
                                        .size(11.5_f32)
                                        .color(ui.visuals().error_fg_color),
                                ))
                                .clicked()
                            {
                                self.confirm_revoke_invite = Some((inv.id.clone(), false));
                            }
                            let dup_lbl = if french { "Dupliquer" } else { "Duplicate" };
                            if ui.small_button(dup_lbl).clicked()
                                && let Some(host) = &self.host
                                && let Err(e) = host.duplicate_invite(&inv.id)
                            {
                                self.error = e;
                            }
                            let rot_lbl = if french { "Nouveau code" } else { "New code" };
                            if ui.small_button(rot_lbl).clicked()
                                && let Some(host) = &self.host
                                && let Err(e) = host.rotate_invite(&inv.id)
                            {
                                self.error = e;
                            }
                            let edit_lbl = if french { "Modifier" } else { "Edit" };
                            if ui.small_button(edit_lbl).clicked() {
                                self.invite_editor = Some(InviteDraft::from_invite(inv));
                            }
                            let msg_key = format!("inv-msg-{}", inv.id);
                            let msg_lbl = if self.is_copied(&msg_key) {
                                if french { "Copié" } else { "Copied" }
                            } else if french {
                                "Copier le message"
                            } else {
                                "Copy message"
                            };
                            if ui.small_button(msg_lbl).clicked() {
                                let msg = format_invite_message(&snap.host_name, &inv.code, french);
                                self.mark_copied(ui.ctx(), msg_key, msg);
                            }
                            let c_key = format!("inv-code-{}", inv.id);
                            let c_lbl = if self.is_copied(&c_key) {
                                if french { "Copié" } else { "Copied" }
                            } else if french {
                                "Copier le code"
                            } else {
                                "Copy code"
                            };
                            if ui.small_button(c_lbl).clicked() {
                                self.mark_copied(ui.ctx(), c_key, inv.code.clone());
                            }
                        });
                    });

                    if let Some((rev_id, remove_people)) = &mut self.confirm_revoke_invite
                        && rev_id == &inv.id
                    {
                        let mut do_revoke: Option<bool> = None;
                        let mut cancel_rev = false;
                        ui.separator();
                        let chk_lbl = if french {
                            "Déconnecter aussi les personnes entrées avec ce code"
                        } else {
                            "Also disconnect people who joined with this code"
                        };
                        ui.checkbox(remove_people, chk_lbl);
                        ui.horizontal(|ui| {
                            if ui
                                .add(egui::Button::new(
                                    RichText::new(if french {
                                        "Confirmer la révocation"
                                    } else {
                                        "Confirm revoke"
                                    })
                                    .color(ui.visuals().error_fg_color),
                                ))
                                .clicked()
                            {
                                do_revoke = Some(*remove_people);
                            }
                            if ui
                                .button(if french { "Annuler" } else { "Cancel" })
                                .clicked()
                            {
                                cancel_rev = true;
                            }
                        });
                        if let Some(rem) = do_revoke {
                            if let Some(host) = &self.host
                                && let Err(e) = host.revoke_invite(&inv.id, rem)
                            {
                                self.error = e;
                            }
                            self.confirm_revoke_invite = None;
                        } else if cancel_rev {
                            self.confirm_revoke_invite = None;
                        }
                    }
                });
            ui.add_space(6.0_f32);
        }
    }

    fn render_host_settings(&mut self, ui: &mut Ui, snap: &HostSnapshot, french: bool) {
        let mut hide_ignored = snap.settings.hide_ignored;
        let toggle_lbl = if french {
            "Masquer les fichiers ignorés et secrets aux invités"
        } else {
            "Hide ignored and secret files from guests"
        };
        if ui.checkbox(&mut hide_ignored, toggle_lbl).changed() {
            self.settings.hide_ignored = hide_ignored;
            if let Some(host) = &self.host {
                host.set_hide_ignored(hide_ignored);
            }
        }
        let learn_lbl = if french {
            "En savoir plus"
        } else {
            "Learn more"
        };
        if ui.small_button(learn_lbl).clicked() {
            self.settings_learn_more_open = !self.settings_learn_more_open;
        }
        if self.settings_learn_more_open {
            ui.weak(if french {
                "Les fichiers .env, clés privées (.pem, .key, id_rsa, id_ed25519), coffres de mots de passe et dossiers .git/.tessel sont protégés."
            } else {
                "Dotfiles, .env files, private keys (.pem, .key, id_rsa, id_ed25519), password vaults, and .git/.tessel directories stay protected."
            });
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(if french {
                "Un partage revient de lui-même"
            } else {
                "A share comes back by itself"
            });
            ui.weak("·");
            ui.strong(if french { "Toujours" } else { "Always" });
        });
        ui.weak(format!(
            "{}: {}",
            if french {
                "Écoute TLS"
            } else {
                "TLS endpoint"
            },
            snap.endpoint
        ));
    }

    // -----------------------------------------------------------------------
    // 5. Guest `Join` Tab (`LiveShareDialog.vue` Join view)
    // -----------------------------------------------------------------------

    fn render_join_tab(&mut self, ui: &mut Ui, french: bool) {
        self.poll_guest_requests();
        let recovery = self.guest_task_snapshot();
        if recovery.scope.is_none() && !recovery.draft.is_empty() {
            ui.label(if french {
                "Brouillon conservé de la session précédente"
            } else {
                "Retained draft from the previous session"
            });
            ui.label(&recovery.draft);
            if ui
                .button(if french {
                    "Copier le brouillon"
                } else {
                    "Copy draft"
                })
                .clicked()
            {
                ui.ctx().copy_text(recovery.draft);
            }
            if let Some(notice) = recovery.notice {
                ui.colored_label(Color32::LIGHT_RED, notice.text(french));
            }
        }
        let guest_snap = self.guest_session.as_ref().map(GuestSession::snapshot);
        if self.guest_files_scope.is_none() {
            if guest_snap
                .as_ref()
                .is_none_or(|g| matches!(g.phase, GuestPhase::Ended { .. }))
                && let Some(retained) = self.retained_files()
                && !retained.other.is_empty()
            {
                ui.label(if french {
                    "Brouillons de fichiers conservés"
                } else {
                    "Retained file drafts"
                });
                egui::ScrollArea::vertical()
                    .id_salt("retained-file-list")
                    .max_height(120.)
                    .show(ui, |ui| {
                        for key in std::iter::once(&retained.document.key).chain(&retained.other) {
                            if ui
                                .selectable_label(
                                    key == &retained.document.key,
                                    guest_files::retained_label(key, french),
                                )
                                .clicked()
                            {
                                self.recover_file(key, guest_files::RecoveryAction::Select);
                            }
                        }
                    });
            }
            self.render_guest_file_editor(ui, french);
            if self.guest_git.snapshot().draft_scope.is_some() {
                self.render_guest_git(ui, french);
            }
        }
        match guest_snap.as_ref().map(|g| &g.phase) {
            None | Some(GuestPhase::Ended { .. }) => {
                if let Some(GuestSnapshotPhaseBanner { text }) = guest_snap
                    .as_ref()
                    .and_then(|g| ended_banner(&g.phase, french))
                {
                    ui.colored_label(Color32::from_rgb(0xf5, 0x9e, 0x0b), text);
                    ui.add_space(6.0_f32);
                }

                ui.label(if french {
                    "Collez un code d'invitation privé pour rejoindre une session en direct."
                } else {
                    "Paste a private invitation code to join a Live Share session."
                });
                ui.add_space(6.0_f32);
                ui.horizontal(|ui| {
                    ui.label(if french { "Votre nom" } else { "Your name" });
                    ui.add(
                        egui::TextEdit::singleline(&mut self.guest_name)
                            .desired_width(200.0_f32)
                            .char_limit(40),
                    );
                });
                ui.add_space(4.0_f32);
                ui.add(
                    egui::TextEdit::multiline(&mut self.join_code)
                        .desired_rows(2)
                        .desired_width(f32::INFINITY)
                        .hint_text("tessel-rust-share:…"),
                );
                ui.add_space(6.0_f32);
                let join_lbl = if french { "Rejoindre" } else { "Join" };
                if ui
                    .add_enabled(
                        !self.join_code.trim().is_empty(),
                        egui::Button::new(RichText::new(join_lbl).strong()),
                    )
                    .clicked()
                {
                    self.join_session();
                }
            }
            Some(GuestPhase::Connecting) => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(if french {
                        "Connexion TLS à l'hôte…"
                    } else {
                        "Connecting over TLS…"
                    });
                });
            }
            Some(GuestPhase::WaitingForHost {
                sas_code,
                host_name,
            }) => {
                Frame::new()
                    .fill(ui.visuals().faint_bg_color)
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.strong(if french {
                                format!("En attente de la réponse de {host_name}…")
                            } else {
                                format!("Waiting for {host_name}'s answer…")
                            });
                        });
                        ui.add_space(6.0_f32);
                        ui.label(if french {
                            format!(
                                "Votre code est {sas_code}. Vérifiez avec l'hôte qu'il voit les mêmes 6 chiffres."
                            )
                        } else {
                            format!(
                                "Your code is {sas_code}. Check with the host that they see the same 6 digits."
                            )
                        });
                        ui.add_space(6.0_f32);
                        if ui
                            .button(if french { "Annuler" } else { "Cancel" })
                            .clicked()
                            && let Some(mut sess) = self.guest_session.take()
                        {
                            sess.leave();
                        }
                    });
            }
            Some(GuestPhase::Joined {
                sas_code,
                host_name,
            }) => {
                let gs = guest_snap.as_ref().expect("joined snapshot");
                self.render_joined_guest_workspace(ui, gs, host_name, sas_code, french);
            }
        }
    }

    fn render_guest_tasks(&mut self, ui: &mut Ui, french: bool) {
        use crate::guest_task_board::Action;
        self.poll_guest_requests();
        let board = self.guest_task_snapshot();
        let Some(scope) = board.scope else {
            return;
        };
        let mut command = None;
        if ui
            .add_enabled(
                !board.pending,
                egui::Button::new(if french {
                    "Actualiser les tâches"
                } else {
                    "Refresh tasks"
                }),
            )
            .clicked()
        {
            command = Some(Action::Refresh);
        }
        if board.pending {
            ui.spinner();
            ui.ctx().request_repaint_after(Duration::from_millis(50));
        }
        if board.limited {
            ui.weak(if french {
                "Affichage partiel du tableau."
            } else {
                "Partial task board."
            });
        }
        for card in &board.cards {
            ui.push_id(card.id, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(&card.title);
                    if let Some(name) = &card.guest_by {
                        ui.weak(name);
                    }
                    let labels = if french {
                        ["À faire", "En cours", "À examiner", "Terminé"]
                    } else {
                        ["To do", "Doing", "Review", "Done"]
                    };
                    ui.weak(labels[card.column]);
                });
            });
        }
        if board.writable {
            let mut draft = board.draft.clone();
            ui.horizontal(|ui| {
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut draft)
                            .char_limit(300)
                            .hint_text(if french {
                                "Nouvelle tâche…"
                            } else {
                                "New task…"
                            }),
                    )
                    .changed()
                {
                    self.edit_guest_task_draft(scope, draft.clone());
                }
                if ui
                    .add_enabled(
                        !board.pending && !board.draft_over_limit && !draft.trim().is_empty(),
                        egui::Button::new(if french { "Ajouter" } else { "Add" }),
                    )
                    .clicked()
                {
                    command = Some(Action::Add);
                }
            });
        }
        if let Some(notice) = board.notice {
            ui.colored_label(Color32::LIGHT_RED, notice.text(french));
        }
        if let Some(command) = command {
            self.request_guest_task(scope, command);
        }
    }

    fn render_joined_guest_workspace(
        &mut self,
        ui: &mut Ui,
        gs: &share::GuestSnapshot,
        host_name: &str,
        sas_code: &str,
        french: bool,
    ) {
        self.poll_guest_requests();

        ui.horizontal_wrapped(|ui| {
            ui.strong(if french {
                format!("Connecté avec {host_name}")
            } else {
                format!("Connected with {host_name}")
            });
            render_rights_chip(ui, gs.rights, french);
            ui.monospace(sas_code);
            let follow_lbl = if french {
                format!("Suivre l'écran de {host_name}")
            } else {
                format!("Follow {host_name}'s screen")
            };
            ui.checkbox(&mut self.follow_host, follow_lbl);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(egui::Button::new(
                        RichText::new(if french { "Quitter" } else { "Leave" })
                            .color(ui.visuals().error_fg_color),
                    ))
                    .clicked()
                    && let Some(mut sess) = self.guest_session.take()
                {
                    sess.leave();
                }
            });
        });
        ui.weak(gs.rights.guest_sentence(french));

        if !gs.last_error.is_empty() {
            ui.colored_label(ui.visuals().error_fg_color, &gs.last_error);
        }

        ui.separator();
        ui.horizontal(|ui| {
            for (sv, en, fr) in [
                (GuestSubView::Panes, "Panes", "Panneaux"),
                (GuestSubView::Files, "Files", "Fichiers"),
                (GuestSubView::Git, "Changes", "Modifications"),
                (GuestSubView::Tasks, "Tasks", "Tâches"),
                (GuestSubView::Pages, "Pages", "Pages"),
            ] {
                if sv == GuestSubView::Pages && !gs.rights.pages_view {
                    continue;
                }
                if ui
                    .selectable_label(self.guest_sub_view == sv, if french { fr } else { en })
                    .clicked()
                {
                    self.guest_sub_view = sv;
                }
            }
        });
        ui.add_space(4.0_f32);

        let current_scope = self.guest_task_snapshot().scope;
        if let Some(scope) = current_scope {
            let mut selected = scope.project;
            egui::ComboBox::from_id_salt("guest-project")
                .selected_text(
                    gs.projects
                        .iter()
                        .find(|(id, _)| *id == selected)
                        .map(|(_, name)| name.as_str())
                        .unwrap_or(""),
                )
                .show_ui(ui, |ui| {
                    for (id, name) in &gs.projects {
                        ui.selectable_value(&mut selected, *id, name);
                    }
                });
            if selected != scope.project {
                self.select_guest_project(scope.session, selected);
            }
        }
        if self.guest_sub_view == GuestSubView::Tasks {
            self.render_guest_tasks(ui, french);
            return;
        }
        if self.guest_sub_view == GuestSubView::Files {
            self.render_guest_files(ui, french);
            return;
        }
        if self.guest_sub_view == GuestSubView::Git {
            self.render_guest_git(ui, french);
            return;
        }
        let pane_view = self.guest_panes_view();
        let mut commit_click = None;
        let mut commit_hovers = Vec::new();
        let Some(sess) = &self.guest_session else {
            return;
        };

        match self.guest_sub_view {
            GuestSubView::Panes => {
                ui.horizontal_wrapped(|ui| {
                    for (pane_id, proj_id, title, _is_agent) in &gs.panes {
                        if Some(*proj_id) != self.guest_selected_project {
                            continue;
                        }
                        if ui
                            .selectable_label(self.guest_selected_pane == Some(*pane_id), title)
                            .clicked()
                        {
                            self.follow_host = false;
                            self.guest_selected_pane = Some(*pane_id);
                            sess.send_async(json!({"op": "term.output", "paneId": pane_id}));
                        }
                    }
                    let open_lbl = if gs.rights.open {
                        if french {
                            "+ Ouvrir un terminal"
                        } else {
                            "+ Open terminal"
                        }
                    } else if french {
                        "+ Demander un terminal"
                    } else {
                        "+ Ask to open terminal"
                    };
                    if ui.small_button(open_lbl).clicked() {
                        sess.send_async(json!({
                            "op": "term.open",
                            "projectId": self.guest_selected_project
                        }));
                    }
                });

                if pane_view
                    .as_ref()
                    .is_some_and(|v| v.missing_project_identity)
                {
                    ui.weak(if french {
                        "Actualisez Tessel sur l’hôte : la sortie ne précise pas son projet."
                    } else {
                        "Update Tessel on the host: this output does not identify its project."
                    });
                }
                if let Some(output) = pane_view
                    .as_ref()
                    .and_then(|v| v.output.as_ref())
                    .filter(|o| Some(o.pane) == self.guest_selected_pane)
                {
                    let pid = output.pane;
                    ScrollArea::vertical()
                        .id_salt("guest-pane-output")
                        .max_height(180.0_f32)
                        .show(ui, |ui| {
                            let ranges = output.candidates();
                            let mut offset = 0;
                            for line in output.text.split_inclusive('\n') {
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing.x = 0.;
                                    let end = offset + line.len();
                                    let mut cursor = offset;
                                    for range in
                                        ranges.iter().filter(|r| r.start >= offset && r.end <= end)
                                    {
                                        ui.label(
                                            RichText::new(&output.text[cursor..range.start])
                                                .monospace(),
                                        );
                                        let hash = &output.text[range.clone()];
                                        let state = pane_view
                                            .as_ref()
                                            .and_then(|v| v.links.get(hash))
                                            .cloned()
                                            .unwrap_or_default();
                                        let mut label = RichText::new(hash).monospace();
                                        if matches!(
                                            state,
                                            crate::guest_git::lookup::State::Found(_)
                                        ) {
                                            label = label
                                                .color(ui.visuals().hyperlink_color)
                                                .underline();
                                        }
                                        let response = ui
                                            .add(egui::Label::new(label).sense(Sense::click()))
                                            .on_hover_text(state.tooltip(french));
                                        if response.hovered() {
                                            commit_hovers.push((output.clone(), hash.to_owned()));
                                        }
                                        if response.clicked() {
                                            commit_click = Some((
                                                output.clone(),
                                                hash.to_owned(),
                                                ui.input(|i| i.modifiers.ctrl),
                                            ));
                                        }
                                        cursor = range.end;
                                    }
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(
                                                output.text[cursor..end].trim_end_matches('\n'),
                                            )
                                            .monospace(),
                                        )
                                        .selectable(true),
                                    );
                                    offset = end;
                                });
                            }
                        });
                    if gs.rights.r#type {
                        ui.horizontal(|ui| {
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut self.guest_term_input)
                                    .desired_width(ui.available_width() - 80.0_f32)
                                    .hint_text(if french {
                                        "Envoyer une commande…"
                                    } else {
                                        "Send command…"
                                    }),
                            );
                            let enter =
                                resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                            if (enter
                                || ui.button(if french { "Envoyer" } else { "Send" }).clicked())
                                && !self.guest_term_input.is_empty()
                            {
                                let mut bytes = self.guest_term_input.as_bytes().to_vec();
                                bytes.push(b'\r');
                                sess.send_async(json!({
                                    "op": "term.write",
                                    "paneId": pid,
                                    "data": B64.encode(bytes),
                                }));
                                self.guest_term_input.clear();
                            }
                        });
                    }
                }
            }
            GuestSubView::Files => unreachable!("files rendered before session borrow"),
            GuestSubView::Git => unreachable!("Git rendered before session borrow"),
            GuestSubView::Tasks => unreachable!("task board rendered before session borrow"),
            GuestSubView::Pages => {
                for pg in &gs.pages {
                    ui.horizontal(|ui| {
                        ui.strong(&pg.title);
                        if ui.link(&pg.url).clicked() {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(&pg.url));
                        }
                    });
                }
            }
        }
        for (output, hash) in commit_hovers {
            self.resolve_guest_pane_commit(&output, &hash, None);
        }
        if let Some((output, hash, copy)) = commit_click {
            if copy {
                self.resolve_guest_pane_commit(&output, &hash, Some(true));
            } else {
                self.navigate_guest_pane_commit(&output, &hash);
            }
        }
        if let Some(hash) = self.take_guest_commit_copy() {
            ui.ctx().copy_text(hash);
        }
    }

    /// Legacy compatibility shim for single-project `Ui` embedding.
    pub fn show(&mut self, ui: &mut Ui, project: Option<&Path>) {
        let projects: Vec<SharedProject> = project
            .map(|p| {
                vec![SharedProject {
                    id: 1,
                    name: p
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| "Project".into()),
                    path: p.to_path_buf(),
                }]
            })
            .unwrap_or_default();
        let _ = self.show_dialog_contents(ui, &projects, false, 520.0_f32);
        let _ = Write::flush(&mut std::io::sink());
    }
}

struct GuestSnapshotPhaseBanner {
    text: String,
}

fn ended_banner(phase: &GuestPhase, french: bool) -> Option<GuestSnapshotPhaseBanner> {
    let GuestPhase::Ended { reason, host_name } = phase else {
        return None;
    };
    let text = match (reason.as_str(), french) {
        ("denied", false) => "The host declined your request to join.".to_owned(),
        ("denied", true) => "L'hôte a refusé votre demande.".to_owned(),
        ("removed", false) => "The host removed you from the session.".to_owned(),
        ("removed", true) => "L'hôte vous a retiré de la session.".to_owned(),
        ("stopped", false) => format!("{host_name} stopped Live Share."),
        ("stopped", true) => format!("{host_name} a arrêté Live Share."),
        ("refused", false) => "This invitation code is invalid, expired, or revoked.".to_owned(),
        ("refused", true) => "Ce code d'invitation est invalide, expiré ou révoqué.".to_owned(),
        ("left", _) => return None,
        (_, false) => "Live Share connection ended.".to_owned(),
        (_, true) => "La connexion Live Share s'est terminée.".to_owned(),
    };
    Some(GuestSnapshotPhaseBanner { text })
}

fn format_invite_message(host_name: &str, code: &str, french: bool) -> String {
    if french {
        format!("Rejoignez la session Live Share de {host_name} dans Tessel :\n{code}")
    } else {
        format!("Join {host_name}'s Live Share session in Tessel:\n{code}")
    }
}

pub fn render_rights_chip(ui: &mut Ui, rights: ShareRights, french: bool) {
    let txt = rights.chip_text(french);
    let color = if rights.r#type {
        Color32::from_rgb(0xef, 0x44, 0x44)
    } else if rights.enabled_count() > 0 {
        ui.visuals().selection.stroke.color
    } else {
        ui.visuals().weak_text_color()
    };
    ui.label(
        RichText::new(txt)
            .size(11.0_f32)
            .color(color)
            .background_color(color.gamma_multiply(0.12_f32)),
    );
}

/// Renders the 4 presets (`View only`, `Collaborate`, `Full control`, `Custom`) + 8-tile
/// `<RightsGrid>` (`RightsGrid.vue` parity), including the red danger `Type` tile with its
/// `"Runs commands as you"` tag and typing warning callout. Returns `true` if `rights` changed.
pub fn render_rights_grid(ui: &mut Ui, rights: &mut ShareRights, french: bool) -> bool {
    let before = *rights;
    let current_preset = rights.preset();

    ui.horizontal_wrapped(|ui| {
        for preset in RightsPreset::ALL {
            let selected = current_preset == preset;
            let enabled = preset != RightsPreset::Custom || selected;
            if ui
                .add_enabled(
                    enabled,
                    egui::Button::selectable(selected, preset.label(french)),
                )
                .clicked()
                && preset != RightsPreset::Custom
            {
                *rights = ShareRights::from_preset(preset);
            }
        }
    });
    ui.weak(rights.preset().hint(*rights, french));
    let danger_red = Color32::from_rgb(0xef, 0x44, 0x44);
    if rights.r#type {
        ui.colored_label(
            danger_red,
            if french {
                "Attention : le droit Taper permet d'exécuter n'importe quelle commande sur ce PC en votre nom."
            } else {
                "Warning: Type permission lets guests run any command on this PC as you."
            },
        );
    }
    ui.add_space(4.0_f32);

    for rid in RightId::ALL {
        let mut on = rights.get(rid);
        let is_danger = rid.is_danger();
        let stroke = if is_danger && on {
            Stroke::new(1.0_f32, danger_red)
        } else if is_danger {
            Stroke::new(1.0_f32, danger_red.gamma_multiply(0.45_f32))
        } else {
            Stroke::new(1.0_f32, ui.visuals().widgets.noninteractive.bg_stroke.color)
        };
        let fill = if is_danger && on {
            danger_red.gamma_multiply(0.12_f32)
        } else {
            ui.visuals().faint_bg_color
        };

        Frame::new()
            .fill(fill)
            .stroke(stroke)
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::symmetric(8, 6))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.checkbox(&mut on, rid.full_label(french)).changed() {
                        rights.set(rid, on);
                    }
                    if is_danger {
                        let tag = if french {
                            "Lance des commandes en votre nom"
                        } else {
                            "Runs commands as you"
                        };
                        ui.colored_label(danger_red, RichText::new(tag).size(10.5_f32).strong());
                    }
                });
                ui.weak(RichText::new(rid.hint(french)).size(11.0_f32));
            });
        ui.add_space(3.0_f32);
    }

    let _ = HashSet::<u64>::new();
    *rights != before
}

fn render_invite_editor_fields(
    ui: &mut Ui,
    draft: &mut InviteDraft,
    projects: &[SharedProject],
    french: bool,
) {
    ui.horizontal(|ui| {
        ui.label(if french { "Nom" } else { "Label" });
        ui.add(
            egui::TextEdit::singleline(&mut draft.label)
                .desired_width(200.0_f32)
                .char_limit(48)
                .hint_text(if french {
                    "ex. Équipe design"
                } else {
                    "e.g. Design review"
                }),
        );
    });

    if projects.len() > 1 {
        ui.horizontal_wrapped(|ui| {
            for proj in projects {
                let mut on = draft.projects.is_empty() || draft.projects.contains(&proj.id);
                if ui.checkbox(&mut on, &proj.name).changed() {
                    if draft.projects.is_empty() {
                        draft.projects = projects.iter().map(|p| p.id).collect();
                    }
                    if on && !draft.projects.contains(&proj.id) {
                        draft.projects.push(proj.id);
                    } else if !on && draft.projects.len() > 1 {
                        draft.projects.retain(|&id| id != proj.id);
                    }
                }
            }
        });
    }

    let later_lbl = if french {
        "Inclure les projets ajoutés plus tard"
    } else {
        "Include projects added later"
    };
    ui.checkbox(&mut draft.include_later, later_lbl);

    ui.horizontal_wrapped(|ui| {
        ui.label(if french { "Expiration :" } else { "Lifetime:" });
        for lt in InviteLifetime::ALL {
            if ui
                .selectable_label(draft.lifetime == lt, lt.label(french))
                .clicked()
            {
                draft.lifetime = lt;
            }
        }
        ui.label(if french {
            "Utilisations max :"
        } else {
            "Max uses:"
        });
        ui.add(
            egui::TextEdit::singleline(&mut draft.max_uses_text)
                .desired_width(56.0_f32)
                .hint_text("∞"),
        );
    });

    ui.add_space(4.0_f32);
    render_rights_grid(ui, &mut draft.rights, french);
}

fn share_icon_button(ui: &mut Ui, icon: Icon, tooltip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(26.0_f32), Sense::click());
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), tooltip)
    });
    if resp.hovered() && ui.is_enabled() {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(6),
            ui.visuals().widgets.hovered.bg_fill,
        );
    }
    let color = if resp.hovered() && ui.is_enabled() {
        ui.visuals().strong_text_color()
    } else {
        ui.visuals().weak_text_color()
    };
    icons::paint(
        ui.painter(),
        Rect::from_center_size(rect.center(), Vec2::splat(15.0_f32)),
        icon,
        color,
    );
    resp.on_hover_text(tooltip)
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub(crate) struct ShareGpuiInviteRow {
    pub id: String,
    pub label: String,
    pub token_url: String,
    pub uses: u32,
    pub max_uses: u32,
    pub status: InviteStatus,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub(crate) struct ShareGpuiGuestRow {
    pub id: String,
    pub name: String,
    pub initials: String,
    pub joined: bool,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub(crate) struct ShareGpuiAskModal {
    pub ask_key: String,
    pub guest_name: String,
    pub sas_code: String,
    pub code_checked: bool,
    pub trust_next_time: bool,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub(crate) struct ShareGpuiSnapshot {
    pub tab: DialogTab,
    pub host_sub_tab: HostSubTab,
    pub hosting: bool,
    pub host_name: String,
    pub bind_address: String,
    pub selected_projects: Vec<u64>,
    pub pill_popover_open: bool,
    pub pill_label: Option<String>,
    pub pill_tooltip: Option<String>,
    pub pill_badge: Option<String>,
    pub pill_dot_live: bool,
    pub waiting_asks_count: usize,
    pub join_code: String,
    pub guest_name: String,
    pub guest_status: Option<String>,
    pub guest_active: bool,
    pub guest_board: crate::guest_task_board::Snapshot,
    pub guest_git: crate::guest_git::Snapshot,
    pub guest_git_open: bool,
    pub guest_panes: Option<guest_panes::View>,
    pub guest_projects: Vec<(u64, String)>,
    pub guest_files: Option<guest_files::GuestFilesView>,
    pub retained_files: Option<guest_files::RetainedFiles>,
    pub follow_host: bool,
    pub require_knock: bool,
    pub invites: Vec<ShareGpuiInviteRow>,
    pub guests: Vec<ShareGpuiGuestRow>,
    pub pending_ask: Option<ShareGpuiAskModal>,
    pub error: String,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub(crate) enum ShareGpuiAction {
    SetTab(DialogTab),
    SetHostSubTab(HostSubTab),
    ToggleProject(u64),
    SetHostName(String),
    SetBindAddress(String),
    ToggleRequireKnock,
    StartHosting,
    StopHosting,
    CreateInvite,
    RevokeInvite(String),
    KickGuest(String),
    SetJoinCode(String),
    SetGuestName(String),
    JoinSession,
    DisconnectGuest,
    ToggleFollowHost,
    GuestDraftTouch(crate::guest_task_board::Scope),
    GuestGitTab(crate::guest_task_board::Scope),
    GuestPane(crate::guest_task_board::Scope, Option<u64>),
    GuestPaneResolve(guest_panes::Output, String, Option<bool>),
    GuestGitHistory(crate::guest_task_board::Scope, u16),
    GuestGitSelect(crate::guest_task_board::Scope, String),
    GuestGitFiles(crate::guest_task_board::Scope),
    GuestGitComparison(crate::guest_task_board::Scope, String, bool),
    GuestGitPinComparison(crate::guest_git::TabKey),
    GuestGitToggleComparisonLayout,
    GuestGitOpenComparison(crate::guest_task_board::Scope),
    GuestGitSelectComparison(crate::guest_git::TabKey),
    GuestGitNavigate(crate::guest_task_board::Scope, String),
    GuestGitCloseComparison(crate::guest_git::TabKey),
    GuestFilesTab(crate::guest_task_board::Scope, bool),
    GuestDirectory(crate::guest_task_board::Scope, String),
    GuestPdfZoom(u64, f32),
    GuestPdfFit(u64),
    GuestFileMenu(crate::guest_file_editor::Key, Option<(f32, f32, f32)>),
    GuestImageMenu(crate::guest_file_editor::Key, Option<(f32, f32, f32)>),
    GuestDownload(crate::guest_file_editor::Key),
    GuestOpenFile(crate::guest_file_editor::Key),
    GuestSelectTab(crate::guest_file_editor::Key),
    GuestCloseTab(crate::guest_file_editor::Key),
    GuestSaveThenClose(crate::guest_file_editor::Key),
    GuestConfirmClose(crate::guest_file_editor::Key, bool),
    GuestVersion(crate::guest_file_editor::Key, Option<String>),
    GuestHistory(crate::guest_file_editor::Key, bool),
    GuestProject {
        session: u64,
        project: u64,
    },
    GuestTask {
        scope: crate::guest_task_board::Scope,
        action: crate::guest_task_board::Action,
    },
    TogglePillPopover,
    ClosePillPopover,
    ToggleAskCodeChecked,
    ToggleAskTrustNext,
    AnswerAsk {
        ask_key: String,
        allow: bool,
    },
}

#[allow(dead_code)]
impl SharePanel {
    pub(crate) fn gpui_snapshot(&self, french: bool, dialog_open: bool) -> ShareGpuiSnapshot {
        let host_snap = self.host.as_ref().map(Host::snapshot);
        let guest_snap = self.guest_session.as_ref().map(GuestSession::snapshot);
        let mut invites = Vec::new();
        let mut guests = Vec::new();
        let mut pending_ask = None;
        let mut waiting_asks_count = 0usize;
        let pill_state = self.pill_state();
        let pill_label = pill_state
            .as_ref()
            .map(|s| crate::toolbar_fit::live_share_pill_label(s, french));
        let pill_tooltip = pill_state
            .as_ref()
            .map(|s| crate::toolbar_fit::live_share_pill_tooltip(s, french));
        let pill_badge = pill_state
            .as_ref()
            .and_then(crate::toolbar_fit::live_share_pill_badge);
        let pill_dot_live = pill_state
            .as_ref()
            .is_some_and(crate::toolbar_fit::live_share_pill_dot_live);

        if let Some(snap) = &host_snap {
            let now_ms = now_epoch_ms();
            waiting_asks_count = snap.asks.len();
            for inv in &snap.invites {
                let token_url = inv.code.clone();
                invites.push(ShareGpuiInviteRow {
                    id: inv.id.clone(),
                    label: if inv.label.trim().is_empty() {
                        if french {
                            "Invitation".into()
                        } else {
                            "Invite link".into()
                        }
                    } else {
                        inv.label.clone()
                    },
                    token_url,
                    uses: inv.uses,
                    max_uses: inv.max_uses,
                    status: inv.status(now_ms),
                });
            }
            for g in &snap.guests {
                guests.push(ShareGpuiGuestRow {
                    id: g.id.clone(),
                    name: g.name.clone(),
                    initials: initials(&g.name),
                    joined: g.state == GuestConnectionState::Joined,
                });
            }
            if let Some(first_ask) = snap.asks.first() {
                let code_checked = self.ask_draft.as_ref().is_some_and(|d| d.code_checked);
                let trust_next_time = self.ask_draft.as_ref().is_some_and(|d| d.trust_next_time);
                let (ask_key, guest_name, sas_code) = match first_ask {
                    LiveShareAsk::Join {
                        key, name, code, ..
                    } => (key.clone(), name.clone(), code.clone()),
                    LiveShareAsk::Open { key, name, .. } => {
                        (key.clone(), name.clone(), String::new())
                    }
                    LiveShareAsk::Close { key, name, .. } => {
                        (key.clone(), name.clone(), String::new())
                    }
                };
                pending_ask = Some(ShareGpuiAskModal {
                    ask_key,
                    guest_name,
                    sas_code,
                    code_checked,
                    trust_next_time,
                });
            }
        }

        let mut guest_status = None;
        let mut guest_active = false;
        if let Some(gs) = &guest_snap {
            match &gs.phase {
                GuestPhase::Connecting => {
                    guest_active = true;
                    let s = if french {
                        "Connexion…".to_owned()
                    } else {
                        "Connecting…".to_owned()
                    };
                    guest_status = Some(s);
                }
                GuestPhase::WaitingForHost { sas_code, .. } => {
                    guest_active = true;
                    let s = if french {
                        format!("En attente de l'hôte · Code SAS : {sas_code}")
                    } else {
                        format!("Waiting for host · SAS code: {sas_code}")
                    };
                    guest_status = Some(s);
                }
                GuestPhase::Joined { host_name, .. } => {
                    guest_active = true;
                    let s = if french {
                        format!("En direct avec {host_name}")
                    } else {
                        format!("Live with {host_name}")
                    };
                    guest_status = Some(s);
                }
                GuestPhase::Ended { .. } => {
                    guest_status = ended_banner(&gs.phase, french).map(|b| b.text);
                }
            }
        }

        ShareGpuiSnapshot {
            tab: self.tab,
            host_sub_tab: self.host_sub_tab,
            hosting: self.hosting(),
            host_name: self.host_name.clone(),
            bind_address: self.bind_address.clone(),
            selected_projects: self.selected_projects.clone(),
            pill_popover_open: self.pill_popover_open,
            pill_label,
            pill_tooltip,
            pill_badge,
            pill_dot_live,
            waiting_asks_count,
            join_code: self.join_code.clone(),
            guest_name: self.guest_name.clone(),
            guest_status,
            guest_active,
            guest_board: self.guest_task_snapshot(),
            guest_git: self.guest_git_snapshot(),
            guest_git_open: self.guest_sub_view == GuestSubView::Git,
            guest_panes: (self.guest_sub_view == GuestSubView::Panes)
                .then(|| self.guest_panes_view())
                .flatten(),
            guest_files: self.guest_files_view(french),
            retained_files: if !dialog_open || guest_active {
                None
            } else {
                self.retained_files()
            },
            guest_projects: guest_snap
                .as_ref()
                .filter(|g| matches!(g.phase, GuestPhase::Joined { .. }))
                .map(|g| g.projects.clone())
                .unwrap_or_default(),
            follow_host: self.follow_host,
            require_knock: self.settings.hide_ignored,
            invites,
            guests,
            pending_ask,
            error: self.error.clone(),
        }
    }

    pub(crate) fn apply_gpui_share_action(
        &mut self,
        action: ShareGpuiAction,
        all_projects: &[SharedProject],
    ) {
        match action {
            ShareGpuiAction::SetTab(t) => self.tab = t,
            ShareGpuiAction::SetHostSubTab(st) => self.host_sub_tab = st,
            ShareGpuiAction::ToggleProject(pid) => {
                if self.selected_projects.contains(&pid) {
                    if self.selected_projects.len() > 1 {
                        self.selected_projects.retain(|&id| id != pid);
                    }
                } else {
                    self.selected_projects.push(pid);
                }
            }
            ShareGpuiAction::SetHostName(n) => self.host_name = n,
            ShareGpuiAction::SetBindAddress(b) => self.bind_address = b,
            ShareGpuiAction::ToggleRequireKnock => {
                self.settings.hide_ignored = !self.settings.hide_ignored;
                if let Some(host) = &self.host {
                    host.set_hide_ignored(self.settings.hide_ignored);
                }
            }
            ShareGpuiAction::StartHosting => {
                if self.selected_projects.is_empty() {
                    self.selected_projects = all_projects.iter().map(|p| p.id).collect();
                }
                self.start_hosting_with(all_projects);
            }
            ShareGpuiAction::StopHosting => self.stop_hosting(),
            ShareGpuiAction::CreateInvite => {
                if let Some(host) = &self.host {
                    let ids: Vec<u64> = if self.selected_projects.is_empty() {
                        all_projects.iter().map(|p| p.id).collect()
                    } else {
                        self.selected_projects.clone()
                    };
                    let spec = self.pre_share_invite.to_spec(&ids);
                    if let Err(e) = host.create_invite(spec) {
                        self.error = e;
                    }
                }
            }
            ShareGpuiAction::RevokeInvite(inv_id) => {
                if let Some(host) = &self.host
                    && let Err(e) = host.revoke_invite(&inv_id, false)
                {
                    self.error = e;
                }
            }
            ShareGpuiAction::KickGuest(gid) => {
                if let Some(host) = &self.host {
                    host.remove_guest(&gid, false);
                }
            }
            ShareGpuiAction::SetJoinCode(code) => self.join_code = code,
            ShareGpuiAction::SetGuestName(name) => self.guest_name = name,
            ShareGpuiAction::JoinSession => self.join_session(),
            ShareGpuiAction::DisconnectGuest => {
                self.guest_session = None;
            }
            ShareGpuiAction::GuestDraftTouch(scope) => {
                self.poll_guest_scope();
                self.guest_task_board.touch_draft(scope);
            }
            ShareGpuiAction::GuestProject { session, project } => {
                self.select_guest_project(session, project)
            }
            ShareGpuiAction::GuestPane(scope, pane) => self.select_guest_pane(scope, pane),
            ShareGpuiAction::GuestPaneResolve(output, hash, intent) => {
                self.resolve_guest_pane_commit(&output, &hash, intent);
            }
            ShareGpuiAction::GuestGitTab(scope) => {
                self.poll_guest_scope();
                if self.guest_files_scope == Some(scope) {
                    self.guest_sub_view = GuestSubView::Git;
                    if self.guest_git_snapshot().history.is_none() {
                        self.request_guest_git(scope, crate::guest_git::Action::History(50));
                    }
                }
            }
            ShareGpuiAction::GuestGitHistory(scope, limit) => {
                self.request_guest_git(scope, crate::guest_git::Action::History(limit));
            }
            ShareGpuiAction::GuestGitNavigate(scope, hash) => {
                self.navigate_guest_commit(scope, &hash);
            }
            ShareGpuiAction::GuestGitFiles(scope) => {
                self.request_guest_commit_files(scope);
            }
            ShareGpuiAction::GuestGitComparison(scope, path, pinned) => {
                self.request_guest_commit_comparison(scope, &path, pinned);
            }
            ShareGpuiAction::GuestGitPinComparison(key) => {
                self.guest_git.pin_comparison_tab(&key);
            }
            ShareGpuiAction::GuestGitToggleComparisonLayout => {
                self.guest_git.toggle_comparison_layout()
            }
            ShareGpuiAction::GuestGitOpenComparison(scope) => {
                self.workspace_comparison_request = self.guest_git.open_comparison_tab(scope);
            }
            ShareGpuiAction::GuestGitSelectComparison(key) => {
                self.workspace_comparison_request = self.guest_git.select_comparison_tab(&key);
            }
            ShareGpuiAction::GuestGitCloseComparison(key) => {
                self.guest_git.close_comparison_tab(&key);
            }
            ShareGpuiAction::GuestGitSelect(scope, hash) => {
                self.poll_guest_scope();
                self.guest_git.select_commit(scope, &hash);
            }
            ShareGpuiAction::GuestFilesTab(scope, files) => {
                self.poll_guest_scope();
                if self.guest_files_scope == Some(scope) {
                    self.guest_sub_view = if files {
                        GuestSubView::Files
                    } else {
                        GuestSubView::Tasks
                    };
                    if files {
                        self.list_guest_files(self.guest_file_listing.path.clone());
                    }
                }
            }
            ShareGpuiAction::GuestDirectory(scope, path) => {
                self.poll_guest_scope();
                if self.guest_files_scope == Some(scope) {
                    self.list_guest_files(path);
                }
            }
            ShareGpuiAction::GuestPdfFit(id) => {
                if let Some(pdf) = self.guest_pdf_mut(id) {
                    pdf.fit_width();
                }
            }
            ShareGpuiAction::GuestPdfZoom(id, delta) => {
                if let Some(pdf) = self.guest_pdf_mut(id) {
                    pdf.step_zoom(delta);
                }
            }
            ShareGpuiAction::GuestFileMenu(key, position) => {
                self.poll_guest_scope();
                if let Some(position) = position
                    && self.downloadable(&key)
                {
                    self.guest_preview.menu = None;
                    self.guest_download.native_menu = Some((key, position));
                } else if self
                    .guest_download
                    .native_menu
                    .as_ref()
                    .is_some_and(|(active, _)| active == &key)
                {
                    self.guest_download.native_menu = None;
                }
            }
            ShareGpuiAction::GuestImageMenu(key, position) => {
                self.poll_guest_scope();
                if self.guest_preview.key.as_ref() == Some(&key) {
                    self.guest_download.native_menu = None;
                    self.guest_preview.menu = position;
                }
            }
            ShareGpuiAction::GuestDownload(key) => {
                self.guest_preview.menu = None;
                self.choose_guest_download(&key);
            }

            ShareGpuiAction::GuestSelectTab(key) => self.select_guest_tab(key),
            ShareGpuiAction::GuestConfirmClose(key, discard) => {
                self.poll_guest_scope();
                if self.guest_files_scope == Some(key.scope) {
                    self.confirm_guest_close(&key, discard);
                }
            }
            ShareGpuiAction::GuestSaveThenClose(key) => self.start_guest_save_then_close(&key),
            ShareGpuiAction::GuestCloseTab(key) => self.close_guest_tab(&key),
            ShareGpuiAction::GuestOpenFile(key) => {
                self.open_guest_file(key);
            }
            ShareGpuiAction::GuestVersion(key, id) => {
                self.poll_guest_scope();
                if self.guest_files_scope == Some(key.scope)
                    && self
                        .guest_file_editor
                        .document
                        .as_ref()
                        .is_some_and(|d| d.key == key)
                    && let Some(session) = &self.guest_session
                {
                    self.guest_versions.bind(Some(&key));
                    self.guest_versions.request(session, id.as_deref());
                }
            }
            ShareGpuiAction::GuestHistory(key, more) => {
                self.poll_guest_scope();
                if self.guest_files_scope == Some(key.scope)
                    && self
                        .guest_file_editor
                        .document
                        .as_ref()
                        .is_some_and(|doc| doc.key == key)
                    && let Some(session) = &self.guest_session
                {
                    self.guest_history.bind(Some(&key));
                    self.guest_history
                        .request(session, self.guest_history.next_limit(more));
                }
            }
            ShareGpuiAction::GuestTask { scope, action } => {
                self.request_guest_task(scope, action);
            }
            ShareGpuiAction::ToggleFollowHost => {
                self.follow_host = !self.follow_host;
            }
            ShareGpuiAction::TogglePillPopover => {
                self.pill_popover_open = !self.pill_popover_open;
            }
            ShareGpuiAction::ClosePillPopover => {
                self.close_pill_popover();
            }
            ShareGpuiAction::ToggleAskCodeChecked => {
                let draft = self.ask_draft.get_or_insert_with(|| AskDraftState {
                    key: String::new(),
                    projects_sig: Vec::new(),
                    opened_instant: Instant::now()
                        .checked_sub(ASK_ARM_DELAY)
                        .unwrap_or_else(Instant::now),
                    opened_egui_time: 0.0,
                    code_checked: false,
                    trust_next_time: false,
                    always_open: false,
                    trust_nudge: false,
                    selected_projects: self.selected_projects.clone(),
                    rights: ShareRights::view_only(),
                });
                draft.code_checked = !draft.code_checked;
            }
            ShareGpuiAction::ToggleAskTrustNext => {
                let draft = self.ask_draft.get_or_insert_with(|| AskDraftState {
                    key: String::new(),
                    projects_sig: Vec::new(),
                    opened_instant: Instant::now()
                        .checked_sub(ASK_ARM_DELAY)
                        .unwrap_or_else(Instant::now),
                    opened_egui_time: 0.0,
                    code_checked: false,
                    trust_next_time: false,
                    always_open: false,
                    trust_nudge: false,
                    selected_projects: self.selected_projects.clone(),
                    rights: ShareRights::view_only(),
                });
                draft.trust_next_time = !draft.trust_next_time;
            }
            ShareGpuiAction::AnswerAsk { ask_key, allow } => {
                if let Some(host) = &self.host {
                    let trust = self
                        .ask_draft
                        .as_ref()
                        .is_some_and(|d| d.code_checked && d.trust_next_time);
                    let projects = if self.selected_projects.is_empty() {
                        all_projects.iter().map(|p| p.id).collect()
                    } else {
                        self.selected_projects.clone()
                    };
                    let snap = host.snapshot();
                    let answer = match snap.asks.iter().find(|a| match a {
                        LiveShareAsk::Join { key, .. }
                        | LiveShareAsk::Open { key, .. }
                        | LiveShareAsk::Close { key, .. } => key == &ask_key,
                    }) {
                        Some(LiveShareAsk::Open { .. }) => AskAnswer::Open {
                            key: ask_key,
                            allow,
                            always: false,
                        },
                        Some(LiveShareAsk::Close { .. }) => AskAnswer::Close {
                            key: ask_key,
                            allow,
                        },
                        Some(LiveShareAsk::Join { .. }) | None => AskAnswer::Join {
                            key: ask_key,
                            allow,
                            projects: if allow { projects } else { Vec::new() },
                            rights: ShareRights::view_only(),
                            trust: allow && trust,
                        },
                    };
                    host.answer_ask(answer);
                    self.ask_draft = None;
                }
            }
        }
    }
}

#[path = "share_panel/guest_download.rs"]
mod guest_download;
#[path = "share_panel/guest_files.rs"]
pub(crate) mod guest_files;
#[path = "share_panel/guest_history.rs"]
mod guest_history;
#[path = "share_panel/guest_panes.rs"]
pub(crate) mod guest_panes;
#[path = "share_panel/guest_preview.rs"]
mod guest_preview;
#[path = "share_panel/guest_versions.rs"]
pub(crate) mod guest_versions;

#[path = "share_panel/guest_git.rs"]
mod guest_git;

#[cfg(test)]
mod identity_tests {
    use super::*;

    #[test]
    fn guest_entropy_failure_keeps_invitation_without_starting_a_session() {
        use base64::Engine as _;
        let invitation: Invitation = serde_json::from_value(serde_json::json!({
            "version": 2,
            "address": "127.0.0.1:1",
            "certificate": "",
            "token": base64::engine::general_purpose::URL_SAFE_NO_PAD.encode([0x11; 32]),
        }))
        .unwrap();
        let code = invitation.encode().unwrap();
        Invitation::decode(&code).expect("fixture must reach the entropy check");
        let mut panel = SharePanel {
            join_code: code.clone(),
            ..Default::default()
        };
        assert!(panel.guest_identity_hex.is_empty());
        panel.join_session_with(|bytes| {
            bytes.fill(0xA5);
            Err("Synthetic entropy failure".into())
        });
        assert!(panel.error.contains("entropy"), "{}", panel.error);
        assert!(panel.guest_identity_hex.is_empty());
        assert!(panel.guest_session.is_none());
        assert_eq!(panel.join_code, code);
        let identity = panel
            .ensure_guest_identity_with(|bytes| {
                bytes.fill(0xBB);
                Ok(())
            })
            .unwrap();
        assert_eq!(identity, "bb".repeat(32));
        assert_eq!(
            panel
                .ensure_guest_identity_with(|_| panic!("reuse cached identity"))
                .unwrap(),
            identity
        );
        assert!(panel.guest_session.is_none());
        panel.join_code = "invalid".into();
        panel.join_session_with(|_| panic!("invalid invitations do not request randomness"));
        assert!(panel.guest_session.is_none());
        assert_eq!(panel.guest_identity_hex, identity);
    }
}
