//! Row-anchored interactive hover cards. Timing/placement follows useCommitHover.js.
use gpui::{
    AnyView, App, AvailableSpace, Bounds, Context, InteractiveElement, IntoElement, ParentElement,
    Pixels, Point, Render, Size, StatefulInteractiveElement, Styled, Task, Window, canvas, div,
    point, px,
};
use std::{
    cell::Cell,
    collections::BTreeMap,
    rc::Rc,
    time::{Duration, Instant},
};

pub(super) type Anchor = Rc<Cell<Bounds<Pixels>>>;
pub(super) type Factory = Rc<dyn Fn(&mut App) -> Option<AnyView>>;

struct Visible {
    key: String,
    anchor: Anchor,
    view: AnyView,
}
#[derive(Default)]
pub(super) struct Hover {
    scope: Option<u64>,
    anchors: BTreeMap<String, Anchor>,
    visible: Option<Visible>,
    show: Option<Task<()>>,
    hide: Option<Task<()>>,
    hidden_at: Option<Instant>,
    #[cfg(feature = "visual-test")]
    geometry: Rc<Cell<Option<Bounds<Pixels>>>>,
}
impl Hover {
    #[cfg(feature = "visual-test")]
    pub fn captured_geometry(&self) -> Option<(Bounds<Pixels>, Bounds<Pixels>)> {
        Some((self.visible.as_ref()?.anchor.get(), self.geometry.get()?))
    }
    pub fn new(scope: u64) -> Self {
        Self {
            scope: Some(scope),
            ..Self::default()
        }
    }
    pub fn anchor(&mut self, key: String) -> Anchor {
        self.anchors
            .entry(key)
            .or_insert_with(|| Rc::new(Cell::new(Bounds::default())))
            .clone()
    }
    pub fn sync(&mut self, scope: Option<u64>, cx: &mut Context<Self>) {
        if self.scope != scope {
            self.scope = scope;
            self.dismiss(cx);
            self.hidden_at = None;
            self.anchors.clear();
        }
    }
    pub fn dismiss(&mut self, cx: &mut Context<Self>) {
        self.show = None;
        self.hide = None;
        if self.visible.take().is_some() {
            self.hidden_at = Some(cx.background_executor().now());
            cx.notify();
        }
    }
    pub fn enter(&mut self, key: String, anchor: Anchor, factory: Factory, cx: &mut Context<Self>) {
        self.hide = None;
        if self.visible.as_ref().is_some_and(|v| v.key == key) {
            return;
        }
        self.show = None;
        let now = cx.background_executor().now();
        let quick = self.visible.is_some()
            || self
                .hidden_at
                .is_some_and(|at| now.duration_since(at) < Duration::from_millis(200));
        let delay = if quick {
            Duration::ZERO
        } else {
            Duration::from_millis(500)
        };
        let timer = cx.background_executor().timer(delay);
        self.show = Some(cx.spawn(async move |this, cx| {
            timer.await;
            let _ = this.update(cx, |state, cx| {
                state.visible = factory(cx).map(|view| Visible { key, anchor, view });
                cx.notify();
            });
        }));
    }
    pub fn leave(&mut self, cx: &mut Context<Self>) {
        self.show = None;
        let timer = cx.background_executor().timer(Duration::from_millis(150));
        self.hide = Some(cx.spawn(async move |this, cx| {
            timer.await;
            let _ = this.update(cx, |state, cx| state.dismiss(cx));
        }));
    }
}

/// Vue uses the measured card width, an 8px side gap and a 4px viewport inset.
fn position(anchor: Bounds<Pixels>, card: Size<Pixels>, viewport: Size<Pixels>) -> Point<Pixels> {
    let x = if anchor.right() + px(8.) + card.width <= viewport.width - px(4.) {
        anchor.right() + px(8.)
    } else {
        (anchor.left() - px(8.) - card.width).max(px(4.))
    };
    let y = (anchor.top() - px(4.))
        .min(viewport.height - card.height - px(4.))
        .max(px(4.));
    point(x, y)
}

