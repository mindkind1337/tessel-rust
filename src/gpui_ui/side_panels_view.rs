//! 1:1 `GPUI` views for all 7 `SidePanel` tabs:
//! - `SideTab::Dashboard` (`AgentDashboard.vue`)
//! - `SideTab::Files` (`ExplorerPanel.vue`)
//! - `SideTab::Changes` (`ScmPanel.vue` + docked `ScmHistoryPanel.vue` with `gpui::canvas` 5-color swimlanes)
//! - `SideTab::Tasks` (`TaskBoard.vue` stacked status sections)
//! - `SideTab::TaskHistory` (`TaskHistoryPanel.vue`)
//! - `SideTab::History` (`SessionHistoryPanel.vue`)
//! - `SideTab::Conversations` (`ConversationsPanel.vue`)

use super::{
    FocusInputTarget, TesselGpuiRoot,
    icons::GpuiIcon,
    theme::{GpuiThemeTokens, mono_font_family, rgba_with_alpha},
};
use crate::{
    app::gpui_bridge::{GpuiAction, GpuiSidePanelsSnapshot, GpuiWorkspaceSnapshot},
    scm_changes_panel::{ScmArea, ScmRemoteOp},
    side_panels_model::{
        ConversationWindow, DashboardGroupBy, DashboardState, SessionHistoryGroupBy,
        SessionHistoryScope, TaskHistoryFilter, TaskHistorySort, format_duration_compact,
        format_thread_as_text, history_csv,
    },
    side_panels_ui::SidePanelsAction,
    workspace::SideTab,
};
use gpui::{
    AnyElement, AppContext, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    Rgba, SharedString, StatefulInteractiveElement, Styled, canvas, div, point,
    prelude::FluentBuilder as _, px,
};

fn rgb_tuple((r, g, b): (u8, u8, u8)) -> Rgba {
    gpui::rgb((u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_side_panel_tab_body(
    snapshot: &GpuiWorkspaceSnapshot,
    scm_input: &super::scm_input::Input,
    explorer_input: &super::explorer_input::Input,
    panel_query_inputs: &super::panel_query_inputs::Inputs,
    task_rename_input: &super::task_rename_input::Input,
    task_card_input: &super::task_card_input::Inputs,
    task_agent_inputs: &super::task_agent_input::Inputs,
    task_decision_inputs: &super::task_decision_input::Inputs,
    tokens: &GpuiThemeTokens,
    cx: &mut Context<TesselGpuiRoot>,
) -> AnyElement {
    let sp = &snapshot.side_panels;
    let french = snapshot.french;
    match snapshot.side_panel.tab {
        SideTab::Dashboard => render_dashboard_tab(sp, panel_query_inputs, french, tokens, cx),
        SideTab::Files => {
            render_explorer_tab(sp, explorer_input, panel_query_inputs, french, tokens, cx)
        }
        SideTab::Changes => {
            render_scm_changes_tab(sp, scm_input, panel_query_inputs, french, tokens, cx)
        }
        SideTab::Tasks => render_tasks_board_tab(
            sp,
            panel_query_inputs,
            task_rename_input,
            task_card_input,
            task_agent_inputs,
            task_decision_inputs,
            french,
            tokens,
            cx,
        ),
        SideTab::TaskHistory => render_task_history_tab(sp, panel_query_inputs, french, tokens, cx),
        // One native input entity cannot appear in two places in the same frame.
        SideTab::History if snapshot.modals.sessions_open => div().into_any_element(),
        SideTab::History => render_sessions_history_tab(sp, panel_query_inputs, french, tokens, cx),
        SideTab::Conversations => {
            render_conversations_tab(sp, panel_query_inputs, french, tokens, cx)
        }
    }
}

// ---------------------------------------------------------------------------
// 1. `SideTab::Dashboard` (`AgentDashboard.vue`)
// ---------------------------------------------------------------------------

fn render_dashboard_tab(
    sp: &GpuiSidePanelsSnapshot,
    panel_query_inputs: &super::panel_query_inputs::Inputs,
    french: bool,
    tokens: &GpuiThemeTokens,
    cx: &mut Context<TesselGpuiRoot>,
) -> AnyElement {
    let vm = &sp.dashboard_vm;
    let sleep_ids = vm.sleepable_pane_ids.clone();

    let mut filter_bar = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(4.0))
        .child(render_chip(
            "gpui-dash-filter-all",
            format!("{} ({})", if french { "Tous" } else { "All" }, vm.total),
            sp.dashboard_filter.is_none(),
            tokens,
            GpuiAction::SetDashboardFilter(None),
            cx,
        ));

    for st in DashboardState::ALL {
        let count = vm.counts.get(&st).copied().unwrap_or(0);
        if count > 0 || sp.dashboard_filter == Some(st) {
            filter_bar = filter_bar.child(render_chip(
                format!("gpui-dash-filter-{st:?}"),
                format!("{} ({count})", st.label(french)),
                sp.dashboard_filter == Some(st),
                tokens,
                GpuiAction::SetDashboardFilter(Some(st)),
                cx,
            ));
        }
    }

    let mut controls = div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(4.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(3.0))
                .child(render_chip(
                    "gpui-dash-grp-status",
                    if french { "Par état" } else { "By status" }.to_owned(),
                    sp.dashboard_group == DashboardGroupBy::Status,
                    tokens,
                    GpuiAction::SetDashboardGroup(DashboardGroupBy::Status),
                    cx,
                ))
                .child(render_chip(
                    "gpui-dash-grp-project",
                    if french { "Par projet" } else { "By project" }.to_owned(),
                    sp.dashboard_group == DashboardGroupBy::Project,
                    tokens,
                    GpuiAction::SetDashboardGroup(DashboardGroupBy::Project),
                    cx,
                )),
        );

    if !sleep_ids.is_empty() {
        let n = sleep_ids.len();
        controls = controls.child(
            div()
                .id("gpui-dash-sleep-idle")
                .px(px(6.0))
                .py(px(2.5))
                .rounded(px(tokens.radius_px - 1.0))
                .bg(tokens.surface_2)
                .border_1()
                .border_color(tokens.border)
                .text_size(px(10.5))
                .text_color(tokens.text_strong)
                .hover(|s| s.border_color(tokens.accent))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.dispatch_action(
                        GpuiAction::SidePanels(SidePanelsAction::SleepPanes(sleep_ids.clone())),
                        cx,
                    );
                }))
                .child(SharedString::from(if french {
                    format!("Mettre en veille ({n})")
                } else {
                    format!("Sleep idle ({n})")
                })),
        );
    }

    let mut list = div()
        .id("gpui-dash-scroll")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(8.0));

    if vm.groups.is_empty() {
        list = list.child(render_empty_note(
            if french {
                "Aucun agent actif."
            } else {
                "No matching agent panes."
            },
            tokens,
        ));
    } else {
        for grp in &vm.groups {
            let mut grp_col = div().flex().flex_col().gap(px(4.0)).child(
                div()
                    .text_size(px(10.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(tokens.text_dim)
                    .child(SharedString::from(grp.heading.clone())),
            );
            for item in &grp.items {
                let pane_id = item.pane_id;
                let dot = rgb_tuple(item.state.rgb());
                grp_col = grp_col.child(
                    div()
                        .id(("gpui-dash-item", pane_id))
                        .p(px(7.0))
                        .rounded(px(tokens.radius_px))
                        .bg(if item.is_focused {
                            tokens.accent_soft
                        } else {
                            tokens.surface
                        })
                        .border_1()
                        .border_color(if item.is_focused {
                            tokens.accent
                        } else {
                            tokens.border
                        })
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .hover(|s| s.bg(tokens.surface_2))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.dispatch_action(
                                GpuiAction::SidePanels(SidePanelsAction::FocusPane(pane_id)),
                                cx,
                            );
                        }))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(4.0))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .items_center()
                                        .gap(px(5.0))
                                        .child(div().w(px(7.0)).h(px(7.0)).rounded(px(3.5)).bg(dot))
                                        .child(
                                            div()
                                                .text_size(px(11.5))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(tokens.text_strong)
                                                .truncate()
                                                .child(SharedString::from(item.title.clone())),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(3.0))
                                        .child(
                                            div()
                                                .id(("gpui-dash-restart", pane_id))
                                                .w(px(18.0))
                                                .h(px(18.0))
                                                .rounded(px(3.0))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .hover(|s| s.bg(tokens.panel))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    cx.stop_propagation();
                                                    this.dispatch_action(
                                                        GpuiAction::SidePanels(
                                                            SidePanelsAction::RestartPane(pane_id),
                                                        ),
                                                        cx,
                                                    );
                                                }))
                                                .child(
                                                    GpuiIcon::RefreshCw
                                                        .render(10.5, tokens.text_dim),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .id(("gpui-dash-close", pane_id))
                                                .w(px(18.0))
                                                .h(px(18.0))
                                                .rounded(px(3.0))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .hover(|s| s.bg(tokens.panel))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    cx.stop_propagation();
                                                    this.dispatch_action(
                                                        GpuiAction::SidePanels(
                                                            SidePanelsAction::ClosePane(pane_id),
                                                        ),
                                                        cx,
                                                    );
                                                }))
                                                .child(
                                                    GpuiIcon::Close.render(10.5, tokens.text_dim),
                                                ),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(10.0))
                                .text_color(tokens.text_dim)
                                .truncate()
                                .child(SharedString::from(format!(
                                    "{} · {}",
                                    item.project_name, item.agent_kind
                                ))),
                        )
                        .when_some(item.task_line.clone(), |el, tline| {
                            el.child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(tokens.text)
                                    .truncate()
                                    .child(SharedString::from(tline)),
                            )
                        }),
                );
            }
            list = list.child(grp_col);
        }
    }

    div()
        .size_full()
        .p(px(8.0))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(panel_query_inputs.render(FocusInputTarget::DashboardQuery, french, tokens, cx))
        .child(filter_bar)
        .child(controls)
        .child(list)
        .into_any_element()
}

// ---------------------------------------------------------------------------
// 2. `SideTab::Files` (`ExplorerPanel.vue`)
// ---------------------------------------------------------------------------

fn explorer_section_toggle(
    id: &'static str,
    title: &str,
    open: bool,
    action: GpuiAction,
    tokens: &GpuiThemeTokens,
    cx: &Context<TesselGpuiRoot>,
) -> gpui::Stateful<gpui::Div> {
    let key_action = action.clone();
    div()
        .id(id)
        .debug_selector(move || id.into())
        .role(gpui::Role::Button)
        .aria_label(title.to_owned())
        .aria_expanded(open)
        .focusable()
        .tab_stop(true)
        .on_key_down(
            cx.listener(move |root, event: &gpui::KeyDownEvent, window, cx| {
                if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                    window.prevent_default();
                    cx.stop_propagation();
                    if !event.is_held {
                        root.dispatch(key_action.clone(), cx);
                    }
                }
            }),
        )
        .flex_1()
        .min_w_0()
        .truncate()
        .cursor_pointer()
        .on_click(cx.listener(move |root, _, _, cx| root.dispatch(action.clone(), cx)))
        .flex()
        .items_center()
        .gap(px(4.))
        .child(
            if open {
                GpuiIcon::ChevronDown
            } else {
                GpuiIcon::ChevronRight
            }
            .render(12., tokens.text),
        )
        .child(div().min_w_0().truncate().child(title.to_owned()))
}

fn render_open_editors(
    sp: &GpuiSidePanelsSnapshot,
    french: bool,
    tokens: &GpuiThemeTokens,
    cx: &mut Context<TesselGpuiRoot>,
) -> AnyElement {
    let title = if french {
        "Éditeurs ouverts"
    } else {
        "Open Editors"
    };
    let dirty = sp.open_editors.iter().filter(|e| e.dirty).count();
    let toggle = explorer_section_toggle(
        "open-editors-head",
        title,
        sp.open_editors_shown,
        GpuiAction::ExplorerToggleEditors,
        tokens,
        cx,
    );
    let mut header = div()
        .h(px(24.))
        .flex()
        .items_center()
        .gap(px(4.))
        .child(toggle);
    if let Some(project) = sp.editor_project {
        if dirty > 0 {
            header = header.child(format!("{dirty}")).child(render_chip(
                "open-editors-save-all",
                if french {
                    "Tout enregistrer"
                } else {
                    "Save all"
                }
                .into(),
                false,
                tokens,
                GpuiAction::ExplorerSaveAll(project),
                cx,
            ));
        }
        if sp
            .open_editors
            .iter()
            .any(|e| matches!(e.select, GpuiAction::ExplorerActivateDocument(_)))
        {
            header = header.child(render_chip(
                "open-editors-close-all",
                if french { "Tout fermer" } else { "Close all" }.into(),
                false,
                tokens,
                GpuiAction::ExplorerCloseAll(project),
                cx,
            ));
        }
    }
    let mut section = div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .text_size(px(12.))
        .text_color(tokens.text)
        .child(header);
    if sp.open_editors_shown {
        // Keep the tree row under the pointer between the preview click and the pin click.
        let reserve_preview = usize::from(!sp.open_editors.iter().any(|entry| entry.preview));
        let list_rows = (sp.open_editors.len() + reserve_preview).min(9);
        let mut list = div()
            .id("open-editors-list")
            .role(gpui::Role::ListBox)
            .aria_label(title)
            .h(px(list_rows as f32 * 22.))
            .overflow_y_scroll();
        for (index, entry) in sp.open_editors.iter().enumerate() {
            let select = entry.select.clone();
            let close = entry.close.clone();
            let middle = close.clone();
            let path = entry.path.clone();
            let (bg, fg, border) = (tokens.surface, tokens.text, tokens.border);
            let icon = if matches!(select, GpuiAction::ExplorerActivateDocument(_)) {
                super::file_icons::render(&path, tokens, tokens.text_dim).into_any_element()
            } else {
                GpuiIcon::Globe
                    .render(14., tokens.text_dim)
                    .into_any_element()
            };
            list = list.child(
                div()
                    .id(("open-editor", index))
                    .debug_selector(move || format!("open-editor-{index}"))
                    .role(gpui::Role::ListBoxOption)
                    .aria_label(entry.title.clone())
                    .aria_selected(entry.selected)
                    .h(px(22.))
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .cursor_pointer()
                    .when(entry.selected, |el| el.bg(tokens.accent_soft))
                    .hover(|s| s.bg(tokens.surface_2))
                    .tooltip(move |_, cx| {
                        cx.new(|_| super::chrome::ToolbarTooltip {
                            text: path.clone().into(),
                            bg,
                            fg,
                            border,
                        })
                        .into()
                    })
                    .on_click(cx.listener(move |root, _, _, cx| root.dispatch(select.clone(), cx)))
                    .on_mouse_up(
                        gpui::MouseButton::Middle,
                        cx.listener(move |root, _, _, cx| {
                            cx.stop_propagation();
                            root.dispatch(middle.clone(), cx);
                        }),
                    )
                    .child(
                        div()
                            .id(("open-editor-close", index))
                            .role(gpui::Role::Button)
                            .aria_label(format!(
                                "{} {}",
                                if french { "Fermer" } else { "Close" },
                                entry.title
                            ))
                            .w(px(16.))
                            .cursor_pointer()
                            .child(if entry.dirty { "●" } else { "×" })
                            .on_click(cx.listener(move |root, _, _, cx| {
                                cx.stop_propagation();
                                root.dispatch(close.clone(), cx);
                            })),
                    )
                    .child(icon)
                    .child(
                        div()
                            .truncate()
                            .when(entry.preview, |el| el.italic())
                            .child(entry.title.clone()),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(11.))
                            .text_color(tokens.text_dim)
                            .child(entry.folder.clone()),
                    ),
            );
        }
        section = section.child(list);
    }
    section.into_any_element()
}

fn explorer_sash(
    pane: crate::app::gpui_bridge::ExplorerPane,
    height: u16,
    room: std::rc::Rc<std::cell::Cell<f32>>,
    tokens: &GpuiThemeTokens,
    cx: &Context<TesselGpuiRoot>,
) -> impl IntoElement {
    let id = match pane {
        crate::app::gpui_bridge::ExplorerPane::Outline => "outline-sash",
        crate::app::gpui_bridge::ExplorerPane::Timeline => "timeline-sash",
    };
    div()
        .id(id)
        .debug_selector(move || id.into())
        .w_full()
        .h(px(4.))
        .flex_shrink_0()
        .cursor_row_resize()
        .hover(|s| s.bg(tokens.accent))
        .on_mouse_down(
            gpui::MouseButton::Left,
            cx.listener(move |root, event: &gpui::MouseDownEvent, window, cx| {
                // Leave three section headers and 66px of working room, as in Vue's paneResize.
                let max_height = (room.get() - 150.).clamp(44., 2000.) as u16;
                root.active_drag = Some(super::DragTarget::ExplorerPane {
                    pane,
                    start_y: event.position.y.into(),
                    start_height: height,
                    height,
                    max_height,
                });
                window.prevent_default();
                cx.stop_propagation();
            }),
        )
}

