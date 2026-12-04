use super::*;
use crate::guest_git::{Action, Snapshot};
impl SharePanel {
    pub fn navigate_guest_commit(
        &mut self,
        scope: crate::guest_task_board::Scope,
        hash: &str,
    ) -> bool {
        self.poll_guest_scope();
        let Some(session) = &self.guest_session else {
            return false;
        };
        if !self
            .guest_git
            .navigate_commit(scope, hash, Instant::now(), |payload| {
                session.request(payload)
            })
        {
            return false;
        }
        self.guest_sub_view = GuestSubView::Git;
        self.guest_git_reveal = true;
        true
    }
    pub(crate) fn take_comparison_layout(&mut self) -> Option<bool> {
        self.guest_git.take_comparison_layout()
    }
    pub(crate) fn set_comparison_layout(&mut self, side: bool) {
        self.guest_git.set_comparison_layout(side);
    }
    pub(crate) fn take_comparison_navigation(&mut self) -> bool {
        self.guest_git.take_comparison_navigation()
    }
    pub(crate) fn pin_comparison_tab(&mut self, key: &crate::guest_git::TabKey) {
        self.guest_git.pin_comparison_tab(key);
    }
    pub(crate) fn select_comparison_tab(&mut self, key: &crate::guest_git::TabKey) -> bool {
        self.poll_guest_scope();
        self.guest_git.select_comparison_tab(key)
    }
    pub(crate) fn close_comparison_tab(&mut self, key: &crate::guest_git::TabKey) {
        self.guest_git.close_comparison_tab(key);
    }
    pub fn request_guest_commit_comparison(
        &mut self,
        scope: crate::guest_task_board::Scope,
        path: &str,
        pinned: bool,
    ) -> bool {
        self.poll_guest_scope();
        let Some(session) = &self.guest_session else {
            return false;
        };
        self.guest_git
            .navigate_comparison(scope, path, pinned, Instant::now(), |payload| {
                session.request(payload)
            })
    }
    pub fn guest_git_snapshot(&self) -> Snapshot {
        self.guest_git.snapshot()
    }
    pub fn edit_guest_commit(
        &mut self,
        scope: crate::guest_task_board::Scope,
        text: String,
    ) -> bool {
        self.poll_guest_scope();
        self.guest_git.edit(scope, text)
    }
    pub fn request_guest_git(
        &mut self,
        scope: crate::guest_task_board::Scope,
        action: Action,
    ) -> bool {
        self.poll_guest_scope();
        let Some(session) = &self.guest_session else {
            return false;
        };
        self.guest_git
            .start(scope, action, Instant::now(), |payload| {
                session.request(payload)
            })
    }
    pub fn request_guest_commit_files(&mut self, scope: crate::guest_task_board::Scope) -> bool {
        self.poll_guest_scope();
        let Some(session) = &self.guest_session else {
            return false;
        };
        self.guest_git
            .start_files(scope, Instant::now(), |payload| session.request(payload))
    }
    pub(super) fn render_guest_git(&mut self, ui: &mut Ui, french: bool) {
        let view = self.guest_git_snapshot();
        if let Some(scope) = view.scope {
            let reveal = std::mem::take(&mut self.guest_git_reveal);
            egui::CollapsingHeader::new(if french {
                "Historique des commits"
            } else {
                "Commit history"
            })
            .open(reveal.then_some(true))
            .show(ui, |ui| {
                if ui
                    .add_enabled(
                        !view.pending && !view.link_pending,
                        egui::Button::new(if french {
                            "Actualiser l’historique"
                        } else {
                            "Refresh history"
                        }),
                    )
                    .clicked()
                {
                    self.request_guest_git(
                        scope,
                        Action::History(view.history.as_ref().map_or(50, |h| h.limit)),
                    );
                }
                if view.link_pending {
                    ui.spinner();
                }
                if let Some(notice) = &view.link_notice {
                    ui.label(notice.text(french));
                }
                let display_history = view.history_for_display();
                if let Some(history) = &display_history {
                    if let Some(current) = &history.current_ref {
                        ui.label(format!("HEAD · {}", current.label(french)));
                    }
                    if history.items.is_empty() {
                        ui.label(if french {
                            "Aucun commit."
                        } else {
                            "No commits."
                        });
                    }
                    let row_spacing = ui.spacing().item_spacing.y;
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for (index, commit) in history.items.iter().enumerate() {
                        let selected = view.selected_commit.as_deref() == Some(commit.id.as_str());
                        let refs = history.display_refs(commit);
                        let clicked = ui
                            .horizontal(|ui| {
                                if !commit.outside
                                    && let Some(row) = history.graph.get(index)
                                {
                                    draw_graph(ui, row);
                                }
                                for reference in refs.iter().take(2) {
                                    ui.label(egui::RichText::new(reference.label(french)).small());
                                }
                                if refs.len() > 2 {
                                    ui.label(format!("+{}", refs.len() - 2)).on_hover_text(
                                        refs.iter()
                                            .skip(2)
                                            .map(|r| r.label(french))
                                            .collect::<Vec<_>>()
                                            .join("\n"),
                                    );
                                }
                                ui.selectable_label(
                                    selected,
                                    format!("{}  {}", &commit.id[..7], commit.subject),
                                )
                                .clicked()
                            })
                            .inner;
                        if clicked {
                            self.guest_git.select_commit(scope, &commit.id);
                        }
                        if selected && refs.len() > 2 {
                            ui.label(
                                refs.iter()
                                    .skip(2)
                                    .map(|r| r.label(french))
                                    .collect::<Vec<_>>()
                                    .join(" · "),
                            );
                        }
                        if selected {
                            if !commit.outside {
                                ui.label(&commit.author);
                                ui.label(commit.date());
                                ui.add(egui::Label::new(&commit.message).selectable(true));
                            }
                            if ui
                                .button(if french {
                                    "Copier le hash"
                                } else {
                                    "Copy hash"
                                })
                                .clicked()
                            {
                                ui.ctx().copy_text(commit.id.clone());
                            }
                            if view.files_pending {
                                ui.spinner();
                            }
                            if let Some(notice) = &view.files_notice {
                                ui.label(notice.text(french));
                                if ui
                                    .button(if french {
                                        "Réessayer les fichiers"
                                    } else {
                                        "Retry files"
                                    })
                                    .clicked()
                                {
                                    self.request_guest_commit_files(scope);
                                }
                            }
                            if let Some(files) = &view.files {
                                if files.hidden > 0 {
                                    ui.label(if french {
                                        format!("Fichiers masqués : {}", files.hidden)
                                    } else {
                                        format!("Hidden files: {}", files.hidden)
                                    });
                                }
                                if files.truncated {
                                    ui.label(if french {
                                        "Liste de fichiers partielle."
                                    } else {
                                        "Partial file list."
                                    });
                                }
                                if files.entries.is_empty() && files.hidden == 0 && !files.truncated
                                {
                                    ui.label(if french {
                                        "Aucun fichier modifié."
                                    } else {
                                        "No changed files."
                                    });
                                }
                                for file in &files.entries {
                                    let response = ui.button(file.label());
                                    if response.clicked() {
                                        self.request_guest_commit_comparison(
                                            scope,
                                            &file.path,
                                            response.double_clicked(),
                                        );
                                    }
                                }
                                if let Some(path) = &view.comparison.path {
                                    ui.label(path);
                                    if view.comparison.pending {
                                        ui.spinner();
                                    }
                                    if let Some(notice) = &view.comparison.notice {
                                        ui.label(notice.text(french));
                                        if ui
                                            .button(if french {
                                                "Réessayer la comparaison"
                                            } else {
                                                "Retry comparison"
                                            })
                                            .clicked()
                                        {
                                            self.request_guest_commit_comparison(
                                                scope, path, false,
                                            );
                                        }
                                    }
                                    if let Some(result) = &view.comparison.result {
                                        if ui
                                            .button(if french {
                                                "Ouvrir la comparaison dans un onglet"
                                            } else {
                                                "Open comparison in tab"
                                            })
                                            .clicked()
                                        {
                                            self.workspace_comparison_request =
                                                self.guest_git.open_comparison_tab(scope);
                                        }
                                        ui.label(if result.binary {
                                            if french {
                                                "Fichier binaire"
                                            } else {
                                                "Binary file"
                                            }
                                        } else if result.patch.line_count() == 0 {
                                            if french {
                                                "Contenu identique"
                                            } else {
                                                "Identical content"
                                            }
                                        } else if french {
                                            "Comparaison du commit"
                                        } else {
                                            "Commit comparison"
                                        });
                                        let height =
                                            ui.text_style_height(&egui::TextStyle::Monospace);
                                        ScrollArea::both()
                                            .id_salt("guest-commit-diff")
                                            .max_height(240.)
                                            .show_rows(
                                                ui,
                                                height,
                                                result.patch.line_count(),
                                                |ui, rows| {
                                                    for i in rows {
                                                        ui.monospace(result.patch.line(i));
                                                    }
                                                },
                                            );
                                    }
                                }
                            }
                        }
                    }
                    ui.spacing_mut().item_spacing.y = row_spacing;
                    if history.has_more
                        && history.limit < 200
                        && ui
                            .add_enabled(
                                !view.pending,
                                egui::Button::new(if french {
                                    "Charger la suite"
                                } else {
                                    "Load more"
                                }),
                            )
                            .clicked()
                    {
                        self.request_guest_git(
                            scope,
                            Action::History((history.limit + 50).min(200)),
                        );
                    }
                }
            });
        }

        if ui
            .add_enabled(
                view.scope.is_some() && !view.pending,
                egui::Button::new(if french {
                    "Actualiser git status"
                } else {
                    "Refresh git status"
                }),
            )
            .clicked()
            && let Some(scope) = view.scope
        {
            self.request_guest_git(scope, Action::Status);
        }
        if view.pending {
            ui.spinner();
            ui.ctx().request_repaint_after(Duration::from_millis(50));
        }
        if view.editable() {
            let mut draft = view.draft.clone();
            if ui
                .add(
                    egui::TextEdit::singleline(&mut draft)
                        .desired_width(360.)
                        .hint_text(if french {
                            "Message de commit…"
                        } else {
                            "Commit message…"
                        }),
                )
                .changed()
                && let Some(scope) = view.scope
            {
                self.edit_guest_commit(scope, draft);
            }
        } else if !view.draft.is_empty() {
            ui.label(if french {
                "Message conservé (lecture seule)"
            } else {
                "Retained message (read-only)"
            });
            ui.add(egui::Label::new(&view.draft).selectable(true));
        }
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    view.editable() && !view.pending,
                    egui::Button::new("Commit"),
                )
                .clicked()
                && let Some(scope) = view.scope
            {
                self.request_guest_git(scope, Action::Commit);
            }
            if view.draft_scope.is_some() {
                if ui
                    .button(if french {
                        "Copier le message"
                    } else {
                        "Copy message"
                    })
                    .clicked()
                {
                    ui.ctx().copy_text(self.guest_git_snapshot().draft);
                }
                if ui
                    .add_enabled(
                        !view.pending,
                        egui::Button::new(if french {
                            "Abandonner le message"
                        } else {
                            "Discard message"
                        }),
                    )
                    .clicked()
                {
                    self.confirm_guest_git_discard = true;
                }
            }
        });
        if self.guest_git_snapshot().draft_scope.is_none() {
            self.confirm_guest_git_discard = false;
        }
        if self.confirm_guest_git_discard {
            ui.label(if french {
                "Abandonner ce message de commit ?"
            } else {
                "Discard this commit message?"
            });
            ui.horizontal(|ui| {
                if ui
                    .button(if french { "Conserver" } else { "Keep" })
                    .clicked()
                {
                    self.confirm_guest_git_discard = false;
                }
                if ui
                    .add_enabled(
                        !self.guest_git.busy(),
                        egui::Button::new(if french {
                            "Confirmer l’abandon"
                        } else {
                            "Confirm discard"
                        }),
                    )
                    .clicked()
                {
                    self.guest_git.discard();
                    self.confirm_guest_git_discard = false;
                }
            });
        }
        let latest = self.guest_git_snapshot();
        if latest.uncertain && latest.notice != Some(crate::guest_git::Notice::Unknown) {
            ui.colored_label(
                Color32::LIGHT_RED,
                crate::guest_git::Notice::Unknown.text(french),
            );
        }
        if let Some(notice) = latest.notice {
            ui.colored_label(Color32::LIGHT_RED, notice.text(french));
        }
        if let Some(status) = &view.status {
            if view.hidden > 0 {
                ui.label(if french {
                    format!("Fichiers masqués : {}", view.hidden)
                } else {
                    format!("Hidden files: {}", view.hidden)
                });
            }
            if view.limited {
                ui.label(if french {
                    "Résultat Git partiel."
                } else {
                    "Partial Git result."
                });
            }
            if status.is_empty() && !view.limited && view.hidden == 0 {
                ui.label(if french {
                    "Aucune modification Git."
                } else {
                    "No Git changes."
                });
            }
            let mut end = status.len().min(64 * 1024);
            while !status.is_char_boundary(end) {
                end -= 1;
            }
            if end < status.len() {
                ui.label(if french {
                    "Aperçu Git partiel."
                } else {
                    "Partial Git preview."
                });
            }
            ScrollArea::vertical()
                .id_salt("guest-git-status")
                .max_height(180.)
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(RichText::new(&status[..end]).monospace())
                            .selectable(true),
                    );
                });
        }
    }
}

fn draw_graph(ui: &mut Ui, row: &crate::guest_git::graph::Row) {
    let g = &row.geometry;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(g.width, 24.0), egui::Sense::hover());
    let point = |xy: [f32; 2]| rect.min + egui::vec2(xy[0], xy[1]);
    let rgb = |n: u32| egui::Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8);
    for path in &g.paths {
        for points in path.polylines() {
            ui.painter().add(egui::Shape::line(
                points.into_iter().map(point).collect(),
                egui::Stroke::new(1.0_f32, rgb(path.color.rgb())),
            ));
        }
    }
    let center = point([g.cx, g.cy]);
    let color = rgb(g.color.rgb());
    let bg = ui.visuals().panel_fill;
    if row.head {
        ui.painter().circle_filled(center, 7.25, bg);
        ui.painter().circle_filled(center, 5.75, color);
        ui.painter().circle_filled(center, 1.5, bg);
    } else if g.merge {
        ui.painter().circle_filled(center, 4.5, color);
        ui.painter().circle_filled(center, 2.0, bg);
    } else {
        ui.painter().circle_filled(center, 3.5, color);
    }
}
