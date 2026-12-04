//! Native focus for ChangesPanel rows and controls. Buttons are not arrow-key rows.
use super::{FocusInputTarget, TesselGpuiRoot};
use crate::app::gpui_bridge::GpuiAction;
use gpui::{
    Context, Div, FocusHandle, InteractiveElement, ParentElement, Stateful,
    StatefulInteractiveElement, Styled, Window, canvas,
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
            .or_insert_with(|| cx.focus_handle().tab_stop(header))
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
                    cycle_focus(root, k.modifiers.shift, window, cx);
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

pub(crate) fn cycle_focus(
    root: &mut TesselGpuiRoot,
    backwards: bool,
    window: &mut Window,
    cx: &mut Context<TesselGpuiRoot>,
) {
    if backwards {
        window.focus_prev(cx);
    } else {
        window.focus_next(cx);
    }
    root.focus_input = if let Some(target) = root.panel_query_inputs.focused(window, cx) {
        target
    } else if root.scm_input.focused(window, cx) {
        FocusInputTarget::ScmCommitMessage
    } else {
        FocusInputTarget::ScmTree
    };
}

pub(crate) fn focus_refresh(
    root: &mut TesselGpuiRoot,
    window: &mut Window,
    cx: &mut Context<TesselGpuiRoot>,
) {
    root.focus_input = FocusInputTarget::ScmTree;
    if let Some(focus) = root
        .scm_input
        .navigation
        .borrow()
        .handles
        .get("gpui-scm-refresh")
    {
        focus.focus(window, cx);
    }
}

/// Keyboard support for actual buttons, kept out of the list's arrow traversal.
/// The mouse action stays with the caller, so attaching focus cannot invoke it twice.
pub(crate) fn button(
    element: Stateful<Div>,
    navigation: &RefCell<Navigation>,
    key: String,
    activate: impl Fn(&mut TesselGpuiRoot, &mut Window, &mut Context<TesselGpuiRoot>) + 'static,
    cx: &mut Context<TesselGpuiRoot>,
) -> Stateful<Div> {
    let (focus, generation) = {
        let mut nav = navigation.borrow_mut();
        nav.visible.insert(key.clone());
        let focus = nav
            .handles
            .entry(key.clone())
            .or_insert_with(|| cx.focus_handle().tab_stop(true))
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
        .tab_stop(true)
        .on_mouse_down(
            gpui::MouseButton::Left,
            cx.listener(move |root, _, window, cx| {
                root.focus_input = FocusInputTarget::ScmTree;
                clicked.focus(window, cx);
                cx.stop_propagation();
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
                    cycle_focus(root, k.modifiers.shift, window, cx);
                    cx.stop_propagation();
                    return;
                }
                if matches!(k.key.as_str(), "enter" | "space") {
                    cx.stop_propagation();
                    let current = {
                        let nav = root.scm_input.navigation.borrow();
                        nav.generation == generation && nav.visible.contains(&key)
                    };
                    if current && !event.is_held {
                        activate(root, window, cx);
                    }
                } else if !k.modifiers.control && !k.modifiers.platform && !k.modifiers.alt {
                    cx.stop_propagation(); // A button is not a terminal or an arrow-navigation row.
                }
            }),
        )
}

pub(crate) fn action_button(
    element: Stateful<Div>,
    navigation: &RefCell<Navigation>,
    key: String,
    action: GpuiAction,
    cx: &mut Context<TesselGpuiRoot>,
) -> Stateful<Div> {
    button(
        element,
        navigation,
        key,
        move |root, window, cx| {
            if matches!(
                action,
                GpuiAction::ScmDirectory { .. }
                    | GpuiAction::ScmChangeIndex { .. }
                    | GpuiAction::ScmRequestDiscard { .. }
            ) {
                // Mutation controls can disappear as soon as work starts. Keep a stable
                // focus target in Changes rather than falling back to the editor.
                if let Some(focus) = root
                    .scm_input
                    .navigation
                    .borrow()
                    .handles
                    .get("gpui-scm-refresh")
                {
                    focus.focus(window, cx);
                }
            }
            let filter = matches!(action, GpuiAction::ScmExpandFilter);
            root.dispatch_action(action.clone(), cx);
            if filter {
                root.focus_input = FocusInputTarget::ScmFilter;
            }
        },
        cx,
    )
}

/// History controls use immutable commit/path identities. Both pointer and keyboard
/// activation reject a panel captured for a different project generation.
pub(crate) fn history_control(
    element: Stateful<Div>,
    navigation: &RefCell<Navigation>,
    key: String,
    action: GpuiAction,
    cx: &mut Context<TesselGpuiRoot>,
) -> Stateful<Div> {
    let generation = navigation.borrow().generation;
    let mouse_action = action.clone();
    button(
        element,
        navigation,
        key,
        move |root, window, cx| {
            history_refresh_focus(root, &action, window, cx);
            root.dispatch_action(action.clone(), cx);
        },
        cx,
    )
    .on_click(
        cx.listener(move |root, event: &gpui::ClickEvent, window, cx| {
            cx.stop_propagation();
            if !root.app.gpui_scm_navigation_current(generation) {
                return;
            }
            let mut action = mouse_action.clone();
            if let GpuiAction::SidePanels(
                crate::side_panels_ui::SidePanelsAction::OpenCommitDiff { pinned, .. },
            ) = &mut action
            {
                *pinned = event.click_count() == 2;
            }
            history_refresh_focus(root, &action, window, cx);
            root.dispatch_action(action, cx);
        }),
    )
}

pub(crate) fn history_resize(
    element: Stateful<Div>,
    navigation: &RefCell<Navigation>,
    height: crate::side_panels_model::HistoryHeight,
    cx: &mut Context<TesselGpuiRoot>,
) -> Stateful<Div> {
    let (focus, generation) = {
        let mut nav = navigation.borrow_mut();
        nav.visible.insert("scm-history-resize".into());
        let focus = nav
            .handles
            .entry("scm-history-resize".into())
            .or_insert_with(|| cx.focus_handle().tab_stop(true))
            .clone();
        (focus, nav.generation)
    };
    let clicked = focus.clone();
    element
        .track_focus(&focus)
        .tab_stop(true)
        .on_mouse_down(
            gpui::MouseButton::Left,
            cx.listener(move |root, event: &gpui::MouseDownEvent, window, cx| {
                if !root.app.gpui_scm_navigation_current(generation) {
                    return;
                }
                root.focus_input = FocusInputTarget::ScmTree;
                clicked.focus(window, cx);
                root.begin_drag(
                    super::DragTarget::ScmHistory {
                        start_y: f32::from(event.position.y),
                        start_height: height.pixels(),
                        generation,
                    },
                    cx,
                );
                window.prevent_default();
                cx.stop_propagation();
            }),
        )
        .on_key_down(
            cx.listener(move |root, event: &gpui::KeyDownEvent, window, cx| {
                if !focus.is_focused(window) || !root.app.gpui_scm_navigation_current(generation) {
                    return;
                }
                let key = &event.keystroke;
                if key.key == "tab"
                    && !key.modifiers.control
                    && !key.modifiers.platform
                    && !key.modifiers.alt
                {
                    cycle_focus(root, key.modifiers.shift, window, cx);
                    cx.stop_propagation();
                } else if let Some(next) = height.key(&key.key, key.modifiers.shift) {
                    root.dispatch_action(
                        GpuiAction::ScmHistoryHeight {
                            generation,
                            height: next,
                        },
                        cx,
                    );
                    window.prevent_default();
                    cx.stop_propagation();
                } else if !key.modifiers.control && !key.modifiers.platform && !key.modifiers.alt {
                    cx.stop_propagation();
                }
            }),
        )
}

fn history_refresh_focus(
    root: &mut TesselGpuiRoot,
    action: &GpuiAction,
    window: &mut Window,
    cx: &mut Context<TesselGpuiRoot>,
) {
    if matches!(
        action,
        GpuiAction::SidePanels(crate::side_panels_ui::SidePanelsAction::RefreshCommits)
    ) && let Some(handle) = root
        .scm_input
        .navigation
        .borrow()
        .handles
        .get("gpui-scm-history-refresh")
    {
        handle.focus(window, cx);
    }
}