fn render_explorer_tab(
    sp: &GpuiSidePanelsSnapshot,
    explorer_input: &super::explorer_input::Input,
    panel_query_inputs: &super::panel_query_inputs::Inputs,
    french: bool,
    tokens: &GpuiThemeTokens,
    cx: &mut Context<TesselGpuiRoot>,
) -> AnyElement {
    let ex = &sp.explorer;
    if !ex.has_root {
        return div()
            .size_full()
            .p(px(12.0))
            .child(render_empty_note(
                if french {
                    "Ouvrez un projet pour parcourir ses fichiers."
                } else {
                    "Select a workspace project to browse files."
                },
                tokens,
            ))
            .into_any_element();
    }

    let explorer_height = std::rc::Rc::new(std::cell::Cell::new(0.));
    let toolbar = div()
        .id("explorer-project-toolbar")
        .on_hover(cx.listener(|root, hovered: &bool, _, cx| {
            root.explorer_input.header_hovered = *hovered;
            cx.notify();
        }))
        .w_full()
        .h(px(24.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .child(explorer_section_toggle(
            "explorer-folder-head",
            &ex.root_title,
            sp.folder_shown,
            GpuiAction::ExplorerToggleFolder,
            tokens,
            cx,
        ))
        .when(explorer_input.header_hovered, |bar| {
            bar.child(
                div()
                    .flex()
                    .items_center()
                    .flex_shrink_0()
                    .gap(px(3.0))
                    .child(render_chip(
                        "gpui-ex-new-file",
                        "+F".to_owned(),
                        false,
                        tokens,
                        GpuiAction::ExplorerNewItem { dir: false },
                        cx,
                    ))
                    .child(render_chip(
                        "gpui-ex-new-dir",
                        "+D".to_owned(),
                        false,
                        tokens,
                        GpuiAction::ExplorerNewItem { dir: true },
                        cx,
                    ))
                    .child(render_chip(
                        "gpui-ex-dotfiles",
                        ".*".to_owned(),
                        ex.show_dotfiles,
                        tokens,
                        GpuiAction::ExplorerToggleDotfiles,
                        cx,
                    ))
                    .child(render_chip(
                        "gpui-ex-compact",
                        "a/b".to_owned(),
                        ex.compact_folders,
                        tokens,
                        GpuiAction::ExplorerToggleCompact,
                        cx,
                    ))
                    .child(render_chip(
                        "gpui-ex-collapse",
                        if french {
                            "Tout replier"
                        } else {
                            "Collapse all"
                        }
                        .into(),
                        false,
                        tokens,
                        GpuiAction::ExplorerCollapseFolders,
                        cx,
                    ))
                    .child(
                        div()
                            .id("gpui-ex-refresh")
                            .w(px(22.0))
                            .h(px(22.0))
                            .rounded(px(tokens.radius_px - 1.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .hover(|s| s.bg(tokens.surface_2))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.dispatch_action(GpuiAction::ExplorerRefresh, cx);
                            }))
                            .child(GpuiIcon::RefreshCw.render(11.5, tokens.text_dim)),
                    ),
            )
        });

    let mut scroll = div()
        .id("gpui-explorer-scroll")
        .track_scroll(&explorer_input.tree_scroll)
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(1.5));

    let tree_focus = explorer_input
        .tree_focus
        .get_or_init(|| cx.focus_handle())
        .clone();
    if ex.filter_query.trim().is_empty() {
        let owner = ex.root_path.clone();
        let focus = tree_focus.clone();
        scroll = scroll
            .track_focus(&tree_focus)
            .tab_stop(true)
            .on_key_down(
                cx.listener(move |root, event: &gpui::KeyDownEvent, window, cx| {
                    let k = &event.keystroke;
                    if !focus.is_focused(window)
                        || k.modifiers.control
                        || k.modifiers.platform
                        || k.modifiers.alt
                        || k.modifiers.shift
                    {
                        return;
                    }
                    use eframe::egui::Key;
                    let key = match k.key.as_str() {
                        "f2" => Key::F2,
                        "delete" => Key::Delete,
                        "home" => Key::Home,
                        "end" => Key::End,
                        "up" => Key::ArrowUp,
                        "down" => Key::ArrowDown,
                        "left" => Key::ArrowLeft,
                        "right" => Key::ArrowRight,
                        "enter" => Key::Enter,
                        _ => return,
                    };
                    root.focus_input = FocusInputTarget::ExplorerTree;
                    root.dispatch_action(GpuiAction::ExplorerNavigate(owner.clone(), key), cx);
                    cx.stop_propagation();
                }),
            );
    }
    if ex.filter_query.trim().is_empty() {
        scroll = super::explorer_menu::trigger(scroll, None, true, cx);
    }
    if let Some((generation, index)) = ex.reveal {
        let token = (ex.root_path.clone(), generation, index);
        if explorer_input.last_tree_reveal.borrow().as_ref() != Some(&token) {
            explorer_input
                .tree_scroll
                .scroll_to_item(index + usize::from(!ex.error.is_empty()));
            explorer_input.last_tree_reveal.replace(Some(token));
        }
    } else {
        explorer_input.last_tree_reveal.replace(None);
    }
    if !ex.error.is_empty() {
        scroll = scroll.child(
            div()
                .p(px(6.0))
                .rounded(px(tokens.radius_px - 1.0))
                .bg(rgba_with_alpha(tokens.danger, 0.14))
                .text_size(px(11.0))
                .text_color(tokens.danger)
                .child(SharedString::from(ex.error.clone())),
        );
    }

    if ex.content_search_mode && !ex.filter_query.trim().is_empty() {
        for (idx, hit) in ex.content_hits.iter().enumerate() {
            let hit_path = hit.path.clone();
            let hit_line = hit.line;
            scroll = scroll.child(
                div()
                    .id(("gpui-ex-hit", idx as u64))
                    .px(px(6.0))
                    .py(px(4.0))
                    .rounded(px(tokens.radius_px - 1.0))
                    .bg(if hit.selected {
                        tokens.accent_soft
                    } else {
                        tokens.surface
                    })
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .hover(|s| s.bg(tokens.surface_2))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.dispatch_action(
                            GpuiAction::ExplorerOpenContentHit {
                                path: hit_path.clone(),
                                line: hit_line,
                            },
                            cx,
                        );
                    }))
                    .child(
                        div()
                            .font_family(mono_font_family())
                            .text_size(px(10.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(tokens.accent)
                            .truncate()
                            .child(SharedString::from(format!(
                                "{}:{}",
                                hit.rel_display, hit.line
                            ))),
                    )
                    .child(
                        div()
                            .font_family(mono_font_family())
                            .text_size(px(10.5))
                            .text_color(tokens.text)
                            .truncate()
                            .child(SharedString::from(hit.preview.clone())),
                    ),
            );
        }
    } else {
        for (idx, row) in ex.rows.iter().enumerate() {
            let row_key = row.key.clone();
            let row_focus = ex
                .filter_query
                .trim()
                .is_empty()
                .then(|| tree_focus.clone());
            let del_path = row.path.clone();
            let indent = (row.depth as f32) * 12.0;
            let icon = if row.dir {
                let arrow = if row.open {
                    GpuiIcon::ChevronDown
                } else {
                    GpuiIcon::ChevronRight
                };
                arrow.render(11.5, tokens.accent).into_any_element()
            } else {
                super::file_icons::render(&row.display_name, tokens, tokens.text_dim)
                    .into_any_element()
            };
            let label = if row.compact_segments.is_empty() {
                div()
                    .truncate()
                    .child(SharedString::from(row.display_name.clone()))
            } else {
                let mut crumbs = div().flex().min_w_0().overflow_hidden();
                for (segment, (name, key)) in row.compact_segments.iter().enumerate() {
                    if segment > 0 {
                        crumbs = crumbs.child("/");
                    }
                    let focus = row_focus.clone();
                    let key = key.clone();
                    crumbs = crumbs.child(
                        super::explorer_menu::trigger(
                            div().id(SharedString::from(format!(
                                "explorer-crumb-{idx}-{segment}"
                            ))),
                            Some(key.clone()),
                            true,
                            cx,
                        )
                        .debug_selector(move || format!("explorer-crumb-{idx}-{segment}"))
                        .flex_shrink_0()
                        .when(row.selected_segment == Some(segment), |el| {
                            el.text_color(tokens.accent)
                        })
                        .child(SharedString::from(name.clone()))
                        .on_click(cx.listener(
                            move |this, _, window, cx| {
                                cx.stop_propagation();
                                if let Some(handle) = &focus {
                                    this.focus_input = FocusInputTarget::ExplorerTree;
                                    window.focus(handle, cx);
                                }
                                this.dispatch_action(
                                    GpuiAction::ExplorerClickRow {
                                        key: key.clone(),
                                        pinned: false,
                                    },
                                    cx,
                                );
                            },
                        )),
                    );
                }
                crumbs
            };
            scroll = scroll.child(
                super::explorer_menu::trigger(
                    div().id(("gpui-ex-row", idx as u64)),
                    Some(row_key.clone()),
                    row.dir,
                    cx,
                )
                .group("explorer-file-row")
                .debug_selector(move || format!("explorer-file-row-{idx}"))
                .pl(px(6.0 + indent))
                .pr(px(6.0))
                .py(px(3.0))
                .rounded(px(tokens.radius_px - 1.0))
                .bg(if row.active_doc || row.selected {
                    tokens.accent_soft
                } else {
                    gpui::rgba(0x0000_0000)
                })
                .flex()
                .items_center()
                .justify_between()
                .gap(px(4.0))
                .hover(|s| s.bg(tokens.surface_2))
                .on_click(
                    cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                        if let Some(focus) = &row_focus {
                            this.focus_input = FocusInputTarget::ExplorerTree;
                            window.focus(focus, cx);
                        }
                        this.dispatch_action(
                            GpuiAction::ExplorerClickRow {
                                key: row_key.clone(),
                                pinned: event.click_count() == 2,
                            },
                            cx,
                        );
                    }),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .child(icon)
                        .child(label.text_size(px(11.5)).text_color(if row.active_doc {
                            tokens.text_strong
                        } else {
                            tokens.text
                        })),
                )
                .child(
                    div()
                        .id(("gpui-ex-del", idx as u64))
                        .invisible()
                        .group_hover("explorer-file-row", |s| s.visible())
                        .w(px(18.0))
                        .h(px(18.0))
                        .rounded(px(3.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .hover(|s| s.bg(tokens.surface))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.dispatch_action(
                                GpuiAction::ExplorerDeletePath {
                                    path: del_path.clone(),
                                    permanent: false,
                                },
                                cx,
                            );
                        }))
                        .child(GpuiIcon::Trash2.render(10.0, tokens.text_dim)),
                ),
            );
        }
    }

    let searching = !ex.filter_query.trim().is_empty();
    let count = if ex.content_search_mode && searching {
        ex.content_hits.len()
    } else {
        ex.rows.len()
    };
    if let Some(note) = &ex.download_notice {
        scroll = scroll.child(
            div()
                .px(px(6.))
                .text_size(px(11.))
                .text_color(tokens.text_dim)
                .child(note.clone()),
        );
    }
    if ex.truncated {
        let message = if !searching {
            if french {
                "Certains fichiers ne sont pas affichés : limite atteinte.".to_owned()
            } else {
                "Some files are not shown: limit reached.".to_owned()
            }
        } else if count == 0 {
            if french {
                "La recherche s'est arrêtée avant la fin : limite atteinte.".to_owned()
            } else {
                "The search stopped early: limit reached.".to_owned()
            }
        } else if french {
            if count == 1 {
                "Seul le premier résultat est affiché. Précisez la recherche.".to_owned()
            } else {
                format!(
                    "Seuls les {count} premiers résultats sont affichés. Précisez la recherche."
                )
            }
        } else if count == 1 {
            "Only the first result is shown. Type more to narrow the search.".to_owned()
        } else {
            format!("Only the first {count} results are shown. Type more to narrow the search.")
        };
        scroll = scroll.child(
            div()
                .px(px(6.))
                .py(px(3.))
                .text_size(px(11.))
                .text_color(tokens.warn)
                .child(message),
        );
    }
    if ex.loading && count == 0 {
        scroll = scroll.child(
            div()
                .px(px(6.))
                .py(px(3.))
                .text_size(px(11.))
                .text_color(tokens.text_dim)
                .child(match (searching, french) {
                    (true, true) => "Recherche…",
                    (true, false) => "Searching…",
                    (false, true) => "Chargement…",
                    (false, false) => "Loading…",
                }),
        );
    }

    let mut heading = div().flex().items_center().child(render_chip(
        "explorer-outline-toggle",
        if french { "Plan" } else { "Outline" }.into(),
        sp.outline_open,
        tokens,
        GpuiAction::OutlineToggle,
        cx,
    ));
    if sp.outline_open
        && let Some((id, tree)) = &sp.outline
    {
        let expand = crate::outline_tree::all_collapsed(tree, &sp.outline_folds);
        heading = heading.child(render_chip(
            "explorer-outline-fold-all",
            crate::json_outline_panel::fold_all_label(expand, french).into(),
            false,
            tokens,
            GpuiAction::OutlineRow(
                *id,
                tree.clone(),
                crate::app::gpui_bridge::OutlineRowAction::SetAllFolds { expand },
            ),
            cx,
        ));
    }
    if sp.outline_open {
        let mut options = div().relative().child(render_chip(
            "outline-options",
            "⋯".into(),
            sp.outline_options_open,
            tokens,
            GpuiAction::OutlineOptions(!sp.outline_options_open),
            cx,
        ));
        if sp.outline_options_open {
            let mut menu = div()
                .id("outline-action-menu")
                .flex()
                .flex_col()
                .p(px(4.))
                .w(px(180.))
                .bg(tokens.surface)
                .border_1()
                .border_color(tokens.border)
                .rounded(px(4.))
                .shadow_lg()
                .occlude()
                .on_mouse_down_out(cx.listener(|root, _: &gpui::MouseDownEvent, _, cx| {
                    root.dispatch_action(GpuiAction::OutlineOptions(false), cx);
                }));
            menu = menu.child(render_chip(
                "outline-follow",
                if french {
                    "Suivre le curseur"
                } else {
                    "Follow Cursor"
                }
                .into(),
                sp.outline_follow_cursor,
                tokens,
                GpuiAction::OutlineFollow(!sp.outline_follow_cursor),
                cx,
            ));
            menu = menu.child(render_chip(
                "outline-filter-mode",
                if french {
                    "Filtrer à la frappe"
                } else {
                    "Filter on Type"
                }
                .into(),
                sp.outline_filter_on_type,
                tokens,
                GpuiAction::OutlineFilterMode(!sp.outline_filter_on_type),
                cx,
            ));
            for (sort, en, fr) in crate::json_outline_panel::SORT_OPTIONS {
                menu = menu.child(render_chip(
                    en,
                    if french { fr } else { en }.into(),
                    sp.outline_sort == sort,
                    tokens,
                    GpuiAction::OutlineSort(sort),
                    cx,
                ));
            }
            options = options.child(
                gpui::deferred(
                    gpui::anchored()
                        .offset(point(px(0.), px(20.)))
                        .snap_to_window_with_margin(px(4.))
                        .child(menu),
                )
                .priority(2),
            );
        }
        heading = heading.child(options);
    }
    let mut outline = div()
        .flex()
        .flex_col()
        .when(!sp.folder_shown && sp.outline_open, |el| {
            el.flex_1().min_h_0()
        })
        .when(sp.folder_shown && sp.outline_open, |el| {
            el.h(px(f32::from(sp.outline_height) + 28.))
                .min_h(px(28.))
                .child(explorer_sash(
                    crate::app::gpui_bridge::ExplorerPane::Outline,
                    sp.outline_height,
                    explorer_height.clone(),
                    tokens,
                    cx,
                ))
        })
        .child(heading);
    if sp.outline_open {
        let mut reveal_index = None;
        let mut body = div()
            .id("explorer-outline-scroll")
            .role(gpui::Role::Tree)
            .aria_label(if french { "Plan" } else { "Outline" })
            .track_scroll(&explorer_input.outline_scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col();
        if let Some((id, tree)) = &sp.outline {
            let owner = *id;
            let focus = explorer_input
                .outline_focus
                .get_or_init(|| cx.focus_handle())
                .clone();
            body = body.track_focus(&focus).on_key_down(cx.listener(
                move |root, event: &gpui::KeyDownEvent, _, cx| {
                    let k = &event.keystroke;
                    if k.modifiers.control
                        || k.modifiers.platform
                        || k.modifiers.alt
                        || root.app.outline_document_id() != Some(owner)
                    {
                        return;
                    }
                    use eframe::egui::Key;
                    let key = match k.key.as_str() {
                        "down" => Some(Key::ArrowDown),
                        "up" => Some(Key::ArrowUp),
                        "left" => Some(Key::ArrowLeft),
                        "right" => Some(Key::ArrowRight),
                        "home" => Some(Key::Home),
                        "end" => Some(Key::End),
                        "enter" => Some(Key::Enter),
                        _ => None,
                    };
                    if let Some(key) = key {
                        root.dispatch_action(GpuiAction::OutlineNavigate(owner, key), cx);
                    } else if k.key == "escape" {
                        root.dispatch_action(GpuiAction::OutlineCloseQuery(owner), cx);
                    } else if let Some(seed) = k
                        .key_char
                        .as_deref()
                        .or(Some(k.key.as_str()))
                        .filter(|s| s.chars().count() == 1 && !s.trim().is_empty())
                    {
                        root.focus_input = FocusInputTarget::OutlineQuery;
                        root.dispatch_action(
                            GpuiAction::OutlineStartQuery(owner, seed.to_owned()),
                            cx,
                        );
                    } else {
                        return;
                    }
                    cx.stop_propagation();
                },
            ));
            let query = sp.outline_query.as_deref().unwrap_or_default().trim();
            let rows = crate::outline_tree::visible_rows(
                tree,
                &sp.outline_folds,
                query,
                !sp.outline_filter_on_type,
            );
            if sp.outline_query.is_some() {
                outline = outline.child(panel_query_inputs.render_with_hint(
                    FocusInputTarget::OutlineQuery,
                    french,
                    sp.outline_filter_on_type.then_some(if french {
                        "Taper pour filtrer"
                    } else {
                        "Type to filter"
                    }),
                    tokens,
                    cx,
                ));
                if !query.is_empty() && !rows.iter().any(|entry| !entry.row.matches.is_empty()) {
                    outline = outline.child(
                        div()
                            .id("outline-no-results")
                            .debug_selector(|| "outline-no-results".into())
                            .child(if french {
                                "Aucun résultat trouvé."
                            } else {
                                "No results found."
                            }),
                    );
                }
            }
            for (index, entry) in rows.into_iter().enumerate() {
                let symbol = entry.symbol;
                let depth = entry.row.depth;
                let selected = sp.outline_selected.as_ref() == Some(&symbol.key);
                if selected
                    && sp.outline_scroll_generation != 0
                    && explorer_input
                        .last_outline_scroll
                        .replace(Some((*id, sp.outline_scroll_generation)))
                        != Some((*id, sp.outline_scroll_generation))
                {
                    reveal_index = Some(index);
                }
                let range = symbol.selection_range.unwrap_or(symbol.range);
                use crate::app::gpui_bridge::OutlineRowAction;
                let open = entry.row.open;
                let (icon, kind) = super::outline_icons::symbol(symbol.kind, french, tokens.text);
                let title = format!("{} ({kind})", symbol.name);
                let (bg, fg, border) = (tokens.surface, tokens.text, tokens.border);
                let row_id = format!("outline-symbol-{}", symbol.key);
                let mut row = div()
                    .id(SharedString::from(row_id.clone()))
                    .debug_selector(move || row_id.clone())
                    .role(gpui::Role::TreeItem)
                    .aria_label(title.clone())
                    .aria_selected(selected)
                    .when(!symbol.children.is_empty(), |el| el.aria_expanded(open))
                    .tooltip(move |_, cx| {
                        cx.new(|_| super::chrome::ToolbarTooltip {
                            text: title.clone().into(),
                            bg,
                            fg,
                            border,
                        })
                        .into()
                    })
                    .when(selected, |row| row.bg(tokens.accent_soft))
                    .pl(px(crate::explorer_scm_model::row_padding(depth)))
                    .h(px(crate::explorer_scm_model::EXPLORER_ROW_HEIGHT))
                    .flex_shrink_0()
                    .flex()
                    .items_center();
                let mut twistie = div().w(px(16.)).flex_shrink_0();
                if !symbol.children.is_empty() {
                    let action = OutlineRowAction::Fold(symbol.key.clone());
                    let owner = *id;
                    let tree = tree.clone();
                    let key = format!("outline-fold-{}", symbol.key);
                    twistie = twistie.child(
                        div()
                            .id(SharedString::from(key.clone()))
                            .debug_selector(move || key.clone())
                            .cursor_pointer()
                            .on_click(cx.listener(move |root, _, _, cx| {
                                cx.stop_propagation();
                                root.dispatch_action(
                                    GpuiAction::OutlineRow(owner, tree.clone(), action.clone()),
                                    cx,
                                );
                            }))
                            .child(if open { "▾" } else { "▸" }),
                    );
                }
                row = row.child(twistie).child(icon);
                let row_key = symbol.key.clone();
                let selection_key = row_key.clone();
                let full_range = symbol.range;
                let id = *id;
                let snapshot = tree.clone();
                let row_focus = focus.clone();
                let hits = crate::outline_tree::highlight_ranges(&symbol.name, &entry.row.matches);
                let label = gpui::StyledText::new(SharedString::from(symbol.name.clone()))
                    .with_highlights(hits.into_iter().map(|span| {
                        (
                            span,
                            gpui::HighlightStyle {
                                color: Some(gpui::rgb_to_hsla(tokens.accent)),
                                ..Default::default()
                            },
                        )
                    }));
                row = row
                    .cursor_pointer()
                    .child(
                        div()
                            .id(SharedString::from(format!("outline-name-{}", symbol.key)))
                            .debug_selector(move || format!("outline-name-{row_key}"))
                            .ml(px(4.))
                            .when(symbol.deprecated, |el| el.line_through())
                            .child(label),
                    )
                    .when(!symbol.detail.is_empty(), |el| {
                        el.child(
                            div()
                                .ml(px(6.))
                                .text_color(tokens.text_dim)
                                .truncate()
                                .child(symbol.detail.clone()),
                        )
                    })
                    .on_click(
                        cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                            let select = event.click_count() == 2;
                            if !select {
                                this.focus_input = FocusInputTarget::OutlineTree;
                                window.focus(&row_focus, cx);
                            }
                            let target = if select { full_range } else { range };
                            this.dispatch_action(
                                GpuiAction::OutlineRow(
                                    id,
                                    snapshot.clone(),
                                    OutlineRowAction::Reveal(selection_key.clone(), target, select),
                                ),
                                cx,
                            );
                        }),
                    );
                body = body.child(row);
            }
            if tree.is_empty() {
                body = body.child(sp.outline_placeholder);
            }
        } else {
            body = body.child(if french {
                "L’éditeur actif ne fournit pas de plan."
            } else {
                "The active editor cannot provide outline information."
            });
        }
        outline = outline.relative().child(body);
        if let Some(index) = reveal_index {
            let scroll = explorer_input.outline_scroll.clone();
            // Children have their new bounds after prepaint, including newly unfolded rows.
            outline = outline.child(
                canvas(
                    |_, _, _| {},
                    move |_, (), window, _| {
                        let Some(row) = scroll.bounds_for_item(index) else {
                            return;
                        };
                        let viewport = scroll.bounds();
                        let offset = scroll.offset();
                        if row.top() + offset.y < viewport.top()
                            || row.bottom() + offset.y > viewport.bottom()
                        {
                            scroll
                                .set_offset(point(offset.x, viewport.center().y - row.center().y));
                            window.refresh();
                        }
                    },
                )
                .absolute()
                .size_full(),
            );
        }
    }

    let measure = explorer_height.clone();
    div()
        .relative()
        .child(
            canvas(
                move |bounds, _, _| measure.set(f32::from(bounds.size.height)),
                |_, (), _, _| {},
            )
            .absolute()
            .size_full(),
        )
        .size_full()
        .p(px(8.0))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(explorer_input.render(ex.content_search_mode, french, tokens, cx))
        .child(
            div()
                .flex()
                .gap(px(4.))
                .child(render_chip(
                    "gpui-ex-names",
                    if french { "Noms" } else { "Names" }.into(),
                    !ex.content_search_mode,
                    tokens,
                    GpuiAction::ExplorerSetSearchMode(false),
                    cx,
                ))
                .child(render_chip(
                    "gpui-ex-content",
                    if french { "Contenu" } else { "Content" }.into(),
                    ex.content_search_mode,
                    tokens,
                    GpuiAction::ExplorerSetSearchMode(true),
                    cx,
                )),
        )
        .child(render_open_editors(sp, french, tokens, cx))
        .child(toolbar)
        .when(sp.folder_shown, |el| el.child(scroll))
        .children(
            explorer_input
                .menu
                .as_ref()
                .filter(|_| sp.folder_shown)
                .map(|menu| {
                    menu.render(
                        french,
                        sp.explorer_editable,
                        sp.explorer_can_insert,
                        ex,
                        tokens,
                        cx,
                    )
                }),
        )
        .child(outline)
        .child(render_timeline(
            sp,
            explorer_input,
            explorer_height,
            french,
            tokens,
            cx,
        ))
        .into_any_element()
}

