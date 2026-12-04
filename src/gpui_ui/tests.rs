use super::{
    editor_view::{layout_mermaid_flowchart, layout_mermaid_sequence},
    icons::GpuiIcon,
    theme::{GpuiThemeTokens, SPLIT_DIVIDER_PX, color_mix_srgb},
};
use crate::{
    app::{
        Tessel,
        gpui_bridge::{GpuiAction, GpuiCenterMode, GpuiFocusTarget},
    },
    rich_previews::{MermaidDiagram, parse_mermaid_diagram},
    syntax::SyntaxLang,
    terminal::{BroadcastInput, encode_gpui_terminal_key, extract_vt_styled_lines},
    theme_palettes::{THEMES, ThemeId},
    workspace::{KeepAwakeSetting, RendererPreference, SideTab, resolve_startup_renderer},
};
use serde_json::json;

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn window_visibility_starts_hidden_and_restores_resource_and_port_requests(
    cx: &mut gpui::TestAppContext,
) {
    use gpui::WindowVisibility::{Hidden, Visible};

    let dir = tempfile::tempdir().unwrap();
    let view = cx.add_window(|_, cx| {
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(dir.path().join("state")), false, cx);
        root.app
            .apply_gpui_action(GpuiAction::AddProjectPath(dir.path().to_owned()));
        root.app.state.status_bar.show_ports = true;
        root.app.state.status_bar.show_resources = true;
        root
    });
    let visibility = |value, cx: &mut gpui::TestAppContext| {
        cx.simulate_window_visibility_change(view.into(), value);
        cx.run_until_parked();
    };
    visibility(Hidden, cx);
    view.update(cx, |root, window, cx| root.observe_visibility(window, cx))
        .unwrap();
    let project_path = dir.path().canonicalize().unwrap();
    let assert_state = |visible, cx: &mut gpui::TestAppContext| {
        view.update(cx, |root, _, _| {
            assert_eq!(root.frame_visibility, Some(visible));
            let request = root.app.telemetry_request_for_test();
            assert_eq!(request.window_minimized, !visible);
            assert!(request.show_ports && request.show_resources);
            assert!(request.workspaces.iter().any(|ws| ws.path == project_path));
        })
        .unwrap();
    };
    assert_state(false, cx);
    for value in [Visible, Hidden, Hidden, Visible] {
        visibility(value, cx);
        assert_state(value.is_visible(), cx);
    }
    // Open Resources even when the headless window has no OS focus.
    view.update(cx, |root, window, _| {
        root.app.gpui_extra.status_popover = Some(crate::status_strip::StatusBarItemId::Resources);
        root.app
            .gpui_sync_telemetry(window.is_window_active(), window.is_visible());
    })
    .unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    loop {
        let bytes = view
            .update(cx, |root, _, _| {
                root.app
                    .gpui_snapshot(960., 640., 4.)
                    .modals
                    .telemetry_app_rss_bytes
            })
            .unwrap();
        if bytes > 0 {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the GPUI resource view never received a process sample"
        );
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    view.update(cx, |root, _, _| {
        root.app.state.status_bar.visible = false;
        root.app.gpui_sync_telemetry(false, true);
        let request = root.app.telemetry_request_for_test();
        assert!(!request.show_ports && !request.show_resources);
    })
    .unwrap();
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn running_quit_checkbox_cancels_then_persists_after_confirm(cx: &mut gpui::TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let profile = dir.path().join("state");
    let view = cx.add_window(|window, cx| {
        super::TesselGpuiRoot::install_close_handler(window, cx);
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(profile.clone()), false, cx);
        root.app
            .apply_gpui_action(GpuiAction::AddProjectPath(dir.path().to_owned()));
        root.app.install_terminal_find_fixture();
        root
    });
    let close = |cx: &mut gpui::TestAppContext| {
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        assert!(!visual.simulate_close());
    };
    let click = |cx: &mut gpui::TestAppContext, id: &'static str| {
        cx.refresh().unwrap();
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        let p = visual.debug_bounds(id).unwrap().center();
        visual.simulate_click(p, gpui::Modifiers::default());
    };
    close(cx);
    cx.refresh().unwrap();
    cx.simulate_keystrokes(view.into(), "tab space");
    view.update(cx, |root, _, _| {
        assert_eq!(root.app.gpui_running_quit_prompt(), Some(true))
    })
    .unwrap();
    cx.simulate_keystrokes(view.into(), "escape");
    view.update(cx, |root, _, _| {
        assert!(root.app.state.general_prefs.confirm_quit_running);
        assert!(root.app.gpui_running_quit_prompt().is_none());
    })
    .unwrap();
    close(cx);
    click(cx, "quit-remember");
    view.update(cx, |root, _, _| {
        assert_eq!(root.app.gpui_running_quit_prompt(), Some(true))
    })
    .unwrap();
    click(cx, "quit-cancel");
    view.update(cx, |root, _, _| {
        assert_eq!(root.app.gpui_running_quit_prompt(), None);
        assert!(root.app.state.general_prefs.confirm_quit_running);
    })
    .unwrap();
    close(cx);
    view.update(cx, |root, _, _| {
        assert_eq!(root.app.gpui_running_quit_prompt(), Some(false))
    })
    .unwrap();
    click(cx, "quit-remember");
    click(cx, "quit-confirm");
    cx.run_until_parked();
    cx.refresh().unwrap();
    let reopened = Tessel::new_for_gpui_in_dir(Some(profile), false, || {});
    assert!(!reopened.state.general_prefs.confirm_quit_running);
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn main_window_quit_prompt_cancels_then_saves_before_close(cx: &mut gpui::TestAppContext) {
    use crate::files::Document;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("edited.txt");
    std::fs::write(&path, "original").unwrap();
    let mut doc = Document::open(dir.path(), &path).unwrap();
    doc.text = "saved through the quit prompt".into();
    let view = cx.add_window(|window, cx| {
        super::TesselGpuiRoot::install_close_handler(window, cx);
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(dir.path().join("state")), false, cx);
        root.app.state.language = crate::i18n::Language::English;
        root.app.install_editor_input_fixture(vec![doc], 0);
        root
    });
    let request = |cx: &mut gpui::TestAppContext| {
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        assert!(!visual.simulate_close());
    };
    request(cx);
    request(cx);
    assert_eq!(cx.pending_prompt().unwrap().0, "Quit Tessel?");
    cx.simulate_prompt_answer("Cancel");
    cx.run_until_parked();
    assert!(!cx.has_pending_prompt());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "original");
    request(cx);
    cx.simulate_prompt_answer("Save all and close");
    cx.run_until_parked();
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "saved through the quit prompt"
    );
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn terminal_repaints_do_not_resize_the_pty(cx: &mut gpui::TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut id = 0;
    let view = cx.add_window(|_, cx| {
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(dir.path().join("state")), false, cx);
        let project = dir.path().join("project");
        std::fs::create_dir(&project).unwrap();
        root.app
            .apply_gpui_action(GpuiAction::AddProjectPath(project));
        id = root.app.install_terminal_find_fixture().0;
        root
    });
    cx.refresh().unwrap();
    let count = |cx: &mut gpui::TestAppContext| {
        view.update(cx, |root, _, _| root.app.terminal_resize_count_for_test(id))
            .unwrap()
    };
    let initial = count(cx);
    assert!(
        initial > 0,
        "the terminal must be fitted to the actual window"
    );
    for _ in 0..3 {
        view.update(cx, |_, _, cx| cx.notify()).unwrap();
        cx.refresh().unwrap();
        assert_eq!(count(cx), initial);
    }
}