impl Render for Hover {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(visible) = &self.visible else {
            return div().into_any_element();
        };
        let anchor = visible.anchor.clone();
        let card = div()
            .id("commit-hover-surface")
            .on_hover(cx.listener(|state, hovered, _, cx| {
                if *hovered {
                    state.hide = None;
                } else {
                    state.leave(cx);
                }
            }))
            .child(visible.view.clone())
            .into_any_element();
        #[cfg(feature = "visual-test")]
        let geometry = self.geometry.clone();
        canvas(
            move |_, window, cx| {
                let mut card = card;
                let size = card.layout_as_root(AvailableSpace::min_size(), window, cx);
                let origin = position(anchor.get(), size, window.viewport_size());
                #[cfg(feature = "visual-test")]
                geometry.set(Some(Bounds::new(origin, size)));
                window.defer_draw(card, origin, 100, None);
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_0()
        .into_any_element()
    }
}

pub(super) fn measure(anchor: Anchor) -> impl IntoElement {
    canvas(move |bounds, _, _| anchor.set(bounds), |_, _, _, _| {})
        .absolute()
        .inset_0()
        .size_full()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::AppContext;
    struct Card;
    impl Render for Card {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().child("synthetic card")
        }
    }
    #[gpui::test]
    fn quick_row_switch_and_scope_change_cancel_obsolete_work(cx: &mut gpui::TestAppContext) {
        let state = cx.new(|_| Hover::new(1));
        let calls = Rc::new(Cell::new(0));
        let factory: Factory = {
            let calls = calls.clone();
            Rc::new(move |cx| {
                calls.set(calls.get() + 1);
                Some(cx.new(|_| Card).into())
            })
        };
        let enter = |key: &str, cx: &mut gpui::TestAppContext| {
            state.update(cx, |state, cx| {
                let anchor = state.anchor(key.into());
                state.enter(key.into(), anchor, factory.clone(), cx);
            });
        };
        enter("cancelled", cx);
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_millis(250));
        cx.run_until_parked();
        state.update(cx, |state, cx| state.leave(cx));
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_millis(600));
        cx.run_until_parked();
        assert_eq!(calls.get(), 0, "brief passes must cancel pending work");
        enter("first", cx);
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_millis(500));
        cx.run_until_parked();
        assert_eq!(calls.get(), 1);
        enter("second", cx);
        cx.run_until_parked();
        assert_eq!(
            calls.get(),
            2,
            "a visible card switches rows without another delay"
        );
        state.read_with(cx, |state, _| {
            assert_eq!(state.visible.as_ref().unwrap().key, "second")
        });
        state.update(cx, |state, cx| state.dismiss(cx));
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_millis(210));
        cx.run_until_parked();
        enter("expired", cx);
        cx.run_until_parked();
        assert_eq!(
            calls.get(),
            2,
            "after the quick-reentry window the full delay returns"
        );
        state.update(cx, |state, cx| state.sync(Some(2), cx));
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_millis(600));
        cx.run_until_parked();
        assert_eq!(
            calls.get(),
            2,
            "changing project cancels the pending factory"
        );
        state.read_with(cx, |state, _| assert!(state.visible.is_none()));
    }
    #[test]
    fn placement_uses_row_edges_and_clamps_to_viewport() {
        let viewport = gpui::size(px(1280.), px(800.));
        let card = gpui::size(px(400.), px(200.));
        assert_eq!(
            position(
                Bounds::new(point(px(950.), px(28.)), gpui::size(px(330.), px(28.))),
                card,
                viewport
            ),
            point(px(542.), px(24.))
        );
        assert_eq!(
            position(
                Bounds::new(point(px(10.), px(780.)), gpui::size(px(100.), px(28.))),
                card,
                viewport
            ),
            point(px(118.), px(596.))
        );
        assert_eq!(
            position(
                Bounds::new(point(px(10.), px(0.)), gpui::size(px(1200.), px(28.))),
                card,
                viewport
            ),
            point(px(4.), px(4.))
        );
    }
}