// ---------------------------------------------------------------------------
// 3. `SideTab::Changes` (`ScmPanel.vue` + `ScmHistoryPanel.vue` Swimlanes)
// ---------------------------------------------------------------------------

fn render_scm_changes_tab(
    sp: &GpuiSidePanelsSnapshot,
    scm_input: &super::scm_input::Input,
    panel_query_inputs: &super::panel_query_inputs::Inputs,
    french: bool,
    tokens: &GpuiThemeTokens,
    cx: &mut Context<TesselGpuiRoot>,
) -> AnyElement {
    scm_input.navigation.borrow_mut().begin(sp.scm_generation);
    let query = sp.scm_filter.trim().to_lowercase();
    let matches = |path: &str| path.to_lowercase().contains(&query);
    let branch_lbl = sp.scm_branch.clone().unwrap_or_else(|| "HEAD".to_owned());

    let top_bar = div()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(4.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(5.0))
                .child(GpuiIcon::GitBranch.render(12.5, tokens.accent))
                .child(
                    div()
                        .font_family(mono_font_family())
                        .text_size(px(11.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(tokens.text_strong)
                        .child(SharedString::from(branch_lbl)),
                )
                .when(sp.scm_ahead > 0 || sp.scm_behind > 0, |el| {
                    el.child(
                        div()
                            .font_family(mono_font_family())
                            .text_size(px(10.5))
                            .text_color(tokens.text_dim)
                            .child(SharedString::from(format!(
                                "↑{} ↓{}",
                                sp.scm_ahead, sp.scm_behind
                            ))),
                    )
                }),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(3.0))
                .when(!sp.scm_remote, |el| {
                    el.child(render_scm_chip(
                        "gpui-scm-fetch",
                        "Fetch".to_owned(),
                        false,
                        tokens,
                        GpuiAction::ScmRemoteOp(ScmRemoteOp::Fetch),
                        &scm_input.navigation,
                        cx,
                    ))
                    .child(render_scm_chip(
                        "gpui-scm-pull",
                        "Pull".to_owned(),
                        false,
                        tokens,
                        GpuiAction::ScmRemoteOp(ScmRemoteOp::Pull),
                        &scm_input.navigation,
                        cx,
                    ))
                    .child(render_scm_chip(
                        "gpui-scm-push",
                        "Push".to_owned(),
                        false,
                        tokens,
                        GpuiAction::ScmRemoteOp(ScmRemoteOp::Push),
                        &scm_input.navigation,
                        cx,
                    ))
                    .child(render_scm_chip(
                        "gpui-scm-notes",
                        "Notes".to_owned(),
                        false,
                        tokens,
                        GpuiAction::OpenNotesModal,
                        &scm_input.navigation,
                        cx,
                    ))
                    .child(render_scm_chip(
                        "gpui-scm-review",
                        "Review".to_owned(),
                        false,
                        tokens,
                        GpuiAction::OpenReviewModal,
                        &scm_input.navigation,
                        cx,
                    ))
                })
                .child(
                    div()
                        .id("gpui-scm-refresh")
                        .when(true, |el| {
                            super::scm_navigation::action_button(
                                el,
                                &scm_input.navigation,
                                "gpui-scm-refresh".into(),
                                GpuiAction::ScmRefresh,
                                cx,
                            )
                        })
                        .focus(|style| style.bg(tokens.accent_soft))
                        .debug_selector(|| "gpui-scm-refresh".into())
                        .w(px(22.0))
                        .h(px(22.0))
                        .rounded(px(tokens.radius_px - 1.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .hover(|s| s.bg(tokens.surface_2))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.dispatch_action(GpuiAction::ScmRefresh, cx);
                        }))
                        .child(GpuiIcon::RefreshCw.render(11.5, tokens.text_dim)),
                ),
        );

    let commit_row = scm_input.render(
        sp.scm_commit_busy,
        !sp.scm_busy
            && sp
                .scm_entries
                .iter()
                .any(|e| e.area == ScmArea::Staged && !e.is_conflict()),
        french,
        tokens,
        cx,
    );

    let mut changes_scroll = div()
        .id("gpui-scm-changes-scroll")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(6.0));

    if let Some(err) = &sp.scm_error {
        changes_scroll = changes_scroll.child(
            div()
                .p(px(6.0))
                .rounded(px(tokens.radius_px - 1.0))
                .bg(rgba_with_alpha(tokens.danger, 0.14))
                .text_size(px(11.0))
                .text_color(tokens.danger)
                .child(SharedString::from(err.clone())),
        );
    }

    let filtered: Vec<_> = sp
        .scm_entries
        .iter()
        .filter(|e| matches(&e.path))
        .cloned()
        .collect();
    for section in
        crate::scm_changes_panel::build_display_sections(&filtered, sp.scm_group_order, "")
    {
        use crate::explorer_scm_model::ScmSectionKind;
        let area = section.area;
        let (heading_en, heading_fr) = match section.kind {
            ScmSectionKind::Conflicts => ("CONFLICTS", "CONFLITS"),
            ScmSectionKind::Staged => ("STAGED", "INDEXÉS"),
            ScmSectionKind::Unstaged => ("CHANGES", "MODIFIÉS"),
            ScmSectionKind::Untracked => ("UNTRACKED", "NON SUIVIS"),
        };
        let entries = &section.items;
        if entries.is_empty() {
            continue;
        }
        let generation = sp.scm_generation;
        let can_toggle = |entry: &crate::scm_changes_panel::ScmEntry| {
            if area == ScmArea::Staged {
                entry.can_unstage()
            } else {
                entry.can_stage()
            }
        };
        let all_paths: Vec<String> = entries
            .iter()
            .filter(|e| can_toggle(e))
            .map(|e| e.path.clone())
            .collect();
        let show_bulk =
            !sp.scm_busy && sp.scm_status_complete && query.is_empty() && !all_paths.is_empty();
        let bulk_action = GpuiAction::ScmChangeIndex {
            generation,
            paths: all_paths,
            unstage: area == ScmArea::Staged,
        };
        let bulk_lbl = if area == ScmArea::Staged {
            if french {
                "Tout désindexer"
            } else {
                "Unstage all"
            }
        } else if french {
            "Tout indexer"
        } else {
            "Stage all"
        };

        let kind = section.kind;
        let collapsed = sp.scm_collapsed_sections.contains(&kind);
        let selector = format!("scm-section-{kind:?}");
        let mut sec = div().flex().flex_col().gap(px(2.0)).child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .id(SharedString::from(selector.clone()))
                        .when(true, |el| {
                            super::scm_navigation::row(
                                el,
                                &scm_input.navigation,
                                selector.clone(),
                                None,
                                true,
                                GpuiAction::ScmToggleSection { generation, kind },
                                cx,
                            )
                        })
                        .focus(|style| style.bg(tokens.accent_soft))
                        .debug_selector(move || selector.clone())
                        .cursor_pointer()
                        .on_click(cx.listener(move |root, _, _, cx| {
                            root.dispatch_action(
                                GpuiAction::ScmToggleSection { generation, kind },
                                cx,
                            )
                        }))
                        .text_size(px(10.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(tokens.text_dim)
                        .child(SharedString::from(format!(
                            "{} {} ({})",
                            if collapsed { "▸" } else { "▾" },
                            if french { heading_fr } else { heading_en },
                            entries.len()
                        ))),
                )
                .when(show_bulk, |el| {
                    el.child(render_scm_chip(
                        format!("gpui-scm-bulk-{:?}", section.kind),
                        bulk_lbl.to_owned(),
                        false,
                        tokens,
                        bulk_action,
                        &scm_input.navigation,
                        cx,
                    ))
                }),
        );

        if collapsed {
            changes_scroll = changes_scroll.child(sec);
            continue;
        }
        for row in crate::scm_changes_panel::build_section_rows(
            &section,
            sp.scm_view_mode,
            &sp.scm_collapsed_dirs,
        ) {
            use crate::scm_changes_panel::FlatRow;
            let (entry, name, hint, depth, row_key) = match row {
                FlatRow::File {
                    entry,
                    name,
                    dir_hint,
                    depth,
                    key,
                    ..
                } => (entry, name, dir_hint, depth, key),
                FlatRow::Directory {
                    key,
                    name,
                    depth,
                    file_count,
                    expanded,
                    stage_paths,
                    unstage_paths,
                    discard_paths,
                    ..
                } => {
                    use crate::app::gpui_bridge::ScmDirectoryAction;
                    let selector = format!("scm-worktree-dir-{key}");
                    let fold_key = key.clone();
                    let enabled = !sp.scm_busy && sp.scm_status_complete && query.is_empty();
                    let mut controls = div().flex().items_center().gap(px(3.));
                    for (action, available, label) in [
                        (
                            ScmDirectoryAction::Discard,
                            !sp.scm_remote && !discard_paths.is_empty(),
                            if french { "Abandonner" } else { "Discard" },
                        ),
                        (
                            ScmDirectoryAction::Stage,
                            !stage_paths.is_empty(),
                            if french { "Indexer" } else { "Stage" },
                        ),
                        (
                            ScmDirectoryAction::Unstage,
                            !unstage_paths.is_empty(),
                            if french { "Désindexer" } else { "Unstage" },
                        ),
                    ] {
                        if enabled && available {
                            controls = controls.child(render_scm_chip(
                                format!("scm-dir-{action:?}-{key}"),
                                label.into(),
                                false,
                                tokens,
                                GpuiAction::ScmDirectory {
                                    generation,
                                    key: key.clone(),
                                    action,
                                },
                                &scm_input.navigation,
                                cx,
                            ));
                        }
                    }
                    sec = sec.child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .id(SharedString::from(selector.clone()))
                                    .when(true, |el| {
                                        super::scm_navigation::row(
                                            el,
                                            &scm_input.navigation,
                                            selector.clone(),
                                            Some(expanded),
                                            false,
                                            GpuiAction::ScmToggleDirectory {
                                                generation,
                                                key: key.clone(),
                                            },
                                            cx,
                                        )
                                    })
                                    .focus(|style| style.bg(tokens.accent_soft))
                                    .debug_selector(move || selector.clone())
                                    .cursor_pointer()
                                    .pl(px(8. + depth as f32 * 12.))
                                    .py(px(4.))
                                    .text_size(px(11.))
                                    .text_color(tokens.text)
                                    .on_click(cx.listener(move |root, _, _, cx| {
                                        root.dispatch_action(
                                            GpuiAction::ScmToggleDirectory {
                                                generation,
                                                key: fold_key.clone(),
                                            },
                                            cx,
                                        )
                                    }))
                                    .child(SharedString::from(format!(
                                        "{} {name} ({file_count})",
                                        if expanded { "▾" } else { "▸" }
                                    ))),
                            )
                            .child(controls),
                    );
                    continue;
                }
            };
            let path = entry.path.clone();
            let old_path = entry.old_path.clone();
            let stage_path = path.clone();
            let discard_path = path.clone();
            let entry_area = entry.area;
            let st_code = entry.status.code();

            sec = sec.child(
                div()
                    .id(SharedString::from(row_key.clone()))
                    .when(true, |el| {
                        super::scm_navigation::row(
                            el,
                            &scm_input.navigation,
                            row_key.clone(),
                            None,
                            false,
                            GpuiAction::ScmOpenDiff {
                                area: entry_area,
                                path: path.clone(),
                                old_path: old_path.clone(),
                                pinned: false,
                            },
                            cx,
                        )
                    })
                    .focus(|style| style.bg(tokens.accent_soft))
                    .debug_selector(move || format!("scm-worktree-{row_key}"))
                    .pl(px(20. + depth as f32 * 12.))
                    .pr(px(6.0))
                    .py(px(3.5))
                    .rounded(px(tokens.radius_px - 1.0))
                    .bg(tokens.surface)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(4.0))
                    .hover(|s| s.bg(tokens.surface_2))
                    .on_click(cx.listener(move |this, event: &gpui::ClickEvent, _, cx| {
                        this.dispatch_action(
                            GpuiAction::ScmOpenDiff {
                                area: entry_area,
                                path: path.clone(),
                                old_path: old_path.clone(),
                                pinned: event.click_count() == 2,
                            },
                            cx,
                        );
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .font_family(mono_font_family())
                                    .text_size(px(10.5))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(tokens.accent)
                                    .child(super::file_icons::render(
                                        &entry.path,
                                        tokens,
                                        tokens.text_dim,
                                    ))
                                    .child(st_code),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .font_family(mono_font_family())
                                    .text_size(px(11.0))
                                    .text_color(tokens.text_strong)
                                    .truncate()
                                    .child(SharedString::from(name))
                                    .when_some(hint, |el, hint| {
                                        el.child(
                                            div()
                                                .text_color(tokens.text_dim)
                                                .text_size(px(10.))
                                                .child(SharedString::from(hint)),
                                        )
                                    }),
                            ),
                    )
                    .when(!sp.scm_busy, |el| {
                        el.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(3.0))
                                .when(!sp.scm_remote && entry_area != ScmArea::Staged, |el| {
                                    el.child(
                                        div()
                                            .id(SharedString::from(format!(
                                                "gpui-scm-discard-{entry_area:?}-{}",
                                                entry.path
                                            )))
                                            .when(true, |el| {
                                                super::scm_navigation::action_button(
                                                    el,
                                                    &scm_input.navigation,
                                                    format!(
                                                        "gpui-scm-discard-{entry_area:?}-{}",
                                                        entry.path
                                                    ),
                                                    GpuiAction::ScmRequestDiscard {
                                                        generation,
                                                        area: entry_area,
                                                        paths: vec![discard_path.clone()],
                                                    },
                                                    cx,
                                                )
                                            })
                                            .focus(|style| style.bg(tokens.accent_soft))
                                            .px(px(5.0))
                                            .py(px(1.0))
                                            .rounded(px(3.0))
                                            .bg(tokens.surface_2)
                                            .text_size(px(10.5))
                                            .text_color(tokens.danger)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.dispatch_action(
                                                    GpuiAction::ScmRequestDiscard {
                                                        generation,
                                                        area: entry_area,
                                                        paths: vec![discard_path.clone()],
                                                    },
                                                    cx,
                                                );
                                            }))
                                            .child("↺"),
                                    )
                                })
                                .when(can_toggle(entry), |el| {
                                    el.child(
                                        div()
                                            .id(SharedString::from(format!(
                                                "gpui-scm-toggle-{entry_area:?}-{}",
                                                entry.path
                                            )))
                                            .when(true, |el| {
                                                super::scm_navigation::action_button(
                                                    el,
                                                    &scm_input.navigation,
                                                    format!(
                                                        "gpui-scm-toggle-{entry_area:?}-{}",
                                                        entry.path
                                                    ),
                                                    GpuiAction::ScmChangeIndex {
                                                        generation,
                                                        paths: vec![stage_path.clone()],
                                                        unstage: entry_area == ScmArea::Staged,
                                                    },
                                                    cx,
                                                )
                                            })
                                            .focus(|style| style.bg(tokens.accent_soft))
                                            .px(px(5.0))
                                            .py(px(1.0))
                                            .rounded(px(3.0))
                                            .bg(tokens.surface_2)
                                            .text_size(px(10.5))
                                            .text_color(tokens.text_strong)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                cx.stop_propagation();
                                                let act = GpuiAction::ScmChangeIndex {
                                                    generation,
                                                    paths: vec![stage_path.clone()],
                                                    unstage: entry_area == ScmArea::Staged,
                                                };
                                                this.dispatch_action(act, cx);
                                            }))
                                            .child(if entry_area == ScmArea::Staged {
                                                "−"
                                            } else {
                                                "+"
                                            }),
                                    )
                                }),
                        )
                    }),
            );
        }
        changes_scroll = changes_scroll.child(sec);
    }

    if let Some(section) = &sp.scm_comparison_files
        && !section.filtered(&query).is_empty()
    {
        let generation = section.generation;
        let (bg, fg, border) = (tokens.surface, tokens.text, tokens.border);
        let heading = format!(
            "{} {} ({})",
            if section.collapsed { "▸" } else { "▾" },
            if french {
                "Commités sur la branche"
            } else {
                "Committed on Branch"
            },
            section.filtered(&query).len()
        );
        let mut committed = div().flex().flex_col().gap(px(2.0)).child(
            div()
                .id("scm-branch-toggle")
                .when(true, |el| {
                    super::scm_navigation::row(
                        el,
                        &scm_input.navigation,
                        "scm-branch-toggle".into(),
                        None,
                        true,
                        GpuiAction::ScmToggleBranch(generation),
                        cx,
                    )
                })
                .focus(|style| style.bg(tokens.accent_soft))
                .debug_selector(|| "scm-branch-toggle".into())
                .py(px(4.0))
                .text_size(px(10.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(tokens.text_dim)
                .on_click(cx.listener(move |root, _, _, cx| {
                    root.dispatch_action(GpuiAction::ScmToggleBranch(generation), cx)
                }))
                .child(SharedString::from(heading)),
        );
        if !section.collapsed {
            for row in section.rows(sp.scm_view_mode, &query) {
                use crate::scm_changes_panel::CommittedRow;
                let (index, name, hint, depth) = match row {
                    CommittedRow::File {
                        index,
                        name,
                        hint,
                        depth,
                    } => (index, name, hint, depth),
                    CommittedRow::Directory {
                        key,
                        name,
                        depth,
                        count,
                        expanded,
                    } => {
                        let label =
                            format!("{} {name} ({count})", if expanded { "▾" } else { "▸" });
                        let selector = format!("scm-branch-dir-{key}");
                        committed = committed.child(
                            div()
                                .id(SharedString::from(selector.clone()))
                                .when(true, |el| {
                                    super::scm_navigation::row(
                                        el,
                                        &scm_input.navigation,
                                        selector.clone(),
                                        Some(expanded),
                                        false,
                                        GpuiAction::ScmToggleBranchDir {
                                            generation,
                                            key: key.clone(),
                                        },
                                        cx,
                                    )
                                })
                                .focus(|style| style.bg(tokens.accent_soft))
                                .debug_selector(move || selector.clone())
                                .pl(px(6.0 + depth as f32 * 14.0))
                                .py(px(3.5))
                                .text_size(px(11.0))
                                .text_color(tokens.text_dim)
                                .hover(|s| s.bg(tokens.surface_2))
                                .on_click(cx.listener(move |root, _, _, cx| {
                                    root.dispatch_action(
                                        GpuiAction::ScmToggleBranchDir {
                                            generation,
                                            key: key.clone(),
                                        },
                                        cx,
                                    )
                                }))
                                .child(SharedString::from(label)),
                        );
                        continue;
                    }
                };
                let file = &section.files[index];
                let path = file.path.clone();
                let tooltip = file.description();
                committed = committed.child(
                    div()
                        .id(SharedString::from(format!("scm-branch-file-{index}")))
                        .when(true, |el| {
                            super::scm_navigation::row(
                                el,
                                &scm_input.navigation,
                                format!("scm-branch-file-{generation}:{}", file.path),
                                None,
                                false,
                                GpuiAction::ScmOpenBranchDiff {
                                    generation,
                                    path: path.clone(),
                                    pinned: false,
                                },
                                cx,
                            )
                        })
                        .focus(|style| style.bg(tokens.accent_soft))
                        .debug_selector(move || format!("scm-branch-file-{index}"))
                        .pl(px(6.0 + depth as f32 * 14.0))
                        .pr(px(6.0))
                        .py(px(3.5))
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .rounded(px(tokens.radius_px - 1.0))
                        .hover(|s| s.bg(tokens.surface_2))
                        .tooltip(move |_, cx| {
                            cx.new(|_| super::chrome::ToolbarTooltip {
                                text: tooltip.clone().into(),
                                bg,
                                fg,
                                border,
                            })
                            .into()
                        })
                        .on_click(cx.listener(move |root, event: &gpui::ClickEvent, _, cx| {
                            root.dispatch_action(
                                GpuiAction::ScmOpenBranchDiff {
                                    generation,
                                    path: path.clone(),
                                    pinned: event.click_count() == 2,
                                },
                                cx,
                            )
                        }))
                        .child(super::file_icons::render(
                            &file.path,
                            tokens,
                            tokens.text_dim,
                        ))
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(tokens.accent)
                                .child(SharedString::from(file.status.clone())),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(11.0))
                                .text_color(tokens.text_strong)
                                .child(SharedString::from(name)),
                        )
                        .when_some(hint, |el, hint| {
                            el.child(
                                div()
                                    .text_size(px(10.0))
                                    .text_color(tokens.text_dim)
                                    .child(SharedString::from(hint)),
                            )
                        })
                        .child(
                            div()
                                .text_size(px(10.0))
                                .text_color(tokens.text_dim)
                                .child(SharedString::from(file.stats(french))),
                        ),
                );
            }
        }
        if section.truncated {
            committed = committed.child(render_empty_note(
                if french {
                    "Liste limitée aux 5 000 premiers fichiers."
                } else {
                    "Only the first 5,000 files are listed."
                },
                tokens,
            ));
        }
        changes_scroll = changes_scroll.child(committed);
    }

    if !query.is_empty()
        && !sp.scm_entries.iter().any(|e| matches(&e.path))
        && sp
            .scm_comparison_files
            .as_ref()
            .is_none_or(|s| s.filtered(&query).is_empty())
        && sp.scm_error.is_none()
        && !sp.scm_busy
        && !sp.scm_comparison_pending
    {
        changes_scroll = changes_scroll.child(
            div()
                .id("scm-filter-empty")
                .debug_selector(|| "scm-filter-empty".into())
                .child(render_empty_note(
                    if french {
                        "Aucun fichier modifié ne correspond au filtre."
                    } else {
                        "No changed files match the filter."
                    },
                    tokens,
                )),
        );
    }
    if query.is_empty()
        && sp.scm_entries.is_empty()
        && sp.scm_error.is_none()
        && sp.scm_comparison_files.is_none()
        && !sp.scm_comparison_pending
    {
        changes_scroll = changes_scroll.child(render_empty_note(
            if sp.scm_busy {
                if french {
                    "Chargement…"
                } else {
                    "Loading…"
                }
            } else if french {
                "Arbre de travail propre."
            } else {
                "Working tree clean."
            },
            tokens,
        ));
    }

    let commits_dock = render_scm_commits_dock(sp, scm_input, french, tokens, cx);

    let panel =
        div()
            .size_full()
            .p(px(8.0))
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(top_bar)
            .child(
                div()
                    .id("scm-view-toggle")
                    .when(true, |el| {
                        super::scm_navigation::action_button(
                            el,
                            &scm_input.navigation,
                            "scm-view-toggle".into(),
                            GpuiAction::ScmToggleView,
                            cx,
                        )
                    })
                    .focus(|style| style.bg(tokens.accent_soft))
                    .debug_selector(|| "scm-view-toggle".into())
                    .cursor_pointer()
                    .text_size(px(11.))
                    .text_color(tokens.text_dim)
                    .on_click(cx.listener(|root, _, _, cx| {
                        root.dispatch_action(GpuiAction::ScmToggleView, cx)
                    }))
                    .child(
                        if sp.scm_view_mode == crate::scm_changes_panel::ScmViewMode::Tree {
                            if french {
                                "Afficher en liste"
                            } else {
                                "Show as list"
                            }
                        } else if french {
                            "Afficher en arborescence"
                        } else {
                            "Show as tree"
                        },
                    ),
            )
            .child(if sp.scm_filter_expanded {
                panel_query_inputs.render_scm(french, tokens, &scm_input.navigation, cx)
            } else {
                div()
                    .id("scm-filter-open")
                    .when(true, |el| {
                        super::scm_navigation::action_button(
                            el,
                            &scm_input.navigation,
                            "scm-filter-open".into(),
                            GpuiAction::ScmExpandFilter,
                            cx,
                        )
                    })
                    .focus(|style| style.bg(tokens.accent_soft))
                    .debug_selector(|| "scm-filter-open".into())
                    .cursor_pointer()
                    .text_size(px(11.))
                    .text_color(tokens.text_dim)
                    .on_click(cx.listener(|root, _, _, cx| {
                        root.dispatch_action(GpuiAction::ScmExpandFilter, cx);
                        root.focus_input = FocusInputTarget::ScmFilter;
                    }))
                    .child(SharedString::from(if query.is_empty() {
                        if french {
                            "Filtrer les fichiers".to_owned()
                        } else {
                            "Filter files".to_owned()
                        }
                    } else {
                        format!(
                            "{}: {}",
                            if french { "Filtre" } else { "Filter" },
                            sp.scm_filter
                        )
                    }))
                    .into_any_element()
            })
            .when_some(sp.scm_comparison_summary.clone(), |el, summary| {
                el.child(
                    div()
                        .id("gpui-scm-comparison-summary")
                        .debug_selector(|| "gpui-scm-comparison-summary".into())
                        .text_size(px(11.0))
                        .text_color(tokens.text_dim)
                        .child(SharedString::from(summary)),
                )
            })
            .child(commit_row)
            .child(changes_scroll)
            .child(commits_dock)
            .into_any_element();
    scm_input.navigation.borrow_mut().finish();
    panel
}

