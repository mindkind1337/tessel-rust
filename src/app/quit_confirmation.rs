#[derive(Default)]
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
        app.pending_exit = true;
        click(&mut app, "Don't ask again");
        assert!(app.skip_running_quit_prompt);
        click(&mut app, "Cancel");
        assert!(!app.pending_exit && app.state.general_prefs.confirm_quit_running);
        app.pending_exit = true;
        click(&mut app, "Don't ask again");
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
