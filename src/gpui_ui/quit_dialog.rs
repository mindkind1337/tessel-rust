use super::{GpuiThemeTokens, TesselGpuiRoot};
use gpui::{prelude::*, *};

pub(super) struct Controls {
    handles: [FocusHandle; 3],
    previous: Option<FocusHandle>,
}

impl Controls {
    pub(super) fn new(cx: &App) -> Self {
        Self {
            handles: std::array::from_fn(|_| cx.focus_handle()),
            previous: None,
        }
    }

    pub(super) fn open(&mut self, window: &mut Window, cx: &mut App) {
        self.previous = window.focused(cx);
        window.focus(&self.handles[2], cx);
    }
}

fn activate(
    root: &mut TesselGpuiRoot,
    index: usize,
    window: &mut Window,
    cx: &mut Context<TesselGpuiRoot>,
) {
    if index == 0 {
        root.app.gpui_toggle_running_quit();
        window.focus(&root.quit_dialog.handles[0], cx);
    } else {
        root.app.gpui_close_running_quit(index == 2);
        if let Some(previous) = root.quit_dialog.previous.take() {
            window.focus(&previous, cx);
        }
    }
    cx.notify();
}

pub(super) fn handle_key(
    root: &mut TesselGpuiRoot,
    event: &KeyDownEvent,
    window: &mut Window,
    cx: &mut Context<TesselGpuiRoot>,
) {
    if root.app.gpui_running_quit_prompt().is_none() {
        return;
    }
    let handles = &root.quit_dialog.handles;
    let index = handles
        .iter()
        .position(|h| h.is_focused(window))
        .unwrap_or(2);
    match event.keystroke.key.as_str() {
        "escape" => activate(root, 1, window, cx),
        "enter" | "space" => activate(root, index, window, cx),
        "tab" => window.focus(
            &handles[(index
                + if event.keystroke.modifiers.shift {
                    2
                } else {
                    1
                })
                % 3],
            cx,
        ),
        _ => {}
    }
    cx.stop_propagation();
    window.prevent_default();
}

pub(super) fn render(
    root: &TesselGpuiRoot,
    t: &GpuiThemeTokens,
    cx: &mut Context<TesselGpuiRoot>,
) -> Option<AnyElement> {
    let checked = root.app.gpui_running_quit_prompt()?;
    let french = root.app.state.language == crate::i18n::Language::French;
    let title = if french {
        "Quitter Tessel ?"
    } else {
        "Quit Tessel?"
    };
    let controls = if french {
        ["Ne plus demander", "Annuler", "Quitter"]
    } else {
        ["Don't ask again", "Cancel", "Quit"]
    };
    let button = |index: usize, cx: &mut Context<TesselGpuiRoot>| {
        let handle = root.quit_dialog.handles[index].clone();
        let label = controls[index];
        let id = ["quit-remember", "quit-cancel", "quit-confirm"][index];
        div()
            .id(id)
            .debug_selector(move || id.to_owned())
            .track_focus(&handle)
            .role(if index == 0 {
                Role::CheckBox
            } else {
                Role::Button
            })
            .aria_label(label)
            .when(index == 0, |d| d.aria_toggled(checked.into()))
            .flex()
            .items_center()
            .gap(px(6.))
            .when(index == 0, |el| {
                el.border_1()
                    .border_color(gpui::rgba(0x00000000))
                    .text_size(px(12.5))
                    .text_color(t.text_dim)
            })
            .when(index != 0, |el| {
                el.h(px(30.))
                    .px(px(14.))
                    .rounded(px(7.))
                    .border_1()
                    .border_color(t.border_strong)
                    .text_color(t.text)
            })
            .when(index == 2, |el| {
                el.bg(super::theme::rgba_with_alpha(t.danger, 0.22))
                    .border_color(super::theme::rgba_with_alpha(t.danger, 0.70))
                    .text_color(t.text_strong)
            })
            .focus(|d| d.border_color(t.accent))
            .cursor_pointer()
            .on_click(cx.listener(move |root, _, window, cx| {
                cx.stop_propagation();
                activate(root, index, window, cx);
            }))
            .when(index == 0, |el| {
                el.child(
                    div()
                        .size(px(14.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .border_1()
                        .border_color(t.border_strong)
                        .rounded(px(2.))
                        .when(checked, |box_el| {
                            box_el.bg(t.accent).text_color(t.accent_fg).child("✓")
                        }),
                )
            })
            .child(label)
    };
    let body = root.app.gpui_exit_message();
    let card = div()
        .id("running-quit-dialog")
        .role(Role::AlertDialog)
        .aria_modal(true)
        .aria_label(title)
        .aria_description(body.clone())
        .w(px(420.))
        .max_w_full()
        .px(px(22.))
        .pt(px(20.))
        .pb(px(18.))
        .rounded(px(8.))
        .bg(t.panel)
        .border_1()
        .border_color(t.border_strong)
        .flex()
        .flex_col()
        .on_click(|_, _, cx| cx.stop_propagation())
        .child(
            div()
                .text_size(px(15.))
                .text_color(t.text_strong)
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .child(
            div()
                .mt(px(6.))
                .text_color(t.text_dim)
                .text_size(px(12.5))
                .line_height(px(18.75))
                .child(body),
        )
        .child(div().mt(px(12.)).flex().child(button(0, cx)))
        .child(
            div()
                .flex()
                .justify_end()
                .mt(px(18.))
                .gap(px(8.))
                .child(button(1, cx))
                .child(button(2, cx)),
        );
    Some(
        div()
            .id("running-quit-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .bg(super::theme::rgba_with_alpha(t.bg, 0.68))
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(|root, _, window, cx| activate(root, 1, window, cx)))
            .child(card)
            .into_any_element(),
    )
}