fn render_scm_commits_dock(
    sp: &GpuiSidePanelsSnapshot,
    input: &super::scm_input::Input,
    french: bool,
    tokens: &GpuiThemeTokens,
    cx: &mut Context<TesselGpuiRoot>,
) -> AnyElement {
    let hover = input
        .history_hover
        .borrow_mut()
        .get_or_insert_with(|| cx.new(|_| super::commit_hover::Hover::new(sp.scm_generation)))
        .clone();
    let (bg, fg, border) = (tokens.surface, tokens.text, tokens.border);
    let header = div()
        .id("gpui-scm-commits-toggle")
        .when(true, |el| {
            super::scm_navigation::history_control(
                el,
                &input.navigation,
                "gpui-scm-commits-toggle".into(),
                GpuiAction::ScmToggleCommitsOpen,
                cx,
            )
        })
        .focus(|style| style.bg(tokens.accent_soft))
        .debug_selector(|| "scm-history-toggle".into())
        .w_full()
        .h(px(28.0))
        .pl(px(4.0))
        .pr(px(12.0))
        .rounded(px(tokens.radius_px - 1.0))
        .flex()
        .items_center()
        .gap(px(4.0))
        .hover(|s| s.bg(tokens.surface_2))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(5.0))
                .child(
                    if sp.commits_open {
                        GpuiIcon::ChevronDown
                    } else {
                        GpuiIcon::ChevronRight
                    }
                    .render(11.5, tokens.text_dim),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(tokens.text_dim)
                        .child("COMMITS"),
                ),
        )
        .child(
            div()
                .font_family(mono_font_family())
                .text_size(px(10.5))
                .text_color(tokens.text_dim)
                .child(SharedString::from(if sp.commits.loaded {
                    sp.commits.count_label()
                } else {
                    String::new()
                })),
        )
        .child(div().flex_1())
        .child(super::scm_navigation::button(
            div()
                .id("scm-history-refs-help")
                .debug_selector(|| "scm-history-refs-help".into())
                .role(gpui::Role::Button)
                .aria_label(if french {
                    "Que sont les refs ?"
                } else {
                    "What are refs?"
                })
                .aria_description(crate::side_panels_model::history_refs_help(french))
                .w(px(22.))
                .h(px(22.))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .focus(|s| s.bg(tokens.accent_soft))
                .tooltip(move |_, cx| {
                    cx.new(|_| super::chrome::ToolbarTooltip {
                        text: crate::side_panels_model::history_refs_help(french).into(),
                        bg,
                        fg,
                        border,
                    })
                    .into()
                })
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(GpuiIcon::HelpCircle.render(12., tokens.text_dim)),
            &input.navigation,
            "scm-history-refs-help".into(),
            |_, _, _| {},
            cx,
        ))
        .child(
            div()
                .id("gpui-scm-history-refresh")
                .when(true, |el| {
                    super::scm_navigation::history_control(
                        el,
                        &input.navigation,
                        "gpui-scm-history-refresh".into(),
                        GpuiAction::SidePanels(SidePanelsAction::RefreshCommits),
                        cx,
                    )
                })
                .focus(|style| style.bg(tokens.accent_soft))
                .debug_selector(|| "scm-history-refresh".into())
                .w(px(22.))
                .h(px(22.))
                .flex()
                .items_center()
                .justify_center()
                .hover(|s| s.bg(tokens.surface_2))
                .tooltip(move |_, cx| {
                    cx.new(|_| super::chrome::ToolbarTooltip {
                        text: if french {
                            "Actualiser les commits"
                        } else {
                            "Refresh commits"
                        }
                        .into(),
                        bg,
                        fg,
                        border,
                    })
                    .into()
                })
                .child(GpuiIcon::RefreshCw.render(11.5, tokens.text_dim)),
        );

    if !sp.commits_open {
        return header.into_any_element();
    }

    let mut list = div()
        .id("gpui-scm-commits-scroll")
        .debug_selector(|| "scm-history-body".into())
        .track_scroll(&input.history_scroll)
        .h(px(sp.history_body_height))
        .flex_shrink_0()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(2.0));

    if let Some(error) = &sp.history_error {
        list = list.child(
            div()
                .id("scm-history-error")
                .debug_selector(|| "scm-history-error".into())
                .text_size(px(11.))
                .text_color(tokens.danger)
                .child(error.clone())
                .child(super::scm_navigation::history_control(
                    div()
                        .id("scm-history-retry")
                        .debug_selector(|| "scm-history-retry".into())
                        .focus(|s| s.bg(tokens.accent_soft))
                        .cursor_pointer()
                        .child(if french { "Réessayer" } else { "Retry" }),
                    &input.navigation,
                    "scm-history-retry".into(),
                    GpuiAction::SidePanels(SidePanelsAction::RefreshCommits),
                    cx,
                )),
        );
    }
    if !sp.commits.loaded && sp.history_error.is_none() {
        list = list.child(
            div()
                .id("scm-history-loading")
                .debug_selector(|| "scm-history-loading".into())
                .text_size(px(11.))
                .text_color(tokens.text_dim)
                .child(if french {
                    "Chargement du graphe…"
                } else {
                    "Loading graph…"
                }),
        );
    } else if sp.commits.loaded && sp.commits.visible_rows().next().is_none() {
        list = list.child(
            div()
                .id("scm-history-empty")
                .debug_selector(|| "scm-history-empty".into())
                .text_size(px(11.))
                .text_color(tokens.text_dim)
                .child(if french {
                    "Aucun commit pour le moment."
                } else {
                    "No commits yet."
                }),
        );
    }

    if input.last_history_reveal.get() != sp.commits.focus_generation
        && let Some(selected) = &sp.commits.selected
    {
        // Following a link reloads the history with only the selected commit expanded.
        if let Some(index) = sp
            .commits
            .visible_rows()
            .position(|r| r.node.hash == *selected)
        {
            input.history_scroll.scroll_to_item(index);
            input.last_history_reveal.set(sp.commits.focus_generation);
        }
    }
    for row in sp.commits.visible_rows() {
        let hash = row.node.hash.clone();
        let expanded = sp.expanded_commits.contains(&hash);
        let graph_w = row.graph.geometry.width;
        let outside = sp
            .commits
            .outside
            .as_ref()
            .is_some_and(|outside| outside.node.hash == hash);
        let swimlane_canvas = if outside {
            div().w(px(graph_w)).h(px(24.0)).into_any_element()
        } else {
            super::guest_history_graph::graph(
                &row.graph,
                if sp.commits.selected.as_ref() == Some(&hash) {
                    tokens.accent_soft
                } else {
                    tokens.surface
                },
            )
        };

        let row_id = format!("scm-history-commit-{hash}");
        let tooltip_hash = hash.clone();
        let tooltip_owner = cx.entity().downgrade();
        let generation = sp.scm_generation;
        let theme = *tokens;
        let anchor = hover.update(cx, |state, _| state.anchor(hash.clone()));
        let measured = anchor.clone();
        let enter_hover = hover.clone();
        let click_hover = hover.clone();
        let hover_key = hash.clone();
        let factory: super::commit_hover::Factory = std::rc::Rc::new(move |cx| {
            let owner = tooltip_owner.upgrade()?;
            let current = owner.update(cx, |root, cx| {
                if !root.app.gpui_scm_navigation_current(generation) {
                    return false;
                }
                root.dispatch_action(
                    GpuiAction::SidePanels(SidePanelsAction::LoadCommitInfo(tooltip_hash.clone())),
                    cx,
                );
                true
            });
            if !current {
                return None;
            }
            Some(
                cx.new(|cx| {
                    let subscription = Some(cx.observe(&owner, |_, _, cx| cx.notify()));
                    TimelineTooltip {
                        owner: tooltip_owner.clone(),
                        target: TimelineTooltipTarget::History {
                            generation,
                            hash: tooltip_hash.clone(),
                        },
                        details: None,
                        status: None,
                        subscription,
                        fr: french,
                        tokens: theme,
                    }
                })
                .into(),
            )
        });
        list = list.child(
            div()
                .id(SharedString::from(row_id.clone()))
                .debug_selector({
                    let id = row_id.clone();
                    move || id.clone()
                })
                .when(true, |el| {
                    super::scm_navigation::history_control(
                        el,
                        &input.navigation,
                        row_id,
                        GpuiAction::SidePanels(SidePanelsAction::ToggleExpandCommit(hash.clone())),
                        cx,
                    )
                })
                .focus(|style| style.bg(tokens.accent_soft))
                .when(sp.commits.selected.as_ref() == Some(&hash), |row| {
                    row.bg(tokens.accent_soft)
                })
                .on_hover(move |inside, _, cx| {
                    enter_hover.update(cx, |state, cx| {
                        if *inside {
                            state.enter(hover_key.clone(), anchor.clone(), factory.clone(), cx);
                        } else {
                            state.leave(cx);
                        }
                    });
                })
                .on_mouse_down(gpui::MouseButton::Left, move |_, _, cx| {
                    click_hover.update(cx, |state, cx| state.dismiss(cx));
                })
                .relative()
                .child(super::commit_hover::measure(measured))
                .px(px(12.0))
                .py(px(2.0))
                .rounded(px(tokens.radius_px - 1.0))
                .flex()
                .items_center()
                .gap(px(6.0))
                .hover(|s| s.bg(tokens.surface_2))
                .child(swimlane_canvas)
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_w_0()
                        .items_center()
                        .gap(px(4.0))
                        .child(if outside {
                            div()
                                .font_family(mono_font_family())
                                .text_size(px(11.0))
                                .text_color(tokens.text_dim)
                                .child(SharedString::from(row.node.short_hash.clone()))
                                .into_any_element()
                        } else {
                            (if expanded {
                                GpuiIcon::ChevronDown
                            } else {
                                GpuiIcon::ChevronRight
                            })
                            .render(12.0, tokens.text_dim)
                            .into_any_element()
                        })
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(12.0))
                                .text_color(tokens.text)
                                .truncate()
                                .child(SharedString::from(row.node.subject.clone())),
                        ),
                )
                .child(history_ref_badges(&row.badges, &hash, tokens)),
        );

        if expanded {
            let message = if let Some(error) = sp.commit_files_errors.get(&hash) {
                Some((error.clone(), true))
            } else if sp.commit_files_loading.contains(&hash) {
                Some((
                    if french {
                        "Chargement des fichiers…"
                    } else {
                        "Loading files…"
                    }
                    .into(),
                    false,
                ))
            } else if sp.commit_files.get(&hash).is_some_and(Vec::is_empty) {
                Some((
                    if french {
                        "Aucun changement de fichier dans ce commit."
                    } else {
                        "No file changes in this commit."
                    }
                    .into(),
                    false,
                ))
            } else {
                None
            };
            if let Some((message, error)) = message {
                list = list.child(
                    div()
                        .pl(px(graph_w + 14.))
                        .text_size(px(11.))
                        .text_color(if error {
                            tokens.danger
                        } else {
                            tokens.text_dim
                        })
                        .id(SharedString::from(format!(
                            "scm-history-files-state-{hash}"
                        )))
                        .debug_selector(move || {
                            if error {
                                "scm-history-files-error"
                            } else {
                                "scm-history-files-state"
                            }
                            .into()
                        })
                        .child(message),
                );
            }
        }

        if expanded && let Some(files) = sp.commit_files.get(&hash) {
            for cf in files.iter() {
                let file_id = format!("scm-history-file-{hash}-{}", cf.path);
                list = list.child(
                    div()
                        .id(SharedString::from(file_id.clone()))
                        .debug_selector({
                            let id = file_id.clone();
                            move || id.clone()
                        })
                        .when(true, |el| {
                            super::scm_navigation::history_control(
                                el,
                                &input.navigation,
                                file_id,
                                GpuiAction::SidePanels(SidePanelsAction::OpenCommitDiff {
                                    commit_hash: hash.clone(),
                                    path: cf.path.clone(),
                                    pinned: false,
                                }),
                                cx,
                            )
                        })
                        .focus(|style| style.bg(tokens.accent_soft))
                        .pl(px(graph_w + 14.0))
                        .pr(px(6.0))
                        .py(px(2.0))
                        .rounded(px(3.0))
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .hover(|s| s.bg(tokens.surface))
                        .child(
                            div()
                                .font_family(mono_font_family())
                                .text_size(px(10.0))
                                .text_color(tokens.accent)
                                .child(SharedString::from(cf.status.clone())),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .font_family(mono_font_family())
                                .text_size(px(10.5))
                                .text_color(tokens.text)
                                .truncate()
                                .child(SharedString::from(cf.label())),
                        ),
                );
            }
        }
    }

    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(super::scm_navigation::history_resize(
            div()
                .id("scm-history-resize")
                .debug_selector(|| "scm-history-resize".into())
                .role(gpui::Role::Splitter)
                .aria_label(if french {
                    "Redimensionner les commits"
                } else {
                    "Resize commits"
                })
                .aria_orientation(gpui::Orientation::Horizontal)
                .aria_min_numeric_value(96.)
                .aria_max_numeric_value(520.)
                .aria_numeric_value(f64::from(sp.history_height.pixels()))
                .aria_numeric_value_step(16.)
                .h(px(6.))
                .w_full()
                .flex_shrink_0()
                .cursor_row_resize()
                .border_t_1()
                .border_color(tokens.border)
                .hover(|s| s.bg(tokens.accent_soft))
                .focus(|s| s.bg(tokens.accent_soft)),
            &input.navigation,
            sp.history_height,
            cx,
        ))
        .child(header)
        .child(list)
        .child(hover)
        .into_any_element()
}

