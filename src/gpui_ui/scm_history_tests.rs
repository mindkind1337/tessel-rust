use super::TesselGpuiRoot;
use crate::{app::gpui_bridge::GpuiAction, workspace::SideTab};

#[gpui::test]
fn history_keyboard_traversal_and_pointer_preview_pin(test: &mut gpui::TestAppContext) {
    let cx = &mut gpui::TestAppContext::build_with_text_system(
        test.dispatcher.clone(),
        None,
        gpui_platform::current_platform(true).text_system(),
    );
    let temp = tempfile::tempdir().unwrap();
    let project = temp.path().join("repo");
    std::fs::create_dir(&project).unwrap();
    let git = |args: &[&str]| crate::git::run(&project, args, None).unwrap();
    git(&["init", "-b", "main"]);
    git(&["config", "user.name", "Fixture"]);
    git(&["config", "user.email", "fixture@example.invalid"]);
    git(&["config", "core.hooksPath", "/nonexistent"]);
    git(&["config", "commit.gpgsign", "false"]);
    std::fs::write(project.join("file.txt"), "first\n").unwrap();
    git(&["add", "file.txt"]);
    git(&["commit", "-m", "first"]);
    let first = git(&["rev-parse", "HEAD"]).trim().to_owned();
    std::fs::write(project.join("file.txt"), "second\n").unwrap();
    git(&["commit", "-am", "second"]);
    let head = git(&["rev-parse", "HEAD"]).trim().to_owned();
    git(&[
        "tag",
        "release-with-a-very-long-name-to-check-badge-truncation",
    ]);
    git(&["branch", "other"]);
    std::fs::create_dir(project.join("subdir")).unwrap();
    // GPUI test selectors require static strings; these two allocations live only for this test process.
    let commit_id: &'static str = Box::leak(format!("scm-history-commit-{head}").into_boxed_str());
    let file_id: &'static str =
        Box::leak(format!("scm-history-file-{head}-file.txt").into_boxed_str());
    let view = cx.add_window(|_, cx| {
        let mut root = TesselGpuiRoot::new_in_dir(Some(temp.path().join("state")), false, cx);
        root.app.synthetic_native_profiles(temp.path());
        root.app
            .apply_gpui_action(GpuiAction::AddProjectPath(project.join("subdir")));
        root.app
            .apply_gpui_action(GpuiAction::SelectSideTab(SideTab::Changes));
        if root
            .app
            .gpui_snapshot(960., 640., 4.)
            .side_panels
            .commits_open
        {
            root.app.apply_gpui_action(GpuiAction::ScmToggleCommitsOpen);
        }
        root
    });
    let click = |cx: &mut gpui::TestAppContext, selector: &'static str, count| {
        cx.refresh().unwrap();
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        let position = visual.debug_bounds(selector).unwrap().center();
        visual.simulate_event(gpui::MouseDownEvent {
            position,
            button: gpui::MouseButton::Left,
            click_count: count,
            ..Default::default()
        });
        visual.simulate_event(gpui::MouseUpEvent {
            position,
            button: gpui::MouseButton::Left,
            click_count: count,
            ..Default::default()
        });
    };
    let focus_is = |cx: &mut gpui::TestAppContext, expected: &str| {
        view.update(cx, |root, window, _| {
            assert_eq!(
                root.scm_input
                    .navigation
                    .borrow()
                    .focused_key(window)
                    .as_deref(),
                Some(expected)
            );
        })
        .unwrap();
    };
    let settle_history = |cx: &mut gpui::TestAppContext| {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(12);
        loop {
            let ready = view
                .update(cx, |root, _, cx| {
                    if root.poll_backend(cx) {
                        cx.notify();
                    }
                    let sp = root.app.gpui_snapshot(960., 640., 4.).side_panels;
                    !sp.history_loading && sp.commits.visible_rows().count() == 2
                })
                .unwrap();
            if ready {
                break;
            }
            assert!(std::time::Instant::now() < deadline, "history did not load");
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        cx.refresh().unwrap();
    };
    click(cx, "scm-history-toggle", 1);
    settle_history(cx);
    {
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        for i in 0..2 {
            let id: &'static str =
                Box::leak(format!("scm-history-ref-{head}-{i}").into_boxed_str());
            let bounds = visual.debug_bounds(id).unwrap();
            assert!(f32::from(bounds.size.width) <= 128.5);
        }
        let more: &'static str = Box::leak(format!("scm-history-ref-more-{head}").into_boxed_str());
        assert!(visual.debug_bounds(more).is_some());
    }
    focus_is(cx, "gpui-scm-commits-toggle");
    click(cx, "scm-history-resize", 1);
    focus_is(cx, "scm-history-resize");
    for (key, expected) in [
        ("up", 272.),
        ("shift-down", 240.),
        ("home", 96.),
        ("down", 96.),
        ("end", 520.),
        ("shift-up", 520.),
    ] {
        cx.simulate_keystrokes(view.into(), key);
        view.update(cx, |root, _, _| {
            assert_eq!(
                root.app
                    .gpui_snapshot(960., 640., 4.)
                    .side_panels
                    .history_height
                    .pixels(),
                expected
            );
        })
        .unwrap();
    }
    cx.refresh().unwrap();
    let viewport_h = view
        .update(cx, |_, window, _| f32::from(window.viewport_size().height))
        .unwrap();
    {
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        let body = visual.debug_bounds("scm-history-body").unwrap();
        assert!((f32::from(body.size.height) - 520_f32.min(viewport_h * 0.33)).abs() < 1.);
    }
    cx.simulate_keystrokes(view.into(), "home");
    cx.refresh().unwrap();
    {
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        let start = visual.debug_bounds("scm-history-resize").unwrap().center();
        visual.simulate_event(gpui::MouseDownEvent {
            position: start,
            button: gpui::MouseButton::Left,
            click_count: 1,
            ..Default::default()
        });
        visual.simulate_mouse_move(
            gpui::point(start.x, start.y - gpui::px(64.)),
            Some(gpui::MouseButton::Left),
            Default::default(),
        );
        visual.simulate_event(gpui::MouseUpEvent {
            position: gpui::point(start.x, start.y - gpui::px(64.)),
            button: gpui::MouseButton::Left,
            click_count: 1,
            ..Default::default()
        });
    }
    view.update(cx, |root, _, _| {
        assert!(root.active_drag.is_none());
        assert_eq!(
            root.app
                .gpui_snapshot(960., 640., 4.)
                .side_panels
                .history_height
                .pixels(),
            160.
        );
    })
    .unwrap();
    cx.simulate_keystrokes(view.into(), "tab");
    focus_is(cx, "gpui-scm-commits-toggle");
    cx.simulate_keystrokes(view.into(), "tab");
    focus_is(cx, "scm-history-refs-help");
    cx.simulate_keystrokes(view.into(), "enter tab");
    focus_is(cx, "gpui-scm-history-refresh");
    cx.simulate_keystrokes(view.into(), "space");
    settle_history(cx);
    focus_is(cx, "gpui-scm-history-refresh");
    // A failed refresh retains the previous page and offers a real retry.
    let head_file = project.join(".git/HEAD");
    let saved_head = std::fs::read(&head_file).unwrap();
    std::fs::write(&head_file, "invalid synthetic HEAD\n").unwrap();
    click(cx, "scm-history-refresh", 1);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(12);
    loop {
        let failed = view
            .update(cx, |root, _, cx| {
                if root.poll_backend(cx) {
                    cx.notify();
                }
                let sp = root.app.gpui_snapshot(960., 640., 4.).side_panels;
                if sp.history_error.is_some() {
                    assert_eq!(sp.commits.visible_rows().count(), 2);
                    assert!(!sp.history_loading);
                    true
                } else {
                    false
                }
            })
            .unwrap();
        if failed {
            break;
        }
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    cx.refresh().unwrap();
    assert!(
        gpui::VisualTestContext::from_window(view.into(), cx)
            .debug_bounds("scm-history-error")
            .is_some()
    );
    std::fs::write(&head_file, saved_head).unwrap();
    click(cx, "scm-history-retry", 1);
    settle_history(cx);
    focus_is(cx, "gpui-scm-history-refresh");
    assert!(
        gpui::VisualTestContext::from_window(view.into(), cx)
            .debug_bounds("scm-history-error")
            .is_none()
    );
    // A missing object fails only this commit's files; folding/reopening retries it.
    let object = project
        .join(".git/objects")
        .join(&head[..2])
        .join(&head[2..]);
    let saved_object = std::fs::read(&object).unwrap();
    std::fs::remove_file(&object).unwrap();
    cx.simulate_keystrokes(view.into(), "tab enter");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(12);
    loop {
        let failed = view
            .update(cx, |root, _, cx| {
                if root.poll_backend(cx) {
                    cx.notify();
                }
                let sp = root.app.gpui_snapshot(960., 640., 4.).side_panels;
                sp.commit_files_errors.contains_key(&head)
                    && !sp.commit_files_loading.contains(&head)
            })
            .unwrap();
        if failed {
            break;
        }
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    cx.refresh().unwrap();
    assert!(
        gpui::VisualTestContext::from_window(view.into(), cx)
            .debug_bounds("scm-history-files-error")
            .is_some()
    );
    std::fs::write(&object, saved_object).unwrap();
    cx.simulate_keystrokes(view.into(), "space space");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(12);
    loop {
        let ready = view
            .update(cx, |root, _, cx| {
                if root.poll_backend(cx) {
                    cx.notify();
                }
                root.app
                    .gpui_snapshot(960., 640., 4.)
                    .side_panels
                    .commit_files
                    .contains_key(&head)
            })
            .unwrap();
        if ready {
            break;
        }
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    cx.refresh().unwrap();
    focus_is(cx, commit_id);
    view.update(cx, |root, _, _| {
        let sp = root.app.gpui_snapshot(960., 640., 4.).side_panels;
        assert!(sp.commits_open && sp.expanded_commits.contains(&head));
        assert_eq!(sp.commit_files[&head][0].path, "file.txt");
        assert_eq!(sp.commit_files[&head][0].added, Some(1));
        assert_eq!(sp.commit_files[&head][0].removed, Some(1));
    })
    .unwrap();
    {
        let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
        visual.simulate_event(gpui::KeyDownEvent {
            keystroke: gpui::Keystroke::parse("space").unwrap(),
            is_held: true,
            prefer_character_input: false,
        });
    }
    cx.simulate_keystrokes(view.into(), "tab");
    focus_is(cx, file_id);
    cx.simulate_keystrokes(view.into(), "enter");
    let settle_diff = |cx: &mut gpui::TestAppContext, preview| {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(12);
        loop {
            let ready = view
                .update(cx, |root, _, cx| {
                    if root.poll_backend(cx) {
                        cx.notify();
                    }
                    let snapshot = root.app.gpui_snapshot(960., 640., 4.);
                    snapshot
                        .view_tabs
                        .iter()
                        .any(|t| t.title.contains("file.txt") && t.preview == preview)
                })
                .unwrap();
            if ready {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "history diff did not open"
            );
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        cx.refresh().unwrap();
    };
    settle_diff(cx, true);
    view.update(cx, |root, _, _| {
        assert_eq!(
            root.app.gpui_editor_document().unwrap().path,
            project.join("file.txt")
        );
    })
    .unwrap();
    focus_is(cx, file_id);
    click(cx, file_id, 1);
    settle_diff(cx, true);
    click(cx, file_id, 2);
    settle_diff(cx, false);
    cx.simulate_keystrokes(view.into(), "shift-tab space");
    cx.refresh().unwrap();
    focus_is(cx, commit_id);
    assert!(
        gpui::VisualTestContext::from_window(view.into(), cx)
            .debug_bounds(file_id)
            .is_none()
    );
    cx.simulate_keystrokes(view.into(), "tab");
    focus_is(cx, &format!("scm-history-commit-{first}"));
    cx.simulate_keystrokes(view.into(), "shift-tab shift-tab shift-tab shift-tab enter");
    cx.refresh().unwrap();
    focus_is(cx, "gpui-scm-commits-toggle");
    view.update(cx, |root, _, _| {
        assert!(
            !root
                .app
                .gpui_snapshot(960., 640., 4.)
                .side_panels
                .commits_open
        );
        assert_eq!(
            root.app
                .gpui_snapshot(960., 640., 4.)
                .side_panels
                .history_height
                .pixels(),
            160.
        );
    })
    .unwrap();
    cx.simulate_keystrokes(view.into(), "space");
    settle_history(cx);
    click(cx, commit_id, 1);
    cx.refresh().unwrap();
    focus_is(cx, commit_id);
    view.update(cx, |root, _, _| {
        let generation = root
            .app
            .gpui_snapshot(960., 640., 4.)
            .side_panels
            .scm_generation;
        let other = temp.path().join("other");
        std::fs::create_dir(&other).unwrap();
        root.app
            .apply_gpui_action(GpuiAction::AddProjectPath(other));
        assert!(!root.app.gpui_scm_navigation_current(generation));
        root.app.apply_gpui_action(GpuiAction::ScmHistoryHeight {
            generation,
            height: 520.,
        });
        assert_eq!(
            root.app
                .gpui_snapshot(960., 640., 4.)
                .side_panels
                .history_height
                .pixels(),
            160.
        );
    })
    .unwrap();
    cx.simulate_keystrokes(view.into(), "enter");
    cx.refresh().unwrap();
    view.update(cx, |root, window, _| {
        let sp = root.app.gpui_snapshot(960., 640., 4.).side_panels;
        assert!(sp.expanded_commits.is_empty());
        assert!(sp.commit_files.is_empty());
        assert_ne!(
            root.scm_input
                .navigation
                .borrow()
                .focused_key(window)
                .as_deref(),
            Some(commit_id)
        );
    })
    .unwrap();
}

#[gpui::test]
fn history_hover_updates_in_place_copies_hash_and_opens_commit(test: &mut gpui::TestAppContext) {
    let cx = &mut gpui::TestAppContext::build_with_text_system(
        test.dispatcher.clone(),
        None,
        gpui_platform::current_platform(true).text_system(),
    );
    let temp = tempfile::tempdir().unwrap();
    let project = temp.path().join("repo");
    std::fs::create_dir(&project).unwrap();
    let git = |args: &[&str]| crate::git::run(&project, args, None).unwrap();
    git(&["init", "-b", "main"]);
    git(&["config", "user.name", "Fixture"]);
    git(&["config", "user.email", "fixture@example.invalid"]);
    git(&["config", "core.hooksPath", "/nonexistent"]);
    git(&["config", "commit.gpgsign", "false"]);
    git(&[
        "remote",
        "add",
        "origin",
        "https://secret@github.com/fixture/repo.git",
    ]);
    std::fs::write(project.join("file.txt"), "first\n").unwrap();
    git(&["add", "file.txt"]);
    git(&["commit", "-m", "Subject", "-m", "- details `code` #12"]);
    let hash = git(&["rev-parse", "HEAD"]).trim().to_owned();
    let row: &'static str = Box::leak(format!("scm-history-commit-{hash}").into_boxed_str());
    let view = cx.add_window(|_, cx| {
        let mut root = TesselGpuiRoot::new_in_dir(Some(temp.path().join("state")), false, cx);
        root.app.synthetic_native_profiles(temp.path());
        root.app
            .apply_gpui_action(GpuiAction::AddProjectPath(project.clone()));
        root.app
            .apply_gpui_action(GpuiAction::SelectSideTab(SideTab::Changes));
        root.app.apply_gpui_action(GpuiAction::SidePanels(
            crate::side_panels_ui::SidePanelsAction::RefreshCommits,
        ));
        root
    });
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    loop {
        let ready = view
            .update(cx, |root, _, cx| {
                if root.poll_backend(cx) {
                    cx.notify();
                }
                root.app
                    .gpui_snapshot(960., 640., 4.)
                    .side_panels
                    .commits
                    .loaded
            })
            .unwrap();
        if ready {
            break;
        }
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    let position = visual.debug_bounds(row).unwrap().center();
    visual.simulate_mouse_move(position, None, Default::default());
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(250));
    cx.run_until_parked();
    cx.refresh().unwrap();
    assert!(
        gpui::VisualTestContext::from_window(view.into(), cx)
            .debug_bounds("timeline-hover")
            .is_none()
    );
    view.update(cx, |root, _, _| {
        assert!(
            root.app
                .gpui_snapshot(960., 640., 4.)
                .side_panels
                .commit_infos
                .is_empty(),
            "passing over a commit must not start a metadata request"
        );
    })
    .unwrap();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(300));
    cx.run_until_parked();
    cx.refresh().unwrap();
    assert!(
        gpui::VisualTestContext::from_window(view.into(), cx)
            .debug_bounds("timeline-hover")
            .is_some()
    );
    let loading_card = gpui::VisualTestContext::from_window(view.into(), cx)
        .debug_bounds("timeline-hover")
        .unwrap();
    // Keep the pointer still: the same hover entity must update when its worker completes.
    loop {
        view.update(cx, |root, _, cx| {
            if root.poll_backend(cx) {
                cx.notify();
            }
        })
        .unwrap();
        cx.run_until_parked();
        cx.refresh().unwrap();
        if gpui::VisualTestContext::from_window(view.into(), cx)
            .debug_bounds("timeline-hover-stats")
            .is_some()
        {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "hover did not update in place"
        );
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    let anchor = visual.debug_bounds(row).unwrap();
    let card = visual.debug_bounds("timeline-hover").unwrap();
    assert!(
        card.size.height > loading_card.size.height,
        "completed metadata must resize the loading card"
    );
    assert!(
        (f32::from(card.right() - (anchor.left() - gpui::px(8.)))).abs() < 1.,
        "card should sit eight pixels left of the row: {anchor:?} / {card:?}"
    );
    visual.simulate_mouse_move(
        gpui::point(gpui::px(0.), gpui::px(0.)),
        None,
        Default::default(),
    );
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(100));
    cx.run_until_parked();
    cx.refresh().unwrap();
    assert!(
        gpui::VisualTestContext::from_window(view.into(), cx)
            .debug_bounds("timeline-hover")
            .is_some()
    );
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(70));
    cx.run_until_parked();
    cx.refresh().unwrap();
    assert!(
        gpui::VisualTestContext::from_window(view.into(), cx)
            .debug_bounds("timeline-hover")
            .is_none()
    );
    gpui::VisualTestContext::from_window(view.into(), cx).simulate_mouse_move(
        anchor.center(),
        None,
        Default::default(),
    );
    cx.run_until_parked();
    cx.refresh().unwrap();
    assert!(
        gpui::VisualTestContext::from_window(view.into(), cx)
            .debug_bounds("timeline-hover")
            .is_some(),
        "reentry within 200ms should reopen immediately"
    );
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    assert!(visual.debug_bounds("timeline-email-author").is_some());
    assert!(visual.debug_bounds("timeline-message-bullet").is_some());
    assert!(visual.debug_bounds("timeline-inline-links").is_some());
    assert!(visual.debug_bounds("timeline-open-github").is_some());
    let copy = visual.debug_bounds("timeline-copy-hash").unwrap().center();
    visual.simulate_mouse_move(copy, None, Default::default());
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(220));
    cx.run_until_parked();
    cx.refresh().unwrap();
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    assert!(
        visual.debug_bounds("timeline-hover").is_some(),
        "card must remain while hovered"
    );
    visual.simulate_click(copy, Default::default());
    assert_eq!(
        cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()))
            .as_deref(),
        Some(hash.as_str())
    );
    let mut visual = gpui::VisualTestContext::from_window(view.into(), cx);
    let open = visual
        .debug_bounds("timeline-open-commit")
        .unwrap()
        .center();
    visual.simulate_mouse_move(open, None, Default::default());
    visual.simulate_click(open, Default::default());
    view.update(cx, |root, _, _| {
        let sp = root.app.gpui_snapshot(960., 640., 4.).side_panels;
        assert_eq!(sp.commits.selected.as_deref(), Some(hash.as_str()));
        assert!(sp.expanded_commits.contains(&hash));
        root.app.apply_gpui_action(GpuiAction::SidePanels(
            crate::side_panels_ui::SidePanelsAction::SelectHistoryCommit(hash.clone()),
        ));
        assert!(
            root.app
                .gpui_snapshot(960., 640., 4.)
                .side_panels
                .expanded_commits
                .contains(&hash)
        );
        assert_eq!(
            sp.commit_infos[&hash]
                .as_ref()
                .unwrap()
                .as_ref()
                .unwrap()
                .github_repo
                .as_deref(),
            Some("https://github.com/fixture/repo")
        );
        let generation = sp.scm_generation;
        let other = temp.path().join("other");
        std::fs::create_dir(&other).unwrap();
        root.app
            .apply_gpui_action(GpuiAction::AddProjectPath(other));
        assert!(!root.app.gpui_scm_navigation_current(generation));
        assert!(
            root.app
                .gpui_history_hover_info(generation, &hash)
                .is_none()
        );
    })
    .unwrap();
}
