//! Position the private project WebView inside the Compatibility editor.
use super::{Tessel, View, gpui_bridge::GpuiAction};
use crate::i18n::tr;
use eframe::egui;

pub(crate) fn present(ui: &egui::Ui, id: u64) {
    let bounds = ui.available_rect_before_wrap().intersect(ui.clip_rect());
    if bounds.is_positive() {
        ui.data_mut(|data| {
            data.insert_temp(egui::Id::new("html-page-viewport"), Some((id, bounds)))
        });
    }
}

impl Tessel {
    pub(super) fn compat_html_toolbar(&mut self, ui: &mut egui::Ui) {
        let Some(toolbar) = self.html_preview_toolbar() else {
            return;
        };
        let id = toolbar.id;
        let mut action = None;
        if toolbar.decision.is_none() {
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Do you trust the files in this folder? Its scripts can read the folder and access the internet."));
                if ui.button(tr("Trust the folder and run scripts")).clicked() {
                    action = Some(GpuiAction::DecideHtmlTrust(id,true));
                }
                if ui.button(tr("Keep it without scripts")).clicked() {
                    action = Some(GpuiAction::DecideHtmlTrust(id,false));
                }
            });
        }
        let trusted = toolbar.decision == Some(true);
        ui.horizontal(|ui| {
            let path_width =
                (ui.available_width() - 3. * (24. + ui.spacing().item_spacing.x)).max(0.);
            ui.add_sized(
                [path_width, 24.],
                egui::Label::new(&toolbar.page_path).truncate(),
            )
            .on_hover_text(&toolbar.page_path);
            for (key, label, icon, active, command) in [
                (
                    "reload",
                    "Reload",
                    crate::icons::Icon::RefreshCw,
                    false,
                    toolbar.reload,
                ),
                (
                    "browser",
                    "Open in browser",
                    crate::icons::Icon::ExternalLink,
                    false,
                    toolbar.open,
                ),
                (
                    "trust",
                    if trusted {
                        "Restrict scripts"
                    } else {
                        "Folder trust"
                    },
                    crate::icons::Icon::ShieldCheck,
                    trusted,
                    if trusted {
                        GpuiAction::DecideHtmlTrust(id, false)
                    } else {
                        GpuiAction::AskHtmlTrust(id)
                    },
                ),
            ] {
                let (_, rect) = ui.allocate_space(egui::Vec2::splat(24.));
                let response = ui.interact(
                    rect,
                    egui::Id::new(("html-preview-command", id, key)),
                    egui::Sense::click(),
                );
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), tr(label))
                });
                let visuals = ui.style().interact_selectable(&response, active);
                ui.painter().rect_filled(rect, 3., visuals.bg_fill);
                crate::icons::paint(
                    ui.painter(),
                    egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(14.)),
                    icon,
                    visuals.text_color(),
                );
                if response.on_hover_text(tr(label)).clicked() {
                    action = Some(command);
                }
            }
        });
        if let Some((owner, url)) = self.editor_page.external_prompt()
            && owner == id
        {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!(
                    "{} {}",
                    tr("External link:"),
                    url.host_str().unwrap_or_default()
                ));
                if ui.button(tr("Open in browser")).clicked() {
                    action = Some(GpuiAction::ResolveHtmlExternal(id, url.clone(), true));
                }
                if ui.button(tr("Dismiss")).clicked() {
                    action = Some(GpuiAction::ResolveHtmlExternal(id, url, false));
                }
            });
        }
        if let Some(action) = action {
            self.apply_gpui_action(action);
        }
    }

    pub(super) fn sync_compat_html(
        &mut self,
        ctx: &egui::Context,
        frame: &impl wry::raw_window_handle::HasWindowHandle,
        unobscured: bool,
    ) {
        let presented = ctx.data_mut(|data| {
            data.remove_temp::<Option<(u64, egui::Rect)>>(egui::Id::new("html-page-viewport"))
                .flatten()
        });
        let presented = presented.filter(|(id, _)| match self.view {
            View::Files => self.documents.get(self.active_document).is_some_and(|doc| {
                doc.instance_id() == *id && doc.preview_mode && doc.tools.html_plain_text.is_none()
            }),
            View::Remote => self.remote.html_page_id() == Some(*id),
            _ => false,
        });
        let menu = (self.view == View::Files)
            .then(|| self.documents.get(self.active_document))
            .flatten()
            .and_then(|doc| {
                doc.tools
                    .html_link_menu
                    .as_ref()
                    .map(|(pos, _, web)| (doc.instance_id(), *pos, *web))
            });
        self.editor_page
            .retain(presented.map(|(id, _)| id), !unobscured || menu.is_some());
        let Some((id, bounds)) = presented.filter(|_| unobscured) else {
            return;
        };
        if let Some((owner, (x, y), web)) = menu.filter(|(owner, _, _)| *owner == id) {
            let popup = egui::Area::new(egui::Id::new(("html-link-menu", owner)))
                .order(egui::Order::Foreground)
                .fixed_pos(egui::pos2(x, y))
                .show(ctx, |ui| {
                    egui::Frame::popup(ui.style())
                        .show(ui, |ui| {
                            ui.button(tr(if web {
                                "Open in browser"
                            } else {
                                "Open in new tab"
                            }))
                            .clicked()
                        })
                        .inner
                });
            if popup.inner {
                self.apply_gpui_action(GpuiAction::OpenHtmlLinkMenuTarget(owner));
            } else if popup.response.clicked_elsewhere()
                || ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
            {
                self.apply_gpui_action(GpuiAction::CloseHtmlLinkMenu);
            }
        } else {
            self.sync_html_page(frame, id, bounds, ctx.pixels_per_point());
            if self.poll_html_page() {
                ctx.request_repaint();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::webview_test_support::{hidden_parent, wait_for};

    #[test]
    #[ignore = "requires installed Windows WebView2 runtime"]
    fn compatibility_html_editor_presents_draft_navigates_and_releases_the_child() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let path = root.join("index.html");
        std::fs::write(&path, "<p>on disk</p>").unwrap();
        std::fs::write(root.join("sample.css"), "p{color:rgb(11,22,33)}").unwrap();
        std::fs::write(root.join("next.html"), "<p>second</p>").unwrap();
        let mut doc = crate::files::Document::open(root, &path).unwrap();
        doc.text = r#"<link rel="stylesheet" href="sample.css"><p>draft</p><a href="next.html">Next</a><script>document.body.dataset.ran='yes'</script>"#.into();
        let id = doc.instance_id();
        let mut app = Tessel::new_for_gpui_in_dir(Some(root.join("state")), false, || {});
        app.documents = vec![doc];
        app.active_document = 0;
        app.view = View::Files;
        let parent = hidden_parent();
        let ctx = egui::Context::default();
        let frame = |app: &mut Tessel, events, allowed| {
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1000., 640.),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        app.compat_html_toolbar(ui);
                        if app.view == View::Files {
                            app.editor(ui);
                        }
                    });
                },
            );
            app.sync_compat_html(&ctx, &parent, allowed);
            output
        };
        let click = |app: &mut Tessel, label: &str| {
            // The trust question changes the height of the toolbar on the next layout.
            frame(app, vec![], true);
            let frame_output = frame(app, vec![], true);
            let key = match label {
                "Reload" => Some("reload"),
                "Folder trust" | "Restrict scripts" => Some("trust"),
                "Open in browser" => Some("browser"),
                _ => None,
            };
            let pos = key
                .and_then(|key| {
                    ctx.read_response(egui::Id::new(("html-preview-command", id, key)))
                        .map(|r| r.rect.center())
                })
                .or_else(|| {
                    frame_output.shapes.into_iter().find_map(|s| match s.shape {
                        egui::Shape::Text(t) if t.galley.text() == tr(label) => {
                            Some(t.visual_bounding_rect().center())
                        }
                        _ => None,
                    })
                })
                .unwrap_or_else(|| panic!("missing toolbar label {label}"));
            for pressed in [true, false] {
                frame(
                    app,
                    vec![
                        egui::Event::PointerMoved(pos),
                        egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: Default::default(),
                        },
                    ],
                    true,
                );
            }
        };
        frame(&mut app, vec![], true);
        wait_for(
            app.editor_page.test_view().unwrap(),
            "document.querySelector('p')?.textContent === 'draft' && getComputedStyle(document.querySelector('p')).color==='rgb(11, 22, 33)' && !document.body.dataset.ran",
        );
        click(&mut app, "Keep it without scripts");
        click(&mut app, "Folder trust");
        click(&mut app, "Trust the folder and run scripts");
        wait_for(
            app.editor_page.test_view().unwrap(),
            "document.body?.dataset.ran === 'yes'",
        );
        let page = app.editor_page.test_view().unwrap();
        page.evaluate_script("document.querySelector('a').click()")
            .unwrap();
        wait_for(
            page,
            "document.querySelector('p')?.textContent === 'second'",
        );
        click(&mut app, "Reload");
        wait_for(
            app.editor_page.test_view().unwrap(),
            "document.querySelector('p')?.textContent === 'draft'",
        );
        frame(&mut app, vec![], false);
        assert!(app.editor_page.test_hidden());
        frame(&mut app, vec![], true);
        assert!(!app.editor_page.test_hidden());
        click(&mut app, "Restrict scripts");
        wait_for(
            app.editor_page.test_view().unwrap(),
            "document.querySelector('p')?.textContent === 'draft' && !document.body.dataset.ran",
        );
        click(&mut app, "Plain text");
        assert!(app.editor_page.test_view().is_none());
        assert_eq!(
            app.documents[0].tools.html_plain_text.as_deref(),
            Some("draft\nNext")
        );
        click(&mut app, "Readable preview");
        frame(&mut app, vec![], true);
        click(&mut app, "Open in browser");
        assert!(
            app.view == View::Browser
                && app.browser_tab_open
                && app.editor_page.test_view().is_none()
        );
        assert_eq!(app.documents[0].instance_id(), id);
        assert_eq!(std::fs::read_to_string(path).unwrap(), "<p>on disk</p>");
    }
}