// ---------------------------------------------------------------------------
// 4. `SideTab::Tasks` (`TaskBoard.vue` stacked status sections)
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn render_tasks_board_tab(
    sp: &GpuiSidePanelsSnapshot,
    panel_query_inputs: &super::panel_query_inputs::Inputs,
    task_rename_input: &super::task_rename_input::Input,
    task_card_input: &super::task_card_input::Inputs,
    task_agent_inputs: &super::task_agent_input::Inputs,
    task_decision_inputs: &super::task_decision_input::Inputs,
    french: bool,
    tokens: &GpuiThemeTokens,
    cx: &mut Context<TesselGpuiRoot>,
) -> AnyElement {
    use super::task_card_input::{Control, Drag, Ghost, control, head_control};
    use crate::native_task_board::Command;
    let Some(scope) = sp.task_board.scope else {
        return render_empty_note(
            if french {
                "Sélectionnez d’abord un projet."
            } else {
                "Select a project first."
            },
            tokens,
        );
    };
    let agents = std::sync::Arc::new(sp.task_agents.clone());
    let action = |command| GpuiAction::NativeTaskBoard { scope, command };
    let mut columns = div()
        .id("gpui-tasks-scroll")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .pt(px(6.))
        .px(px(12.))
        .pb(px(16.));
    for (column, en, fr, color) in [
        (0, "To do", "À faire", 0x8b93a1),
        (1, "Doing", "En cours", 0x6c9cff),
        (2, "Review", "À examiner", 0xf5a524),
        (3, "Done", "Terminé", 0x3ddc84),
    ] {
        let accent = gpui::rgb(color);
        let cards: Vec<_> = sp.tasks.iter().filter(|t| t.column == column).collect();
        let mut header = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .pt(px(4.))
            .px(px(2.))
            .pb(px(8.))
            .child(div().w(px(8.)).h(px(8.)).rounded(px(4.)).bg(accent))
            .child(
                div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(tokens.text_strong)
                    .child(if french { fr } else { en }),
            )
            .child(
                div()
                    .min_w(px(18.))
                    .px(px(6.))
                    .rounded(px(9.))
                    .bg(tokens.surface_3)
                    .line_height(px(17.))
                    .text_center()
                    .text_size(px(10.5))
                    .text_color(tokens.text_dim)
                    .child(cards.len().to_string()),
            );
        let mut tools = div().flex().flex_wrap().gap(px(4.)).ml_auto();
        if column == 3 && !cards.is_empty() {
            if sp.task_board.selecting {
                let all = cards.iter().all(|t| sp.task_board.picked.contains(&t.id));
                tools = tools
                    .child(head_control(
                        "task-all",
                        if all {
                            if french { "Aucun" } else { "None" }
                        } else if french {
                            "Tout"
                        } else {
                            "All"
                        }
                        .into(),
                        Some(action(Command::ToggleAll)),
                        false,
                        tokens,
                        cx,
                    ))
                    .child(head_control(
                        "task-delete-picked",
                        format!(
                            "{} ({})",
                            if french { "Supprimer" } else { "Delete" },
                            sp.task_board.picked.len()
                        ),
                        (!sp.task_board.picked.is_empty()).then(|| action(Command::RequestDelete)),
                        true,
                        tokens,
                        cx,
                    ))
                    .child(head_control(
                        "task-selection",
                        if french { "Annuler" } else { "Cancel" }.into(),
                        Some(action(Command::ToggleSelection)),
                        false,
                        tokens,
                        cx,
                    ));
            } else {
                tools = tools.child(head_control(
                    "task-selection",
                    if french { "Sélectionner" } else { "Select" }.into(),
                    Some(action(Command::ToggleSelection)),
                    false,
                    tokens,
                    cx,
                ));
            }
        }
        header = header.child(tools);
        let col = div().pt(px(10.)).flex().flex_col().child(header);
        let mut body = div()
            .id(("task-drop", column))
            .role(gpui::Role::List)
            .debug_selector(move || format!("task-drop-{column}"))
            .flex()
            .flex_col()
            .gap(px(6.))
            .min_h(px(32.))
            .on_drag_over::<Drag>(move |style, drag, _, _| {
                if drag.scope == scope {
                    style.bg(rgba_with_alpha(accent, 0.12))
                } else {
                    style
                }
            })
            .on_drop(cx.listener(move |root, drag: &Drag, _, cx| {
                if drag.scope == scope {
                    root.dispatch_action(
                        GpuiAction::NativeTaskBoard {
                            scope,
                            command: Command::Move {
                                id: drag.id,
                                column,
                            },
                        },
                        cx,
                    );
                }
            }));
        if cards.is_empty() {
            body = body.child(
                div()
                    .p(px(10.))
                    .border_1()
                    .border_dashed()
                    .border_color(tokens.border_strong)
                    .rounded(px(tokens.radius_px))
                    .text_color(gpui::rgb(0x5d6572))
                    .text_size(px(11.5))
                    .text_center()
                    .child(if french { "Aucune tâche" } else { "No tasks" }),
            );
        }
        for task in cards {
            let id = task.id;
            let editing = sp.task_board.edit.as_ref().is_some_and(|e| e.id == id);
            let focus = task_card_input
                .handle(id)
                .expect("board focus synchronized")
                .clone();
            let click_focus = focus.clone();
            let row_focus = focus.clone();
            let selecting = column == 3 && sp.task_board.selecting;
            let selected = selecting && sp.task_board.picked.contains(&id);
            let drag = Drag {
                scope,
                id,
                title: task.title.clone(),
            };
            let ghost_tokens = *tokens;
            let dragging = cx
                .active_drag()
                .and_then(|d| d.value.downcast_ref::<Drag>())
                .is_some_and(|d| d.scope == scope && d.id == id);
            let title = if editing {
                task_rename_input.render(french, tokens, cx)
            } else {
                div()
                    .id(("task-title", id))
                    .debug_selector(move || format!("task-title-{id}"))
                    .flex_1()
                    .min_w_0()
                    .text_size(px(12.5))
                    .line_height(px(17.5))
                    .whitespace_normal()
                    .text_color(tokens.text_strong)
                    .on_click(cx.listener(move |root, event: &gpui::ClickEvent, w, cx| {
                        w.focus(&click_focus, cx);
                        if column == 0 && event.click_count() == 2 {
                            root.dispatch_action(
                                GpuiAction::NativeTaskBoard {
                                    scope,
                                    command: Command::BeginRename(id),
                                },
                                cx,
                            );
                        }
                    }))
                    .child(task.title.clone())
                    .into_any_element()
            };
            let mut row = div()
                .id(("task-card", id))
                .role(gpui::Role::ListItem)
                .aria_label(task.title.clone())
                .aria_keyshortcuts("Alt+ArrowLeft Alt+ArrowRight")
                .debug_selector(move || format!("task-card-{id}"))
                .track_focus(&focus)
                .tab_stop(!editing)
                .flex_shrink_0()
                .when(dragging, |r| r.opacity(0.45))
                .on_key_down(cx.listener(move |root, event: &gpui::KeyDownEvent, w, cx| {
                    if !focus.is_focused(w) {
                        return;
                    }
                    let k = &event.keystroke;
                    if k.modifiers.alt
                        && !k.modifiers.control
                        && !k.modifiers.platform
                        && !k.modifiers.shift
                        && matches!(k.key.as_str(), "left" | "right")
                    {
                        cx.stop_propagation();
                        if !event.is_held {
                            super::task_card_input::step(
                                root,
                                scope,
                                id,
                                if k.key == "left" { -1 } else { 1 },
                                cx,
                            );
                        }
                    }
                }))
                .p(px(10.))
                .rounded(px(tokens.radius_px))
                .bg(if selected {
                    tokens.accent_soft_bg
                } else {
                    tokens.surface_2
                })
                .border_1()
                .border_color(if selected {
                    tokens.accent
                } else {
                    tokens.border
                })
                .border_l(px(3.))
                .relative()
                .overflow_hidden()
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .top_0()
                        .bottom_0()
                        .w(px(3.))
                        .bg(accent),
                )
                .flex()
                .items_start()
                .gap(px(6.))
                .on_click(cx.listener(move |root, _, w, cx| {
                    if !editing {
                        w.focus(&row_focus, cx);
                        if selecting {
                            root.dispatch_action(
                                GpuiAction::NativeTaskBoard {
                                    scope,
                                    command: Command::TogglePick(id),
                                },
                                cx,
                            );
                        }
                    }
                }))
                .when(!editing, |row| {
                    row.cursor(gpui::CursorStyle::OpenHand)
                        .on_drag(drag, move |drag, _, _, cx| {
                            cx.new(|_| Ghost {
                                title: drag.title.clone(),
                                tokens: ghost_tokens,
                            })
                        })
                });

            if selecting {
                row = row.child(control(
                    format!("task-pick-{id}"),
                    if french {
                        "Sélectionner la tâche"
                    } else {
                        "Select task"
                    },
                    Control::Pick(selected),
                    action(Command::TogglePick(id)),
                    tokens,
                    cx,
                ));
            }
            let timing = crate::task_card_timing::cached(&task.timeline, column, french);
            let mut content = div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(title);
            if column == 1
                && let Some(pane) = task.timeline.pane_id
                && let Some(notice) = sp.task_limits.get(&pane)
            {
                content = content
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(tokens.warn)
                            .child(notice.clone()),
                    )
                    .child(
                        div()
                            .id(("task-handoff-boundary", id))
                            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                                cx.stop_propagation()
                            })
                            .on_click(|_, _, cx| cx.stop_propagation())
                            .child(head_control(
                                "task-handoff",
                                if french {
                                    "Confier à un autre agent"
                                } else {
                                    "Give to another agent"
                                }
                                .into(),
                                Some(action(Command::Handoff { id, pane })),
                                false,
                                tokens,
                                cx,
                            )),
                    );
            }
            if !editing {
                if task.report.is_some()
                    && let Some(handle) = task_card_input.report_handle(id)
                {
                    content = content.child(super::task_report_view::render(
                        task,
                        scope,
                        sp.task_board.open_reports.contains(&id),
                        handle,
                        french,
                        tokens,
                        cx,
                    ));
                }
                content = content.child(super::task_decision_input::render(
                    task_decision_inputs,
                    scope,
                    task,
                    french,
                    tokens,
                    cx,
                ));
                content = content.child(super::task_agent_input::render(
                    task_agent_inputs,
                    scope,
                    task,
                    agents.clone(),
                    french,
                    tokens,
                    cx,
                ));
                if matches!(column, 1 | 2)
                    && let Some(pane) = task.timeline.pane_id
                    && agents.iter().any(|p| p.id == pane)
                {
                    content = content.child(
                        div()
                            .id(("task-show-boundary", id))
                            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                                cx.stop_propagation()
                            })
                            .on_click(|_, _, cx| cx.stop_propagation())
                            .child(head_control(
                                "task-show-agent",
                                if french { "Voir l'agent" } else { "Show agent" }.into(),
                                Some(action(Command::ShowAgent { id, pane })),
                                false,
                                tokens,
                                cx,
                            )),
                    );
                }
            }
            if !timing.text.is_empty() {
                let tooltip = timing.tooltip;
                let theme = *tokens;
                content = content.child(
                    div()
                        .id(("task-timing", id))
                        .debug_selector(move || format!("task-timing-{id}"))
                        .font_features(TASK_TIMING_FIGURES.clone())
                        .text_size(px(10.5))
                        .text_color(tokens.text_dim)
                        .whitespace_normal()
                        .tooltip(move |_, cx| {
                            cx.new(|_| TaskTimingTooltip {
                                text: tooltip.clone(),
                                tokens: theme,
                            })
                            .into()
                        })
                        .child(timing.text),
                );
            }
            row = row.child(content);
            if column == 0 && !editing {
                row = row.child(control(
                    format!("task-rename-{id}"),
                    if french {
                        "Renommer la tâche"
                    } else {
                        "Rename task"
                    },
                    Control::Rename,
                    action(Command::BeginRename(id)),
                    tokens,
                    cx,
                ));
            }
            if !selecting {
                row = row.child(control(
                    format!("task-delete-{id}"),
                    if french {
                        "Supprimer la tâche"
                    } else {
                        "Delete task"
                    },
                    Control::Delete,
                    action(Command::RequestDeleteOne(id)),
                    tokens,
                    cx,
                ));
            }
            body = body.child(row);
        }
        columns = columns.child(col.child(body));
    }
    div()
        .id("native-task-board")
        .track_focus(
            task_card_input
                .board_handle()
                .expect("board focus synchronized"),
        )
        .tab_stop(false)
        .size_full()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(panel_query_inputs.render(FocusInputTarget::TaskNewTitle, french, tokens, cx))
        .child(columns)
        .into_any_element()
}

