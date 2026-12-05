//! Compatibility history hover lifecycle, matching Vue's row/card transitions.
use eframe::egui::{self, Pos2, Rect, Vec2};
#[derive(Default)]
pub struct State {
    row: Option<String>,
    pending: Option<(String, Rect, f64)>,
    visible: Option<(String, Rect)>,
    hide_at: Option<f64>,
    hidden_at: Option<f64>,
    card: Option<Rect>,
    size: Vec2,
}
impl State {
    #[cfg(any(test, feature = "visual-test"))]
    pub fn geometry(&self) -> Option<(Rect, Rect)> {
        Some((self.visible.as_ref()?.1, self.card?))
    }
    #[cfg(feature = "visual-test")]
    pub fn capture_ready(&self, viewport: Rect) -> bool {
        self.geometry().is_some_and(|(row, card)| {
            position(row, card.size(), viewport).distance(card.min) < 0.5
        })
    }
    pub fn reset(&mut self) {
        *self = Self::default();
    }
    pub fn key(&self) -> Option<&str> {
        self.visible.as_ref().map(|v| v.0.as_str())
    }
    pub fn dismiss(&mut self, now: f64) {
        self.pending = None;
        self.hide_at = None;
        if self.visible.take().is_some() {
            self.hidden_at = Some(now);
        }
        self.card = None;
    }
    fn advance(&mut self, candidate: Option<(String, Rect)>, over_card: bool, now: f64) {
        if let Some((key, rect)) = candidate {
            self.hide_at = None;
            if self.row.as_ref() != Some(&key) {
                let quick =
                    self.visible.is_some() || self.hidden_at.is_some_and(|at| now - at < 0.2);
                self.pending = (self.key() != Some(key.as_str()))
                    .then(|| (key.clone(), rect, now + if quick { 0. } else { 0.5 }));
            }
            if let Some(pending) = &mut self.pending {
                pending.1 = rect;
            }
            self.row = Some(key);
        } else {
            self.row = None;
            self.pending = None;
            if over_card {
                self.hide_at = None;
            } else if self.visible.is_some() && self.hide_at.is_none() {
                self.hide_at = Some(now + 0.15);
            }
        }
        if self.pending.as_ref().is_some_and(|v| now + 1e-9 >= v.2) {
            let (key, rect, _) = self.pending.take().unwrap();
            self.visible = Some((key, rect));
        }
        if self.hide_at.is_some_and(|at| now + 1e-9 >= at) {
            self.dismiss(now);
        }
    }
    pub fn show<R>(
        &mut self,
        ui: &egui::Ui,
        candidate: Option<(String, Rect)>,
        anchor: Option<Rect>,
        content: impl FnOnce(&mut egui::Ui, &str) -> R,
    ) -> Option<R> {
        let now = ui.input(|i| i.time);
        if let Some(visible) = &mut self.visible {
            if let Some(anchor) = anchor {
                visible.1 = anchor;
            } else {
                self.reset();
            }
        }
        let over_card = ui
            .input(|i| i.pointer.hover_pos())
            .is_some_and(|p| self.card.is_some_and(|r| r.contains(p)));
        self.advance(candidate, over_card, now);
        if let Some(deadline) = self.pending.as_ref().map(|v| v.2).or(self.hide_at) {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64(
                    (deadline - now).max(0.),
                ));
        }
        let (key, anchor) = self.visible.as_ref()?;
        let viewport = ui.ctx().viewport_rect();
        let pos = position(*anchor, self.size, viewport);
        let pal = &crate::theme::active(ui.ctx()).spec().ui;
        let response = egui::Area::new(ui.make_persistent_id("scm-commit-hover"))
            .order(egui::Order::Tooltip)
            .fixed_pos(pos)
            .constrain(false)
            .sense(egui::Sense::hover())
            .show(ui.ctx(), |ui| {
                egui::Frame::new()
                    .fill(pal.backdrop.gamma_multiply(0.9))
                    .stroke(egui::Stroke::new(
                        1_f32,
                        pal.text_strong.gamma_multiply(0.14),
                    ))
                    .corner_radius(6)
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 16],
                        blur: 36,
                        spread: 0,
                        color: egui::Color32::from_black_alpha(61),
                    })
                    .inner_margin(egui::Margin::symmetric(12, 10))
                    .show(ui, |ui| {
                        ui.set_max_width(474.);
                        ui.visuals_mut().override_text_color = Some(pal.text_strong);
                        ui.style_mut().override_font_id = Some(egui::FontId::proportional(12.5));
                        ui.style_mut().interaction.selectable_labels = true;
                        content(ui, key)
                    })
                    .inner
            });
        self.size = response.response.rect.size();
        self.card = Some(response.response.rect);
        if position(*anchor, self.size, viewport).distance(pos) > 0.5 {
            ui.ctx()
                .request_discard("commit hover changed size or placement");
            if ui.ctx().will_discard() {
                // Only the final layout pass may dispatch a card navigation action.
                return None;
            }
            // Respect integrations with a one-pass budget, without spinning.
            ui.ctx().request_repaint();
        }
        Some(response.inner)
    }
}
fn position(anchor: Rect, size: Vec2, viewport: Rect) -> Pos2 {
    let x = if anchor.right() + 8. + size.x <= viewport.right() - 4. {
        anchor.right() + 8.
    } else {
        (anchor.left() - 8. - size.x).max(viewport.left() + 4.)
    };
    let y = (anchor.top() - 4.)
        .min(viewport.bottom() - size.y - 4.)
        .max(viewport.top() + 4.);
    egui::pos2(x, y)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compatibility_hover_resize_is_placed_in_the_presented_frame() {
        let ctx = egui::Context::default();
        let viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(800., 500.));
        let row = Rect::from_min_size(egui::pos2(500., 450.), egui::vec2(150., 24.));
        let mut state = State::default();
        state.advance(Some(("commit".into(), row)), false, 0.);
        state.advance(Some(("commit".into(), row)), false, 0.5);
        let mut render = |size: Vec2, time| {
            let mut actions = Vec::new();
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(viewport),
                    time: Some(time),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        if let Some(action) =
                            state.show(ui, Some(("commit".into(), row)), Some(row), |ui, _| {
                                ui.allocate_exact_size(size, egui::Sense::hover());
                                "navigation"
                            })
                        {
                            actions.push(action);
                        }
                    });
                },
            );
            let card = state.geometry().unwrap().1;
            assert!(
                card.min
                    .distance(super::position(row, card.size(), viewport))
                    < 0.5,
                "presented card must already use its new measured size: {card:?}"
            );
            assert!(card.bottom() <= viewport.bottom() - 4. + 0.5);
            assert_eq!(
                actions,
                ["navigation"],
                "discarded passes must not route actions"
            );
            (card, output.platform_output.num_completed_passes)
        };
        let (small, _) = render(egui::vec2(60., 20.), 1.);
        let (large, passes) = render(egui::vec2(360., 180.), 2.);
        assert!(large.height() > small.height());
        assert!(
            large.left() < row.left(),
            "larger card must switch to the left"
        );
        assert!(passes > 1, "resize needs an immediate sizing pass");
        let (stable, passes) = render(egui::vec2(360., 180.), 3.);
        assert_eq!(large, stable);
        assert_eq!(passes, 1, "settled card must not schedule redundant passes");
    }

    #[test]
    fn compatibility_hover_uses_current_row_bounds_when_the_delay_expires() {
        let mut state = State::default();
        let first = Rect::from_min_size(egui::pos2(900., 20.), egui::vec2(300., 28.));
        let moved = first.translate(egui::vec2(-50., 100.));
        state.advance(Some(("a".into(), first)), false, 0.);
        state.advance(Some(("a".into(), moved)), false, 0.49);
        state.advance(Some(("a".into(), moved)), false, 0.5);
        assert_eq!(state.visible.as_ref().unwrap().1, moved);
    }
    #[test]
    fn compatibility_hover_delays_switches_and_cancels_pending_entries() {
        let mut s = State::default();
        let row = |key: &str| {
            Some((
                key.to_owned(),
                Rect::from_min_size(Pos2::ZERO, Vec2::splat(20.)),
            ))
        };
        s.advance(row("a"), false, 0.);
        s.advance(row("a"), false, 0.49);
        assert_eq!(s.key(), None);
        s.advance(row("a"), false, 0.5);
        assert_eq!(s.key(), Some("a"));
        s.advance(row("b"), false, 0.51);
        assert_eq!(s.key(), Some("b"));
        s.advance(None, false, 0.6);
        s.advance(None, true, 0.7);
        s.advance(None, true, 1.);
        assert_eq!(s.key(), Some("b"));
        s.advance(None, false, 1.1);
        s.advance(None, false, 1.24);
        assert_eq!(s.key(), Some("b"));
        s.advance(None, false, 1.25);
        assert_eq!(s.key(), None);
        s.advance(row("a"), false, 1.3);
        assert_eq!(s.key(), Some("a"));
        s.dismiss(1.3);
        s.advance(row("a"), false, 1.4);
        assert_eq!(
            s.key(),
            None,
            "click dismissal must not reopen while still on the row"
        );
        s.advance(None, false, 1.5);
        s.advance(row("c"), false, 2.);
        s.advance(None, false, 2.1);
        s.advance(None, false, 3.);
        assert_eq!(s.key(), None);
        s.advance(row("d"), false, 4.);
        s.reset();
        s.advance(None, false, 5.);
        assert_eq!(s.key(), None);
    }
    #[test]
    fn compatibility_hover_placement_matches_row_and_viewport_edges() {
        let viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(1280., 800.));
        let size = egui::vec2(400., 200.);
        assert_eq!(
            position(
                Rect::from_min_size(egui::pos2(950., 28.), egui::vec2(330., 28.)),
                size,
                viewport
            ),
            egui::pos2(542., 24.)
        );
        assert_eq!(
            position(
                Rect::from_min_size(egui::pos2(10., 780.), egui::vec2(100., 28.)),
                size,
                viewport
            ),
            egui::pos2(118., 596.)
        );
    }
}