#[gpui::test]
fn side_tool_tabs_keep_the_panel_open_and_select_all_seven_sections(cx: &mut gpui::TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let view = cx.add_window(|_, cx| {
        super::TesselGpuiRoot::new_in_dir(Some(dir.path().join("state")), false, cx)
    });
    for (selector, expected) in [
        ("right-side-tab-0", SideTab::Dashboard),
        ("right-side-tab-1", SideTab::Files),
        ("right-side-tab-2", SideTab::Changes),
        ("right-side-tab-3", SideTab::Tasks),
        ("right-side-tab-4", SideTab::TaskHistory),
        ("right-side-tab-5", SideTab::History),
        ("right-side-tab-6", SideTab::Conversations),
    ] {
        for _ in 0..2 {
            cx.refresh().unwrap();
            let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
            let bounds = visual.debug_bounds(selector).unwrap();
            assert_eq!(bounds.size, gpui::size(gpui::px(36.), gpui::px(36.)));
            visual.simulate_click(bounds.center(), Default::default());
            view.update(cx, |root, _, _| {
                let snap = root.app.gpui_snapshot(960., 640., 4.);
                assert!(snap.toolbar.right_open);
                assert_eq!(snap.right_tab, expected);
            })
            .unwrap();
        }
    }
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn notification_controls_change_the_badge_and_keep_the_inbox_open(cx: &mut gpui::TestAppContext) {
    let temp = tempfile::tempdir().unwrap();
    let view = cx.add_window(|_, cx| {
        let mut root =
            super::TesselGpuiRoot::new_in_dir(Some(temp.path().join("state")), false, cx);
        root.app.synthetic_native_profiles(temp.path());
        root.dispatch(GpuiAction::AddProjectPath(temp.path().to_owned()), cx);
        root.dispatch(GpuiAction::LaunchClaudeChat, cx);
        let pane = root.app.gpui_snapshot(960., 640., 4.).tiles[0].session_id;
        root.app.inject_claude_frame_for_test(
            pane,
            serde_json::json!({
                "type":"control_request", "request_id":"approval", "request":{
                    "subtype":"can_use_tool","tool_name":"Bash","input":{"command":"cargo test"}
                }
            }),
        );
        root.dispatch(GpuiAction::ToggleNotificationsPopover, cx);
        root
    });
    for (name, expected) in [
        ("gpui-notif-toggle-1", 0),
        ("gpui-notif-toggle-1", 1),
        ("gpui-notif-read-all", 0),
        ("gpui-notif-clear", 0),
    ] {
        cx.refresh().unwrap();
        let mut ui = gpui::VisualTestContext::from_window(view.into(), cx);
        let point = ui.debug_bounds(name).unwrap().center();
        ui.simulate_mouse_down(point, gpui::MouseButton::Left, Default::default());
        ui.simulate_mouse_up(point, gpui::MouseButton::Left, Default::default());
        let snap = view
            .update(cx, |root, _, _| root.app.gpui_snapshot(960., 640., 4.))
            .unwrap();
        assert!(snap.modals.notifications_popover_open);
        assert_eq!(snap.toolbar.unread_notifications, expected, "{name}");
        assert_eq!(
            snap.modals.notifications_items.is_empty(),
            name == "gpui-notif-clear"
        );
    }
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn arrow_navigation_routes_input_only_to_visible_panes_and_saves_focus(
    cx: &mut gpui::TestAppContext,
) {
    let temp = tempfile::tempdir().unwrap();
    let state = temp.path().join("state");
    let mut panes = Vec::new();
    let view = cx.add_window(|window, cx| {
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(state.clone()), false, cx);
        root.dispatch(GpuiAction::AddProjectPath(temp.path().to_owned()), cx);
        panes.push(root.app.install_terminal_find_fixture());
        panes.push(root.app.install_terminal_find_fixture());
        root.focus_input = GpuiFocusTarget::Terminal(Some(panes[1].0));
        root.focus_handle.focus(window, cx);
        root
    });
    cx.refresh().unwrap();
    cx.simulate_keystrokes(view.into(), "alt-left a");
    assert_eq!(panes[0].1.try_recv().unwrap(), b"a");
    assert!(panes[1].1.try_recv().is_err());
    view.update(cx, |root, _, cx| {
        root.dispatch(GpuiAction::ToggleMaximizeSession(panes[0].0), cx)
    })
    .unwrap();
    cx.simulate_keystrokes(view.into(), "alt-right b");
    assert_eq!(panes[0].1.try_recv().unwrap(), b"b");
    assert!(panes[1].1.try_recv().is_err());
    cx.simulate_keystrokes(view.into(), "escape alt-right c");
    assert_eq!(panes[1].1.try_recv().unwrap(), b"c");
    assert!(panes[0].1.try_recv().is_err());
    view.update(cx, |_, window, _| window.remove_window())
        .unwrap();
    cx.run_until_parked();
    let reopened = Tessel::new_for_gpui_in_dir(Some(state), false, || {});
    assert_eq!(
        reopened.gpui_default_focus_target(),
        GpuiFocusTarget::Terminal(Some(panes[1].0))
    );
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn split_shortcuts_follow_the_local_document_and_selected_terminal(cx: &mut gpui::TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("source.txt");
    std::fs::write(&path, "unchanged").unwrap();
    let view = cx.add_window(|window, cx| {
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(dir.path().join("state")), false, cx);
        root.dispatch(GpuiAction::AddProjectPath(dir.path().to_owned()), cx);
        root.focus_handle.focus(window, cx);
        root
    });
    let snap = |cx: &mut gpui::TestAppContext| {
        view.update(cx, |root, _, _| root.app.gpui_snapshot(1000., 700., 4.))
            .unwrap()
    };
    cx.refresh().unwrap();
    cx.simulate_keystrokes(view.into(), "ctrl-shift-e");
    assert!(snap(cx).tiles.is_empty());
    view.update(cx, |root, _, cx| {
        root.app.install_editor_input_fixture(
            vec![crate::files::Document::open(dir.path(), &path).unwrap()],
            0,
        );
        cx.notify();
    })
    .unwrap();
    cx.refresh().unwrap();
    assert_eq!(snap(cx).center_mode, GpuiCenterMode::DocumentEditor);
    cx.simulate_keystrokes(view.into(), "ctrl-shift-o");
    let first = snap(cx);
    assert_eq!(first.center_mode, GpuiCenterMode::WorkGrid);
    assert_eq!(first.tiles.len(), 1);
    let original = first.tiles[0].session_id;
    cx.simulate_keystrokes(view.into(), "ctrl-shift-e");
    let two = snap(cx).tiles;
    assert_eq!(two.len(), 2);
    assert_eq!(two[0].session_id, original);
    assert!(two[1].rect_px.left > two[0].rect_px.left);
    assert_eq!(two[0].rect_px.top, two[1].rect_px.top);
    let right = two[1].session_id;
    cx.simulate_keystrokes(view.into(), "ctrl-shift-o");
    let three = snap(cx).tiles;
    assert_eq!(three.len(), 3);
    let upper = three.iter().find(|p| p.session_id == right).unwrap();
    let lower = three.iter().find(|p| p.active).unwrap();
    assert!(lower.rect_px.top > upper.rect_px.top);
    assert_eq!(lower.rect_px.left, upper.rect_px.left);
    assert_eq!(std::fs::read_to_string(path).unwrap(), "unchanged");
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn broadcast_shortcut_and_write_checkbox_route_only_selected_terminals(
    cx: &mut gpui::TestAppContext,
) {
    let dir = tempfile::tempdir().unwrap();
    let mut panes = Vec::new();
    let view = cx.add_window(|window, cx| {
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(dir.path().join("state")), false, cx);
        for (name, count) in [("hidden", 1), ("visible", 2)] {
            let project = dir.path().join(name);
            std::fs::create_dir(&project).unwrap();
            root.dispatch(GpuiAction::AddProjectPath(project), cx);
            for _ in 0..count {
                panes.push(root.app.install_terminal_find_fixture());
            }
        }
        root.focus_handle.focus(window, cx);
        root
    });
    let target: &'static str = Box::leak(format!("pane-write-{}", panes[1].0).into_boxed_str());
    let bounds = |name, cx: &mut gpui::TestAppContext| {
        cx.refresh().unwrap();
        gpui::VisualTestContext::from_window(view.into(), cx).debug_bounds(name)
    };
    let click = |name, cx: &mut gpui::TestAppContext| {
        let point = bounds(name, cx).unwrap().center();
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        visual.simulate_mouse_down(point, gpui::MouseButton::Left, Default::default());
        visual.simulate_mouse_up(point, gpui::MouseButton::Left, Default::default());
    };
    assert!(bounds(target, cx).is_none());
    cx.simulate_keystrokes(view.into(), "ctrl-shift-b");
    assert_eq!(
        f32::from(bounds("broadcast-banner", cx).unwrap().size.height),
        24.
    );
    cx.simulate_keystrokes(view.into(), "z");
    assert_eq!(panes[2].1.try_recv().unwrap(), b"z");
    assert_eq!(panes[1].1.try_recv().unwrap(), b"z");
    click(target, cx);
    cx.simulate_keystrokes(view.into(), "y");
    assert_eq!(panes[2].1.try_recv().unwrap(), b"y");
    assert!(panes[1].1.try_recv().is_err());
    assert!(panes[0].1.try_recv().is_err());
    click("broadcast-toggle", cx);
    assert!(bounds("broadcast-banner", cx).is_none());
    assert!(bounds(target, cx).is_none());
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn toolbar_layout_menu_changes_the_grid_only_after_a_choice(cx: &mut gpui::TestAppContext) {
    use gpui::MouseButton::Left;
    let temp = tempfile::tempdir().unwrap();
    let view = cx.add_window(|w, cx| {
        w.activate();
        let mut root =
            super::TesselGpuiRoot::new_in_dir(Some(temp.path().join("state")), false, cx);
        root.dispatch(GpuiAction::AddProjectPath(temp.path().to_owned()), cx);
        root.app.install_terminal_find_fixture();
        root.app.install_terminal_find_fixture();
        root
    });
    let click = |name: &'static str, cx: &mut gpui::TestAppContext| {
        cx.refresh().unwrap();
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        let point = visual.debug_bounds(name).unwrap().center();
        visual.simulate_mouse_down(point, Left, Default::default());
        visual.simulate_mouse_up(point, Left, Default::default());
    };
    let panes = |cx: &mut gpui::TestAppContext| {
        view.update(cx, |root, _, _| {
            root.app.gpui_snapshot(1000., 700., 4.).tiles
        })
        .unwrap()
    };
    let original: Vec<_> = panes(cx).iter().map(|tile| tile.session_id).collect();
    click("toolbar-layout", cx);
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    for id in [
        "layout-1x2",
        "layout-2x1",
        "layout-2x2",
        "layout-3x2",
        "layout-3x3",
    ] {
        assert!(visual.debug_bounds(id).is_some(), "{id}");
    }
    assert!(visual.debug_bounds("layout-arrange").is_some());
    cx.simulate_keystrokes(view.into(), "escape");
    cx.refresh().unwrap();
    assert!(
        gpui::VisualTestContext::from_window(view.into(), cx)
            .debug_bounds("toolbar-layout-menu")
            .is_none()
    );
    click("toolbar-layout", cx);
    cx.refresh().unwrap();
    cx.simulate_keystrokes(view.into(), "tab tab tab");
    cx.refresh().unwrap();
    let enter = gpui::Keystroke::parse("enter").unwrap();
    cx.dispatch_keystroke(view.into(), enter.clone());
    gpui::VisualTestContext::from_window(view.into(), cx)
        .simulate_event(gpui::KeyUpEvent { keystroke: enter });
    cx.refresh().unwrap();
    assert!(
        gpui::VisualTestContext::from_window(view.into(), cx)
            .debug_bounds("toolbar-layout-menu")
            .is_none()
    );
    click("toolbar-layout", cx);
    click("layout-2x1", cx);
    cx.refresh().unwrap();
    assert!(
        gpui::VisualTestContext::from_window(view.into(), cx)
            .debug_bounds("toolbar-layout-menu")
            .is_none()
    );
    let tiles = panes(cx);
    assert_eq!(
        tiles.iter().map(|tile| tile.session_id).collect::<Vec<_>>(),
        original
    );
    assert_eq!(tiles.len(), 2);
    assert_ne!(tiles[0].rect_px.left, tiles[1].rect_px.left);
    assert_eq!(tiles[0].rect_px.top, tiles[1].rect_px.top);
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn maximized_grid_restores_on_escape_and_project_switch(cx: &mut gpui::TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut terminals = Vec::new();
    let view = cx.add_window(|window, cx| {
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(dir.path().join("state")), false, cx);
        for name in ["first", "second"] {
            let path = dir.path().join(name);
            std::fs::create_dir(&path).unwrap();
            root.dispatch(GpuiAction::AddProjectPath(path), cx);
            for _ in 0..2 {
                terminals.push(root.app.install_terminal_find_fixture());
            }
        }
        root.dispatch(GpuiAction::ToggleMaximizeSession(terminals[3].0), cx);
        root.focus_handle.focus(window, cx);
        root
    });
    cx.refresh().unwrap();
    let check = |count: usize, cx: &mut gpui::TestAppContext| {
        view.update(cx, |root, _, _| {
            let snap = root.app.gpui_snapshot(960., 640., 4.);
            assert_eq!(snap.tiles.len(), count);
            assert_eq!(snap.tiles.iter().any(|t| t.maximized), count == 1);
        })
        .unwrap()
    };
    check(1, cx);
    cx.simulate_keystrokes(view.into(), "escape");
    check(2, cx);
    assert!(terminals[3].1.try_recv().is_err());
    cx.simulate_keystrokes(view.into(), "escape");
    assert_eq!(terminals[3].1.try_recv().unwrap(), [27]);
    view.update(cx, |root, _, cx| {
        root.dispatch(GpuiAction::ToggleMaximizeSession(terminals[3].0), cx)
    })
    .unwrap();
    cx.simulate_keystrokes(view.into(), "ctrl-pageup");
    view.update(cx, |root, _, cx| {
        root.dispatch(GpuiAction::ToggleMaximizeSession(terminals[3].0), cx)
    })
    .unwrap();
    check(2, cx);
    cx.simulate_keystrokes(view.into(), "ctrl-pagedown");
    check(2, cx);
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn ctrl_page_keys_cycle_workspaces_and_route_terminal_input(cx: &mut gpui::TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut panes = Vec::new();
    let view = cx.add_window(|window, cx| {
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(dir.path().join("state")), false, cx);
        for name in ["first", "second", "empty"] {
            let path = dir.path().join(name);
            std::fs::create_dir(&path).unwrap();
            root.dispatch(GpuiAction::AddProjectPath(path), cx);
            if name != "empty" {
                panes.push(root.app.install_terminal_find_fixture());
            }
        }
        assert_eq!(root.app.gpui_default_focus_target(), GpuiFocusTarget::None);
        // A delayed key from the previous pane must not reach the hidden terminal.
        root.app
            .send_gpui_terminal_key(Some(panes[1].0), "z", Some("z"), false, false, false);
        root.dispatch(
            GpuiAction::TerminalPaste {
                session_id: Some(panes[1].0),
                text: "hidden".into(),
            },
            cx,
        );
        assert!(panes[1].1.try_recv().is_err());
        root.focus_input = GpuiFocusTarget::Terminal(Some(panes[1].0));
        root.focus_handle.focus(window, cx);
        root
    });
    for (stroke, name, pane) in [
        ("ctrl-pagedown", "first", Some(0)),
        ("ctrl-pagedown", "second", Some(1)),
        ("ctrl-pageup", "first", Some(0)),
        ("ctrl-pageup", "empty", None),
    ] {
        cx.refresh().unwrap();
        cx.simulate_keystrokes(view.into(), stroke);
        view.update(cx, |root, _, _| {
            assert_eq!(
                root.app
                    .gpui_snapshot(960., 640., 4.)
                    .toolbar
                    .active_project_name
                    .as_deref(),
                Some(name)
            );
            assert_eq!(
                root.app.gpui_default_focus_target(),
                pane.map_or(GpuiFocusTarget::None, |i: usize| GpuiFocusTarget::Terminal(
                    Some(panes[i].0)
                ))
            );
        })
        .unwrap();
        cx.simulate_keystrokes(view.into(), "x");
        for (i, (_, input)) in panes.iter().enumerate() {
            assert_eq!(
                input.try_recv().ok(),
                (pane == Some(i)).then(|| b"x".to_vec())
            );
        }
    }
    view.update(cx, |root, _, cx| root.dispatch(GpuiAction::OpenHelp, cx))
        .unwrap();
    cx.refresh().unwrap();
    cx.simulate_keystrokes(view.into(), "ctrl-pagedown");
    view.update(cx, |root, _, _| {
        assert_eq!(
            root.app
                .gpui_snapshot(960., 640., 4.)
                .toolbar
                .active_project_name
                .as_deref(),
            Some("empty")
        );
    })
    .unwrap();
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn explorer_sashes_resize_independently_and_save_on_release(cx: &mut gpui::TestAppContext) {
    use gpui::MouseButton::Left;
    let temp = tempfile::tempdir().unwrap();
    let state = temp.path().join("state");
    let project = temp.path().join("project");
    std::fs::create_dir(&project).unwrap();
    let view = cx.add_window(|_, cx| {
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(state.clone()), false, cx);
        root.app
            .apply_gpui_action(GpuiAction::AddProjectPath(project));
        let snap = root.app.gpui_snapshot(960., 640., 4.);
        if !snap.toolbar.right_open || snap.right_tab != SideTab::Files {
            root.app
                .apply_gpui_action(GpuiAction::SelectSideTab(SideTab::Files));
        }
        if !root
            .app
            .gpui_snapshot(960., 640., 4.)
            .side_panels
            .outline_open
        {
            root.app.apply_gpui_action(GpuiAction::OutlineToggle);
        }
        root
    });
    for (sash, delta, expected) in [("outline-sash", 60., 160), ("timeline-sash", 40., 180)] {
        cx.refresh().unwrap();
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        let start = visual.debug_bounds(sash).unwrap().center();
        let end = gpui::point(start.x, start.y + gpui::px(delta));
        visual.simulate_mouse_down(start, Left, Default::default());
        visual.simulate_mouse_move(end, Some(Left), Default::default());
        view.update(cx, |root,_,_| {
            assert!(matches!(root.active_drag,Some(super::DragTarget::ExplorerPane {height,..}) if height == expected));
            let prefs = &root.app.state.editor_prefs;
            assert_eq!(if sash == "outline-sash" {prefs.explorer_outline_height} else {prefs.explorer_timeline_height},220);
        }).unwrap();
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        visual.simulate_mouse_up(end, Left, Default::default());
        view.update(cx, |root, _, cx| {
            if sash == "outline-sash" {
                assert_eq!(root.app.state.editor_prefs.explorer_outline_height, 160);
                root.dispatch(GpuiAction::OutlineToggle, cx);
                root.dispatch(
                    GpuiAction::Timeline(crate::file_timeline::Action::Toggle),
                    cx,
                );
            }
        })
        .unwrap();
    }
    let saved: crate::workspace::Workspace =
        serde_json::from_slice(&std::fs::read(state.join("workspace.json")).unwrap()).unwrap();
    assert_eq!(
        (
            saved.editor_prefs.explorer_outline_height,
            saved.editor_prefs.explorer_timeline_height
        ),
        (160, 180)
    );
    view.update(cx, |root, _, cx| {
        root.dispatch(GpuiAction::ExplorerToggleFolder, cx)
    })
    .unwrap();
    cx.refresh().unwrap();
    assert!(
        gpui::VisualTestContext::from_window(view.into(), cx)
            .debug_bounds("timeline-sash")
            .is_none()
    );
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn explorer_folder_fold_persists_and_header_creation_reopens_the_project_root(
    cx: &mut gpui::TestAppContext,
) {
    let temp = tempfile::tempdir().unwrap();
    let state = temp.path().join("state");
    let project = temp.path().join("project");
    let file = project.join("notes.txt");
    std::fs::create_dir(&project).unwrap();
    std::fs::write(&file, "notes").unwrap();
    let view = cx.add_window(|_, cx| {
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(state.clone()), false, cx);
        root.app
            .apply_gpui_action(GpuiAction::AddProjectPath(project.clone()));
        root.app
            .apply_gpui_action(GpuiAction::OpenDocumentPath(file));
        let s = root.app.gpui_snapshot(960., 640., 4.);
        if !s.toolbar.right_open || s.right_tab != SideTab::Files {
            root.app
                .apply_gpui_action(GpuiAction::SelectSideTab(SideTab::Files));
        }
        root
    });
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    let head = visual.debug_bounds("explorer-folder-head").unwrap();
    let head = gpui::point(head.left() + gpui::px(6.), head.center().y);
    visual.simulate_click(head, Default::default());
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    assert!(visual.debug_bounds("explorer-file-row-0").is_none());
    assert!(visual.debug_bounds("open-editor-0").is_some());
    view.update(cx, |root, _, cx| {
        // Release the workspace lock before opening the same profile again.
        root.app = crate::app::Tessel::new_for_gpui_in_dir(
            Some(temp.path().join("scratch")),
            false,
            || {},
        );
        root.app = crate::app::Tessel::new_for_gpui_in_dir(Some(state), false, || {});
        assert!(
            !root
                .app
                .gpui_snapshot(960., 640., 4.)
                .side_panels
                .folder_shown
        );
        cx.notify();
    })
    .unwrap();
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    let restored = visual.debug_bounds("explorer-folder-head").unwrap();
    visual.simulate_mouse_move(restored.center(), None, Default::default());
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    let add = visual.debug_bounds("gpui-ex-new-file").unwrap().center();
    visual.simulate_mouse_move(add, None, Default::default());
    visual.simulate_click(add, Default::default());
    view.update(cx, |root, _, _| {
        let s = root.app.gpui_snapshot(960., 640., 4.);
        assert!(s.side_panels.folder_shown);
        assert_eq!(
            std::fs::canonicalize(s.modals.prompt_modal.unwrap().subtitle).unwrap(),
            std::fs::canonicalize(&project).unwrap()
        );
    })
    .unwrap();
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn explorer_open_editors_controls_save_select_fold_and_close(cx: &mut gpui::TestAppContext) {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("workspace");
    std::fs::create_dir(&dir).unwrap();
    let mut docs = Vec::new();
    for name in ["one.txt", "two.txt"] {
        let path = dir.join(name);
        std::fs::write(&path, name).unwrap();
        let mut doc = crate::files::Document::open(&dir, &path).unwrap();
        doc.text.push_str(" edited");
        docs.push(doc);
    }
    let view = cx.add_window(|_, cx| {
        let mut root =
            super::TesselGpuiRoot::new_in_dir(Some(temp.path().join("state")), false, cx);
        root.app
            .apply_gpui_action(GpuiAction::AddProjectPath(dir.clone()));
        root.app.install_editor_input_fixture(docs, 1);
        let snap = root.app.gpui_snapshot(960., 640., 4.);
        if !snap.toolbar.right_open || snap.right_tab != SideTab::Files {
            root.app
                .apply_gpui_action(GpuiAction::SelectSideTab(SideTab::Files));
        }
        root
    });
    for selector in [
        "open-editors-head",
        "open-editors-head",
        "open-editor-0",
        "open-editors-save-all",
        "open-editors-close-all",
    ] {
        cx.refresh().unwrap();
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        let point = visual.debug_bounds(selector).expect(selector).center();
        visual.simulate_click(point, Default::default());
        if selector == "open-editor-0" {
            view.update(cx, |root, _, _| {
                assert!(
                    root.app
                        .gpui_editor_document()
                        .unwrap()
                        .path
                        .ends_with("one.txt")
                )
            })
            .unwrap();
        }
    }
    view.update(cx, |root, _, _| {
        assert!(
            root.app
                .gpui_snapshot(960., 640., 4.)
                .side_panels
                .open_editors
                .is_empty()
        )
    })
    .unwrap();
    for name in ["one.txt", "two.txt"] {
        assert_eq!(
            std::fs::read_to_string(dir.join(name)).unwrap(),
            format!("{name} edited")
        );
    }
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn explorer_insert_path_menu_pastes_selected_row_and_focuses_the_terminal(
    cx: &mut gpui::TestAppContext,
) {
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("project");
    std::fs::create_dir(&project).unwrap();
    std::fs::write(project.join("my report.txt"), "fixture").unwrap();
    let mut channel = None;
    let view = cx.add_window(|_, cx| {
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(dir.path().join("state")), false, cx);
        root.app
            .apply_gpui_action(GpuiAction::AddProjectPath(project));
        channel = Some(root.app.install_terminal_find_fixture());
        let snapshot = root.app.gpui_snapshot(960., 640., 4.);
        if !snapshot.toolbar.right_open || snapshot.right_tab != SideTab::Files {
            root.app
                .apply_gpui_action(GpuiAction::SelectSideTab(SideTab::Files));
        }
        root
    });
    let (id, input) = channel.unwrap();
    let end = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        cx.refresh().unwrap();
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        if let Some(row) = visual.debug_bounds("explorer-file-row-0") {
            visual.simulate_mouse_down(row.center(), gpui::MouseButton::Right, Default::default());
            visual.simulate_mouse_up(row.center(), gpui::MouseButton::Right, Default::default());
            break;
        }
        assert!(std::time::Instant::now() < end);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    let choice = visual.debug_bounds("explorer-context-InsertPath").unwrap();
    visual.simulate_click(choice.center(), Default::default());
    assert_eq!(input.try_recv().unwrap(), br#""my report.txt""#);
    view.update(cx, |root, window, _| {
        assert_eq!(
            root.focus_input,
            super::FocusInputTarget::Terminal(Some(id))
        );
        assert!(root.focus_handle.is_focused(window));
    })
    .unwrap();
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn explorer_compact_parent_click_targets_that_folder_for_rename(test: &mut gpui::TestAppContext) {
    let platform = gpui_platform::current_platform(true);
    let cx = &mut gpui::TestAppContext::build_with_text_system(
        test.dispatcher.clone(),
        None,
        platform.text_system(),
    );
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("project");
    let parent = project.join("parent");
    std::fs::create_dir_all(parent.join("child")).unwrap();
    let view = cx.add_window(|_, cx| {
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(dir.path().join("state")), false, cx);
        root.app
            .apply_gpui_action(GpuiAction::AddProjectPath(project));
        let snap = root.app.gpui_snapshot(960., 640., 4.);
        if !snap.toolbar.right_open || snap.right_tab != SideTab::Files {
            root.app
                .apply_gpui_action(GpuiAction::SelectSideTab(SideTab::Files));
        }
        if !root
            .app
            .gpui_snapshot(960., 640., 4.)
            .side_panels
            .explorer
            .compact_folders
        {
            root.app
                .apply_gpui_action(GpuiAction::ExplorerToggleCompact);
        }
        root
    });
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    let mut opened_parent = false;
    loop {
        cx.refresh().unwrap();
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        if let Some(outer) = visual.debug_bounds("explorer-crumb-0-0") {
            let inner = visual.debug_bounds("explorer-crumb-0-1").unwrap();
            assert!(outer.size.width > gpui::px(0.) && outer.right() <= inner.left());
            visual.simulate_click(outer.center(), Default::default());
            visual.simulate_keystrokes("f2");
            break;
        }
        if !opened_parent && let Some(row) = visual.debug_bounds("explorer-file-row-0") {
            visual.simulate_click(row.center(), Default::default());
            opened_parent = true;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "compact path did not appear"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let snap = view
        .update(cx, |root, _, _| root.app.gpui_snapshot(960., 640., 4.))
        .unwrap();
    let rename = snap
        .modals
        .prompt_modal
        .expect("F2 on clicked compact segment");
    assert_eq!(rename.draft, "parent");
    assert_eq!(
        std::fs::canonicalize(&rename.subtitle).unwrap(),
        std::fs::canonicalize(&parent).unwrap()
    );
    view.update(cx, |root, _, cx| {
        root.dispatch(GpuiAction::CancelPromptModal, cx)
    })
    .unwrap();
    for (selector, expected) in [
        ("explorer-crumb-0-1", parent.join("child")),
        ("explorer-crumb-0-0", parent.clone()),
    ] {
        cx.refresh().unwrap();
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        let point = visual.debug_bounds(selector).unwrap().center();
        visual.simulate_mouse_down(point, gpui::MouseButton::Right, Default::default());
        visual.simulate_mouse_up(point, gpui::MouseButton::Right, Default::default());
        cx.refresh().unwrap();
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        assert!(visual.debug_bounds("explorer-context-Reveal").is_some());
        assert!(
            visual
                .debug_bounds("explorer-context-TerminalHere")
                .is_some()
        );
        let choice = visual
            .debug_bounds("explorer-context-Rename")
            .expect("right-click opens the explorer menu");
        visual.simulate_click(choice.center(), Default::default());
        view.update(cx, |root, _, cx| {
            let dialog = root
                .app
                .gpui_snapshot(960., 640., 4.)
                .modals
                .prompt_modal
                .unwrap();
            assert_eq!(
                std::fs::canonicalize(dialog.subtitle).unwrap(),
                std::fs::canonicalize(expected).unwrap()
            );
            root.dispatch(GpuiAction::CancelPromptModal, cx);
        })
        .unwrap();
    }
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn explorer_file_row_previews_then_pins_with_a_double_click(cx: &mut gpui::TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("project");
    std::fs::create_dir(&project).unwrap();
    std::fs::write(project.join("example.txt"), "example").unwrap();
    std::fs::write(project.join("other.txt"), "second file").unwrap();
    let view = cx.add_window(|_, cx| {
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(dir.path().join("state")), false, cx);
        root.app
            .apply_gpui_action(GpuiAction::AddProjectPath(project));
        let snapshot = root.app.gpui_snapshot(960., 640., 4.);
        if !snapshot.toolbar.right_open || snapshot.right_tab != SideTab::Files {
            root.app
                .apply_gpui_action(GpuiAction::SelectSideTab(SideTab::Files));
        }
        root
    });
    for click_count in [1, 2] {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let bounds = loop {
            cx.refresh().unwrap();
            let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
            if let Some(bounds) = visual.debug_bounds("explorer-file-row-0") {
                break bounds;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "file row did not appear"
            );
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        let position = bounds.center();
        visual.simulate_event(gpui::MouseDownEvent {
            position,
            button: gpui::MouseButton::Left,
            click_count,
            ..Default::default()
        });
        visual.simulate_event(gpui::MouseUpEvent {
            position,
            button: gpui::MouseButton::Left,
            click_count,
            ..Default::default()
        });
        loop {
            let preview = view
                .update(cx, |root, _, _| {
                    root.app.poll_for_gpui();
                    root.app
                        .gpui_snapshot(960., 640., 4.)
                        .view_tabs
                        .iter()
                        .find(|t| t.title == "example.txt")
                        .map(|t| t.preview)
                })
                .unwrap();
            if let Some(preview) = preview {
                assert_eq!(preview, click_count == 1);
                break;
            }
            assert!(std::time::Instant::now() < deadline, "file did not open");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    visual.simulate_keystrokes("end");
    view.update(cx, |root, _, _| {
        let snapshot = root.app.gpui_snapshot(960., 640., 4.);
        assert!(
            snapshot
                .side_panels
                .explorer
                .rows
                .iter()
                .any(|r| r.selected && r.name == "other.txt")
        );
        assert!(!snapshot.view_tabs.iter().any(|t| t.title == "other.txt"));
    })
    .unwrap();
    gpui::VisualTestContext::from_window(view.into(), cx).simulate_keystrokes("enter");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        if view
            .update(cx, |root, _, _| {
                root.app.poll_for_gpui();
                root.app
                    .gpui_snapshot(960., 640., 4.)
                    .view_tabs
                    .iter()
                    .any(|t| t.title == "other.txt" && t.preview)
            })
            .unwrap()
        {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "Enter did not open the selected file"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn view_tab_layout_keeps_long_unicode_titles_and_controls_separate(
    test: &mut gpui::TestAppContext,
) {
    use crate::files::Document;
    let platform = gpui_platform::current_platform(true);
    let cx = &mut gpui::TestAppContext::build_with_text_system(
        test.dispatcher.clone(),
        None,
        platform.text_system(),
    );
    let dir = tempfile::tempdir().unwrap();
    let name = format!("É{}.rs", "long".repeat(12));
    let mut docs = Vec::new();
    for (folder, filename) in [("alpha", name.clone()), ("beta", name.to_lowercase())] {
        let parent = dir.path().join(folder);
        std::fs::create_dir(&parent).unwrap();
        let path = parent.join(filename);
        std::fs::write(&path, "original").unwrap();
        docs.push(Document::open(dir.path(), &path).unwrap());
    }
    docs[0].text.push('!');
    let path = docs[0].path.clone();
    docs.push(Document::from_diff(
        dir.path(),
        path,
        format!("{name} (diff)"),
        "+line".into(),
        false,
    ));
    let view = cx.add_window(|_, cx| {
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(dir.path().join("state")), false, cx);
        root.app.install_editor_input_fixture(docs, 0);
        root
    });
    cx.refresh().unwrap();
    let snapshot = view
        .update(cx, |root, _, _| root.app.gpui_snapshot(960., 640., 4.))
        .unwrap();
    assert_eq!(snapshot.view_tabs[1].title, format!("{name} · alpha"));
    assert_eq!(
        snapshot.view_tabs[2].title,
        format!("{} · beta", name.to_lowercase())
    );
    assert_eq!(snapshot.view_tabs[3].title, format!("{name} (diff)"));
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    let tab = visual.debug_bounds("view-tab-1").unwrap();
    let label = visual.debug_bounds("view-tab-label-1").unwrap();
    let dot = visual.debug_bounds("view-tab-dirty-1").unwrap();
    let close = visual.debug_bounds("view-tab-close-1").unwrap();
    assert!(tab.size.width <= gpui::px(220.) && label.size.width > gpui::px(0.));
    assert_eq!(dot.size.width, gpui::px(7.));
    assert_eq!(close.size.width, gpui::px(18.));
    assert!(
        label.right() <= dot.left() && dot.right() <= close.left() && close.right() <= tab.right()
    );
    let other = visual.debug_bounds("view-tab-2").unwrap();
    visual.simulate_mouse_move(other.center(), None, Default::default());
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    let other_close = visual.debug_bounds("view-tab-close-2").unwrap();
    visual.simulate_click(other_close.center(), Default::default());
    let after = view
        .update(cx, |root, _, _| root.app.gpui_snapshot(960., 640., 4.))
        .unwrap();
    assert_eq!(after.view_tabs.len(), 3);
    assert_eq!(after.view_tabs[1].title, name);
    assert!(after.view_tabs[1].selected);
}

#[cfg(feature = "visual-test")]
#[gpui::test]
fn split_divider_keyboard_resizes_only_its_axis_and_persists(cx: &mut gpui::TestAppContext) {
    use crate::layout_broadcast_ui::LayoutMenuAction;
    use crate::pane_grid::{GridPreset, PaneNode, SplitDir};
    let temp = tempfile::tempdir().unwrap();
    let state = temp.path().join("state");
    let view = cx.add_window(|window, cx| {
        window.activate();
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(state.clone()), false, cx);
        root.dispatch(GpuiAction::AddProjectPath(temp.path().to_owned()), cx);
        for _ in 0..2 {
            root.app.install_terminal_find_fixture();
        }
        root
    });
    cx.simulate_window_resize(view.into(), gpui::size(gpui::px(1400.), gpui::px(840.)));
    let saved_sizes = || {
        let workspace: crate::workspace::Workspace =
            serde_json::from_slice(&std::fs::read(state.join("workspace.json")).unwrap()).unwrap();
        let key = crate::terminal_layout::project_key(workspace.active_project);
        match workspace.terminal_layouts[&key].tree.as_ref().unwrap() {
            PaneNode::Split { sizes, .. } => sizes.clone(),
            _ => panic!("Expected the saved two-pane split"),
        }
    };
    for preset in [GridPreset::OneByTwo, GridPreset::TwoByOne] {
        let divider = view
            .update(cx, |root, _, cx| {
                root.dispatch(
                    GpuiAction::ChooseLayout(LayoutMenuAction::ApplyPreset(preset)),
                    cx,
                );
                root.app.gpui_snapshot(1000., 700., 4.).dividers.remove(0)
            })
            .unwrap();
        let selector: &'static str = Box::leak(
            format!("split-divider-{}-{}", divider.split_id, divider.index).into_boxed_str(),
        );
        cx.refresh().unwrap();
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        let point = visual.debug_bounds(selector).unwrap().center();
        visual.simulate_click(point, Default::default());
        let focused = view
            .update(cx, |_, window, cx| window.focused(cx))
            .unwrap()
            .unwrap();
        cx.simulate_keystrokes(view.into(), "tab");
        view.update(cx, |_, window, cx| {
            assert_ne!(window.focused(cx), Some(focused.clone()));
            window.focus_prev(cx);
            assert_eq!(window.focused(cx), Some(focused.clone()));
        })
        .unwrap();
        let (forward, back, wrong) = match divider.dir {
            SplitDir::Row => ("right", "left", "down"),
            SplitDir::Col => ("down", "up", "right"),
        };
        let before = saved_sizes();
        assert_eq!(before, [50., 50.], "initial geometry for {preset:?}");
        cx.simulate_keystrokes(view.into(), wrong);
        assert_eq!(saved_sizes(), before);
        cx.simulate_keystrokes(view.into(), forward);
        assert_eq!(
            saved_sizes(),
            [52., 48.],
            "{selector} should move by two percentage points"
        );
        cx.simulate_keystrokes(view.into(), back);
        assert_eq!(saved_sizes(), before);
        for _ in 0..24 {
            cx.simulate_keystrokes(view.into(), back);
        }
        assert_eq!(saved_sizes(), [6., 94.]);
        cx.simulate_keystrokes(view.into(), forward);
        assert_eq!(saved_sizes(), [8., 92.]);
        for _ in 0..21 {
            cx.simulate_keystrokes(view.into(), forward);
        }
        assert_eq!(saved_sizes(), before);
    }
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn side_browser_address_reflows_at_the_reference_breakpoint(cx: &mut gpui::TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let view = cx.add_window(|_, cx| {
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(dir.path().to_owned()), false, cx);
        root.dispatch(GpuiAction::NewSideBrowser, cx);
        root
    });
    cx.simulate_window_resize(view.into(), gpui::size(gpui::px(1800.), gpui::px(900.)));
    for (width, narrow) in [(520., true), (521., false), (360., true)] {
        view.update(cx, |root, _, cx| {
            root.right_width = width;
            cx.notify();
        })
        .unwrap();
        cx.refresh().unwrap();
        let mut ui = gpui::VisualTestContext::from_window(view.into(), cx);
        let back = ui.debug_bounds("side-browser-back").unwrap();
        let address = ui.debug_bounds("side-browser-address").unwrap();
        assert_eq!(address.size.height, gpui::px(28.));
        view.update(cx, |root, w, cx| w.focus(&root.focus_handle, cx))
            .unwrap();
        ui.simulate_click(
            address.origin + gpui::point(gpui::px(17.), gpui::px(14.)),
            Default::default(),
        );
        view.update(cx, |root, w, cx| {
            assert!(root.side_browser_input.focused(w, cx))
        })
        .unwrap();
        if narrow {
            assert!(address.top() >= back.bottom());
            assert!(address.size.width >= gpui::px(width - 22.));
        } else {
            assert!(address.left() > back.right());
            assert!(address.top() < back.bottom());
        }
    }
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn close_side_browser_tabs_using_mouse(cx: &mut gpui::TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut ids = Vec::new();
    let view = cx.add_window(|_, cx| {
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(dir.path().join("state")), false, cx);
        root.dispatch(GpuiAction::AddProjectPath(dir.path().to_owned()), cx);
        for _ in 0..2 {
            root.app
                .execute_palette_command(&eframe::egui::Context::default(), "browser");
            root.app.browser = crate::browser::Browser::default();
            root.dispatch(GpuiAction::DockBrowser(root.app.browser.tab_id), cx);
            ids.push(root.app.selected_side_browser.unwrap());
        }
        root.dispatch(GpuiAction::ToggleRightFullscreen, cx);
        root
    });
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    let button = visual
        .debug_bounds(Box::leak(
            format!("side-browser-close-{}", ids[0]).into_boxed_str(),
        ))
        .unwrap();
    visual.simulate_click(button.center(), Default::default());
    view.update(cx, |root, _, _| {
        assert_eq!(root.app.side_browsers.len(), 1);
        assert_eq!(root.app.selected_side_browser, Some(ids[1]));
    })
    .unwrap();
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    let tab = visual
        .debug_bounds(Box::leak(
            format!("side-browser-tab-{}", ids[1]).into_boxed_str(),
        ))
        .unwrap()
        .center();
    visual.simulate_mouse_down(tab, gpui::MouseButton::Middle, Default::default());
    visual.simulate_mouse_up(tab, gpui::MouseButton::Middle, Default::default());
    view.update(cx, |root, _, _| assert!(root.app.side_browsers.is_empty()))
        .unwrap();
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn side_page_drops_on_expanded_project_and_collapsed_rail(cx: &mut gpui::TestAppContext) {
    use gpui::MouseButton::Left;
    let dir = tempfile::tempdir().unwrap();
    let mut projects = Vec::new();
    let view = cx.add_window(|_, cx| {
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(dir.path().join("state")), false, cx);
        root.right_width = 720.;
        for name in ["destination", "origin"] {
            let path = dir.path().join(name);
            std::fs::create_dir(&path).unwrap();
            root.dispatch(GpuiAction::AddProjectPath(path), cx);
            projects.push(
                root.app
                    .gpui_snapshot(960., 640., 4.)
                    .projects
                    .iter()
                    .find(|p| p.active)
                    .unwrap()
                    .id,
            );
        }
        root
    });
    cx.simulate_window_resize(view.into(), gpui::size(gpui::px(1800.), gpui::px(900.)));
    for (expanded, target, selector) in [
        (true, projects[0], "gpui-proj-header"),
        (false, projects[1], "gpui-rail-proj"),
    ] {
        let id = view
            .update(cx, |root, _, cx| {
                if root.app.gpui_snapshot(960., 640., 4.).toolbar.left_open != expanded {
                    root.dispatch(GpuiAction::ToggleLeftSidebar, cx);
                }
                root.dispatch(GpuiAction::NewSideBrowser, cx);
                root.app.selected_side_browser.unwrap()
            })
            .unwrap();
        cx.refresh().unwrap();
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        let tab = visual
            .debug_bounds(Box::leak(format!("side-browser-tab-{id}").into_boxed_str()))
            .unwrap();
        let start = gpui::point(tab.origin.x + gpui::px(10.), tab.center().y);
        let end = visual
            .debug_bounds(Box::leak(format!("{selector}-{target}").into_boxed_str()))
            .unwrap()
            .center();
        visual.simulate_mouse_down(start, Left, Default::default());
        visual.simulate_mouse_move(
            start + gpui::point(gpui::px(10.), gpui::px(0.)),
            Some(Left),
            Default::default(),
        );
        visual.simulate_mouse_move(end, Some(Left), Default::default());
        visual.simulate_mouse_up(end, Left, Default::default());
        view.update(cx, |root, _, cx| {
            root.dispatch(
                GpuiAction::UndockBrowserToProject {
                    page: id,
                    project: if target == projects[0] {
                        projects[1]
                    } else {
                        projects[0]
                    },
                },
                cx,
            );
            let snapshot = root.app.gpui_snapshot(960., 640., 4.);
            assert!(snapshot.projects.iter().any(|p| p.id == target && p.active));
            assert!(snapshot.side_browser_tabs.is_empty());
            assert!(
                snapshot
                    .view_tabs
                    .iter()
                    .any(|tab| tab.selected && tab.browser_id.is_some())
            );
        })
        .unwrap();
    }
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn side_page_mouse_drop_targets_the_terminal_under_pointer(cx: &mut gpui::TestAppContext) {
    use gpui::MouseButton::Left;
    let dir = tempfile::tempdir().unwrap();
    let view = cx.add_window(|_, cx| {
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(dir.path().join("state")), false, cx);
        root.dispatch(GpuiAction::AddProjectPath(dir.path().to_owned()), cx);
        for _ in 0..2 {
            root.dispatch(GpuiAction::LaunchClaudeChat, cx);
        }
        root.dispatch(GpuiAction::NewSideBrowser, cx);
        root.right_width = 640.;
        root
    });
    cx.simulate_window_resize(view.into(), gpui::size(gpui::px(1800.), gpui::px(900.)));
    cx.refresh().unwrap();
    let (side, pane) = view
        .update(cx, |root, _, _| {
            let snapshot = root.app.gpui_snapshot(1800., 900., 4.);
            (
                root.app.selected_side_browser.unwrap(),
                snapshot
                    .tiles
                    .iter()
                    .find(|tile| !tile.active)
                    .unwrap()
                    .session_id,
            )
        })
        .unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    let tab = visual
        .debug_bounds(Box::leak(
            format!("side-browser-tab-{side}").into_boxed_str(),
        ))
        .unwrap();
    let start = gpui::point(tab.origin.x + gpui::px(10.), tab.center().y);
    let end = visual
        .debug_bounds(Box::leak(format!("pane-drop-{pane}").into_boxed_str()))
        .unwrap()
        .center();
    visual.simulate_mouse_down(start, Left, Default::default());
    visual.simulate_mouse_move(
        start + gpui::point(gpui::px(12.), gpui::px(0.)),
        Some(Left),
        Default::default(),
    );
    visual.simulate_mouse_move(end, Some(Left), Default::default());
    visual.simulate_mouse_up(end, Left, Default::default());
    view.update(cx, |root, _, cx| {
        let snapshot = root.app.gpui_snapshot(1800., 900., 4.);
        assert!(snapshot.side_browser_tabs.is_empty());
        assert!(
            snapshot
                .view_tabs
                .iter()
                .any(|t| t.selected && t.browser_id.is_some())
        );
        root.dispatch(GpuiAction::SelectWorkTab, cx);
        assert!(
            root.app
                .gpui_snapshot(1800., 900., 4.)
                .tiles
                .iter()
                .any(|tile| tile.session_id == pane && tile.active)
        );
    })
    .unwrap();
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn side_page_mouse_drop_before_selected_browser_preserves_other_tabs(
    cx: &mut gpui::TestAppContext,
) {
    use gpui::MouseButton::Left;
    let dir = tempfile::tempdir().unwrap();
    let mut initial = Vec::new();
    let view = cx.add_window(|_, cx| {
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(dir.path().join("state")), false, cx);
        root.dispatch(GpuiAction::AddProjectPath(dir.path().to_owned()), cx);
        for _ in 0..3 {
            root.app
                .execute_palette_command(&eframe::egui::Context::default(), "browser");
            initial.push(root.app.browser.tab_id);
        }
        root.dispatch(GpuiAction::SelectBrowserPage(initial[1]), cx);
        root.dispatch(GpuiAction::NewSideBrowser, cx);
        root.right_width = 640.;
        root
    });
    cx.simulate_window_resize(view.into(), gpui::size(gpui::px(1800.), gpui::px(900.)));
    cx.refresh().unwrap();
    let side = view
        .update(cx, |root, _, _| root.app.selected_side_browser.unwrap())
        .unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    let tab = visual
        .debug_bounds(Box::leak(
            format!("side-browser-tab-{side}").into_boxed_str(),
        ))
        .unwrap();
    let start = gpui::point(tab.origin.x + gpui::px(10.), tab.center().y);
    let rect = visual.debug_bounds("browser-center-drop").unwrap();
    let end = gpui::point(rect.origin.x + gpui::px(64.), rect.center().y);
    visual.simulate_mouse_down(start, Left, Default::default());
    visual.simulate_mouse_move(
        start + gpui::point(gpui::px(12.), gpui::px(0.)),
        Some(Left),
        Default::default(),
    );
    visual.simulate_mouse_move(end, Some(Left), Default::default());
    visual.simulate_mouse_up(end, Left, Default::default());
    view.update(cx, |root, _, _| {
        let snapshot = root.app.gpui_snapshot(1800., 900., 4.);
        let ids: Vec<_> = snapshot
            .view_tabs
            .iter()
            .filter_map(|tab| tab.browser_id)
            .collect();
        assert!(snapshot.side_browser_tabs.is_empty());
        assert_eq!(
            ids,
            [initial[0], root.app.browser.tab_id, initial[1], initial[2]]
        );
    })
    .unwrap();
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn browser_tab_drags_into_right_panel_and_returns(cx: &mut gpui::TestAppContext) {
    use gpui::MouseButton::Left;
    let dir = tempfile::tempdir().unwrap();
    let view = cx.add_window(|_, cx| {
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(dir.path().join("state")), false, cx);
        root.dispatch(GpuiAction::AddProjectPath(dir.path().to_owned()), cx);
        root.app
            .execute_palette_command(&eframe::egui::Context::default(), "browser");
        // This fixture exercises pointer routing without an OS browser window.
        root.app.browser = crate::browser::Browser::default();
        root.dispatch(GpuiAction::SelectWorkTab, cx);
        if !root.app.gpui_snapshot(960., 640., 4.).toolbar.right_open {
            root.dispatch(GpuiAction::ToggleRightSidebar, cx);
        }
        root
    });
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    let src = visual.debug_bounds("view-tab-1").unwrap().center();
    let dst = visual.debug_bounds("browser-side-drop").unwrap().center();
    visual.simulate_mouse_down(src, Left, Default::default());
    visual.simulate_mouse_move(
        src + gpui::point(gpui::px(12.), gpui::px(0.)),
        Some(Left),
        Default::default(),
    );
    visual.simulate_mouse_move(dst, Some(Left), Default::default());
    visual.simulate_mouse_up(dst, Left, Default::default());
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    let button = visual.debug_bounds("side-browser-return").unwrap();
    visual.simulate_click(button.center(), Default::default());
    let snapshot = view
        .update(cx, |root, _, _| root.app.gpui_snapshot(960., 640., 4.))
        .unwrap();
    assert!(snapshot.side_browser_tabs.is_empty());
    assert!(
        snapshot
            .view_tabs
            .iter()
            .any(|tab| tab.browser_id.is_some() && tab.selected)
    );
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn tab_sound_click_unmutes_without_selecting_browser(cx: &mut gpui::TestAppContext) {
    use crate::app::gpui_bridge::GpuiAction;
    let dir = tempfile::tempdir().unwrap();
    let view = cx.add_window(|_, cx| {
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(dir.path().join("state")), false, cx);
        root.app
            .apply_gpui_action(GpuiAction::AddProjectPath(dir.path().to_owned()));
        for command in ["browser", "browser:mute"] {
            root.app
                .execute_palette_command(&eframe::egui::Context::default(), command);
        }
        root.app.apply_gpui_action(GpuiAction::SelectWorkTab);
        root
    });
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    let sound = visual.debug_bounds("view-tab-sound-1").unwrap();
    visual.simulate_click(sound.center(), Default::default());
    let tabs = view
        .update(cx, |root, _, _| {
            root.app.gpui_snapshot(960., 640., 4.).view_tabs
        })
        .unwrap();
    assert!(tabs[0].selected);
    assert!(!tabs[1].selected);
    assert_eq!(tabs[1].sound, None);
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn view_tab_mouse_gestures_keep_preview_and_confirm_dirty_close(cx: &mut gpui::TestAppContext) {
    use crate::files::Document;
    use gpui::MouseButton::{Left, Middle, Right};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("preview.txt");
    std::fs::write(&path, "original").unwrap();
    let mut doc = Document::open(dir.path(), &path).unwrap();
    doc.unpinned_preview = true;
    let view = cx.add_window(|_, cx| {
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(dir.path().join("state")), false, cx);
        root.app.install_editor_input_fixture(vec![doc], 0);
        root
    });
    let snapshot = |cx: &mut gpui::TestAppContext| {
        view.update(cx, |root, _, _| root.app.gpui_snapshot(960., 640., 4.))
            .unwrap()
    };
    let click = |cx: &mut gpui::TestAppContext, selector: &'static str, button, click_count| {
        cx.refresh().unwrap();
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        let position = visual.debug_bounds(selector).unwrap().center();
        visual.simulate_event(gpui::MouseDownEvent {
            position,
            button,
            click_count,
            ..Default::default()
        });
        visual.simulate_event(gpui::MouseUpEvent {
            position,
            button,
            click_count,
            ..Default::default()
        });
    };
    click(cx, "view-tab-1", Left, 1);
    assert!(snapshot(cx).view_tabs[1].preview);
    view.update(cx, |root, window, cx| {
        root.focus_handle.focus(window, cx);
        for _ in 0..128 {
            window.focus_next(cx);
            if window
                .context_stack()
                .iter()
                .any(|context| context.contains("TesselViewTab"))
            {
                return;
            }
        }
        panic!("center tabs must be reachable in the window tab order");
    })
    .unwrap();
    assert!(snapshot(cx).view_tabs[1].selected);
    cx.simulate_keystrokes(view.into(), "enter");
    assert!(snapshot(cx).view_tabs[0].selected);
    cx.simulate_keystrokes(view.into(), "tab space");
    assert!(snapshot(cx).view_tabs[1].selected);
    assert!(snapshot(cx).view_tabs[1].preview);
    cx.simulate_keystrokes(view.into(), "shift-tab enter");
    assert!(snapshot(cx).view_tabs[0].selected);
    click(cx, "view-tab-1", Left, 2);
    assert!(!snapshot(cx).view_tabs[1].preview);
    click(cx, "view-tab-0", Middle, 1);
    click(cx, "view-tab-1", Right, 1);
    assert_eq!(snapshot(cx).view_tabs.len(), 2);
    view.update(cx, |root, _, _| {
        let mut doc = Document::open(dir.path(), &path).unwrap();
        doc.text.push('!');
        root.app.install_editor_input_fixture(vec![doc], 0);
    })
    .unwrap();
    click(cx, "view-tab-1", Middle, 1);
    let result = snapshot(cx);
    assert_eq!(result.view_tabs.len(), 2);
    assert!(result.modals.confirm_modal.is_some());
    assert_eq!(std::fs::read_to_string(path).unwrap(), "original");
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn settings_language_buttons_persist_system_and_manual_choices(cx: &mut gpui::TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let view = cx.add_window(|_, cx| {
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(dir.path().into()), false, cx);
        root.app
            .apply_gpui_action(GpuiAction::OpenSettingsPage("general".into()));
        root
    });
    let system_french =
        crate::i18n::Language::from_preferred(crate::regional_date::preferred_languages())
            == crate::i18n::Language::French;
    for (button, automatic, french) in [
        ("gpui-st-lang-en", false, false),
        ("gpui-st-lang-fr", false, true),
        ("gpui-st-lang-system", true, system_french),
    ] {
        cx.refresh().unwrap();
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        let center = visual.debug_bounds(button).unwrap().center();
        visual.simulate_click(center, Default::default());
        view.update(cx, |root, _, _| {
            let snapshot = root.app.gpui_snapshot(960., 640., 4.);
            assert_eq!(snapshot.french, french);
            assert_eq!(snapshot.settings.unwrap().follow_system_language, automatic);
        })
        .unwrap();
        let saved: crate::workspace::Workspace =
            serde_json::from_slice(&std::fs::read(dir.path().join("workspace.json")).unwrap())
                .unwrap();
        assert_eq!(saved.follow_system_language, automatic);
    }
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn settings_search_edits_matching_rows_across_pages(cx: &mut gpui::TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let view = cx.add_window(|_, cx| {
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(dir.path().into()), false, cx);
        root.app
            .apply_gpui_action(GpuiAction::SetLanguage { french: false });
        root.app
            .apply_gpui_action(GpuiAction::OpenSettingsPage("general".into()));
        root.app
            .apply_gpui_action(GpuiAction::SetSettingsSearch("WRAP word".into()));
        root
    });
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    assert!(visual.debug_bounds("gpui-st-ed-dwrap").is_some());
    assert!(visual.debug_bounds("gpui-st-ed-syn").is_none());
    let point = visual.debug_bounds("gpui-st-ed-wrap").unwrap().center();
    let before = view
        .update(cx, |root, _, _| {
            root.app
                .gpui_snapshot(960., 640., 4.)
                .settings
                .unwrap()
                .editor_prefs
                .word_wrap
        })
        .unwrap();
    gpui::VisualTestContext::from_window(view.into(), cx).simulate_click(point, Default::default());
    view.update(cx, |root, _, _| {
        let settings = root.app.gpui_snapshot(960., 640., 4.).settings.unwrap();
        assert_ne!(before, settings.editor_prefs.word_wrap);
        assert_eq!(settings.active_page_id, "general");
    })
    .unwrap();
    cx.refresh().unwrap();
    cx.simulate_keystrokes(view.into(), "space");
    view.update(cx, |root, _, cx| {
        let settings = root.app.gpui_snapshot(960., 640., 4.).settings.unwrap();
        assert_eq!(before, settings.editor_prefs.word_wrap);
        root.dispatch_action(GpuiAction::SetLanguage { french: true }, cx);
        root.dispatch_action(GpuiAction::SetSettingsSearch("cliquer SURVOLER".into()), cx);
    })
    .unwrap();
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    assert!(visual.debug_bounds("gpui-st-tp-focus").is_some());
    assert!(visual.debug_bounds("gpui-st-ed-wrap").is_none());
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn ssh_settings_tab_expands_endpoint_before_save(cx: &mut gpui::TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let view = cx.add_window(|_, cx| {
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(dir.path().into()), false, cx);
        root.app
            .apply_gpui_action(GpuiAction::OpenSettingsPage("ssh".into()));
        root.app.apply_gpui_action(GpuiAction::BeginSshAdd);
        root.app.apply_gpui_action(GpuiAction::SetSshDraft {
            alias: "deploy@server:2222".into(),
            folder: String::new(),
        });
        root
    });
    cx.refresh().unwrap();
    view.update(cx, |root, window, cx| {
        root.set_focus_input(super::FocusInputTarget::SshAlias, window, cx);
    })
    .unwrap();
    cx.simulate_keystrokes(view.into(), "tab");
    view.update(cx, |root, _, _| {
        assert_eq!(
            root.focus_input,
            super::FocusInputTarget::SshProfile(crate::ssh_profile::Field::Username)
        );
        assert_eq!(root.app.gpui_extra.new_ssh_alias, "server");
        assert_eq!(root.app.gpui_extra.ssh_profile_draft.username, "deploy");
        assert_eq!(root.app.gpui_extra.ssh_profile_draft.port, "2222");
    })
    .unwrap();
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn ssh_settings_mouse_edit_add_and_cancel_return_to_list(cx: &mut gpui::TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let view = cx.add_window(|_, cx| {
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(dir.path().into()), false, cx);
        root.app
            .apply_gpui_action(GpuiAction::OpenSettingsPage("ssh".into()));
        root.app.apply_gpui_action(GpuiAction::SetSshDraft {
            alias: "test-box".into(),
            folder: "/srv".into(),
        });
        root.app.apply_gpui_action(GpuiAction::SaveSshHostFromDraft);
        root
    });
    cx.simulate_window_resize(view.into(), gpui::size(gpui::px(1280.), gpui::px(800.)));
    cx.refresh().unwrap();
    for selector in [
        "gpui-ssh-edit-0",
        "gpui-ssh-cancel",
        "gpui-ssh-open-add",
        "gpui-ssh-cancel",
    ] {
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        let point = visual.debug_bounds(selector).unwrap().center();
        visual.simulate_click(point, Default::default());
        cx.refresh().unwrap();
    }
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    assert!(visual.debug_bounds("gpui-ssh-open-add").is_some());
    assert!(visual.debug_bounds("gpui-ssh-add").is_none());
    assert!(visual.debug_bounds("gpui-ssh-cancel").is_none());
    let add = visual.debug_bounds("gpui-ssh-open-add").unwrap().center();
    visual.simulate_click(add, Default::default());
    for (key, expected) in [
        (
            "shift-tab",
            super::FocusInputTarget::SshProfile(crate::ssh_profile::Field::Label),
        ),
        ("shift-tab", super::FocusInputTarget::SshClose),
        ("shift-tab", super::FocusInputTarget::SshSave),
        ("tab", super::FocusInputTarget::SshClose),
        (
            "tab",
            super::FocusInputTarget::SshProfile(crate::ssh_profile::Field::Label),
        ),
        ("tab", super::FocusInputTarget::SshAlias),
    ] {
        cx.simulate_keystrokes(view.into(), key);
        view.update(cx, |root, _, _| assert_eq!(root.focus_input, expected))
            .unwrap();
    }
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    visual.simulate_keystrokes("x");
    let outside = gpui::point(gpui::px(25.), gpui::px(300.));
    visual.simulate_click(outside, Default::default());
    cx.refresh().unwrap();
    view.update(cx, |root, _, _| {
        assert!(root.app.ssh_form_visible());
        assert_eq!(root.app.gpui_extra.new_ssh_alias, "x");
    })
    .unwrap();
    cx.simulate_keystrokes(view.into(), "escape");
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    assert!(visual.debug_bounds("gpui-ssh-cancel").is_none());
    visual.simulate_event(gpui::KeyDownEvent {
        keystroke: gpui::Keystroke::parse("escape").unwrap(),
        is_held: true,
        prefer_character_input: false,
    });
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    assert!(visual.debug_bounds("gpui-ssh-open-add").is_some());
    visual.simulate_click(add, Default::default());
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    visual.simulate_click(outside, Default::default());
    cx.refresh().unwrap();
    assert!(
        gpui::VisualTestContext::from_window(view.into(), cx)
            .debug_bounds("gpui-ssh-cancel")
            .is_none()
    );
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn settings_workspace_resizes_below_toolbar_and_returns_to_app(cx: &mut gpui::TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let view = cx.add_window(|_, cx| {
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(dir.path().into()), false, cx);
        root.app
            .apply_gpui_action(GpuiAction::OpenSettingsPage("appearance".into()));
        root
    });
    for (w, h, rail) in [(740., 520., 200.), (1000., 750., 240.), (1440., 900., 290.)] {
        cx.simulate_window_resize(view.into(), gpui::size(gpui::px(w), gpui::px(h)));
        cx.refresh().unwrap();
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        let page = visual.debug_bounds("settings-page").unwrap();
        assert_eq!(page.origin, gpui::point(gpui::px(0.), gpui::px(40.)));
        assert_eq!(page.size, gpui::size(gpui::px(w), gpui::px(h - 40.)));
        assert_eq!(
            visual.debug_bounds("settings-nav").unwrap().size.width,
            gpui::px(rail)
        );
    }
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    let back = visual.debug_bounds("settings-back").unwrap().center();
    visual.simulate_click(back, Default::default());
    cx.refresh().unwrap();
    assert!(
        gpui::VisualTestContext::from_window(view.into(), cx)
            .debug_bounds("settings-page")
            .is_none()
    );
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn custom_agent_color_arrows_wrap_and_move_focus(cx: &mut gpui::TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let view = cx.add_window(|_, cx| {
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(dir.path().into()), false, cx);
        root.app
            .apply_gpui_action(GpuiAction::OpenSettingsPage("agents".into()));
        root
    });
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    let position = visual.debug_bounds("settings-body").unwrap().center();
    visual.simulate_event(gpui::ScrollWheelEvent {
        position,
        delta: gpui::ScrollDelta::Pixels(gpui::point(gpui::px(0.), gpui::px(-10000.))),
        modifiers: Default::default(),
        touch_phase: gpui::TouchPhase::Moved,
    });
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    let first = visual.debug_bounds("agent-color-0").unwrap().center();
    visual.simulate_click(first, Default::default());
    view.update(cx, |root, w, _| {
        assert!(root.settings_controls.swatches[0].is_focused(w))
    })
    .unwrap();
    for (key, index) in [("left", 7), ("down", 0), ("right", 1), ("up", 0)] {
        gpui::VisualTestContext::from_window(view.into(), cx).simulate_keystrokes(key);
        view.update(cx, |root, w, cx| {
            assert!(root.settings_controls.swatches[index].is_focused(w));
            assert_eq!(
                root.app
                    .gpui_snapshot(960., 640., 4.)
                    .settings
                    .unwrap()
                    .new_custom_agent_accent,
                index
            );
            cx.notify();
        })
        .unwrap();
        cx.refresh().unwrap();
    }
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn html_folder_trust_controls_cover_decline_reconsider_grant_and_revoke(
    cx: &mut gpui::TestAppContext,
) {
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("project");
    std::fs::create_dir(&project).unwrap();
    let path = project.join("index.html");
    std::fs::write(&path, "<p>index</p>").unwrap();
    let view = cx.add_window(|_, cx| {
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(dir.path().into()), false, cx);
        root.app
            .apply_gpui_action(GpuiAction::AddProjectPath(project));
        root.app
            .apply_gpui_action(GpuiAction::OpenDocumentPath(path));
        root
    });
    for (selector, expected) in [
        ("restrict-html-folder", Some(false)),
        ("ask-html-trust", None),
        ("trust-html-folder", Some(true)),
        ("restrict-html-folder", Some(false)),
    ] {
        cx.refresh().unwrap();
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        let point = visual.debug_bounds(selector).unwrap().center();
        visual.simulate_click(point, Default::default());
        view.update(cx, |root, _, _| {
            assert_eq!(
                root.app
                    .gpui_snapshot(960., 640., 4.)
                    .html_toolbar
                    .unwrap()
                    .decision,
                expected
            )
        })
        .unwrap();
    }
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn html_external_prompt_dismisses_or_opens_in_the_owner_browser(cx: &mut gpui::TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("project");
    std::fs::create_dir(&project).unwrap();
    let path = project.join("index.html");
    std::fs::write(&path, "<p>Index</p>").unwrap();
    let view = cx.add_window(|_, cx| {
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(dir.path().into()), false, cx);
        root.app
            .apply_gpui_action(GpuiAction::AddProjectPath(project));
        root.app
            .apply_gpui_action(GpuiAction::OpenDocumentPath(path));
        root
    });
    for (selector, open) in [("dismiss-held-link", false), ("open-held-link", true)] {
        view.update(cx, |root, _, cx| {
            let id = root
                .app
                .gpui_snapshot(960., 640., 4.)
                .active_document
                .unwrap()
                .instance_id;
            root.app.editor_page.queue_external_fixture(
                id,
                url::Url::parse("https://example.invalid/report").unwrap(),
            );
            assert!(root.app.poll_html_page());
            cx.notify();
        })
        .unwrap();
        cx.refresh().unwrap();
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        let button = visual.debug_bounds(selector).unwrap().center();
        visual.simulate_click(button, Default::default());
        cx.refresh().unwrap();
        view.update(cx, |root, _, _| {
            let snapshot = root.app.gpui_snapshot(960., 640., 4.);
            assert!(snapshot.held_html_link.is_none());
            assert_eq!(
                snapshot.center_mode,
                if open {
                    super::GpuiCenterMode::BrowserTab
                } else {
                    super::GpuiCenterMode::DocumentEditor
                }
            );
        })
        .unwrap();
    }
}

#[cfg(feature = "visual-test")]
#[gpui::test]
fn html_plain_mode_displays_selectable_body_and_switches_back_to_source(
    cx: &mut gpui::TestAppContext,
) {
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("project");
    std::fs::create_dir(&project).unwrap();
    let path = project.join("index.HTML");
    std::fs::write(
        &path,
        "<h1>Title</h1><p>First &amp; second</p><p>Last<br>line</p><script>hidden()</script>",
    )
    .unwrap();
    let view = cx.add_window(|_, cx| {
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(dir.path().into()), false, cx);
        root.app
            .apply_gpui_action(GpuiAction::AddProjectPath(project));
        root.app
            .apply_gpui_action(GpuiAction::OpenDocumentPath(path));
        root
    });
    for selector in ["html-plain-mode", "html-source-mode", "html-preview-mode"] {
        cx.refresh().unwrap();
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        let pos = visual.debug_bounds(selector).unwrap().center();
        visual.simulate_click(pos, Default::default());
        cx.refresh().unwrap();
        #[cfg(windows)]
        {
            let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
            let reload = visual.debug_bounds("html-reload");
            assert_eq!(reload.is_some(), selector == "html-preview-mode");
            if let Some(bounds) = reload {
                visual.simulate_click(bounds.center(), Default::default());
                cx.refresh().unwrap();
            }
        }
        view.update(cx, |root, _, cx| {
            let doc = root
                .app
                .gpui_snapshot(960., 640., 4.)
                .active_document
                .unwrap();
            assert_eq!(doc.preview_mode, selector != "html-source-mode");
            assert_eq!(
                root.editor_input.plain().map(|s| s.read(cx).as_str()),
                (selector == "html-plain-mode").then_some("Title\nFirst & second\nLast\nline")
            );
            assert!(doc.text.contains("<script>hidden()</script>"));
        })
        .unwrap();
    }
}

#[cfg(feature = "visual-test")]
#[gpui::test]
fn html_link_context_menu_opens_local_target_and_keeps_index(cx: &mut gpui::TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("project");
    std::fs::create_dir(&project).unwrap();
    let index = project.join("index.html");
    let links = r#"<p><a href="report.pdf">Report</a></p><p><a href="https://example.invalid/">Site</a></p>"#;
    // Exercise the upper end of the editor's HTML size range with links at EOF.
    let padding = " ".repeat(crate::files::MAX_TEXT - links.len() - "<!---->".len());
    std::fs::write(&index, format!("<!--{padding}-->{links}")).unwrap();
    let target = project.join("report.pdf");
    std::fs::write(&target, crate::pdf::fixture()).unwrap();
    let view = cx.add_window(|_, cx| {
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(dir.path().into()), false, cx);
        root.app
            .apply_gpui_action(GpuiAction::AddProjectPath(project));
        root.app
            .apply_gpui_action(GpuiAction::OpenDocumentPath(index));
        root
    });
    for (selector, web) in [("html-link-1", true), ("html-link-0", false)] {
        cx.refresh().unwrap();
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        let pos = visual.debug_bounds(selector).unwrap().center();
        visual.simulate_mouse_down(pos, gpui::MouseButton::Right, Default::default());
        visual.simulate_mouse_up(pos, gpui::MouseButton::Right, Default::default());
        cx.refresh().unwrap();
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        assert!(visual.debug_bounds("html-link-menu").is_some());
        view.update(cx, |root, _, _| {
            let doc = root
                .app
                .gpui_snapshot(960., 640., 4.)
                .active_document
                .unwrap();
            assert!(doc.title.ends_with("index.html"));
            assert_eq!(doc.html_link_menu.unwrap().1, web);
        })
        .unwrap();
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        visual.simulate_keystrokes(if web { "escape" } else { "down enter" });
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while view
        .update(cx, |root, _, _| {
            root.app.poll_for_gpui();
            root.app.gpui_document_ids().len() == 1
        })
        .unwrap()
    {
        assert!(
            std::time::Instant::now() < deadline,
            "linked PDF did not open"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    cx.refresh().unwrap();
    view.update(cx, |root, _, _| {
        let report = root
            .app
            .gpui_snapshot(960., 640., 4.)
            .active_document
            .unwrap();
        assert!(report.title.ends_with("report.pdf") && report.pdf_summary.is_some());
        assert_eq!(root.app.gpui_document_ids().len(), 2);
        root.app.apply_gpui_action(GpuiAction::SelectDocumentTab(0));
        let index = root
            .app
            .gpui_snapshot(960., 640., 4.)
            .active_document
            .unwrap();
        assert!(index.title.ends_with("index.html") && index.preview_mode);
    })
    .unwrap();
}

#[cfg(feature = "visual-test")]
#[gpui::test]
fn local_image_menu_opens_on_the_displayed_pixels(cx: &mut gpui::TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("project");
    std::fs::create_dir(&project).unwrap();
    let path = project.join("test.avif");
    std::fs::write(
        &path,
        include_bytes!("../../tests/fixtures/alpha-bars.avif"),
    )
    .unwrap();
    let view = cx.add_window(|_, cx| {
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(dir.path().into()), false, cx);
        root.app
            .apply_gpui_action(GpuiAction::AddProjectPath(project));
        root.app
            .apply_gpui_action(GpuiAction::OpenDocumentPath(path));
        root
    });
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    let pos = visual.debug_bounds("local-preview-image").unwrap().center();
    visual.simulate_mouse_down(pos, gpui::MouseButton::Right, Default::default());
    visual.simulate_mouse_up(pos, gpui::MouseButton::Right, Default::default());
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    assert!(visual.debug_bounds("local-image-menu").is_some());
    visual.simulate_keystrokes("down");
    view.update(cx, |root, window, _| {
        assert!(root.image_menu_item.is_focused(window))
    })
    .unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    visual.simulate_keystrokes("escape");
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    assert!(visual.debug_bounds("local-image-menu").is_none());
    visual.simulate_mouse_down(pos, gpui::MouseButton::Right, Default::default());
    visual.simulate_mouse_up(pos, gpui::MouseButton::Right, Default::default());
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    assert!(visual.debug_bounds("local-image-menu").is_some());
    let saved = dir.path().join("original-copy");
    crate::download_name::TEST_DOWNLOAD_DESTINATION.with(|next| next.set(Some(saved.clone())));
    visual.simulate_keystrokes("down");
    visual.simulate_keystrokes("enter");
    cx.refresh().unwrap();
    assert_eq!(
        std::fs::read(saved).unwrap(),
        include_bytes!("../../tests/fixtures/alpha-bars.avif")
    );
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    assert!(visual.debug_bounds("local-image-menu").is_none());
    visual.simulate_mouse_down(pos, gpui::MouseButton::Right, Default::default());
    visual.simulate_mouse_up(pos, gpui::MouseButton::Right, Default::default());
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    assert!(visual.debug_bounds("local-image-menu").is_some());
    visual.simulate_click(gpui::point(gpui::px(5.), gpui::px(5.)), Default::default());
    cx.refresh().unwrap();
    assert!(
        gpui::VisualTestContext::from_window(view.into(), cx)
            .debug_bounds("local-image-menu")
            .is_none()
    );
}

#[cfg(feature = "visual-test")]
#[gpui::test]
fn tall_image_fits_the_local_viewport_and_the_margin_has_no_download_menu(
    cx: &mut gpui::TestAppContext,
) {
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("project");
    std::fs::create_dir(&project).unwrap();
    let path = project.join("portrait.png");
    image::RgbaImage::new(100, 2000).save(&path).unwrap();
    let view = cx.add_window(|_, cx| {
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(dir.path().into()), false, cx);
        root.app
            .apply_gpui_action(GpuiAction::AddProjectPath(project));
        root.app
            .apply_gpui_action(GpuiAction::OpenDocumentPath(path));
        root
    });
    cx.refresh().unwrap();
    let visual = gpui::VisualTestContext::from_window(view.into(), cx);
    visual.simulate_resize(gpui::size(gpui::px(900.), gpui::px(720.)));
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    let pane = visual.debug_bounds("local-image-viewport").unwrap();
    let image = visual.debug_bounds("local-preview-image").unwrap();
    let expected_height = f32::from(pane.size.height) - 40.;
    assert!(expected_height > 0. && expected_height < 2000.);
    assert!(
        (f32::from(image.size.height) - expected_height).abs() <= 1.,
        "image {image:?} in {pane:?}; expected {expected_height}"
    );
    assert!((f32::from(image.size.width) - expected_height / 20.).abs() <= 1.);
    visual.simulate_click(image.center(), Default::default());
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    let fitted = visual.debug_bounds("viewer-pixels").unwrap();
    assert!(visual.debug_bounds("image-viewer-external").is_some());
    // The matching Chromium fixture measures 27 x 543 at this window size.
    assert!(
        (f32::from(fitted.size.height) - 543.).abs() <= 1.,
        "{fitted:?}"
    );
    assert!(
        (f32::from(fitted.size.width) - 27.).abs() <= 1.,
        "{fitted:?}"
    );
    visual.simulate_click(fitted.center(), Default::default());
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    let natural = visual.debug_bounds("viewer-pixels").unwrap();
    assert_eq!(natural.size, gpui::size(gpui::px(100.), gpui::px(2000.)));
    visual.simulate_keystrokes("escape");
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    assert!(visual.debug_bounds("image-viewer-card").is_none());
    assert_eq!(visual.debug_bounds("local-preview-image").unwrap(), image);
    visual.simulate_click(image.center(), Default::default());
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    assert_eq!(visual.debug_bounds("viewer-pixels").unwrap(), fitted);
    let close = visual.debug_bounds("image-viewer-close").unwrap().center();
    visual.simulate_click(close, Default::default());
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    assert!(visual.debug_bounds("image-viewer-card").is_none());
    let margin = gpui::point(pane.origin.x + gpui::px(10.), image.center().y);
    visual.simulate_mouse_down(margin, gpui::MouseButton::Right, Default::default());
    visual.simulate_mouse_up(margin, gpui::MouseButton::Right, Default::default());
    cx.refresh().unwrap();
    assert!(
        gpui::VisualTestContext::from_window(view.into(), cx)
            .debug_bounds("local-image-menu")
            .is_none()
    );
}

#[gpui::test]
fn ssh_picker_click_selects_saved_target_in_add_project(cx: &mut gpui::TestAppContext) {
    let temp = tempfile::tempdir().unwrap();
    let view = cx.add_window(|_, cx| {
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(temp.path().into()), false, cx);
        root.app.state.hosts = ["office", "lab"]
            .into_iter()
            .map(|id| crate::workspace::Host {
                alias: "box".into(),
                folder: format!("/home/{id}"),
                target_id: Some(id.into()),
                ..Default::default()
            })
            .collect();
        root.app.apply_gpui_action(GpuiAction::OpenAddProjectDialog);
        root
    });
    cx.refresh().unwrap();
    for id in ["gpui-ap-tab-ssh", "gpui-ap-ssh-al-1"] {
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        let pos = visual.debug_bounds(id).expect(id).center();
        visual.simulate_click(pos, Default::default());
        cx.refresh().unwrap();
    }
    view.update(cx, |root, _, _| {
        let s = root.app.gpui_snapshot(960., 640., 4.);
        assert_eq!(s.modals.add_ssh_selected, "lab");
        assert!(s.modals.add_ssh_targets[1].1.contains("/home/lab"));
    })
    .unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    assert!(visual.debug_bounds("gpui-ap-ssh-browse").is_some());
    assert!(visual.debug_bounds("gpui-ap-ssh-home").is_some());
}

#[test]
fn gpui_remote_files_routes_palette_commands_and_editable_fields_to_the_real_panel() {
    use crate::remote_panel::control::Command;
    let temp = tempfile::tempdir().unwrap();
    let mut app = Tessel::new_for_gpui_in_dir(Some(temp.path().to_path_buf()), false, || {});
    app.apply_gpui_action(GpuiAction::Remote(Command::Name("hidden".into())));
    assert!(app.gpui_snapshot(960., 640., 4.).remote.new_name.is_empty());
    app.apply_gpui_action(GpuiAction::PaletteExecute("remote".into()));
    assert_eq!(
        app.gpui_snapshot(960., 640., 4.).center_mode,
        GpuiCenterMode::RemoteSftp
    );
    assert!(app.gpui_handle_text_target_key(
        GpuiFocusTarget::RemoteName,
        "x",
        Some("x"),
        false,
        None
    ));
    assert_eq!(app.gpui_snapshot(960., 640., 4.).remote.new_name, "x");
    app.apply_gpui_action(GpuiAction::Remote(Command::Connect(usize::MAX)));
    let state = app.gpui_snapshot(960., 640., 4.);
    assert!(!state.remote.busy);
    assert!(state.remote.connected.is_none());
    app.apply_gpui_action(GpuiAction::SelectWorkTab);
    assert!(!app.gpui_handle_text_target_key(
        GpuiFocusTarget::RemoteName,
        "y",
        Some("y"),
        false,
        None
    ));
    assert_eq!(app.gpui_snapshot(960., 640., 4.).remote.new_name, "x");
}

#[test]
fn gpui_bridge_initializes_and_mutates_shared_workspace_state() {
    let temp = tempfile::tempdir().expect("tempdir");
    let proj_dir = temp.path().join("alpha-repo");
    std::fs::create_dir_all(&proj_dir).expect("create project dir");

    let mut app = Tessel::new_for_gpui_in_dir(Some(temp.path().to_path_buf()), false, || {});
    let snap0 = app.gpui_snapshot(960.0, 640.0, SPLIT_DIVIDER_PX);
    assert_eq!(snap0.center_mode, GpuiCenterMode::NoProjectsWelcome);
    assert!(snap0.projects.is_empty());
    assert_eq!(snap0.renderer, RendererPreference::AutoGpui);

    // Add a project folder and verify EmptyProjectLauncher mode + initials
    app.apply_gpui_action(GpuiAction::AddProjectPath(proj_dir.clone()));
    let snap1 = app.gpui_snapshot(960.0, 640.0, SPLIT_DIVIDER_PX);
    assert_eq!(snap1.projects.len(), 1);
    assert_eq!(snap1.projects[0].name, "alpha-repo");
    assert_eq!(snap1.projects[0].initials, "AR");
    assert!(snap1.projects[0].active);
    assert_eq!(snap1.center_mode, GpuiCenterMode::EmptyProjectLauncher);

    // Toggle sidebars, right fullscreen, and cycle all 7 SidePanel tabs
    let initial_left = snap1.toolbar.left_open;
    app.apply_gpui_action(GpuiAction::ToggleLeftSidebar);
    assert_eq!(
        app.gpui_snapshot(960.0, 640.0, 4.0).toolbar.left_open,
        !initial_left
    );

    for tab in [
        SideTab::Dashboard,
        SideTab::Files,
        SideTab::Changes,
        SideTab::Tasks,
        SideTab::TaskHistory,
        SideTab::History,
        SideTab::Conversations,
    ] {
        app.apply_gpui_action(GpuiAction::SelectSideTab(tab));
        let snap = app.gpui_snapshot(960.0, 640.0, 4.0);
        assert!(snap.toolbar.right_open);
        assert_eq!(snap.right_tab, tab);
    }

    // Switch themes, language, font zoom, keep-awake, and renderer preference
    for theme in THEMES {
        app.apply_gpui_action(GpuiAction::SetTheme(theme));
        assert_eq!(app.gpui_snapshot(960.0, 640.0, 4.0).theme, theme);
    }

    app.apply_gpui_action(GpuiAction::SetLanguage { french: true });
    assert!(app.gpui_snapshot(960.0, 640.0, 4.0).french);
    app.apply_gpui_action(GpuiAction::SetLanguage { french: false });
    assert!(!app.gpui_snapshot(960.0, 640.0, 4.0).french);

    let f0 = app.gpui_snapshot(960.0, 640.0, 4.0).terminal_cell.font_size;
    app.apply_gpui_action(GpuiAction::ZoomFont(1));
    assert!(app.gpui_snapshot(960.0, 640.0, 4.0).terminal_cell.font_size > f0);
    app.apply_gpui_action(GpuiAction::ZoomFont(0));
    assert!(
        (app.gpui_snapshot(960.0, 640.0, 4.0).terminal_cell.font_size - f0).abs() < f32::EPSILON
    );

    app.apply_gpui_action(GpuiAction::CycleKeepAwake);
    assert_ne!(
        app.gpui_snapshot(960.0, 640.0, 4.0).status_bar.keep_awake,
        KeepAwakeSetting::Off
    );

    app.apply_gpui_action(GpuiAction::SetRenderer(RendererPreference::CompatEgui));
    assert_eq!(
        app.gpui_snapshot(960.0, 640.0, 4.0).renderer,
        RendererPreference::CompatEgui
    );
}

#[test]
fn gpui_theme_tokens_and_svg_icons_cover_all_palettes_and_glyphs() {
    for theme in THEMES {
        let tokens = GpuiThemeTokens::from_theme(theme);
        assert_eq!(tokens.id, theme);
        assert!(tokens.radius_px >= 4.0);
        let expected_ring = if theme == ThemeId::Warp { 0.80 } else { 0.70 };
        assert!((tokens.active_pane_ring.alpha - expected_ring).abs() < 1e-5);
    }

    let mixed = color_mix_srgb(gpui::rgb(0xff0000), 0.25, gpui::rgb(0x0000ff));
    assert!((mixed.color.red - 0.25).abs() < 1e-4);
    assert!((mixed.color.blue - 0.75).abs() < 1e-4);

    for icon in GpuiIcon::ALL {
        let svg_text = std::str::from_utf8(icon.svg_bytes()).expect("valid utf8 svg");
        assert!(svg_text.starts_with("<svg "));
        assert!(svg_text.ends_with("</svg>"));
    }

    let args = vec!["tessel".into(), "--renderer=compat".into()];
    assert_eq!(
        resolve_startup_renderer(&args, Some("gpui"), RendererPreference::AutoGpui, false),
        RendererPreference::CompatEgui
    );
}

#[test]
fn gpui_vt_styled_lines_and_key_encoder_preserve_ansi_unicode_and_modes() {
    let mut parser = vt100::Parser::new(6, 40, 100);
    parser.process(
        b"\x1b[1;38;2;255;128;64;48;2;10;20;30mRGB\x1b[0m \x1b[3;4mItalUnder\x1b[0m A\xf0\x9f\x99\x82B\r\nSecond line",
    );
    let palette = ThemeId::TokyoNight.spec().term;
    let lines = extract_vt_styled_lines(&parser, &palette, Some(((1, 0), (1, 6))));
    assert_eq!(lines.len(), 6);
    assert!(lines[0].iter().any(|s| {
        s.text == "RGB" && s.bold && s.fg == [255, 128, 64] && s.bg == Some([10, 20, 30])
    }));
    assert!(
        lines[0]
            .iter()
            .any(|s| s.text.contains("ItalUnder") && s.italic && s.underline)
    );
    let joined_row0: String = lines[0].iter().map(|s| s.text.as_str()).collect();
    assert!(joined_row0.contains("A🙂B"));
    assert!(lines[1].iter().any(|s| s.text == "Second" && s.selected));

    assert_eq!(
        encode_gpui_terminal_key("c", Some("c"), true, false, false, false, None),
        Some((vec![3], None))
    );
    assert_eq!(
        encode_gpui_terminal_key("up", None, false, false, false, false, None),
        Some((b"\x1b[A".to_vec(), Some(BroadcastInput::CursorKey(b'A'))))
    );
    assert_eq!(
        encode_gpui_terminal_key("up", None, false, false, false, true, None),
        Some((b"\x1bOA".to_vec(), Some(BroadcastInput::CursorKey(b'A'))))
    );
    assert_eq!(
        encode_gpui_terminal_key("tab", None, false, false, true, false, None),
        Some((b"\x1b[Z".to_vec(), None))
    );
    let (shift_enter, _) =
        encode_gpui_terminal_key("enter", None, false, false, true, false, Some("claude"))
            .expect("agent shift+enter");
    if cfg!(windows) {
        assert_eq!(shift_enter, b"\x1b\r");
    } else {
        assert_eq!(shift_enter, b"\n");
    }
    assert_eq!(
        encode_gpui_terminal_key("é", Some("Québec"), false, false, false, false, None),
        Some(("Québec".as_bytes().to_vec(), None))
    );
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn git_commit_links_click_in_claude_chat_opens_history(test: &mut gpui::TestAppContext) {
    let cx = &mut gpui::TestAppContext::build_with_text_system(
        test.dispatcher.clone(),
        None,
        gpui_platform::current_platform(true).text_system(),
    );
    let temp = tempfile::tempdir().unwrap();
    let project = temp.path().join("repo");
    std::fs::create_dir(&project).unwrap();
    crate::git::run(&project, &["init", "-q"], None).unwrap();
    crate::git::run(
        &project,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "--allow-empty",
            "-qm",
            "Example",
        ],
        None,
    )
    .unwrap();
    let hash = crate::git::run(&project, &["rev-parse", "HEAD"], None)
        .unwrap()
        .trim()
        .to_owned();
    let view=cx.add_window(|_,cx| {
        let mut root=super::TesselGpuiRoot::new_in_dir(Some(temp.path().join("state")),false,cx);
        let app=&mut root.app;
        app.synthetic_native_profiles(temp.path());
        app.apply_gpui_action(GpuiAction::AddProjectPath(project));
        app.apply_gpui_action(GpuiAction::LaunchClaudeChat);
        let pane=app.gpui_snapshot(960.,640.,4.).tiles[0].session_id;
        let _mock=app.gpui_chat_sender_for_test(pane);
        let composer = app.gpui_chat_composer(pane).unwrap().0;
        app.apply_gpui_action(GpuiAction::ApplyNativeChatEdit {pane_id:pane,instance_id:composer,base:String::new(),text:"begin".into()});
        app.apply_gpui_action(GpuiAction::NativeChatSend {pane_id:pane,instance_id:composer,text:"begin".into()});
        app.inject_claude_frame_for_test(pane,json!({"type":"assistant","session_id":"synthetic-session","message":{"id":"reply","content":[{"type":"text","text":hash}]}}));
        root
    });
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(8);
    let point = loop {
        view.update(cx, |root, _, cx| {
            root.poll_backend(cx);
            cx.notify();
        })
        .unwrap();
        cx.refresh().unwrap();
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        if let Some(bounds) = visual.debug_bounds("chat-citation-body") {
            break gpui::point(bounds.origin.x + gpui::px(5.), bounds.center().y);
        }
        assert!(
            std::time::Instant::now() < deadline,
            "commit link never became clickable"
        );
        std::thread::sleep(std::time::Duration::from_millis(15));
    };
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    visual.simulate_mouse_move(point, None, Default::default());
    visual.simulate_click(point, Default::default());
    cx.run_until_parked();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(8);
    loop {
        let done = view
            .update(cx, |root, _, cx| {
                root.poll_backend(cx);
                cx.notify();
                let panel = root.app.gpui_snapshot(960., 640., 4.).side_panels;
                panel.commits.selected.is_some() && !panel.history_loading
            })
            .unwrap();
        if done {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "deferred commit click never completed"
        );
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    view.update(cx, |root, _, _| {
        let panel = root.app.gpui_snapshot(960., 640., 4.).side_panels;
        assert_eq!(panel.commits.selected.as_deref(), Some(hash.as_str()));
        assert!(panel.expanded_commits.contains(&hash));
        assert!(panel.commits.outside.is_none());
    })
    .unwrap();
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn terminal_commit_links_click_opens_history(test: &mut gpui::TestAppContext) {
    check_terminal_commit_click(test, false);
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn remote_commit_links_click_opens_history(test: &mut gpui::TestAppContext) {
    check_terminal_commit_click(test, true);
}

#[cfg(all(windows, feature = "visual-test"))]
fn check_terminal_commit_click(test: &mut gpui::TestAppContext, remote: bool) {
    let cx = &mut gpui::TestAppContext::build_with_text_system(
        test.dispatcher.clone(),
        None,
        gpui_platform::current_platform(true).text_system(),
    );
    let temp = tempfile::tempdir().unwrap();
    let project = temp.path().join("repo");
    std::fs::create_dir(&project).unwrap();
    crate::git::run(&project, &["init", "-q"], None).unwrap();
    crate::git::run(
        &project,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "--allow-empty",
            "-qm",
            "Example",
        ],
        None,
    )
    .unwrap();
    let hash = crate::git::run(&project, &["rev-parse", "HEAD"], None)
        .unwrap()
        .trim()
        .to_owned();
    let view = cx.add_window(|_, cx| {
        let mut root =
            super::TesselGpuiRoot::new_in_dir(Some(temp.path().join("state")), false, cx);
        let app = &mut root.app;
        app.synthetic_native_profiles(temp.path());
        app.apply_gpui_action(GpuiAction::AddProjectPath(project));
        let (pane, _input) = app.install_terminal_find_fixture();
        if remote {
            app.make_remote_commit_fixture(pane, &hash);
        }
        app.inject_terminal_commit_fixture(pane, &hash);
        root
    });
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(8);
    let point = loop {
        view.update(cx, |root, _, cx| {
            root.poll_backend(cx);
            cx.notify();
        })
        .unwrap();
        cx.refresh().unwrap();
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        if let Some(bounds) = visual.debug_bounds("terminal-candidate-0") {
            visual.simulate_mouse_move(bounds.center(), None, Default::default());
        }
        if let Some(bounds) = visual.debug_bounds("terminal-commit-0") {
            break gpui::point(bounds.origin.x + gpui::px(5.), bounds.center().y);
        }
        assert!(
            std::time::Instant::now() < deadline,
            "commit link never became clickable"
        );
        std::thread::sleep(std::time::Duration::from_millis(15));
    };
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    visual.simulate_mouse_move(point, None, Default::default());
    visual.simulate_click(
        point,
        gpui::Modifiers {
            control: true,
            ..Default::default()
        },
    );
    assert_eq!(
        cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()))
            .as_deref(),
        Some(hash.as_str())
    );
    view.update(cx, |root, _, _| {
        assert!(
            root.app
                .gpui_snapshot(960., 640., 4.)
                .side_panels
                .commits
                .selected
                .is_none()
        );
    })
    .unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    visual.simulate_click(point, Default::default());
    cx.run_until_parked();
    if !remote {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(8);
        loop {
            let ready = view
                .update(cx, |root, _, cx| {
                    root.poll_backend(cx);
                    cx.notify();
                    let panel = root.app.gpui_snapshot(960., 640., 4.).side_panels;
                    panel.commits.selected.is_some() && !panel.history_loading
                })
                .unwrap();
            if ready {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "local history did not load"
            );
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
    }
    view.update(cx, |root, _, _| {
        let panel = root.app.gpui_snapshot(960., 640., 4.).side_panels;
        assert_eq!(panel.commits.selected.as_deref(), Some(hash.as_str()));
        assert!(panel.expanded_commits.contains(&hash));
        assert_eq!(panel.commits.outside.is_some(), remote);
    })
    .unwrap();
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn codex_file_citation_opens_the_project_document_in_a_tab(test: &mut gpui::TestAppContext) {
    check_chat_file_click(
        test,
        GpuiAction::LaunchCodexChat,
        ":codex-file-citation{path='my report.txt:1:8'}",
    );
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn markdown_file_link_opens_the_project_document_in_a_tab(test: &mut gpui::TestAppContext) {
    check_chat_file_click(
        test,
        GpuiAction::LaunchCodexChat,
        "[Read the report](<my report.txt#L1>)",
    );
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn claude_markdown_file_link_opens_the_project_document_in_a_tab(test: &mut gpui::TestAppContext) {
    check_chat_file_click(
        test,
        GpuiAction::LaunchClaudeChat,
        "[Read the report](<my report.txt>)",
    );
}

#[cfg(all(windows, feature = "visual-test"))]
fn check_chat_file_click(test: &mut gpui::TestAppContext, launch: GpuiAction, reply: &str) {
    let claude = matches!(launch, GpuiAction::LaunchClaudeChat);
    let cx = &mut gpui::TestAppContext::build_with_text_system(
        test.dispatcher.clone(),
        None,
        gpui_platform::current_platform(true).text_system(),
    );
    let temp = tempfile::tempdir().unwrap();
    let project = temp.path().join("project");
    std::fs::create_dir(&project).unwrap();
    std::fs::write(project.join("my report.txt"), "original contents").unwrap();
    let code = "  let text = \"[sample](unused.txt)\";\n";
    let reply = format!("{reply}\n\n~~~rust\n{code}~~~");
    let view = cx.add_window(|_, cx| {
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(temp.path().join("state")), false, cx);
        let app = &mut root.app;
        app.synthetic_native_profiles(temp.path());
        app.apply_gpui_action(GpuiAction::AddProjectPath(project));
        app.apply_gpui_action(launch);
        let pane = app.gpui_snapshot(960.,640.,4.).tiles[0].session_id;
        let _receiver = app.gpui_chat_sender_for_test(pane);
        let composer = app.gpui_chat_composer(pane).unwrap().0;
        app.apply_gpui_action(GpuiAction::ApplyNativeChatEdit {pane_id:pane,instance_id:composer,base:String::new(),text:"begin".into()});
        app.apply_gpui_action(GpuiAction::NativeChatSend {pane_id:pane,instance_id:composer,text:"begin".into()});
        if claude {
            app.inject_claude_frame_for_test(pane,json!({"type":"assistant","session_id":"synthetic-session","message":{"id":"reply","content":[{"type":"text","text":reply}]}}));
        } else {
        app.inject_codex_frame_for_test(pane,json!({"method":"turn/started","params":{"threadId":"synthetic-thread","turn":{"id":"turn-1"}}}));
        app.inject_codex_frame_for_test(pane,json!({"method":"item/agentMessage/delta","params":{"threadId":"synthetic-thread","turnId":"turn-1","itemId":"reply","delta":reply}}));
        }
        let tail = "Further output\n".repeat(90);
        if claude {
            app.inject_claude_frame_for_test(pane,json!({"type":"assistant","message":{"id":"next","content":[{"type":"text","text":tail}]}}));
        } else {
            app.inject_codex_frame_for_test(pane,json!({"method":"item/agentMessage/delta","params":{"threadId":"synthetic-thread","turnId":"turn-1","itemId":"next","delta":tail}}));
        }
        root
    });
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    let viewport = visual.debug_bounds("chat-transcript").unwrap();
    let append_output = |cx: &mut gpui::TestAppContext, id: &str| {
        view.update(cx, |root, _, cx| {
            let app = &mut root.app;
            let pane = app.gpui_snapshot(960., 640., 4.).tiles[0].session_id;
            let text = "Streamed output\n".repeat(30);
            if claude {
                app.inject_claude_frame_for_test(pane,json!({"type":"assistant","message":{"id":id,"content":[{"type":"text","text":text}]}}));
            } else {
                app.inject_codex_frame_for_test(pane,json!({"method":"item/agentMessage/delta","params":{"threadId":"synthetic-thread","turnId":"turn-1","itemId":id,"delta":text}}));
            }
            cx.notify();
        }).unwrap();
        cx.refresh().unwrap();
    };
    let wheel_up = gpui::ScrollWheelEvent {
        position: viewport.center(),
        delta: gpui::ScrollDelta::Pixels(gpui::point(gpui::px(0.), gpui::px(10000.))),
        modifiers: Default::default(),
        touch_phase: gpui::TouchPhase::Moved,
    };
    assert!(visual.debug_bounds("chat-row-1").unwrap().origin.y < viewport.origin.y);
    visual.simulate_event(wheel_up.clone());
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    let reading_position = visual.debug_bounds("chat-row-1").unwrap().origin.y;
    append_output(cx, "older-reading");
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    assert_eq!(
        visual.debug_bounds("chat-row-1").unwrap().origin.y,
        reading_position
    );
    let latest = visual.debug_bounds("jump-latest").unwrap().center();
    visual.simulate_click(latest, Default::default());
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    assert!(visual.debug_bounds("chat-row-1").unwrap().origin.y < viewport.origin.y);
    let initial_position = visual.debug_bounds("chat-row-1").unwrap().origin.y;
    append_output(cx, "following-latest");
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    assert!(visual.debug_bounds("chat-row-1").unwrap().origin.y < initial_position);
    visual.simulate_event(wheel_up);
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    for (selector, expected) in [
        ("copy-chat-message-0", "begin"),
        ("copy-chat-message-1", reply.as_str()),
    ] {
        let button = visual
            .debug_bounds(selector)
            .expect("message copy control")
            .center();
        visual.simulate_mouse_move(button, None, Default::default());
        visual.simulate_click(button, Default::default());
        assert_eq!(
            cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()))
                .as_deref(),
            Some(expected)
        );
    }
    let copy = visual
        .debug_bounds("copy-reply-code")
        .expect("copy button")
        .center();
    visual.simulate_mouse_move(copy, None, Default::default());
    visual.simulate_click(copy, Default::default());
    assert_eq!(
        cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()))
            .as_deref(),
        Some(code)
    );
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    let viewport = visual.debug_bounds("chat-transcript").unwrap();
    let before = visual.debug_bounds("chat-row-1").unwrap().origin.y;
    let up = visual.debug_bounds("scroll-reply-1").unwrap().center();
    visual.simulate_mouse_move(up, None, Default::default());
    visual.simulate_click(up, Default::default());
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    let after = visual.debug_bounds("chat-row-1").unwrap().origin.y;
    assert!(
        after < before && (after - viewport.origin.y).abs() <= gpui::px(12.),
        "row {before:?} -> {after:?}; viewport {viewport:?}"
    );
    let bounds = visual.debug_bounds("chat-citation-body").unwrap();
    let click = gpui::point(bounds.origin.x + gpui::px(5.), bounds.center().y);
    visual.simulate_mouse_move(click, None, Default::default());
    visual.simulate_click(click, Default::default());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        let opened = view
            .update(cx, |root, _, _| {
                root.app.poll_for_gpui();
                root.app.gpui_snapshot(960., 640., 4.).active_document
            })
            .unwrap();
        if let Some(doc) = opened {
            assert!(doc.title.ends_with("my report.txt"));
            assert_eq!(doc.text.as_str(), "original contents");
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "citation did not open"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

#[test]
fn gpui_native_chat_approvals_questions_and_mode_switch_roundtrip() {
    let temp = tempfile::tempdir().expect("tempdir");
    let proj_dir = temp.path().join("chat-repo");
    std::fs::create_dir_all(&proj_dir).expect("create project dir");

    let mut app = Tessel::new_for_gpui_in_dir(Some(temp.path().to_path_buf()), false, || {});
    app.synthetic_native_profiles(temp.path());
    app.apply_gpui_action(GpuiAction::AddProjectPath(proj_dir));
    app.apply_gpui_action(GpuiAction::LaunchClaudeChat);

    let snap = app.gpui_snapshot(960.0, 640.0, 4.0);
    assert_eq!(snap.tiles.len(), 1);
    let pane_id = snap.tiles[0].session_id;
    assert!(snap.tiles[0].is_native_chat);
    assert!(snap.tiles[0].can_switch_chat_mode);
    assert_eq!(
        snap.tiles[0].native_chat.as_ref().map(|c| c.provider),
        Some("claude")
    );

    let instance_id = app.gpui_chat_composer(pane_id).unwrap().0;
    app.apply_gpui_action(GpuiAction::ApplyNativeChatEdit {
        pane_id,
        instance_id,
        base: String::new(),
        text: "Hello GPUI\n".into(),
    });
    let snap2 = app.gpui_snapshot(960.0, 640.0, 4.0);
    assert_eq!(
        snap2.tiles[0]
            .native_chat
            .as_ref()
            .expect("chat")
            .composer
            .as_str(),
        "Hello GPUI\n"
    );

    // Inject structured AskUserQuestion + tool approval frames
    app.inject_claude_frame_for_test(
        pane_id,
        json!({
            "type": "control_request",
            "request_id": "req-q-1",
            "request": {
                "subtype": "can_use_tool",
                "tool_name": "AskUserQuestion",
                "input": {
                    "questions": [{
                        "header": "Renderer",
                        "question": "Which renderer?",
                        "multiSelect": false,
                        "options": [
                            {"label": "GPUI", "description": "Hardware GPU"},
                            {"label": "Compat", "description": "OpenGL"}
                        ]
                    }]
                }
            }
        }),
    );
    app.inject_claude_frame_for_test(
        pane_id,
        json!({
            "type": "control_request",
            "request_id": "req-tool-1",
            "request": {
                "subtype": "can_use_tool",
                "tool_name": "Bash",
                "input": {"command": "cargo test"}
            }
        }),
    );

    let snap3 = app.gpui_snapshot(960.0, 640.0, 4.0);
    let chat3 = snap3.tiles[0].native_chat.as_ref().expect("chat3");
    assert_eq!(chat3.questions.len(), 1);
    assert!(chat3.approval.is_some());
    assert_eq!(snap3.toolbar.waiting_agents_count, 1);
    assert_eq!(snap3.toolbar.unread_notifications, 1);
    assert_eq!(snap3.modals.notifications_items[0].pane_id, Some(pane_id));
    assert_eq!(
        app.gpui_snapshot(960.0, 640.0, 4.0)
            .modals
            .notifications_items[0]
            .count,
        1
    );

    app.apply_gpui_action(GpuiAction::ChatSelectQuestionOption {
        pane_id,
        request_instance_id: chat3.questions[0].request_instance_id,
        q_idx: 0,
        opt_idx: 0,
    });
    app.apply_gpui_action(GpuiAction::ChatSubmitQuestions {
        pane_id,
        request_instance_id: chat3.questions[0].request_instance_id,
        skip: false,
    });
    app.apply_gpui_action(GpuiAction::ChatRespondApproval {
        pane_id,
        request_instance_id: chat3.approval.as_ref().unwrap().instance_id,
        allow: false,
    });
    let snap4 = app.gpui_snapshot(960.0, 640.0, 4.0);
    let chat4 = snap4.tiles[0].native_chat.as_ref().expect("chat4");
    assert!(chat4.questions.is_empty());
    assert!(chat4.approval.is_none());

    // Switch session mode in-place to CLI terminal and back to Native Chat
    app.synthetic_wait_for_terminal_operation(pane_id);
    app.apply_gpui_action(GpuiAction::SwitchSessionChatMode(pane_id));
    app.synthetic_wait_for_terminal_operation(pane_id);
    let snap5 = app.gpui_snapshot(960.0, 640.0, 4.0);
    assert_eq!(snap5.tiles[0].session_id, pane_id);
    assert!(!snap5.tiles[0].is_native_chat);
    assert!(snap5.tiles[0].can_switch_chat_mode);

    app.synthetic_wait_for_terminal_operation(pane_id);
    app.apply_gpui_action(GpuiAction::SwitchSessionChatMode(pane_id));
    app.synthetic_wait_for_terminal_operation(pane_id);
    let snap6 = app.gpui_snapshot(960.0, 640.0, 4.0);
    assert_eq!(snap6.tiles[0].session_id, pane_id);
    assert!(snap6.tiles[0].is_native_chat);
}

#[test]
fn delimited_preview_keeps_header_and_5000_data_rows_with_full_source() {
    use std::fmt::Write;
    let dir = tempfile::tempdir().unwrap();
    let mut app = Tessel::new_for_gpui_in_dir(Some(dir.path().join("state")), false, || {});
    app.apply_gpui_action(GpuiAction::AddProjectPath(dir.path().into()));
    for (extension, delim) in [("csv", ','), ("tsv", '\t')] {
        let path = dir.path().join(format!("records.{extension}"));
        let mut source = format!("Name{delim}Value\n");
        for n in 1..=5003 {
            writeln!(source, "entry{delim}{n}").unwrap();
        }
        std::fs::write(&path, &source).unwrap();
        app.apply_gpui_action(GpuiAction::OpenDocumentPath(path));
        let preview = app.gpui_snapshot(960., 640., 4.).active_document.unwrap();
        let sheet = preview.sheet.unwrap();
        assert_eq!(sheet.body_start(), 1);
        assert_eq!(sheet.row_number(sheet.body_start()), 1);
        assert_eq!(sheet.column_title(1), "Value");
        assert_eq!(sheet.rows[sheet.body_start()..].len(), 5000);
        assert_eq!(sheet.rows.last().unwrap()[1], "5000");
        assert_eq!(
            sheet.omitted_data_notice(false).unwrap(),
            "3 more rows in Source."
        );
        let context = eframe::egui::Context::default();
        let frame = context.run(eframe::egui::RawInput::default(), |ctx| {
            eframe::egui::CentralPanel::default().show(ctx, |ui| {
                crate::rich_previews::show_sheet_grid(ui, extension, &sheet);
            });
        });
        for expected in ["Name", "Value", "entry"] {
            assert!(
                frame.shapes.iter().any(|shape| matches!(
                    &shape.shape, eframe::egui::Shape::Text(t) if t.galley.text() == expected
                )),
                "missing painted table text: {expected}"
            );
        }
        app.apply_gpui_action(GpuiAction::ToggleActiveDocumentPreview);
        let editor = app.gpui_snapshot(960., 640., 4.).active_document.unwrap();
        assert!(!editor.preview_mode);
        assert_eq!(editor.text.as_str(), source);
    }
}

#[cfg(feature = "visual-test")]
#[gpui::test]
fn markdown_inline_image_keeps_its_link_and_neighboring_diagram(cx: &mut gpui::TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let guide = dir.path().join("guide.md");
    std::fs::write(
        &guide,
        "[![Map](map.png)](notes.md)\n\n~~~mermaid\nflowchart LR\n A --> B\n~~~",
    )
    .unwrap();
    std::fs::write(dir.path().join("notes.md"), "# Notes").unwrap();
    image::RgbaImage::from_pixel(24, 12, image::Rgba([51u8, 103, 222, 255]))
        .save(dir.path().join("map.png"))
        .unwrap();
    let window = cx.add_window(|_, cx| {
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(dir.path().join("state")), false, cx);
        root.app
            .apply_gpui_action(GpuiAction::AddProjectPath(dir.path().into()));
        root.app
            .apply_gpui_action(GpuiAction::OpenDocumentPath(guide));
        root
    });
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let bounds = loop {
        cx.refresh().unwrap();
        let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
        if let Some(bounds) = visual.debug_bounds("markdown-inline-image") {
            break bounds;
        }
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    assert_eq!(bounds.size.width, gpui::px(24.));
    assert_eq!(bounds.size.height, gpui::px(12.));
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    assert!(visual.debug_bounds("mermaid-node-A").is_some());
    visual.simulate_click(bounds.center(), Default::default());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        let title = window
            .update(cx, |root, _, _| {
                root.app.poll_for_gpui();
                root.app
                    .gpui_snapshot(960., 640., 4.)
                    .active_document
                    .unwrap()
                    .title
            })
            .unwrap();
        if title == "notes.md" {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "linked tab did not open: {title}"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

#[cfg(feature = "visual-test")]
#[gpui::test]
fn markdown_large_document_offers_source_and_guards_render_choice(cx: &mut gpui::TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let medium = dir.path().join("medium.md");
    let huge = dir.path().join("huge.md");
    std::fs::write(&medium, "é".repeat(307201)).unwrap();
    std::fs::write(&huge, "é".repeat(524289)).unwrap();
    let window = cx.add_window(|_, cx| {
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(dir.path().join("state")), false, cx);
        root.app
            .apply_gpui_action(GpuiAction::AddProjectPath(dir.path().into()));
        root.app
            .apply_gpui_action(GpuiAction::OpenDocumentPath(medium));
        root
    });
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    assert!(visual.debug_bounds("markdown-render-anyway").is_some());
    let source = visual.debug_bounds("markdown-show-source").unwrap();
    visual.simulate_click(source.center(), Default::default());
    window
        .update(cx, |root, _, cx| {
            let doc = root
                .app
                .gpui_snapshot(960., 640., 4.)
                .active_document
                .unwrap();
            assert!(!doc.preview_mode);
            let old = doc.instance_id;
            root.app
                .apply_gpui_action(GpuiAction::ToggleActiveDocumentPreview);
            root.app
                .apply_gpui_action(GpuiAction::ChooseMarkdownPreview(old, true));
            assert!(
                root.app
                    .gpui_snapshot(960., 640., 4.)
                    .active_document
                    .unwrap()
                    .force_large_markdown_render
            );
            root.app
                .apply_gpui_action(GpuiAction::OpenDocumentPath(huge));
            if !root
                .app
                .gpui_snapshot(960., 640., 4.)
                .active_document
                .unwrap()
                .preview_mode
            {
                root.app
                    .apply_gpui_action(GpuiAction::ToggleActiveDocumentPreview);
            }
            root.app
                .apply_gpui_action(GpuiAction::ChooseMarkdownPreview(old, false));
            let current = root
                .app
                .gpui_snapshot(960., 640., 4.)
                .active_document
                .unwrap()
                .instance_id;
            root.app
                .apply_gpui_action(GpuiAction::ChooseMarkdownPreview(current, true));
            assert!(
                !root
                    .app
                    .gpui_snapshot(960., 640., 4.)
                    .active_document
                    .unwrap()
                    .force_large_markdown_render
            );
            cx.notify();
        })
        .unwrap();
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    assert!(visual.debug_bounds("markdown-render-anyway").is_none());
    assert!(visual.debug_bounds("markdown-show-source").is_some());
}

#[gpui::test]
fn standalone_mermaid_tabs_render_nodes_or_syntax_errors(cx: &mut gpui::TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let good = dir.path().join("flow.MMD");
    let bad = dir.path().join("incomplete.mermaid");
    std::fs::write(&good, "flowchart LR\n Entrée[Entrée] --> Sortie[Sortie]").unwrap();
    std::fs::write(&bad, "flowchart LR\n A -->").unwrap();
    let window = cx.add_window(|_, cx| {
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(dir.path().join("state")), false, cx);
        root.app
            .apply_gpui_action(GpuiAction::AddProjectPath(dir.path().into()));
        root.app
            .apply_gpui_action(GpuiAction::OpenDocumentPath(good));
        root
    });
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    let left = visual.debug_bounds("mermaid-node-Entrée").unwrap();
    let right = visual.debug_bounds("mermaid-node-Sortie").unwrap();
    assert!(left.center().x < right.center().x);
    window
        .update(cx, |root, _, cx| {
            root.app
                .apply_gpui_action(GpuiAction::OpenDocumentPath(bad));
            cx.notify();
        })
        .unwrap();
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    assert!(visual.debug_bounds("mermaid-error").is_some());
    assert!(visual.debug_bounds("mermaid-node-Entrée").is_none());
}

#[test]
fn gpui_document_editor_rich_previews_and_mermaid_layouts_work_end_to_end() {
    let temp = tempfile::tempdir().expect("tempdir");
    let proj_dir = temp.path().join("editor-repo");
    std::fs::create_dir_all(&proj_dir).expect("create project dir");

    let rs_path = proj_dir.join("lib.rs");
    std::fs::write(&rs_path, "pub fn answer() -> i32 {\n    41\n}\n").expect("write rs");
    let csv_path = proj_dir.join("table.csv");
    std::fs::write(&csv_path, "name,score\nAlice,98\nBob,95\n").expect("write csv");
    let jsonl_path = proj_dir.join("log.jsonl");
    std::fs::write(
        &jsonl_path,
        "{\"step\":1,\"ok\":true}\n{\"step\":2,\"ok\":false}\n",
    )
    .expect("write jsonl");

    let mut app = Tessel::new_for_gpui_in_dir(Some(temp.path().to_path_buf()), false, || {});
    app.apply_gpui_action(GpuiAction::AddProjectPath(proj_dir));

    // Open Rust source file, Find/Replace `41` -> `42`, and atomic Save
    app.apply_gpui_action(GpuiAction::OpenDocumentPath(rs_path.clone()));
    let snap = app.gpui_snapshot(960.0, 640.0, 4.0);
    assert_eq!(snap.center_mode, GpuiCenterMode::DocumentEditor);
    let doc = snap.active_document.expect("active doc");
    assert_eq!(doc.lang, SyntaxLang::Rust);
    assert!(!doc.dirty);

    app.apply_gpui_action(GpuiAction::ToggleEditorFind);
    app.apply_gpui_action(GpuiAction::SetEditorFindQuery("41".into()));
    app.apply_gpui_action(GpuiAction::SetEditorReplaceText("42".into()));
    app.apply_gpui_action(GpuiAction::ReplaceEditorAll);
    let snap_edited = app.gpui_snapshot(960.0, 640.0, 4.0);
    let doc_edited = snap_edited.active_document.expect("edited doc");
    assert!(doc_edited.dirty);
    assert!(doc_edited.text.contains("42"));
    assert!(!doc_edited.hunk_lines.is_empty());

    app.apply_gpui_action(GpuiAction::SaveActiveDocument);
    assert!(
        std::fs::read_to_string(&rs_path)
            .expect("read saved")
            .contains("42")
    );
    assert!(
        !app.gpui_snapshot(960.0, 640.0, 4.0)
            .active_document
            .expect("saved doc")
            .dirty
    );

    // Open CSV (auto-opens in SheetView preview) & JSONL (toggles into JsonDocumentPreview)
    app.apply_gpui_action(GpuiAction::OpenDocumentPath(csv_path));
    let csv_doc = app
        .gpui_snapshot(960.0, 640.0, 4.0)
        .active_document
        .expect("csv doc");
    assert!(csv_doc.preview_mode);
    assert_eq!(csv_doc.sheet.as_ref().map(|s| s.rows.len()), Some(3));
    let cached_sheet = csv_doc.sheet.unwrap();
    let repeated_sheet = app
        .gpui_snapshot(960., 640., 4.)
        .active_document
        .unwrap()
        .sheet
        .unwrap();
    assert!(std::sync::Arc::ptr_eq(&cached_sheet, &repeated_sheet));
    app.apply_gpui_action(GpuiAction::ToggleActiveDocumentPreview);
    assert!(
        !app.gpui_snapshot(960.0, 640.0, 4.0)
            .active_document
            .expect("csv source doc")
            .preview_mode
    );

    app.apply_gpui_action(GpuiAction::SetEditorFindQuery("Alice".into()));
    app.apply_gpui_action(GpuiAction::SetEditorReplaceText("Alicia".into()));
    app.apply_gpui_action(GpuiAction::ReplaceEditorAll);
    app.apply_gpui_action(GpuiAction::ToggleActiveDocumentPreview);
    let updated_sheet = app
        .gpui_snapshot(960., 640., 4.)
        .active_document
        .unwrap()
        .sheet
        .unwrap();
    assert!(!std::sync::Arc::ptr_eq(&cached_sheet, &updated_sheet));
    assert_eq!(cached_sheet.rows[1][0], "Alice");
    assert_eq!(updated_sheet.rows[1][0], "Alicia");

    app.apply_gpui_action(GpuiAction::OpenDocumentPath(jsonl_path));
    app.apply_gpui_action(GpuiAction::ToggleActiveDocumentPreview);
    let jsonl_doc = app
        .gpui_snapshot(960.0, 640.0, 4.0)
        .active_document
        .expect("jsonl doc");
    assert!(jsonl_doc.json_preview.is_some());

    // Deterministic Mermaid flowchart & sequence geometry
    if let Ok(MermaidDiagram::Flowchart {
        direction,
        nodes,
        edges,
    }) = parse_mermaid_diagram("flowchart LR\n  A[Client] --> B[GPUI]\n  B --> C[PTY]")
    {
        let flow = layout_mermaid_flowchart(direction, &nodes, &edges);
        assert_eq!(flow.nodes.len(), 3);
        assert_eq!(flow.edges.len(), 2);
        assert!(flow.width > 400.0 && flow.height >= 96.0);
    } else {
        panic!("expected Mermaid flowchart");
    }

    if let Ok(MermaidDiagram::Sequence {
        participants,
        messages,
    }) =
        parse_mermaid_diagram("sequenceDiagram\n  User->>Tessel: Ctrl+`\n  Tessel-->>PTY: spawn")
    {
        let seq = layout_mermaid_sequence(&participants, &messages);
        assert_eq!(seq.actor_centers_x.len(), 3);
        assert_eq!(seq.message_rows.len(), 2);
        assert!(seq.width >= 260.0 && seq.height >= 120.0);
    } else {
        panic!("expected Mermaid sequence diagram");
    }
}

#[test]
fn gpui_sidebar_and_seven_side_panels_roundtrip() {
    use crate::{
        project_panel::ProjectAction,
        side_panels_model::{
            ConversationWindow, DashboardGroupBy, DashboardState, SessionHistoryGroupBy,
            SessionHistoryScope, TaskHistoryFilter, TaskHistorySort,
        },
        tasks_board_panel::TasksBoardAction,
        workspace::SidebarPreferences,
    };

    let temp = tempfile::tempdir().expect("tempdir");
    let proj_dir = temp.path().join("panels-repo");
    std::fs::create_dir_all(proj_dir.join("src")).expect("create src");
    std::fs::write(
        proj_dir.join("src").join("main.rs"),
        "fn main() {\n    println!(\"needle_token\");\n}\n",
    )
    .expect("write main.rs");

    let mut app = Tessel::new_for_gpui_in_dir(Some(temp.path().to_path_buf()), false, || {});
    app.apply_gpui_action(GpuiAction::AddProjectPath(proj_dir));
    let pid = app.gpui_snapshot(960.0, 640.0, 4.0).projects[0].id;

    // Sidebar folder group assignment + collapse/expand + preferences
    app.apply_gpui_action(GpuiAction::Project(ProjectAction::EditProjectGroup(pid)));
    app.apply_gpui_action(GpuiAction::SetPromptDraft("Platform".into()));
    app.apply_gpui_action(GpuiAction::SubmitPromptModal);
    let snap_grp = app.gpui_snapshot(960.0, 640.0, 4.0);
    assert_eq!(snap_grp.projects[0].group_name.as_deref(), Some("Platform"));

    app.apply_gpui_action(GpuiAction::Project(ProjectAction::ToggleProjectGroup(
        "Platform".into(),
    )));
    assert!(
        app.gpui_snapshot(960.0, 640.0, 4.0)
            .sidebar
            .collapsed_groups
            .contains("Platform")
    );
    app.apply_gpui_action(GpuiAction::Project(ProjectAction::ToggleProjectGroup(
        "Platform".into(),
    )));

    app.apply_gpui_action(GpuiAction::SetSidebarPrefs(SidebarPreferences {
        compact_rows: true,
        hide_agent_task_line: true,
        ..Default::default()
    }));
    let snap_prefs = app.gpui_snapshot(960.0, 640.0, 4.0);
    assert!(snap_prefs.sidebar.prefs.compact_rows);
    assert!(snap_prefs.sidebar.prefs.hide_agent_task_line);

    // 1. Dashboard
    app.apply_gpui_action(GpuiAction::SelectSideTab(SideTab::Dashboard));
    app.apply_gpui_action(GpuiAction::SetDashboardGroup(DashboardGroupBy::Project));
    app.apply_gpui_action(GpuiAction::SetDashboardFilter(Some(
        DashboardState::Working,
    )));
    app.apply_gpui_action(GpuiAction::SetDashboardQuery("agent".into()));
    let dash = app.gpui_snapshot(960.0, 640.0, 4.0).side_panels;
    assert_eq!(dash.dashboard_group, DashboardGroupBy::Project);
    assert_eq!(dash.dashboard_filter, Some(DashboardState::Working));
    assert_eq!(dash.dashboard_query, "agent");

    // 2. Files (Explorer + async background content search)
    app.apply_gpui_action(GpuiAction::SelectSideTab(SideTab::Files));
    app.apply_gpui_action(GpuiAction::ExplorerSetFilter("needle_token".into()));
    app.apply_gpui_action(GpuiAction::ExplorerToggleSearchMode);
    let mut exp = app.gpui_snapshot(960.0, 640.0, 4.0).side_panels.explorer;
    for _ in 0..80 {
        if !exp.content_hits.is_empty() || !exp.loading {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        exp = app.gpui_snapshot(960.0, 640.0, 4.0).side_panels.explorer;
    }
    assert!(exp.content_search_mode);
    assert!(!exp.content_hits.is_empty());

    // 3. Changes (SCM + commits drawer toggle)
    app.apply_gpui_action(GpuiAction::SelectSideTab(SideTab::Changes));
    let initial_commits_open = app
        .gpui_snapshot(960.0, 640.0, 4.0)
        .side_panels
        .commits_open;
    app.apply_gpui_action(GpuiAction::ScmSetCommitMessage("feat: gpui scm".into()));
    app.apply_gpui_action(GpuiAction::ScmToggleCommitsOpen);
    let scm = app.gpui_snapshot(960.0, 640.0, 4.0).side_panels;
    assert_eq!(scm.scm_commit_msg, "feat: gpui scm");
    assert_eq!(scm.commits_open, !initial_commits_open);

    // 4. Tasks Kanban (Add -> Move -> Delete)
    app.apply_gpui_action(GpuiAction::SelectSideTab(SideTab::Tasks));
    app.apply_gpui_action(GpuiAction::TasksSetNewTitle("Ship Lot b176".into()));
    app.apply_gpui_action(GpuiAction::TasksAddFromDraft);
    let tasks1 = app.gpui_snapshot(960.0, 640.0, 4.0).side_panels.tasks;
    assert_eq!(tasks1.len(), 1);
    let tid = tasks1[0].id;
    assert_eq!(tasks1[0].column, 0);

    app.apply_gpui_action(GpuiAction::TasksBoard(TasksBoardAction::Move {
        id: tid,
        column: 3,
    }));
    assert_eq!(
        app.gpui_snapshot(960.0, 640.0, 4.0).side_panels.tasks[0].column,
        3
    );

    app.apply_gpui_action(GpuiAction::TasksBoard(TasksBoardAction::Delete(tid)));
    assert!(
        app.gpui_snapshot(960.0, 640.0, 4.0)
            .side_panels
            .tasks
            .is_empty()
    );

    // 5. TaskHistory, 6. History, 7. Conversations
    app.apply_gpui_action(GpuiAction::SelectSideTab(SideTab::TaskHistory));
    app.apply_gpui_action(GpuiAction::SetTaskHistoryWindow(TaskHistoryFilter::Days7));
    app.apply_gpui_action(GpuiAction::SetTaskHistorySort(TaskHistorySort::Time));
    app.apply_gpui_action(GpuiAction::SetTaskHistoryQuery("build".into()));

    app.apply_gpui_action(GpuiAction::SelectSideTab(SideTab::History));
    app.apply_gpui_action(GpuiAction::SetSessionsScope(SessionHistoryScope::All));
    app.apply_gpui_action(GpuiAction::SetSessionsGroup(SessionHistoryGroupBy::Agent));
    app.apply_gpui_action(GpuiAction::SetSessionsQuery("claude".into()));

    app.apply_gpui_action(GpuiAction::SelectSideTab(SideTab::Conversations));
    app.apply_gpui_action(GpuiAction::SetConversationsWindow(
        ConversationWindow::Days30,
    ));
    app.apply_gpui_action(GpuiAction::SetConversationsQuery("relay".into()));

    let sp_final = app.gpui_snapshot(960.0, 640.0, 4.0).side_panels;
    assert_eq!(sp_final.history_window, TaskHistoryFilter::Days7);
    assert_eq!(sp_final.history_sort, TaskHistorySort::Time);
    assert_eq!(sp_final.sessions_scope, SessionHistoryScope::All);
    assert_eq!(sp_final.conv_window, ConversationWindow::Days30);
    assert_eq!(sp_final.conv_query, "relay");
}

#[test]
fn gpui_settings_twenty_two_pages_and_preferences_roundtrip() {
    let temp = tempfile::tempdir().expect("tempdir");
    let mut app = Tessel::new_for_gpui_in_dir(Some(temp.path().to_path_buf()), false, || {});

    app.apply_gpui_action(GpuiAction::OpenSettings);
    let initial_settings = app
        .gpui_snapshot(960.0, 640.0, 4.0)
        .settings
        .expect("settings open");
    let all_page_ids: Vec<String> = initial_settings
        .groups
        .iter()
        .flat_map(|(_, pages)| pages.iter().map(|(id, _)| id.clone()))
        .collect();
    assert_eq!(all_page_ids.len(), 22);

    for page_id in &all_page_ids {
        app.apply_gpui_action(GpuiAction::OpenSettingsPage(page_id.clone()));
        let cur = app
            .gpui_snapshot(960.0, 640.0, 4.0)
            .settings
            .expect("settings page");
        assert_eq!(&cur.active_page_id, page_id);
    }

    // Page navigation clears the previous filter.
    app.apply_gpui_action(GpuiAction::SetSettingsSearch("git".into()));
    let filtered = app
        .gpui_snapshot(960.0, 640.0, 4.0)
        .settings
        .expect("filtered settings");
    let filtered_count: usize = filtered.groups.iter().map(|(_, p)| p.len()).sum();
    assert_eq!(filtered_count, all_page_ids.len());
    app.apply_gpui_action(GpuiAction::OpenSettingsPage("git".into()));
    assert!(
        app.gpui_snapshot(960.0, 640.0, 4.0)
            .settings
            .expect("cleared search")
            .search_query
            .is_empty()
    );

    // Quick commands, SSH hosts, and Custom CLI agent creation
    app.apply_gpui_action(GpuiAction::SetQuickCommandDraft {
        name: "Cargo Check".into(),
        text: "cargo check".into(),
        press_enter: true,
    });
    app.apply_gpui_action(GpuiAction::SubmitNewQuickCommand);

    app.apply_gpui_action(GpuiAction::SetSshDraft {
        alias: "prod-box".into(),
        folder: "/srv/app".into(),
    });
    app.apply_gpui_action(GpuiAction::SaveSshHostFromDraft);

    app.apply_gpui_action(GpuiAction::SetCustomAgentDraft {
        name: "My Bot".into(),
        cmd: "my-bot --chat".into(),
    });
    app.apply_gpui_action(GpuiAction::SubmitNewCustomAgent);

    let updated = app
        .gpui_snapshot(960.0, 640.0, 4.0)
        .settings
        .expect("updated settings");
    assert_eq!(updated.quick_commands.len(), 1);
    assert_eq!(updated.quick_commands[0].name, "Cargo Check");
    assert_eq!(updated.ssh_hosts.len(), 1);
    assert_eq!(updated.ssh_hosts[0].alias, "prod-box");
    assert_eq!(updated.custom_agents.len(), 1);
    assert_eq!(updated.custom_agents[0].name, "My Bot");

    #[cfg(windows)]
    {
        app.apply_gpui_action(GpuiAction::OpenSettingsPage("passwords".into()));
        let pw = app
            .gpui_snapshot(960.0, 640.0, 4.0)
            .settings
            .expect("passwords page");
        assert_eq!(pw.active_page_id, "passwords");
        assert!(pw.vault.is_some());
    }

    app.apply_gpui_action(GpuiAction::CloseOverlays);
    assert!(app.gpui_snapshot(960.0, 640.0, 4.0).settings.is_none());
}

#[test]
fn gpui_modals_palette_finder_launch_notes_teams_and_popovers_roundtrip() {
    use crate::{
        dialogs_toolbar_ui::AddProjectTab, finder_model::LaunchPlacement,
        side_panels_ui::SidePanelsAction, status_strip::StatusBarItemId, teams_ui::TeamsUiAction,
    };

    let temp = tempfile::tempdir().expect("tempdir");
    let proj_dir = temp.path().join("modals-repo");
    std::fs::create_dir_all(&proj_dir).expect("create modals-repo");
    std::fs::write(proj_dir.join("hello.txt"), "hello world\n").expect("write hello.txt");

    let mut app = Tessel::new_for_gpui_in_dir(Some(temp.path().to_path_buf()), false, || {});
    app.apply_gpui_action(GpuiAction::SetLanguage { french: false });
    app.apply_gpui_action(GpuiAction::AddProjectPath(proj_dir.clone()));
    let pid = app.gpui_snapshot(960.0, 640.0, 4.0).projects[0].id;

    // Command Palette
    app.apply_gpui_action(GpuiAction::ToggleCommandPalette);
    assert!(app.gpui_is_palette_open());
    app.apply_gpui_action(GpuiAction::PaletteSetQuery("theme".into()));
    app.apply_gpui_action(GpuiAction::PaletteStep(1));
    assert!(
        !app.gpui_snapshot(960.0, 640.0, 4.0)
            .modals
            .palette_rows
            .is_empty()
    );
    app.apply_gpui_action(GpuiAction::CloseOverlays);
    assert!(!app.gpui_is_palette_open());

    // Launch Menu
    app.apply_gpui_action(GpuiAction::ToggleLaunchMenu);
    app.apply_gpui_action(GpuiAction::SetLaunchPlacement(LaunchPlacement::Right));
    app.apply_gpui_action(GpuiAction::ToggleLaunchInWorktree);
    let m_launch = app.gpui_snapshot(960.0, 640.0, 4.0).modals;
    assert!(m_launch.launch_menu_open);
    assert_eq!(m_launch.launch_placement, LaunchPlacement::Right);
    assert!(m_launch.launch_in_worktree);
    app.apply_gpui_action(GpuiAction::CloseOverlays);

    // Help Dialog + AddProjectDialog clone URL auto-folder derivation
    app.apply_gpui_action(GpuiAction::OpenHelp);
    app.apply_gpui_action(GpuiAction::SetHelpQuery("palette".into()));
    assert!(
        !app.gpui_snapshot(960.0, 640.0, 4.0)
            .modals
            .help_groups
            .is_empty()
    );
    app.apply_gpui_action(GpuiAction::CloseOverlays);

    app.apply_gpui_action(GpuiAction::OpenAddProjectDialog);
    app.apply_gpui_action(GpuiAction::SetAddProjectTab(AddProjectTab::CloneRepo));
    app.apply_gpui_action(GpuiAction::SetAddProjectCloneUrl(
        "https://github.com/acme/super-widget.git".into(),
    ));
    assert_eq!(
        app.gpui_snapshot(960.0, 640.0, 4.0).modals.add_folder_name,
        "super-widget"
    );
    app.apply_gpui_action(GpuiAction::CloseOverlays);

    // Project Notes `.tessel/notes.md` modal
    app.apply_gpui_action(GpuiAction::OpenNotesModal);
    app.apply_gpui_action(GpuiAction::SetNotesText("# Sprint Notes\nAll green".into()));
    assert!(app.gpui_snapshot(960.0, 640.0, 4.0).modals.notes_dirty);
    app.apply_gpui_action(GpuiAction::SidePanels(SidePanelsAction::SaveNotes {
        force: true,
    }));
    assert!(
        std::fs::read_to_string(proj_dir.join(".tessel").join("notes.md"))
            .expect("notes.md")
            .contains("All green")
    );
    app.apply_gpui_action(GpuiAction::CloseOverlays);

    // Teams Manager + Toolbar & StatusBar popovers
    app.apply_gpui_action(GpuiAction::OpenTeamsManager(pid));
    app.apply_gpui_action(GpuiAction::Teams(TeamsUiAction::CreateTeam {
        project: pid,
        name: "Team 2".into(),
    }));
    assert_eq!(
        app.gpui_snapshot(960.0, 640.0, 4.0).modals.teams_list.len(),
        1
    );
    app.apply_gpui_action(GpuiAction::CloseTeamsManager);

    app.apply_gpui_action(GpuiAction::ToggleUsagePopover);
    assert!(
        app.gpui_snapshot(960.0, 640.0, 4.0)
            .modals
            .usage_popover_open
    );
    app.apply_gpui_action(GpuiAction::ToggleNotificationsPopover);
    let m_notif = app.gpui_snapshot(960.0, 640.0, 4.0).modals;
    assert!(m_notif.notifications_popover_open);
    assert!(!m_notif.usage_popover_open);

    app.apply_gpui_action(GpuiAction::ToggleStatusPopover(StatusBarItemId::Resources));
    assert_eq!(
        app.gpui_snapshot(960.0, 640.0, 4.0).modals.status_popover,
        Some(StatusBarItemId::Resources)
    );
    app.apply_gpui_action(GpuiAction::CloseOverlays);
    assert!(!app.gpui_has_open_modal());
}

#[test]
fn native_chat_message_limit_matches_vue_and_preserves_original_text() {
    // Each emoji occupies two JavaScript string units. This input exceeds
    // both former Rust byte limits while fitting the reference exactly.
    let text = format!(" {}\n", "😀".repeat(49_999));
    assert!(crate::chat::message_is_blank(" \u{feff}\n"));
    assert!(!crate::chat::message_is_blank("\u{85}"));
    assert_eq!(text.encode_utf16().count(), 100_000);
    assert!(crate::chat::message_fits(&"界".repeat(100_000)));
    assert!(!crate::chat::message_fits(&format!("{text}x")));
    for launch in [GpuiAction::LaunchCodexChat, GpuiAction::LaunchClaudeChat] {
        let dir = tempfile::tempdir().unwrap();
        let mut app = Tessel::new_for_gpui_in_dir(Some(dir.path().join("state")), false, || {});
        app.synthetic_native_profiles(dir.path());
        app.apply_gpui_action(GpuiAction::AddProjectPath(dir.path().to_owned()));
        app.apply_gpui_action(launch);
        let pane = app.gpui_snapshot(960., 640., 4.).tiles[0].session_id;
        let outgoing = app.gpui_chat_sender_for_test(pane);
        let id = app.gpui_chat_composer(pane).unwrap().0;
        app.apply_gpui_action(GpuiAction::ApplyNativeChatEdit {
            pane_id: pane,
            instance_id: id,
            base: String::new(),
            text: text.clone(),
        });
        assert_eq!(app.gpui_chat_composer(pane), Some((id, text.as_str())));
        app.apply_gpui_action(GpuiAction::NativeChatSend {
            pane_id: pane,
            instance_id: id,
            text: text.clone(),
        });
        let frame = outgoing.try_recv().unwrap();
        assert_eq!(
            frame
                .pointer("/params/input/0/text")
                .or_else(|| frame.pointer("/message/content/0/text"))
                .and_then(|v| v.as_str()),
            Some(text.as_str())
        );
        let snapshot = app.gpui_snapshot(960., 640., 4.);
        let chat = snapshot.tiles[0].native_chat.as_ref().unwrap();
        assert!(
            chat.messages
                .iter()
                .any(|(role, body)| role == "You" && body == &text)
        );
        assert!(chat.composer.is_empty());
    }
}

#[test]
fn gpui_native_chat_draft_guards_scope_size_and_stale_events() {
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("project");
    std::fs::create_dir(&project).unwrap();
    let mut app = Tessel::new_for_gpui_in_dir(Some(dir.path().join("state")), false, || {});
    app.apply_gpui_action(GpuiAction::AddProjectPath(project));
    app.apply_gpui_action(GpuiAction::LaunchClaudeChat);
    let pane = app.gpui_snapshot(960., 640., 4.).tiles[0].session_id;
    let id = app.gpui_chat_composer(pane).unwrap().0;
    app.apply_gpui_action(GpuiAction::ApplyNativeChatEdit {
        pane_id: pane,
        instance_id: id,
        base: String::new(),
        text: "draft".into(),
    });
    for (instance_id, base, text) in [
        (id, "", "stale".into()),
        (id + 1, "draft", "other instance".into()),
        (id, "draft", "x".repeat(crate::chat::MESSAGE_UNITS + 1)),
    ] {
        app.apply_gpui_action(GpuiAction::ApplyNativeChatEdit {
            pane_id: pane,
            instance_id,
            base: base.into(),
            text,
        });
        assert_eq!(app.gpui_chat_composer(pane), Some((id, "draft")));
    }
    // A stale send cannot even enter the backend (which would set an offline error).
    app.apply_gpui_action(GpuiAction::NativeChatSend {
        pane_id: pane,
        instance_id: id,
        text: "old".into(),
    });
    assert!(
        app.gpui_snapshot(960., 640., 4.).tiles[0]
            .native_chat
            .as_ref()
            .unwrap()
            .error
            .is_empty()
    );
    app.apply_gpui_action(GpuiAction::OpenHelp);
    assert!(!app.gpui_chat_input_allowed(pane));
    app.apply_gpui_action(GpuiAction::ApplyNativeChatEdit {
        pane_id: pane,
        instance_id: id,
        base: "draft".into(),
        text: "hidden".into(),
    });
    assert_eq!(app.gpui_chat_composer(pane), Some((id, "draft")));
}

#[test]
fn gpui_native_approval_delayed_click_cannot_resolve_the_next_request() {
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("project");
    std::fs::create_dir(&project).unwrap();
    let mut app = Tessel::new_for_gpui_in_dir(Some(dir.path().join("state")), false, || {});
    app.apply_gpui_action(GpuiAction::AddProjectPath(project));
    app.apply_gpui_action(GpuiAction::LaunchClaudeChat);
    let pane = app.gpui_snapshot(960., 640., 4.).tiles[0].session_id;
    for id in ["first", "second"] {
        app.inject_claude_frame_for_test(pane,json!({"type":"control_request","request_id":id,"request":{"subtype":"can_use_tool","tool_name":"Bash","input":{"command":"synthetic command; never executed"}}}));
    }
    let first = app.gpui_chat_request_id(pane, true).unwrap();
    app.apply_gpui_action(GpuiAction::ChatRespondApproval {
        pane_id: pane,
        request_instance_id: first,
        allow: false,
    });
    let second = app.gpui_chat_request_id(pane, true).unwrap();
    assert_ne!(first, second);
    for allow in [true, false] {
        app.apply_gpui_action(GpuiAction::ChatRespondApproval {
            pane_id: pane,
            request_instance_id: first,
            allow,
        });
        assert_eq!(app.gpui_chat_request_id(pane, true), Some(second));
    }
    app.apply_gpui_action(GpuiAction::OpenHelp);
    app.apply_gpui_action(GpuiAction::ChatRespondApproval {
        pane_id: pane,
        request_instance_id: second,
        allow: true,
    });
    assert_eq!(app.gpui_chat_request_id(pane, true), Some(second));
    app.apply_gpui_action(GpuiAction::CloseOverlays);
    app.apply_gpui_action(GpuiAction::ChatRespondApproval {
        pane_id: pane,
        request_instance_id: second,
        allow: false,
    });
    assert!(app.gpui_chat_request_id(pane, true).is_none());
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn pane_drop_header_swaps_native_grid_tiles(cx: &mut gpui::TestAppContext) {
    use gpui::MouseButton::Left;
    let dir = tempfile::tempdir().unwrap();
    let mut ids = Vec::new();
    let view = cx.add_window(|_, cx| {
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(dir.path().join("state")), false, cx);
        root.dispatch(GpuiAction::AddProjectPath(dir.path().to_owned()), cx);
        for _ in 0..2 {
            ids.push(root.app.install_terminal_find_fixture().0);
        }
        root
    });
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    let src = visual
        .debug_bounds(Box::leak(
            format!("pane-drag-header-{}", ids[0]).into_boxed_str(),
        ))
        .unwrap();
    let dst = visual
        .debug_bounds(Box::leak(format!("pane-drop-{}", ids[1]).into_boxed_str()))
        .unwrap();
    let start = src.center();
    visual.simulate_mouse_down(start, Left, Default::default());
    visual.simulate_mouse_move(
        start + gpui::point(gpui::px(12.), gpui::px(0.)),
        Some(Left),
        Default::default(),
    );
    visual.simulate_mouse_move(dst.center(), Some(Left), Default::default());
    visual.simulate_mouse_up(dst.center(), Left, Default::default());
    let tiles = view
        .update(cx, |root, _, _| {
            root.app.gpui_snapshot(900., 600., 4.).tiles
        })
        .unwrap();
    assert_eq!(
        tiles.iter().map(|tile| tile.session_id).collect::<Vec<_>>(),
        [ids[1], ids[0]]
    );
    assert!(tiles[1].active);
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    let src = visual
        .debug_bounds(Box::leak(
            format!("pane-drag-header-{}", ids[0]).into_boxed_str(),
        ))
        .unwrap()
        .center();
    let dst = visual
        .debug_bounds(Box::leak(format!("pane-drop-{}", ids[1]).into_boxed_str()))
        .unwrap();
    let bottom = gpui::point(dst.center().x, dst.origin.y + dst.size.height * 0.8);
    visual.simulate_mouse_down(src, Left, Default::default());
    visual.simulate_mouse_move(
        src + gpui::point(gpui::px(12.), gpui::px(0.)),
        Some(Left),
        Default::default(),
    );
    visual.simulate_mouse_move(bottom, Some(Left), Default::default());
    visual.simulate_mouse_up(bottom, Left, Default::default());
    let tiles = view
        .update(cx, |root, _, _| {
            root.app.gpui_snapshot(900., 600., 4.).tiles
        })
        .unwrap();
    assert_eq!(tiles[0].session_id, ids[1]);
    assert_eq!(tiles[1].session_id, ids[0]);
    assert_eq!(tiles[0].rect_px.left, tiles[1].rect_px.left);
    assert!(tiles[1].rect_px.top > tiles[0].rect_px.top);
    // Drop against the outside edge, including over the source's own tile.
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    let src = visual
        .debug_bounds(Box::leak(
            format!("pane-drag-header-{}", ids[0]).into_boxed_str(),
        ))
        .unwrap()
        .center();
    let grid = visual.debug_bounds("pane-grid-drop-bounds").unwrap();
    let edge = gpui::point(grid.origin.x + gpui::px(3.), src.y);
    visual.simulate_mouse_down(src, Left, Default::default());
    visual.simulate_mouse_move(
        src + gpui::point(gpui::px(12.), gpui::px(0.)),
        Some(Left),
        Default::default(),
    );
    visual.simulate_mouse_move(edge, Some(Left), Default::default());
    visual.simulate_mouse_up(edge, Left, Default::default());
    let tiles = view
        .update(cx, |root, _, _| {
            root.app.gpui_snapshot(900., 600., 4.).tiles
        })
        .unwrap();
    assert_eq!(tiles[0].session_id, ids[0]);
    assert_eq!(tiles[0].rect_px.height, tiles[1].rect_px.height);
    assert!(tiles[0].rect_px.width < tiles[1].rect_px.width);
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn initial_workspace_group_and_summary_fold_independently(cx: &mut gpui::TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let view = cx.add_window(|_, cx| {
        let mut root = super::TesselGpuiRoot::new_in_dir(Some(dir.path().into()), false, cx);
        root.app.state.initial_workspace_name = Some("Workspace 1".into());
        root.dispatch(GpuiAction::LayoutMenu(Some(720.)), cx);
        root.dispatch(
            GpuiAction::ChooseLayout(crate::layout_broadcast_ui::LayoutMenuAction::ApplyPreset(
                crate::pane_grid::GridPreset::OneByTwo,
            )),
            cx,
        );
        root
    });
    let summary = "gpui-initial-workspace-collapse";
    let group = "gpui-initial-workspace-group";
    for (button, show_workspace, show_session) in [
        (summary, true, false),
        (group, false, false),
        (group, true, false),
        (summary, true, true),
    ] {
        cx.refresh().unwrap();
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        let point = visual.debug_bounds(button).unwrap().center();
        visual.simulate_click(point, Default::default());
        cx.refresh().unwrap();
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        assert_eq!(
            visual.debug_bounds("gpui-initial-workspace").is_some(),
            show_workspace
        );
        assert_eq!(
            visual.debug_bounds("gpui-sidebar-sess-1").is_some(),
            show_session
        );
    }
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn ssh_pasted_endpoint_blur_and_submit_match_vue(cx: &mut gpui::TestAppContext) {
    for (raw, expected) in [
        ("ssh://deploy@server:2222", Some(("server", "deploy", 2222))),
        ("ssh://me@[::1]:2200", Some(("::1", "me", 2200))),
        ("server:65536", None),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let view = cx.add_window(|_, cx| {
            let mut root = super::TesselGpuiRoot::new_in_dir(Some(dir.path().into()), false, cx);
            root.dispatch(GpuiAction::SetLanguage { french: false }, cx);
            root.dispatch(GpuiAction::OpenSettingsPage("ssh".into()), cx);
            root
        });
        cx.simulate_window_resize(view.into(), gpui::size(gpui::px(1280.), gpui::px(800.)));
        cx.refresh().unwrap();
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        let add = visual.debug_bounds("gpui-ssh-open-add").unwrap().center();
        visual.simulate_click(add, Default::default());
        cx.update(|app| app.write_to_clipboard(gpui::ClipboardItem::new_string(raw.into())));
        cx.simulate_keystrokes(view.into(), "ctrl-v tab");
        view.update(cx, |root, _, _| {
            if let Some((host, user, port)) = expected {
                assert_eq!(root.app.gpui_extra.new_ssh_alias, host);
                assert_eq!(root.app.gpui_extra.ssh_profile_draft.username, user);
                assert_eq!(root.app.gpui_extra.ssh_profile_draft.port, port.to_string());
            } else {
                assert_eq!(root.app.gpui_extra.new_ssh_alias, raw);
            }
        })
        .unwrap();
        cx.refresh().unwrap();
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        let save = visual.debug_bounds("gpui-ssh-add").unwrap().center();
        visual.simulate_click(save, Default::default());
        view.update(cx, |root, _, _| {
            if let Some((host, user, port)) = expected {
                let disk: crate::workspace::Workspace = serde_json::from_slice(
                    &std::fs::read(dir.path().join("workspace.json")).unwrap(),
                )
                .unwrap();
                let args = disk.hosts[0].connection_args().unwrap();
                assert_eq!(args, ["-p", &port.to_string(), "-l", user, "--", host]);
            } else {
                assert!(root.app.state.hosts.is_empty());
                assert!(root.app.ssh_form_visible());
                let snapshot = root.app.gpui_snapshot(1280., 800., 4.);
                assert!(
                    snapshot
                        .settings
                        .unwrap()
                        .ssh_notice
                        .unwrap()
                        .0
                        .contains("65535")
                );
            }
        })
        .unwrap();
    }
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn history_image_gallery_click_and_escape(cx: &mut gpui::TestAppContext) {
    check_image_gallery(cx, false);
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn claude_tool_image_gallery_click_and_escape(cx: &mut gpui::TestAppContext) {
    check_image_gallery(cx, true);
}

#[cfg(all(windows, feature = "visual-test"))]
fn check_image_gallery(cx: &mut gpui::TestAppContext, claude: bool) {
    let dir = tempfile::tempdir().unwrap();
    let url = "data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///ywAAAAAAQABAAACAUwAOw==";
    let window=cx.add_window(|_,cx|{
        let mut root=super::TesselGpuiRoot::new_in_dir(Some(dir.path().join("state")),false,cx);
        let app=&mut root.app;
        app.synthetic_native_profiles(dir.path());
        app.apply_gpui_action(GpuiAction::AddProjectPath(dir.path().into()));
        app.apply_gpui_action(if claude { GpuiAction::LaunchClaudeChat } else { GpuiAction::LaunchCodexChat });
        let pane=app.gpui_snapshot(960.,640.,4.).tiles[0].session_id;
        let _rx=app.gpui_chat_sender_for_test(pane);
        if claude {
            let composer = app.gpui_chat_composer(pane).unwrap().0;
            app.apply_gpui_action(GpuiAction::ApplyNativeChatEdit {pane_id:pane,instance_id:composer,base:String::new(),text:"begin".into()});
            app.apply_gpui_action(GpuiAction::NativeChatSend {pane_id:pane,instance_id:composer,text:"begin".into()});
            let image = json!({"type":"image","mimeType":"image/gif","data":url.split_once(',').unwrap().1});
            let second = json!({"type":"image","data":"R0lGODlhAQABAIAAAAAAAP///ywAAAAAAQABAAACAUwAOwA=","mimeType":"image/gif"});
            app.inject_claude_frame_for_test(pane,json!({"type":"user","message":{"content":[{"type":"tool_result","content":[image,second]}]}}));
        } else {
            use base64::Engine;
            let file = dir.path().join("gallery original.gif");
            let bytes = base64::engine::general_purpose::STANDARD.decode(url.split_once(',').unwrap().1).unwrap();
            std::fs::write(&file, bytes).unwrap();
            app.inject_codex_history_for_test(pane,&json!({"data":[{"item":{"id":"fixture","type":"userMessage","content":[{"type":"text","text":"Gallery"},{"type":"localImage","path":file},{"type":"image","url":url}]}}]}));
        }
        root
    });
    let snapshot = |root: &mut super::TesselGpuiRoot| {
        root.app.poll_for_gpui();
        root.app.gpui_snapshot(960., 640., 4.).tiles[0]
            .native_chat
            .clone()
            .unwrap()
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        let state = window
            .update(cx, |root, _, cx| {
                let s = snapshot(root);
                cx.notify();
                s
            })
            .unwrap();
        if state
            .images
            .values()
            .next()
            .is_some_and(|images| images[0].thumbnail.is_some())
        {
            break;
        }
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    let chip_key = if claude {
        "chat-image-chip-1-0"
    } else {
        "chat-image-chip-0-0"
    };
    let trigger = visual.debug_bounds(chip_key).unwrap();
    visual.simulate_click(trigger.center(), Default::default());
    loop {
        let state = window
            .update(cx, |root, _, cx| {
                let s = snapshot(root);
                cx.notify();
                s
            })
            .unwrap();
        if state
            .image_viewer
            .as_ref()
            .and_then(|v| v.pixels.as_ref())
            .is_some()
        {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "thumbnail did not open"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    let copy = visual.debug_bounds("chat-image-copy").unwrap();
    visual.simulate_click(copy.center(), Default::default());
    cx.run_until_parked();
    let copied = cx.update(|cx| cx.read_from_clipboard()).unwrap();
    let [gpui::ClipboardEntry::Image(png)] = copied.entries() else {
        panic!("expected one clipboard image");
    };
    let image = image::load_from_memory(&png.bytes).unwrap().to_rgba8();
    assert_eq!(image.dimensions(), (1, 1));
    let saved = dir.path().join("original.gif");
    crate::download_name::TEST_DOWNLOAD_DESTINATION.set(Some(saved.clone()));
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    let button = visual.debug_bounds("chat-image-save").unwrap();
    visual.simulate_click(button.center(), Default::default());
    assert!(std::fs::read(saved).unwrap().starts_with(b"GIF89a"));
    cx.simulate_keystrokes(window.into(), "right");
    assert_eq!(
        window
            .update(cx, |root, _, _| snapshot(root)
                .image_viewer
                .unwrap()
                .position)
            .unwrap(),
        2
    );
    cx.simulate_keystrokes(window.into(), "escape");
    assert!(
        window
            .update(cx, |root, _, _| snapshot(root).image_viewer.is_none())
            .unwrap()
    );
    // Reopen the first image and follow the editor-tab command through its UI.
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    let chip = visual.debug_bounds(chip_key).unwrap();
    visual.simulate_click(chip.center(), Default::default());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        let state = window
            .update(cx, |root, _, cx| {
                let s = snapshot(root);
                cx.notify();
                s
            })
            .unwrap();
        if state.image_viewer.and_then(|v| v.pixels).is_some() {
            break;
        }
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
    let open = visual.debug_bounds("chat-image-tab").unwrap();
    visual.simulate_click(open.center(), Default::default());
    window
        .update(cx, |root, _, _| {
            let s = root.app.gpui_snapshot(960., 640., 4.);
            assert_eq!(s.center_mode, GpuiCenterMode::DocumentEditor);
            assert_eq!(s.active_document.unwrap().image_dims, Some([1, 1]));
        })
        .unwrap();
}

#[cfg(all(windows, feature = "visual-test"))]
#[gpui::test]
fn branch_comparison_summary_loads_refreshes_and_clears_in_native_changes(
    test: &mut gpui::TestAppContext,
) {
    let cx = &mut gpui::TestAppContext::build_with_text_system(
        test.dispatcher.clone(),
        None,
        gpui_platform::current_platform(true).text_system(),
    );
    cx.update(|cx| {
        use gpui_ce_elements::editable_text::actions::{DEFAULT_INPUT_CONTEXT, default_bindings};
        cx.bind_keys(default_bindings().as_keybindings(Some(DEFAULT_INPUT_CONTEXT)));
        cx.bind_keys([
            gpui::KeyBinding::new("tab", super::scm_input::NextControl, Some("TesselScm")),
            gpui::KeyBinding::new(
                "shift-tab",
                super::scm_input::PreviousControl,
                Some("TesselScm"),
            ),
        ]);
    });
    let temp = tempfile::tempdir().unwrap();
    let project = temp.path().join("repo");
    std::fs::create_dir(&project).unwrap();
    let git = |args: &[&str]| crate::git::run(&project, args, None).unwrap();
    git(&["init", "-b", "main"]);
    git(&["config", "user.name", "Test"]);
    git(&["config", "user.email", "test@example.invalid"]);
    git(&["config", "core.hooksPath", "/nonexistent"]);
    git(&["config", "commit.gpgsign", "false"]);
    git(&["commit", "--allow-empty", "-m", "base"]);
    git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    git(&["checkout", "-b", "feature"]);
    std::fs::create_dir_all(project.join("src/a/b")).unwrap();
    std::fs::write(project.join("src/a/b/one.txt"), "one").unwrap();
    git(&["add", "--all"]);
    git(&["commit", "-m", "one"]);
    let view = cx.add_window(|_, cx| {
        let mut root =
            super::TesselGpuiRoot::new_in_dir(Some(temp.path().join("state")), false, cx);
        root.app.synthetic_native_profiles(temp.path());
        root.app
            .apply_gpui_action(GpuiAction::AddProjectPath(project.clone()));
        root.app
            .apply_gpui_action(GpuiAction::SelectSideTab(SideTab::Changes));
        root.app.apply_gpui_action(GpuiAction::ScmRefresh);
        root
    });
    for expected in [1, 2] {
        if expected == 2 {
            std::fs::write(project.join("two.txt"), "two").unwrap();
            git(&["add", "--all"]);
            git(&["commit", "-m", "two"]);
            cx.refresh().unwrap();
            let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
            let point = visual.debug_bounds("gpui-scm-refresh").unwrap().center();
            visual.simulate_click(point, Default::default());
            cx.run_until_parked();
        }
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
        loop {
            let summary = view
                .update(cx, |root, _, cx| {
                    root.poll_backend(cx);
                    cx.notify();
                    root.app
                        .gpui_snapshot(960., 640., 4.)
                        .side_panels
                        .scm_comparison_summary
                })
                .unwrap();
            if summary.as_ref().is_some_and(|text| {
                text.contains(&format!("Base origin/main · ↑{expected} ↓0 · {expected}"))
            }) {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "comparison did not settle: {summary:?}"
            );
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        cx.refresh().unwrap();
        assert!(
            gpui::VisualTestContext::from_window(view.into(), cx)
                .debug_bounds("gpui-scm-comparison-summary")
                .is_some()
        );
    }
    // Refresh retains focus across renders; Tab enters the native view control.
    cx.simulate_keystrokes(view.into(), "tab");
    view.update(cx, |root, w, _| {
        assert_eq!(
            root.scm_input.navigation.borrow().focused_key(w).as_deref(),
            Some("scm-view-toggle")
        )
    })
    .unwrap();
    cx.simulate_keystrokes(view.into(), "space");
    cx.refresh().unwrap();
    {
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        visual.simulate_event(gpui::KeyDownEvent {
            keystroke: gpui::Keystroke::parse("space").unwrap(),
            is_held: true,
            prefer_character_input: false,
        });
    }
    view.update(cx, |root, _, _| {
        assert_eq!(
            root.app
                .gpui_snapshot(960., 640., 4.)
                .side_panels
                .scm_view_mode,
            crate::scm_changes_panel::ScmViewMode::List
        )
    })
    .unwrap();
    cx.simulate_keystrokes(view.into(), "space shift-tab tab tab enter");
    // Open the filter with the keyboard, then use its native text input.
    cx.run_until_parked();
    cx.refresh().unwrap();
    let old_filter_scope = view
        .update(cx, |root, w, cx| {
            use gpui::EntityInputHandler;
            let state = root.panel_query_inputs.state().unwrap().clone();
            state.update(cx, |s, cx| {
                s.replace_text_in_range(None, " TWO.TXT ", w, cx)
            });
            super::panel_query_inputs::flush(root, cx);
            root.app.gpui_panel_query_input().unwrap().0
        })
        .unwrap();
    cx.refresh().unwrap();
    {
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        assert!(visual.debug_bounds("scm-branch-file-0").is_none());
        assert!(visual.debug_bounds("scm-branch-file-1").is_some());
    }
    view.update(cx, |root, _, cx| {
        root.dispatch_action(
            GpuiAction::ScmCloseFilter {
                scope: old_filter_scope,
                clear: false,
            },
            cx,
        );
        assert_eq!(
            root.app
                .gpui_snapshot(960., 640., 4.)
                .side_panels
                .scm_filter,
            " TWO.TXT "
        );
        root.dispatch_action(GpuiAction::ScmExpandFilter, cx);
        let new_scope = root.app.gpui_panel_query_input().unwrap().0;
        assert_ne!(old_filter_scope, new_scope);
        root.dispatch_action(
            GpuiAction::NativePanelQueryEdit {
                scope: old_filter_scope,
                base: " TWO.TXT ".into(),
                text: "stale".into(),
            },
            cx,
        );
        assert_eq!(root.app.gpui_panel_query_input().unwrap().1, " TWO.TXT ");
    })
    .unwrap();
    cx.refresh().unwrap();
    cx.simulate_keystrokes(view.into(), "tab");
    view.update(cx, |root, w, _| {
        assert_eq!(
            root.scm_input.navigation.borrow().focused_key(w).as_deref(),
            Some("native-panel-query-clear")
        )
    })
    .unwrap();
    cx.simulate_keystrokes(view.into(), "enter");
    cx.refresh().unwrap();
    view.update(cx, |root, w, _| {
        assert!(
            root.app
                .gpui_snapshot(960., 640., 4.)
                .side_panels
                .scm_filter
                .is_empty()
        );
        assert_eq!(
            root.scm_input.navigation.borrow().focused_key(w).as_deref(),
            Some("gpui-scm-refresh")
        );
    })
    .unwrap();
    for visible in [false, true] {
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        let folder = visual
            .debug_bounds("scm-branch-dir-dir::branch::src/a/b")
            .unwrap()
            .center();
        visual.simulate_click(folder, Default::default());
        cx.run_until_parked();
        cx.refresh().unwrap();
        assert_eq!(
            gpui::VisualTestContext::from_window(view.into(), cx)
                .debug_bounds("scm-branch-file-0")
                .is_some(),
            visible
        );
    }
    {
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        let point = visual.debug_bounds("scm-view-toggle").unwrap().center();
        visual.simulate_click(point, Default::default());
    }
    cx.run_until_parked();
    view.update(cx, |root, _, _| {
        assert_eq!(
            root.app.state.git_prefs.scm_view_mode,
            crate::workspace::ScmViewModeSetting::List
        );
    })
    .unwrap();
    cx.refresh().unwrap();
    assert!(
        gpui::VisualTestContext::from_window(view.into(), cx)
            .debug_bounds("scm-branch-dir-dir::branch::src/a/b")
            .is_none()
    );
    let generation = view
        .update(cx, |root, _, _| {
            root.app
                .gpui_snapshot(960., 640., 4.)
                .side_panels
                .scm_comparison_files
                .unwrap()
                .generation
        })
        .unwrap();
    std::fs::write(project.join("src/a/b/one.txt"), "uncommitted replacement").unwrap();
    {
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        let point = visual.debug_bounds("scm-branch-file-0").unwrap().center();
        visual.simulate_click(point, Default::default());
    }
    cx.run_until_parked();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        let doc = view
            .update(cx, |root, _, cx| {
                root.poll_backend(cx);
                root.app.gpui_snapshot(960., 640., 4.).active_document
            })
            .unwrap();
        if let Some(doc) = doc {
            assert!(doc.text.contains("+one"), "{}", doc.text);
            assert!(!doc.text.contains("uncommitted replacement"));
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "branch diff did not open"
        );
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    // Working files share compact folders, sorting, and saved view preference.
    std::fs::create_dir_all(project.join("work/a")).unwrap();
    std::fs::write(project.join("work/a/file2.txt"), "two").unwrap();
    std::fs::write(project.join("work/a/file10.txt"), "ten").unwrap();
    std::fs::write(project.join("outside.txt"), "outside").unwrap();
    view.update(cx, |root, _, _| {
        root.app.apply_gpui_action(GpuiAction::ScmRefresh)
    })
    .unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
    loop {
        let ready = view
            .update(cx, |root, _, cx| {
                root.poll_backend(cx);
                let snapshot = root.app.gpui_snapshot(960., 640., 4.);
                cx.notify();
                !snapshot.side_panels.scm_busy && snapshot.side_panels.scm_entries.len() == 4
            })
            .unwrap();
        if ready {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "working status did not settle"
        );
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    cx.refresh().unwrap();
    {
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        assert!(
            visual
                .debug_bounds("scm-worktree-dir-dir::untracked::work/a")
                .is_none()
        );
        let point = visual.debug_bounds("scm-view-toggle").unwrap().center();
        visual.simulate_click(point, Default::default());
    }
    cx.run_until_parked();
    cx.refresh().unwrap();
    // Keyboard rows use Vue's visible file/directory order, never section headers.
    // Focus the directory through its actual mouse target, then unfold with Right.
    {
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        let point = visual
            .debug_bounds("scm-worktree-dir-dir::untracked::work/a")
            .unwrap()
            .center();
        visual.simulate_click(point, Default::default());
    }
    cx.run_until_parked();
    cx.refresh().unwrap();
    cx.simulate_keystrokes(view.into(), "left right down");
    cx.run_until_parked();
    view.update(cx, |root, window, _| {
        assert_eq!(
            root.scm_input
                .navigation
                .borrow()
                .focused_key(window)
                .as_deref(),
            Some("file::untracked::untracked::work/a/file2.txt")
        );
    })
    .unwrap();
    for (keys, preview) in [("enter", true), ("ctrl-enter", false)] {
        cx.simulate_keystrokes(view.into(), keys);
        cx.run_until_parked();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            let opened = view
                .update(cx, |root, _, cx| {
                    root.poll_backend(cx);
                    root.app
                        .gpui_snapshot(960., 640., 4.)
                        .view_tabs
                        .iter()
                        .any(|tab| tab.title.contains("file2.txt") && tab.preview == preview)
                })
                .unwrap();
            if opened {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "keyboard diff preview/pin did not open"
            );
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        cx.refresh().unwrap();
    }
    cx.simulate_keystrokes(view.into(), "down up up");
    cx.run_until_parked();
    view.update(cx, |root, window, _| {
        assert_eq!(
            root.scm_input
                .navigation
                .borrow()
                .focused_key(window)
                .as_deref(),
            Some("scm-worktree-dir-dir::untracked::work/a")
        );
    })
    .unwrap();
    // Space collapses, Right opens, typing cannot edit a commit draft/terminal.
    let draft = view
        .update(cx, |root, _, _| {
            root.app
                .gpui_snapshot(960., 640., 4.)
                .side_panels
                .scm_commit_msg
        })
        .unwrap();
    cx.simulate_keystrokes(view.into(), "space right z");
    cx.run_until_parked();
    view.update(cx, |root, _, _| {
        assert_eq!(root.focus_input, GpuiFocusTarget::ScmTree);
        assert_eq!(
            root.app
                .gpui_snapshot(960., 640., 4.)
                .side_panels
                .scm_commit_msg,
            draft
        );
    })
    .unwrap();
    cx.refresh().unwrap();
    for visible in [false, true] {
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        let point = visual
            .debug_bounds("scm-worktree-dir-dir::untracked::work/a")
            .unwrap()
            .center();
        visual.simulate_click(point, Default::default());
        cx.run_until_parked();
        cx.refresh().unwrap();
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        assert_eq!(
            visual
                .debug_bounds("scm-worktree-file::untracked::untracked::work/a/file2.txt")
                .is_some(),
            visible
        );
    }
    for visible in [false, true] {
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        let point = visual
            .debug_bounds("scm-section-Untracked")
            .unwrap()
            .center();
        visual.simulate_click(point, Default::default());
        cx.run_until_parked();
        cx.refresh().unwrap();
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        assert_eq!(
            visual
                .debug_bounds("scm-worktree-dir-dir::untracked::work/a")
                .is_some(),
            visible
        );
        assert!(visual.debug_bounds("scm-section-Untracked").is_some());
    }
    for (selector, staged) in [
        ("scm-dir-Stage-dir::untracked::work/a", true),
        ("scm-dir-Unstage-dir::staged::work/a", false),
    ] {
        for _ in 0..64 {
            let focused = view
                .update(cx, |root, w, _| {
                    root.scm_input.navigation.borrow().focused_key(w)
                })
                .unwrap();
            if focused.as_deref() == Some(selector) {
                break;
            }
            cx.simulate_keystrokes(view.into(), "tab");
            cx.refresh().unwrap();
        }
        view.update(cx, |root, w, _| {
            assert_eq!(
                root.scm_input.navigation.borrow().focused_key(w).as_deref(),
                Some(selector)
            )
        })
        .unwrap();
        cx.simulate_keystrokes(view.into(), "enter");
        view.update(cx, |root, w, _| {
            assert_eq!(
                root.scm_input.navigation.borrow().focused_key(w).as_deref(),
                Some("gpui-scm-refresh")
            )
        })
        .unwrap();
        cx.run_until_parked();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
        loop {
            let ready = view
                .update(cx, |root, _, cx| {
                    root.poll_backend(cx);
                    let snapshot = root.app.gpui_snapshot(960., 640., 4.);
                    cx.notify();
                    let count = snapshot
                        .side_panels
                        .scm_entries
                        .iter()
                        .filter(|e| e.area == crate::scm_changes_panel::ScmArea::Staged)
                        .count();
                    !snapshot.side_panels.scm_busy && count == if staged { 2 } else { 0 }
                })
                .unwrap();
            if ready {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "folder index mutation did not settle"
            );
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        let names = git(&["diff", "--cached", "--name-only"]);
        if staged {
            assert!(names.contains("work/a/file2.txt") && names.contains("work/a/file10.txt"));
            assert!(!names.contains("outside.txt") && !names.contains("src/a/b/one.txt"));
        } else {
            assert!(names.trim().is_empty());
        }
        cx.refresh().unwrap();
    }
    let discard = "scm-dir-Discard-dir::untracked::work/a";
    for _ in 0..64 {
        let focused = view
            .update(cx, |root, w, _| {
                root.scm_input.navigation.borrow().focused_key(w)
            })
            .unwrap();
        if focused.as_deref() == Some(discard) {
            break;
        }
        cx.simulate_keystrokes(view.into(), "tab");
        cx.refresh().unwrap();
    }
    view.update(cx, |root, w, _| {
        assert_eq!(
            root.scm_input.navigation.borrow().focused_key(w).as_deref(),
            Some(discard)
        )
    })
    .unwrap();
    cx.simulate_keystrokes(view.into(), "space");
    cx.run_until_parked();
    view.update(cx, |root, _, cx| {
        assert!(
            root.app
                .gpui_snapshot(960., 640., 4.)
                .modals
                .confirm_modal
                .is_some()
        );
        // Cancelling the folder confirmation must leave every working file intact.
        root.dispatch_action(GpuiAction::CancelConfirmModal, cx);
    })
    .unwrap();
    assert_eq!(
        std::fs::read_to_string(project.join("work/a/file2.txt")).unwrap(),
        "two"
    );
    assert_eq!(
        std::fs::read_to_string(project.join("outside.txt")).unwrap(),
        "outside"
    );
    cx.refresh().unwrap();
    let directory_generation = view
        .update(cx, |root, _, _| {
            let generation = root
                .app
                .gpui_snapshot(960., 640., 4.)
                .side_panels
                .scm_generation;
            root.app.apply_gpui_action(GpuiAction::ScmToggleDirectory {
                generation,
                key: "forged".into(),
            });
            assert!(
                !root
                    .app
                    .gpui_snapshot(960., 640., 4.)
                    .side_panels
                    .scm_collapsed_dirs
                    .contains("forged")
            );
            generation
        })
        .unwrap();
    let other = temp.path().join("other");
    std::fs::create_dir(&other).unwrap();
    view.update(cx, |root, _, _| {
        root.app
            .apply_gpui_action(GpuiAction::AddProjectPath(other));
        root.app.apply_gpui_action(GpuiAction::ScmToggleSection {
            generation: directory_generation,
            kind: crate::explorer_scm_model::ScmSectionKind::Untracked,
        });
        assert!(
            root.app
                .gpui_snapshot(960., 640., 4.)
                .side_panels
                .scm_collapsed_sections
                .is_empty()
        );
        root.app.apply_gpui_action(GpuiAction::ScmToggleDirectory {
            generation: directory_generation,
            key: "dir::untracked::work/a".into(),
        });
        assert!(
            root.app
                .gpui_snapshot(960., 640., 4.)
                .side_panels
                .scm_collapsed_dirs
                .is_empty()
        );
        root.app.apply_gpui_action(GpuiAction::ScmOpenBranchDiff {
            generation,
            path: "src/a/b/one.txt".into(),
            pinned: true,
        });
        let summary = root
            .app
            .gpui_snapshot(960., 640., 4.)
            .side_panels
            .scm_comparison_summary;
        assert!(
            summary.is_none(),
            "previous project comparison leaked: {summary:?}"
        );
    })
    .unwrap();
}