// ---------------------------------------------------------------------------
// 5. `SideTab::TaskHistory` (`TaskHistoryPanel.vue`)
// ---------------------------------------------------------------------------

fn render_task_history_tab(
    sp: &GpuiSidePanelsSnapshot,
    panel_query_inputs: &super::panel_query_inputs::Inputs,
    french: bool,
    tokens: &GpuiThemeTokens,
    cx: &mut Context<TesselGpuiRoot>,
) -> AnyElement {
    let mut win_chips = div().flex().flex_wrap().items_center().gap(px(3.0));
    for w in TaskHistoryFilter::ALL {
        win_chips = win_chips.child(render_chip(
            format!("gpui-th-win-{w:?}"),
            w.label(french).to_owned(),
            sp.history_window == w,
            tokens,
            GpuiAction::SetTaskHistoryWindow(w),
            cx,
        ));
    }

    let mut sort_bar = div().flex().flex_wrap().items_center().gap(px(3.0));
    for s in TaskHistorySort::ALL {
        sort_bar = sort_bar.child(render_chip(
            format!("gpui-th-sort-{s:?}"),
            s.label(french).to_owned(),
            sp.history_sort == s,
            tokens,
            GpuiAction::SetTaskHistorySort(s),
            cx,
        ));
    }
    sort_bar = sort_bar.child(render_chip(
        "gpui-th-proj-only",
        if french {
            "Projet actif"
        } else {
            "Project only"
        }
        .to_owned(),
        sp.history_current_project_only,
        tokens,
        GpuiAction::ToggleTaskHistoryCurrentProject,
        cx,
    ));

    let csv_payload = history_csv(&sp.task_history_rows);
    let actions_row = div()
        .flex()
        .items_center()
        .gap(px(4.0))
        .child(render_chip(
            "gpui-th-export-csv",
            "Export CSV".to_owned(),
            false,
            tokens,
            GpuiAction::SidePanels(SidePanelsAction::ExportTaskHistoryCsv(csv_payload)),
            cx,
        ))
        .child(render_chip(
            "gpui-th-clear",
            if french { "Effacer" } else { "Clear" }.to_owned(),
            false,
            tokens,
            GpuiAction::SidePanels(SidePanelsAction::ClearTaskHistory),
            cx,
        ));

    let mut list = div()
        .id("gpui-th-scroll")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(4.0));

    if sp.task_history_rows.is_empty() {
        list = list.child(render_empty_note(
            if french {
                "Aucune exécution terminée."
            } else {
                "No completed task runs yet."
            },
            tokens,
        ));
    } else {
        for rec in &sp.task_history_rows {
            list = list.child(
                div()
                    .p(px(7.0))
                    .rounded(px(tokens.radius_px))
                    .bg(tokens.surface)
                    .border_1()
                    .border_color(tokens.border)
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(tokens.text_strong)
                            .child(SharedString::from(rec.title.clone())),
                    )
                    .child(
                        div()
                            .font_family(mono_font_family())
                            .text_size(px(10.0))
                            .text_color(tokens.text_dim)
                            .child(SharedString::from(format!(
                                "{} · {} · {} · ${:.3}",
                                rec.project_name,
                                rec.agent_name,
                                format_duration_compact(rec.duration_ms),
                                rec.cost_usd
                            ))),
                    ),
            );
        }
    }

    div()
        .size_full()
        .p(px(8.0))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(panel_query_inputs.render(FocusInputTarget::TaskHistoryQuery, french, tokens, cx))
        .child(win_chips)
        .child(sort_bar)
        .child(actions_row)
        .child(list)
        .into_any_element()
}

// ---------------------------------------------------------------------------
// 6. `SideTab::History` (`SessionHistoryPanel.vue`)
// ---------------------------------------------------------------------------

