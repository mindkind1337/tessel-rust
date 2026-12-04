//! Native focus for ChangesPanel rows. Section buttons are not arrow-key rows.
use super::{FocusInputTarget, TesselGpuiRoot};
use crate::app::gpui_bridge::GpuiAction;
use gpui::{
    Context, Div, FocusHandle, InteractiveElement, ParentElement, Stateful, Styled, Window, canvas,
};
use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    rc::Rc,
};

#[derive(Default)]
pub(crate) struct Navigation {
    generation: u64,
    handles: HashMap<String, FocusHandle>,
    was_focused: HashMap<String, Rc<Cell<bool>>>,
    visible: HashSet<String>,
    rows: Vec<String>,
}
impl Navigation {
    pub fn begin(&mut self, generation: u64) {
        if self.generation != generation {
            self.handles.clear();
            self.was_focused.clear();
        }
        self.generation = generation;
        self.visible.clear();
        self.rows.clear();
    }
    pub fn finish(&mut self) {
        self.handles.retain(|key, _| self.visible.contains(key));
        self.was_focused.retain(|key, _| self.visible.contains(key));
    }
    #[cfg(test)]
    pub fn focused_key(&self, window: &Window) -> Option<String> {
        self.handles
            .iter()
            .find(|(_, h)| h.is_focused(window))
            .map(|(key, _)| key.clone())
    }
    pub fn focused(&self, window: &Window) -> bool {
        self.handles.values().any(|h| h.is_focused(window))
    }
}

/// Attach to the label, not its mutation buttons, so their clicks never move focus.
pub(crate) fn row(
    element: Stateful<Div>,
    navigation: &RefCell<Navigation>,
    key: String,
    expanded: Option<bool>,
    header: bool,
    action: GpuiAction,
    cx: &mut Context<TesselGpuiRoot>,
) -> Stateful<Div> {
    let (focus, generation) = {
        let mut nav = navigation.borrow_mut();
        nav.visible.insert(key.clone());
        if !header {
            nav.rows.push(key.clone());
        }
        let focus = nav
            .handles
            .entry(key.clone())
            .or_insert_with(|| cx.focus_handle())
            .clone();
        (focus, nav.generation)
    };
    let was_focused = navigation
        .borrow_mut()
        .was_focused
        .entry(key.clone())
        .or_default()
        .clone();
    let reveal = focus.clone();
    let clicked = focus.clone();
    element
        .child(
            canvas(
                move |bounds, window, _| {
                    let focused = reveal.is_focused(window);
                    if !was_focused.replace(focused) && focused {
                        window.request_autoscroll(bounds);
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_full(),
        )
        .track_focus(&focus)
        .tab_stop(header)
        .on_mouse_down(
            gpui::MouseButton::Left,
            cx.listener(move |root, _, window, cx| {
                root.focus_input = FocusInputTarget::ScmTree;
                clicked.focus(window, cx);
            }),
        )
        .on_key_down(
            cx.listener(move |root, event: &gpui::KeyDownEvent, window, cx| {
                if !focus.is_focused(window) || !root.app.gpui_scm_navigation_current(generation) {
                    return;
                }
                let k = &event.keystroke;
                root.focus_input = FocusInputTarget::ScmTree;
                if k.key == "tab"
                    && !k.modifiers.control
                    && !k.modifiers.platform
                    && !k.modifiers.alt
                {
                    if k.modifiers.shift {
                        window.focus_prev(cx);
                    } else {
                        window.focus_next(cx);
                    }
                    cx.stop_propagation();
                    return;
                }
                if (k.modifiers.control || k.modifiers.platform || k.modifiers.alt || k.key == "f1")
                    && !matches!(
                        k.key.as_str(),
                        "up" | "down" | "left" | "right" | "enter" | "space" | "f"
                    )
                {
                    return; // Preserve application shortcuts without treating this as terminal input.
                }
                // Even unhandled typing belongs to this control, never the terminal.
                cx.stop_propagation();
                let nav = root.scm_input.navigation.borrow();
                if nav.generation != generation || !nav.visible.contains(&key) {
                    return;
                }
                if k.key == "up" || k.key == "down" {
                    let index = nav.rows.iter().position(|id| id == &key);
                    let next = match index {
                        None => 0,
                        Some(i) if k.key == "up" => i.saturating_sub(1),
                        Some(i) => (i + 1).min(nav.rows.len().saturating_sub(1)),
                    };
                    if let Some(handle) = nav.rows.get(next).and_then(|id| nav.handles.get(id)) {
                        handle.focus(window, cx);
                    }
                    return;
                }
                drop(nav);
                if k.key == "f" && (k.modifiers.control || k.modifiers.platform) {
                    root.dispatch_action(GpuiAction::ScmExpandFilter, cx);
                    root.focus_input = FocusInputTarget::ScmFilter;
                    return;
                }
                let activate = matches!(k.key.as_str(), "enter" | "space")
                    || (k.key == "left" && expanded == Some(true))
                    || (k.key == "right" && expanded == Some(false));
                if activate {
                    let mut action = action.clone();
                    let pin = k.key == "enter" && (k.modifiers.control || k.modifiers.platform);
                    match &mut action {
                        GpuiAction::ScmOpenDiff { pinned, .. }
                        | GpuiAction::ScmOpenBranchDiff { pinned, .. } => *pinned = pin,
                        _ => {}
                    }
                    root.dispatch_action(action, cx);
                }
            }),
        )
}
