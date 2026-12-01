#[derive(Clone, Copy, Default)]
pub(super) struct Running {
    pub agents: usize,
    pub terminals: usize,
}

impl Running {
    pub fn any(&self) -> bool {
        self.agents != 0 || self.terminals != 0
    }

    pub fn message(&self, french: bool) -> String {
        let mut parts = Vec::new();
        if self.agents > 0 {
            parts.push(format!(
                "{} agent{}",
                self.agents,
                if self.agents == 1 { "" } else { "s" }
            ));
        }
        if self.terminals > 0 {
            let noun = match (self.terminals, french) {
                (1, _) => "terminal",
                (_, true) => "terminaux",
                (_, false) => "terminals",
            };
            parts.push(format!("{} {noun}", self.terminals));
        }
        let names = parts.join(if french { " et " } else { " and " });
        let mut text = match (french, self.agents + self.terminals) {
            (_, 0) => return String::new(),
            (true, 1) => format!("{names} tourne encore. Quitter l’arrête."),
            (true, _) => format!("{names} tournent encore. Quitter les arrête."),
            (false, 1) => format!("{names} is running. Quitting stops it."),
            (false, _) => format!("{names} are running. Quitting stops them."),
        };
        if self.agents > 0 {
            text.push_str(if french {
                " Les conversations des agents pourront être reprises plus tard."
            } else {
                " Agent conversations can be resumed later."
            });
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quit_confirmation_counts_connected_idle_chat_and_keeps_the_open_question_stable() {
        use super::super::{Tessel, gpui_bridge::GpuiAction};
        let dir = tempfile::tempdir().unwrap();
        let profile = dir.path().join("profile");
        let mut app = Tessel::new_for_gpui_in_dir(Some(profile.clone()), false, || {});
        app.apply_gpui_action(GpuiAction::AddProjectPath(dir.path().to_owned()));
        let path = dir.path().join("notes.txt");
        std::fs::write(&path, "saved").unwrap();
        app.open_document_preview(path);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while app.documents.is_empty() {
            app.poll();
            assert!(
                std::time::Instant::now() < deadline,
                "the local document did not open"
            );
            std::thread::yield_now();
        }
        app.state.language = crate::i18n::Language::English;
        assert_eq!(app.documents.len(), 1);
        #[cfg(windows)]
        {
            app.apply_gpui_action(GpuiAction::SelectBrowserTab);
            assert!(matches!(app.view, super::super::View::Browser));
        }
        app.apply_gpui_action(GpuiAction::LaunchCodexChat);
        assert_eq!(app.chats.len(), 1);
        assert!(!app.window_close_needs_confirmation());
        app.chats[0].attach_idle_process_for_test();
        assert_eq!(app.running_at_quit().agents, 1);
        assert_eq!(app.running_at_quit().terminals, 0);
        assert!(app.gpui_open_running_quit());
        let question = app.gpui_exit_message();
        assert_eq!(
            question,
            "1 agent is running. Quitting stops it. Agent conversations can be resumed later."
        );
        app.gpui_toggle_running_quit();
        let pane = app.chats[0].pane;
        app.put_session_to_sleep(pane);
        assert!(!app.running_at_quit().any());
        assert_eq!(app.gpui_exit_message(), question);
        app.gpui_close_running_quit(true);
        assert!(app.gpui_exit_ready());
        drop(app);
        let restored = Tessel::new_for_gpui_in_dir(Some(profile), false, || {});
        assert!(restored.store.is_some() && !restored.state.general_prefs.confirm_quit_running);
    }

    #[cfg(feature = "visual-test")]
    #[test]
    fn quit_confirmation_matches_the_mixed_vue_session_counts() {
        use super::super::{Launch, Tessel, gpui_bridge::GpuiAction};
        let dir = tempfile::tempdir().unwrap();
        let mut app = Tessel::new_for_gpui_in_dir(Some(dir.path().join("state")), false, || {});
        app.apply_gpui_action(GpuiAction::AddProjectPath(dir.path().to_owned()));
        for provider in [Some("codex"), Some("claude"), None, None, Some("sleeping")] {
            let (id, _input) = app.install_terminal_find_fixture();
            if let Some(provider) = provider {
                let pane = app.sessions.iter_mut().find(|s| s.id == id).unwrap();
                pane.launch = Launch::Agent(provider.into());
                if provider == "sleeping" {
                    app.put_session_to_sleep(id);
                }
            }
        }
        app.apply_gpui_action(GpuiAction::LaunchCodexChat);
        app.chats.last_mut().unwrap().attach_idle_process_for_test();
        app.apply_gpui_action(GpuiAction::LaunchClaudeChat);
        assert_eq!(app.running_at_quit().agents, 3);
        assert_eq!(app.running_at_quit().terminals, 2);
        assert!(app.gpui_open_running_quit());
        app.apply_gpui_action(GpuiAction::SetLanguage { french: false });
        assert!(app.gpui_exit_message().contains("3 agents and 2 terminals"));
        app.apply_gpui_action(GpuiAction::SetLanguage { french: true });
        assert!(app.gpui_exit_message().contains("3 agents et 2 terminaux"));
    }

    #[test]
    fn quit_confirmation_ignores_an_ssh_retry_after_explicit_sleep() {
        use super::super::{Launch, Tessel};
        let dir = tempfile::tempdir().unwrap();
        let mut app = Tessel::new_for_gpui_in_dir(Some(dir.path().join("state")), false, || {});
        let project = app.state.add_project(dir.path()).unwrap();
        let pane = app
            .new_session_with_history(Some(project), Launch::Shell, None, false, None, None)
            .unwrap();
        let session = app.sessions.iter_mut().find(|s| s.id == pane).unwrap();
        session.launch = Launch::ssh(crate::workspace::Host {
            alias: "sleep-test".into(),
            ..Default::default()
        });
        session.loading = None;
        session.terminal = None;
        let now = std::time::Instant::now();
        let mut channel = crate::ssh_reconnect::Channel::new(false).unwrap();
        channel.opened = Some(now);
        assert!(!session.ssh_retry.due(now, &channel, Some(255)));
        assert!(session.ssh_retry.pending());
        assert_eq!(app.running_at_quit().terminals, 1);
        app.put_session_to_sleep(pane);
        assert!(!app.window_close_needs_confirmation());
        assert!(
            !app.sessions
                .iter()
                .find(|s| s.id == pane)
                .unwrap()
                .ssh_retry
                .pending()
        );
    }

    #[test]
    fn gpui_does_not_apply_a_stale_quit_to_new_edits_or_a_busy_file_operation() {
        use super::super::{Tessel, gpui_bridge::QuitAction};
        use crate::files::Document;
        let dir = tempfile::tempdir().unwrap();
        let mut app = Tessel::new_for_gpui_in_dir(Some(dir.path().join("state")), false, || {});
        let path = dir.path().join("draft.txt");
        std::fs::write(&path, "original").unwrap();
        let mut doc = Document::open(dir.path(), &path).unwrap();
        doc.text = "newer".into();
        app.documents.push(doc);
        app.gpui_finish_exit(QuitAction::Quit);
        assert!(!app.gpui_exit_ready());
        app.file_action_pending = true;
        assert!(app.gpui_exit_actions().is_empty());
        app.gpui_finish_exit(QuitAction::Save);
        assert!(!app.gpui_exit_ready());
        assert_eq!(std::fs::read_to_string(path).unwrap(), "original");
    }

    #[test]
    fn quit_confirmation_clicks_cancel_or_quit_from_the_visible_dialog() {
        use super::super::{Launch, Tessel};
        use eframe::egui::{self, Event, Modifiers, PointerButton, Pos2};

        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("state");
        let mut app = Tessel::new_for_gpui_in_dir(Some(dir.clone()), false, || {});
        let project = app.state.add_project(temp.path()).unwrap();
        app.new_session_with_history(Some(project), Launch::Shell, None, false, None, None)
            .unwrap();
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let frame = |app: &mut Tessel, events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        Pos2::ZERO,
                        egui::vec2(800., 600.),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| app.confirmations(ctx),
            )
        };
        let click = |app: &mut Tessel, label: &str| {
            for _ in 0..3 {
                frame(app, vec![]);
            }
            let out = frame(app, vec![]);
            let bounds = out
                .platform_output
                .accesskit_update
                .unwrap()
                .nodes
                .into_iter()
                .filter(|(_, node)| node.label() == Some(crate::i18n::tr(label)))
                .find_map(|(_, node)| node.bounds())
                .unwrap_or_else(|| panic!("Missing {label}"));
            let pos = egui::pos2(
                ((bounds.x0 + bounds.x1) * 0.5) as f32,
                ((bounds.y0 + bounds.y1) * 0.5) as f32,
            );
            for pressed in [true, false] {
                frame(
                    app,
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                );
            }
        };
        app.begin_quit_prompt();
        click(&mut app, "Don't ask again");
        assert!(app.skip_running_quit_prompt);
        click(&mut app, "Cancel");
        assert!(!app.pending_exit && app.state.general_prefs.confirm_quit_running);
        app.begin_quit_prompt();
        click(&mut app, "Don't ask again");
        let pane = app.sessions[0].id;
        app.put_session_to_sleep(pane);
        click(&mut app, "Quit");
        assert!(app.allow_exit);
        drop(app);
        let restored = Tessel::new_for_gpui_in_dir(Some(dir), false, || {});
        assert!(restored.store.is_some() && !restored.state.general_prefs.confirm_quit_running);
    }

    #[test]
    fn quit_confirmation_localizes_counts_and_resume_notice() {
        let mixed = Running {
            agents: 3,
            terminals: 6,
        };
        assert_eq!(
            mixed.message(false),
            "3 agents and 6 terminals are running. Quitting stops them. Agent conversations can be resumed later."
        );
        assert_eq!(
            mixed.message(true),
            "3 agents et 6 terminaux tournent encore. Quitter les arrête. Les conversations des agents pourront être reprises plus tard."
        );
        assert_eq!(
            Running {
                agents: 0,
                terminals: 1
            }
            .message(true),
            "1 terminal tourne encore. Quitter l’arrête."
        );
        assert_eq!(
            Running {
                agents: 1,
                terminals: 0
            }
            .message(false),
            "1 agent is running. Quitting stops it. Agent conversations can be resumed later."
        );
        assert_eq!(Running::default().message(true), "");
    }
}