pub(crate) fn render_sessions_history_tab(
    sp: &GpuiSidePanelsSnapshot,
    panel_query_inputs: &super::panel_query_inputs::Inputs,
    french: bool,
    tokens: &GpuiThemeTokens,
    cx: &mut Context<TesselGpuiRoot>,
) -> AnyElement {
    let mut scope_bar = div().flex().flex_wrap().items_center().gap(px(3.0));
    for sc in SessionHistoryScope::ALL {
        scope_bar = scope_bar.child(render_chip(
            format!("gpui-sh-scope-{sc:?}"),
            sc.label(french).to_owned(),
            sp.sessions_scope == sc,
            tokens,
            GpuiAction::SetSessionsScope(sc),
            cx,
        ));
    }

    let group_bar = div()
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(3.0))
                .child(render_chip(
                    "gpui-sh-grp-folder",
                    SessionHistoryGroupBy::Folder.label(french).to_owned(),
                    sp.sessions_group == SessionHistoryGroupBy::Folder,
                    tokens,
                    GpuiAction::SetSessionsGroup(SessionHistoryGroupBy::Folder),
                    cx,
                ))
                .child(render_chip(
                    "gpui-sh-grp-agent",
                    SessionHistoryGroupBy::Agent.label(french).to_owned(),
                    sp.sessions_group == SessionHistoryGroupBy::Agent,
                    tokens,
                    GpuiAction::SetSessionsGroup(SessionHistoryGroupBy::Agent),
                    cx,
                )),
        )
        .child(
            div()
                .id("gpui-sh-refresh")
                .w(px(22.0))
                .h(px(22.0))
                .rounded(px(tokens.radius_px - 1.0))
                .flex()
                .items_center()
                .justify_center()
                .hover(|s| s.bg(tokens.surface_2))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.dispatch_action(
                        GpuiAction::SidePanels(SidePanelsAction::RefreshSessions),
                        cx,
                    );
                }))
                .child(GpuiIcon::RefreshCw.render(11.5, tokens.text_dim)),
        );

    let mut list = div()
        .id("gpui-sh-scroll")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(4.0));

    if sp.past_sessions.is_empty() && !sp.sessions_loading && !sp.sessions_limited {
        list = list.child(render_empty_note(
            if french {
                "Aucune session passée trouvée."
            } else {
                "No past transcripts found."
            },
            tokens,
        ));
    } else {
        for (idx, entry) in sp.past_sessions.iter().enumerate() {
            let resume_act = if let Some(pid) = entry.open_pane_id {
                GpuiAction::SidePanels(SidePanelsAction::FocusPane(pid))
            } else {
                GpuiAction::SidePanels(SidePanelsAction::ResumeSession {
                    profile_binding: entry.profile_binding.clone(),
                    agent_id: entry.agent_id.clone(),
                    session_id: entry.id.clone(),
                    folder: entry.folder.clone(),
                })
            };
            let del_entry = entry.clone();

            list = list.child(
                div()
                    .id(("gpui-sh-row", idx as u64))
                    .p(px(7.0))
                    .rounded(px(tokens.radius_px))
                    .bg(tokens.surface)
                    .border_1()
                    .border_color(tokens.border)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.0))
                    .hover(|s| s.bg(tokens.surface_2))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.dispatch_action(resume_act.clone(), cx);
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(tokens.text_strong)
                                    .truncate()
                                    .child(SharedString::from(entry.title.clone())),
                            )
                            .child(
                                div()
                                    .font_family(mono_font_family())
                                    .text_size(px(10.0))
                                    .text_color(tokens.text_dim)
                                    .truncate()
                                    .child(SharedString::from(format!(
                                        "{} · {} · {}",
                                        entry.agent_id,
                                        crate::side_panels_model::session_profile_label(
                                            entry, french
                                        ),
                                        entry.folder.display()
                                    ))),
                            ),
                    )
                    .child(
                        div()
                            .id(("gpui-sh-del", idx as u64))
                            .w(px(20.0))
                            .h(px(20.0))
                            .rounded(px(3.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .hover(|s| s.bg(tokens.panel))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.dispatch_action(
                                    GpuiAction::SidePanels(SidePanelsAction::DeleteSession(
                                        del_entry.clone(),
                                    )),
                                    cx,
                                );
                            }))
                            .child(GpuiIcon::Trash2.render(10.5, tokens.text_dim)),
                    ),
            );
        }
    }

    if sp.sessions_loading {
        list = list.child(render_empty_note(
            if french {
                "Recherche dans les conversations…"
            } else {
                "Searching conversations…"
            },
            tokens,
        ));
    }
    if sp.sessions_limited {
        list = list.child(render_empty_note(if french { "Recherche partielle : certains transcripts n’ont pas pu être lus ou la limite a été atteinte." } else { "Partial search: some transcripts could not be read or the search limit was reached." }, tokens));
    }
    div()
        .size_full()
        .p(px(8.0))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(panel_query_inputs.render(FocusInputTarget::SessionsQuery, french, tokens, cx))
        .child(render_chip(
            "gpui-sh-transcripts",
            if french {
                "Chercher aussi dans les transcripts"
            } else {
                "Search transcript contents too"
            }
            .to_owned(),
            sp.sessions_include_transcripts,
            tokens,
            GpuiAction::ToggleSessionsTranscripts,
            cx,
        ))
        .child(scope_bar)
        .child(group_bar)
        .child(list)
        .into_any_element()
}

// ---------------------------------------------------------------------------
// 7. `SideTab::Conversations` (`ConversationsPanel.vue`)
// ---------------------------------------------------------------------------

fn render_conversations_tab(
    sp: &GpuiSidePanelsSnapshot,
    panel_query_inputs: &super::panel_query_inputs::Inputs,
    french: bool,
    tokens: &GpuiThemeTokens,
    cx: &mut Context<TesselGpuiRoot>,
) -> AnyElement {
    let mut win_bar = div().flex().flex_wrap().items_center().gap(px(3.0));
    for w in ConversationWindow::ALL {
        win_bar = win_bar.child(render_chip(
            format!("gpui-conv-win-{w:?}"),
            w.label(french).to_owned(),
            sp.conv_window == w,
            tokens,
            GpuiAction::SetConversationsWindow(w),
            cx,
        ));
    }

    let selected = sp
        .selected_thread_key
        .as_ref()
        .and_then(|k| sp.threads.iter().find(|t| &t.key == k))
        .or_else(|| sp.threads.first());

    let mut thread_list = div()
        .id("gpui-conv-threads")
        .max_h(px(160.0))
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(3.0));

    for (idx, th) in sp.threads.iter().enumerate() {
        let is_sel = selected.is_some_and(|s| s.key == th.key);
        let key = th.key.clone();
        thread_list = thread_list.child(
            div()
                .id(("gpui-conv-th", idx as u64))
                .px(px(7.0))
                .py(px(4.5))
                .rounded(px(tokens.radius_px - 1.0))
                .bg(if is_sel {
                    tokens.accent_soft
                } else {
                    tokens.surface
                })
                .border_1()
                .border_color(if is_sel { tokens.accent } else { tokens.border })
                .flex()
                .items_center()
                .justify_between()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.dispatch_action(
                        GpuiAction::SelectConversationThread(Some(key.clone())),
                        cx,
                    );
                }))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(tokens.text_strong)
                        .truncate()
                        .child(SharedString::from(th.title.clone())),
                )
                .child(
                    div()
                        .font_family(mono_font_family())
                        .text_size(px(10.0))
                        .text_color(tokens.text_dim)
                        .child(SharedString::from(th.messages.len().to_string())),
                ),
        );
    }

    let detail = if let Some(th) = selected {
        let copy_txt = format_thread_as_text(th);
        let mut msgs = div()
            .id("gpui-conv-messages")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(5.0));
        for msg in &th.messages {
            msgs = msgs.child(
                div()
                    .p(px(6.0))
                    .rounded(px(tokens.radius_px - 1.0))
                    .bg(tokens.surface)
                    .border_1()
                    .border_color(tokens.border)
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .font_family(mono_font_family())
                            .text_size(px(10.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(tokens.accent)
                            .child(SharedString::from(format!(
                                "{} → {}",
                                msg.sender, msg.recipient
                            ))),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(tokens.text)
                            .child(SharedString::from(msg.body.clone())),
                    ),
            );
        }
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(tokens.text_strong)
                            .truncate()
                            .child(SharedString::from(th.title.clone())),
                    )
                    .child(render_chip(
                        "gpui-conv-copy",
                        if french { "Copier" } else { "Copy" }.to_owned(),
                        false,
                        tokens,
                        GpuiAction::SidePanels(SidePanelsAction::CopyText(copy_txt)),
                        cx,
                    )),
            )
            .child(msgs)
            .into_any_element()
    } else {
        render_empty_note(
            if sp.conversations_loading {
                "…"
            } else if french {
                "Aucun fil de conversation."
            } else {
                "No conversation threads yet."
            },
            tokens,
        )
    };

    div()
        .size_full()
        .p(px(8.0))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(panel_query_inputs.render(FocusInputTarget::ConversationsQuery, french, tokens, cx))
        .child(win_bar)
        .child(thread_list)
        .child(detail)
        .when(sp.conversations_loading, |view| {
            view.child(render_empty_note(
                if french {
                    "Chargement des messages récents…"
                } else {
                    "Loading recent messages…"
                },
                tokens,
            ))
        })
        .when(sp.conversations_limited, |view| {
            view.child(render_empty_note(
                if french {
                    "Aperçu partiel : limite atteinte ou fichiers indisponibles."
                } else {
                    "Partial preview: limit reached or unavailable files."
                },
                tokens,
            ))
        })
        .into_any_element()
}

// ---------------------------------------------------------------------------
// Shared Side-Panel Primitives
// ---------------------------------------------------------------------------

pub(crate) fn render_focus_input_box(
    id: impl Into<gpui::ElementId>,
    target: FocusInputTarget,
    focused: bool,
    value: &str,
    placeholder: &str,
    tokens: &GpuiThemeTokens,
    cx: &mut Context<TesselGpuiRoot>,
) -> AnyElement {
    let empty = value.is_empty();
    let shown = if empty {
        placeholder.to_owned()
    } else if focused {
        format!("{value}▍")
    } else {
        value.to_owned()
    };

    div()
        .id(id)
        .w_full()
        .h(px(28.0))
        .px(px(8.0))
        .rounded(px(tokens.radius_px))
        .bg(tokens.surface)
        .border_1()
        .border_color(if focused {
            tokens.accent
        } else {
            tokens.border
        })
        .flex()
        .items_center()
        .text_size(px(11.5))
        .text_color(if empty && !focused {
            tokens.text_dim
        } else {
            tokens.text_strong
        })
        .on_click(cx.listener(move |this, _, window, cx| {
            this.set_focus_input(target, window, cx);
        }))
        .child(SharedString::from(shown))
        .into_any_element()
}

fn render_chip(
    id: impl Into<SharedString>,
    label: String,
    active: bool,
    tokens: &GpuiThemeTokens,
    action: GpuiAction,
    cx: &mut Context<TesselGpuiRoot>,
) -> AnyElement {
    chip_element(id, label, active, tokens, action, cx).into_any_element()
}

fn render_scm_chip(
    id: impl Into<SharedString>,
    label: String,
    active: bool,
    tokens: &GpuiThemeTokens,
    action: GpuiAction,
    navigation: &std::cell::RefCell<super::scm_navigation::Navigation>,
    cx: &mut Context<TesselGpuiRoot>,
) -> AnyElement {
    let id = id.into();
    let element = chip_element(id.clone(), label, active, tokens, action.clone(), cx);
    super::scm_navigation::action_button(element, navigation, id.to_string(), action, cx)
        .focus(|style| style.bg(tokens.accent_soft))
        .into_any_element()
}

fn chip_element(
    id: impl Into<SharedString>,
    label: String,
    active: bool,
    tokens: &GpuiThemeTokens,
    action: GpuiAction,
    cx: &mut Context<TesselGpuiRoot>,
) -> gpui::Stateful<gpui::Div> {
    let id_shared: SharedString = id.into();
    div()
        .id(id_shared.clone())
        .debug_selector(move || id_shared.to_string())
        .px(px(6.0))
        .py(px(2.0))
        .rounded(px(tokens.radius_px - 1.0))
        .bg(if active {
            tokens.accent_soft
        } else {
            tokens.surface
        })
        .border_1()
        .border_color(if active { tokens.accent } else { tokens.border })
        .text_size(px(10.5))
        .text_color(if active {
            tokens.text_strong
        } else {
            tokens.text_dim
        })
        .hover(|s| s.bg(tokens.surface_2))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.dispatch_action(action.clone(), cx);
        }))
        .child(SharedString::from(label))
}

fn render_timeline(
    sp: &GpuiSidePanelsSnapshot,
    input: &super::explorer_input::Input,
    room: std::rc::Rc<std::cell::Cell<f32>>,
    fr: bool,
    tokens: &GpuiThemeTokens,
    cx: &mut Context<TesselGpuiRoot>,
) -> AnyElement {
    use crate::file_timeline::Action;
    let snap = &sp.timeline;
    let hover = input
        .timeline_hover
        .borrow_mut()
        .get_or_insert_with(|| {
            cx.new(|_| {
                super::commit_hover::Hover::new(snap.scope.as_ref().map_or(0, |s| s.revision))
            })
        })
        .clone();
    *input.timeline_hover_scope.borrow_mut() = snap.scope.clone();
    let fill = !sp.folder_shown;
    let mut section = div()
        .flex()
        .flex_col()
        .when(fill && snap.shown, |el| el.flex_1().min_h_0())
        .when(!fill && snap.shown, |el| {
            el.h(px(f32::from(sp.timeline_height) + 28.))
                .min_h(px(28.))
                .child(explorer_sash(
                    crate::app::gpui_bridge::ExplorerPane::Timeline,
                    sp.timeline_height,
                    room,
                    tokens,
                    cx,
                ))
        });
    section = section.child(render_chip(
        "timeline-toggle",
        if fr { "Chronologie" } else { "Timeline" }.into(),
        snap.shown,
        tokens,
        GpuiAction::Timeline(Action::Toggle),
        cx,
    ));
    if !snap.shown {
        return section.into_any_element();
    }
    let mut filter = div().relative().child(render_chip(
        "timeline-filter",
        if fr {
            "Filtrer la chronologie"
        } else {
            "Filter Timeline"
        }
        .into(),
        snap.filters_open,
        tokens,
        GpuiAction::Timeline(Action::Filters(!snap.filters_open)),
        cx,
    ));
    if snap.filters_open {
        use crate::file_timeline::Source;
        let mut menu = div()
            .id("timeline-source-menu")
            .flex()
            .flex_col()
            .w(px(176.))
            .p(px(4.))
            .bg(tokens.surface)
            .border_1()
            .border_color(tokens.border)
            .rounded(px(4.))
            .shadow_lg()
            .occlude()
            .on_mouse_down_out(cx.listener(|root, _: &gpui::MouseDownEvent, _, cx| {
                root.dispatch_action(GpuiAction::Timeline(Action::Filters(false)), cx);
            }));
        for (key, source) in [
            ("timeline-filter-git", Source::Git),
            ("timeline-filter-local", Source::Local),
        ] {
            menu = menu.child(render_chip(
                key,
                source.label(fr).into(),
                source.enabled(snap.sources),
                tokens,
                GpuiAction::Timeline(Action::ToggleSource(source)),
                cx,
            ));
        }
        filter = filter.child(
            gpui::deferred(
                gpui::anchored()
                    .offset(point(px(0.), px(20.)))
                    .snap_to_window_with_margin(px(4.))
                    .child(menu),
            )
            .priority(2),
        );
    }
    section = section.child(filter);
    if let Some(file) = &snap.file {
        section = section.child(
            div()
                .flex()
                .items_center()
                .child(snap.file_label(file, fr))
                .child(render_chip(
                    "timeline-pin",
                    snap.pin_label(fr).into(),
                    snap.pinned,
                    tokens,
                    GpuiAction::Timeline(Action::TogglePin(file.clone())),
                    cx,
                ))
                .child(render_chip(
                    "timeline-refresh",
                    if fr { "Actualiser" } else { "Refresh" }.into(),
                    false,
                    tokens,
                    GpuiAction::Timeline(Action::Refresh(file.clone(), false)),
                    cx,
                )),
        );
    }
    if let Some(status) = snap.status(fr) {
        section = section.child(render_empty_note(&status, tokens));
    }
    if let (Some(file), Some(Ok(history)), Some(scope)) = (&snap.file, &snap.data, &snap.scope) {
        let mut list = div()
            .id("timeline-entries")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col();
        for (index, row) in history
            .rows(chrono::Utc::now().timestamp(), fr)
            .into_iter()
            .enumerate()
        {
            let commit = row.key();
            let hover_key = commit.clone();
            let hover_history = history.clone();
            let owner = cx.weak_entity();
            let theme = *tokens;
            let key = format!("timeline-{}", commit.as_deref().unwrap_or("working"));
            let path = file.clone();
            let hover_scope = scope.clone();
            let click_scope = scope.clone();
            let anchor = hover.update(cx, |state, _| state.anchor(key.clone()));
            let measured = anchor.clone();
            let enter_hover = hover.clone();
            let click_hover = hover.clone();
            let row_key = key.clone();
            let factory: super::commit_hover::Factory = std::rc::Rc::new(move |cx| {
                if !owner
                    .update(cx, |root, _| root.app.gpui_timeline_current(&hover_scope))
                    .ok()?
                {
                    return None;
                }
                Some(
                    cx.new(|cx| {
                        let details = hover_history.details(
                            hover_key.as_deref(),
                            fr,
                            chrono::Utc::now().timestamp(),
                        );
                        if let Some(rx) = details.as_ref().and_then(|d| d.stats.clone())
                            && rx.borrow().is_none()
                        {
                            cx.spawn(async move |this, cx| {
                                loop {
                                    cx.background_executor()
                                        .timer(std::time::Duration::from_millis(80))
                                        .await;
                                    let pending = rx.has_changed().is_ok() && rx.borrow().is_none();
                                    let alive = this.update(cx, |_, cx| {
                                        if !pending {
                                            cx.notify();
                                        }
                                    });
                                    if !pending || alive.is_err() {
                                        break;
                                    }
                                }
                            })
                            .detach();
                        }
                        TimelineTooltip {
                            owner: owner.clone(),
                            target: TimelineTooltipTarget::File(hover_scope.clone()),
                            details,
                            status: None,
                            subscription: None,
                            fr,
                            tokens: theme,
                        }
                    })
                    .into(),
                )
            });

            list = list.child(
                div()
                    .id(SharedString::from(key))
                    .debug_selector(move || format!("timeline-entry-{index}"))
                    .on_hover(move |inside, _, cx| {
                        enter_hover.update(cx, |state, cx| {
                            if *inside {
                                state.enter(row_key.clone(), anchor.clone(), factory.clone(), cx);
                            } else {
                                state.leave(cx);
                            }
                        });
                    })
                    .on_mouse_down(gpui::MouseButton::Left, move |_, _, cx| {
                        click_hover.update(cx, |state, cx| state.dismiss(cx));
                    })
                    .relative()
                    .child(super::commit_hover::measure(measured))
                    .cursor_pointer()
                    .text_size(px(12.))
                    .flex()
                    .gap_1()
                    .items_center()
                    .child(div().flex_1().overflow_hidden().child(row.label.to_owned()))
                    .children(
                        row.commit
                            .map(|c| div().overflow_hidden().child(c.author.clone())),
                    )
                    .children(row.age)
                    .on_click(cx.listener(move |root, event: &gpui::ClickEvent, _, cx| {
                        if !root.app.gpui_timeline_current(&click_scope) {
                            return;
                        }
                        root.dispatch_action(
                            GpuiAction::Timeline(Action::Open(
                                path.clone(),
                                commit.clone(),
                                event.click_count() == 2,
                            )),
                            cx,
                        );
                    })),
            );
        }
        if history.more {
            let label = crate::file_timeline::more_label(snap.loading, fr);
            list = if snap.loading {
                list.child(
                    div()
                        .id("timeline-more-loading")
                        .role(gpui::Role::Status)
                        .text_color(tokens.text_dim)
                        .child(label),
                )
            } else {
                list.child(render_chip(
                    "timeline-more",
                    label.into(),
                    false,
                    tokens,
                    GpuiAction::Timeline(Action::Refresh(file.clone(), true)),
                    cx,
                ))
            };
        }
        section = section.child(list);
    }
    section.child(hover).into_any_element()
}

fn render_empty_note(text: &str, tokens: &GpuiThemeTokens) -> AnyElement {
    div()
        .p(px(12.0))
        .rounded(px(tokens.radius_px))
        .bg(tokens.surface)
        .border_1()
        .border_color(tokens.border)
        .text_size(px(11.5))
        .text_color(tokens.text_dim)
        .child(SharedString::from(text.to_owned()))
        .into_any_element()
}

#[derive(Clone)]
enum TimelineTooltipTarget {
    File(crate::file_timeline::Scope),
    History { generation: u64, hash: String },
}
impl TimelineTooltipTarget {
    fn current(&self, root: &mut TesselGpuiRoot) -> bool {
        match self {
            Self::File(scope) => root.app.gpui_timeline_current(scope),
            Self::History { generation, .. } => root.app.gpui_scm_navigation_current(*generation),
        }
    }
    fn open(&self, hash: &str) -> GpuiAction {
        match self {
            Self::File(scope) => GpuiAction::Timeline(crate::file_timeline::Action::Open(
                scope.file.clone(),
                Some(hash.into()),
                false,
            )),
            Self::History { .. } => {
                GpuiAction::SidePanels(SidePanelsAction::SelectHistoryCommit(hash.into()))
            }
        }
    }
}

struct TimelineTooltip {
    owner: gpui::WeakEntity<TesselGpuiRoot>,
    target: TimelineTooltipTarget,
    fr: bool,
    details: Option<crate::file_timeline::Details>,
    status: Option<&'static str>,
    // Keep the owner observation alive while this hover card is open.
    subscription: Option<gpui::Subscription>,
    tokens: GpuiThemeTokens,
}
impl gpui::Render for TimelineTooltip {
    fn render(&mut self, window: &mut gpui::Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _ = &self.subscription;
        if let TimelineTooltipTarget::History { generation, hash } = &self.target {
            let info = self.owner.upgrade().and_then(|owner| {
                owner
                    .read(cx)
                    .app
                    .gpui_history_hover_info(*generation, hash)
                    .cloned()
            });
            self.details = None;
            self.status = match info {
                Some(Some(Ok(info))) => {
                    self.details = Some(crate::file_timeline::Details::from_commit_info(
                        &info,
                        self.fr,
                        chrono::Utc::now().timestamp(),
                    ));
                    None
                }
                Some(Some(Err(_))) => Some(if self.fr {
                    "Détails indisponibles. Actualisez l’historique pour réessayer."
                } else {
                    "Details unavailable. Refresh history to retry."
                }),
                Some(None) => Some(if self.fr {
                    "Chargement…"
                } else {
                    "Loading…"
                }),
                None => Some(if self.fr {
                    "Ce commit n’est plus actif."
                } else {
                    "This commit is no longer active."
                }),
            };
        }
        let icon = |glyph: char| {
            div()
                .flex_shrink_0()
                .font_family("codicon")
                .text_size(px(14.))
                .line_height(px(18.75))
                .child(glyph.to_string())
        };
        let bg = self.tokens.surface_3;
        let fg = self.tokens.text_strong;
        let border = self.tokens.border;
        let help = move |label: &'static str| {
            move |_: &mut gpui::Window, cx: &mut gpui::App| {
                cx.new(|_| super::chrome::ToolbarTooltip {
                    text: label.into(),
                    bg,
                    fg,
                    border,
                })
                .into()
            }
        };
        let mut panel = div()
            .debug_selector(|| "timeline-hover".into())
            .flex()
            .flex_col()
            .gap(px(8.))
            .max_w(px(500.))
            .px(px(12.))
            .py(px(10.))
            .rounded(px(6.))
            .shadow(vec![
                gpui::BoxShadow::new(px(0.), px(16.), gpui::rgba(0x0000003d)).blur_radius(px(36.)),
                gpui::BoxShadow::new(px(0.), px(1.), gpui::rgba(0xffffff0f)).inset(),
            ])
            .backdrop_filter(vec![gpui::Filter::Blur(px(40.))])
            .bg(rgba_with_alpha(self.tokens.backdrop, 0.9))
            .border_1()
            .border_color(rgba_with_alpha(self.tokens.text_strong, 0.14))
            .text_color(self.tokens.text_strong)
            .text_size(px(12.5))
            .line_height(px(18.75))
            .whitespace_normal();
        if let Some(status) = self.status {
            panel = panel.child(status);
        }
        if let Some(d) = &self.details {
            let mut head = div().flex().items_center().gap_1();
            if let Some(icon) = &d.avatar {
                let mut grid = div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .p(px(5. / 3.))
                    .rounded(px(3.))
                    .overflow_hidden()
                    .bg(gpui::rgb(0xf0f0f0));
                let color = rgb_tuple((icon.rgb[0], icon.rgb[1], icon.rgb[2]));
                for row in icon.cells.as_chunks::<5>().0 {
                    grid =
                        grid.child(div().flex().children(
                            row.iter().map(|on| {
                                div().size(px(10. / 3.)).when(*on, |cell| cell.bg(color))
                            }),
                        ));
                }
                head = head.child(grid);
            }
            if let Some((author, target)) = &d.author {
                let name = div()
                    .font_weight(gpui::FontWeight::BOLD)
                    .child(author.clone());
                head = if let Some(target) = target {
                    let target = target.clone();
                    let owner = self.owner.clone();
                    let scope = self.target.clone();
                    head.child(
                        name.id("timeline-email-author")
                            .debug_selector(|| "timeline-email-author".into())
                            .cursor_pointer()
                            .text_color(self.tokens.accent)
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.stop_propagation();
                                let _ = owner.update(cx, |root, cx| {
                                    if !scope.current(root) {
                                        return;
                                    }
                                    root.dispatch_action(
                                        GpuiAction::Timeline(
                                            crate::file_timeline::Action::OpenMail(target.clone()),
                                        ),
                                        cx,
                                    )
                                });
                            })),
                    )
                } else {
                    head.child(name)
                };
            }
            if d.heading.starts_with(", ") {
                head = head.child(",");
            }
            panel = panel.child(
                head.child(icon('\u{ea82}').text_color(self.tokens.text_dim))
                    .child(d.heading.trim_start_matches(", ").to_owned()),
            );
            let mut message = div().flex().flex_col();
            for (index, (bullet, starts_block, line)) in
                crate::file_timeline::message_layout_lines(&d.text).enumerate()
            {
                let mut label = String::new();
                let mut runs = Vec::new();
                let mut ranges = Vec::new();
                let mut actions = Vec::new();
                for part in crate::file_timeline::inline_parts(line, d.repository_url()) {
                    let start = label.len();
                    label.push_str(part.text);
                    let mut run = window.text_style().to_run(part.text.len());
                    run.color = gpui::rgb_to_hsla(self.tokens.text_strong);
                    if let Some(action) = part.action {
                        ranges.push(start..label.len());
                        actions.push(action);
                        run.color = gpui::rgb_to_hsla(self.tokens.accent);
                    } else if part.code {
                        run.font = gpui::font(super::theme::mono_font_family());
                        run.background_color = Some(gpui::rgb_to_hsla(self.tokens.surface));
                    }
                    runs.push(run);
                }
                let styled = gpui::StyledText::new(label).with_runs(runs);
                let mut text = div().min_w_0();
                if ranges.is_empty() {
                    text = text.child(styled);
                } else {
                    let owner = self.owner.clone();
                    let scope = self.target.clone();
                    text = text
                        .debug_selector(|| "timeline-inline-links".into())
                        .child(
                            gpui::InteractiveText::new(("timeline-message", index), styled)
                                .on_click(ranges, move |i, _, cx| {
                                    cx.stop_propagation();
                                    let _ = owner.update(cx, |root, cx| {
                                        if !scope.current(root) {
                                            return;
                                        }
                                        root.dispatch_action(
                                            GpuiAction::Timeline(actions[i].clone()),
                                            cx,
                                        )
                                    });
                                }),
                        );
                }
                let row = if bullet {
                    div()
                        .flex()
                        .debug_selector(|| "timeline-message-bullet".into())
                        .items_start()
                        .gap_1()
                        .pl(px(12.))
                        .child("•")
                        .child(text)
                } else {
                    text
                };
                message = message.child(row.when(index > 0 && starts_block, |row| row.mt(px(8.))));
            }
            if !d.text.trim().is_empty() {
                panel = panel.child(message);
            }
            let separator = || {
                div()
                    .h(px(1.))
                    .mx(px(-12.))
                    .bg(rgba_with_alpha(self.tokens.text_strong, 0.14))
            };
            if let Some(stats) = d.stats.as_ref().and_then(|rx| *rx.borrow()) {
                let (files, added, removed) = stats.labels(self.fr);
                panel = panel.child(separator()).child(
                    div()
                        .debug_selector(|| "timeline-hover-stats".into())
                        .flex()
                        .flex_wrap()
                        .gap_1()
                        .child(format!(
                            "{files}{}",
                            if added.is_some() || removed.is_some() {
                                ","
                            } else {
                                ""
                            }
                        ))
                        .children(added.map(|s| {
                            div()
                                .text_color(self.tokens.ok_green)
                                .child(format!("{s}{}", if removed.is_some() { "," } else { "" }))
                        }))
                        .children(removed.map(|s| div().text_color(self.tokens.danger).child(s))),
                );
            }
            if let Some(hash) = &d.hash {
                let copy = hash.clone();
                let copy_owner = self.owner.clone();
                let copy_scope = self.target.clone();
                let action = div()
                    .id("timeline-copy-hash")
                    .debug_selector(|| "timeline-copy-hash".into())
                    .cursor_pointer()
                    .text_color(self.tokens.accent)
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.stop_propagation();
                        let _ = copy_owner.update(cx, |root, cx| {
                            if copy_scope.current(root) {
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                    copy.clone(),
                                ));
                            }
                        });
                    }))
                    .role(gpui::Role::Button)
                    .aria_label(crate::file_timeline::copy_hash_label(self.fr))
                    .tooltip(help(crate::file_timeline::copy_hash_label(self.fr)))
                    .child(icon('\u{ebcc}'));
                let owner = self.owner.clone();
                let scope = self.target.clone();
                let open_action = self.target.open(hash);
                let open = div()
                    .id("timeline-open-commit")
                    .debug_selector(|| "timeline-open-commit".into())
                    .tooltip(help(if self.fr {
                        "Ouvrir le commit"
                    } else {
                        "Open Commit"
                    }))
                    .cursor_pointer()
                    .text_color(self.tokens.accent)
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.stop_propagation();
                        let _ = owner.update(cx, |root, cx| {
                            if !scope.current(root) {
                                return;
                            }
                            let hover = match &scope {
                                TimelineTooltipTarget::History { .. } => {
                                    root.scm_input.history_hover.borrow().clone()
                                }
                                TimelineTooltipTarget::File(_) => {
                                    root.explorer_input.timeline_hover.borrow().clone()
                                }
                            };
                            if let Some(hover) = hover {
                                hover.update(cx, |state, cx| state.dismiss(cx));
                            }
                            root.dispatch_action(open_action.clone(), cx)
                        });
                    }))
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(icon('\u{eafc}'))
                    .child(hash[..7].to_owned());
                let mut commands = div().flex().flex_wrap().gap_1().child(open).child(action);
                if let Some(url) = d.github_url() {
                    let owner = self.owner.clone();
                    let scope = self.target.clone();
                    commands = commands
                        .child(div().mx(px(8.)).text_color(self.tokens.text_dim).child("|"))
                        .child(
                            div()
                                .id("timeline-open-github")
                                .debug_selector(|| "timeline-open-github".into())
                                .tooltip(help(if self.fr {
                                    "Ouvrir sur GitHub"
                                } else {
                                    "Open on GitHub"
                                }))
                                .cursor_pointer()
                                .text_color(self.tokens.accent)
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    cx.stop_propagation();
                                    let _ = owner.update(cx, |root, cx| {
                                        if !scope.current(root) {
                                            return;
                                        }
                                        root.dispatch_action(
                                            GpuiAction::Timeline(
                                                crate::file_timeline::Action::OpenWeb(url.clone()),
                                            ),
                                            cx,
                                        )
                                    });
                                }))
                                .flex()
                                .items_center()
                                .gap(px(4.))
                                .child(icon('\u{ea84}'))
                                .child(if self.fr {
                                    "Ouvrir sur GitHub"
                                } else {
                                    "Open on GitHub"
                                }),
                        );
                }
                panel = panel.child(separator()).child(commands);
            }
        }
        panel
    }
}

static TASK_TIMING_FIGURES: std::sync::LazyLock<gpui::FontFeatures> =
    std::sync::LazyLock::new(|| gpui::FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)])));

struct TaskTimingTooltip {
    text: String,
    tokens: GpuiThemeTokens,
}
impl gpui::Render for TaskTimingTooltip {
    fn render(&mut self, _: &mut gpui::Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .p(px(8.))
            .rounded(px(5.))
            .bg(self.tokens.surface_3)
            .text_color(self.tokens.text)
            .text_size(px(11.))
            .whitespace_normal()
            .child(self.text.clone())
    }
}

fn history_ref_badges(
    badges: &[crate::side_panels_model::history_refs::Badge],
    hash: &str,
    tokens: &GpuiThemeTokens,
) -> AnyElement {
    let mut refs = div().flex().flex_shrink_0().items_center().gap(px(4.0));
    for (index, badge) in badges.iter().take(2).enumerate() {
        let color = badge
            .color
            .map(|c| gpui::rgb(c.rgb()))
            .unwrap_or(tokens.text_dim);
        let border = badge
            .color
            .map(|c| gpui::rgb(c.rgb()))
            .unwrap_or(tokens.border);
        let tip = badge.tooltip();
        let (bg, fg, tooltip_border) = (tokens.surface, tokens.text, tokens.border);
        refs = refs.child(
            div()
                .id(SharedString::from(format!(
                    "scm-history-ref-{hash}-{index}"
                )))
                .debug_selector({
                    let id = format!("scm-history-ref-{hash}-{index}");
                    move || id.clone()
                })
                .max_w(px(128.0))
                .px(px(6.0))
                .py(px(2.0))
                .rounded(px(999.0))
                .border_1()
                .border_color(border)
                .bg(tokens.surface)
                .text_size(px(10.0))
                .text_color(color)
                .truncate()
                .tooltip(move |_, cx| {
                    cx.new(|_| super::chrome::ToolbarTooltip {
                        text: tip.clone().into(),
                        bg,
                        fg,
                        border: tooltip_border,
                    })
                    .into()
                })
                .child(SharedString::from(badge.name.clone())),
        );
    }
    if badges.len() > 2 {
        let tip = badges[2..]
            .iter()
            .map(|b| b.name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let (bg, fg, border) = (tokens.surface, tokens.text, tokens.border);
        refs = refs.child(
            div()
                .id(SharedString::from(format!("scm-history-ref-more-{hash}")))
                .debug_selector({
                    let id = format!("scm-history-ref-more-{hash}");
                    move || id.clone()
                })
                .flex_shrink_0()
                .text_size(px(10.0))
                .text_color(tokens.text_dim)
                .tooltip(move |_, cx| {
                    cx.new(|_| super::chrome::ToolbarTooltip {
                        text: tip.clone().into(),
                        bg,
                        fg,
                        border,
                    })
                    .into()
                })
                .child(format!("+{}", badges.len() - 2)),
        );
    }
    refs.into_any_element()
}
