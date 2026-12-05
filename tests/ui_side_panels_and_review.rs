#[allow(dead_code)]
#[path = "../src/session_profile_identity.rs"]
mod session_profile_identity;
#[allow(dead_code)]
#[path = "../src/task_timeline.rs"]
mod task_timeline;
#[allow(dead_code)]
mod git {
    use std::io::Write;
    use std::path::Path;
    use std::process::{Command, Stdio};

    pub fn run(root: &Path, args: &[&str], input: Option<&[u8]>) -> Result<String, String> {
        let mut cmd = Command::new("git");
        cmd.current_dir(root)
            .args(args)
            .stdin(if input.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = cmd.spawn().map_err(|e| e.to_string())?;
        if let (Some(bytes), Some(mut stdin)) = (input, child.stdin.take()) {
            stdin.write_all(bytes).map_err(|e| e.to_string())?;
        }
        let out = child.wait_with_output().map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).into_owned())
        } else {
            let mut combined = String::from_utf8_lossy(&out.stdout).into_owned();
            if !out.stderr.is_empty() {
                if !combined.is_empty() {
                    combined.push('\n');
                }
                combined.push_str(&String::from_utf8_lossy(&out.stderr));
            }
            Err(combined)
        }
    }
}
#[allow(dead_code)]
#[path = "../src/git_history_graph.rs"]
mod git_history_graph;
#[allow(dead_code)]
#[path = "../src/icons.rs"]
mod icons;
#[allow(dead_code)]
#[path = "../src/side_panels_model.rs"]
mod side_panels_model;
#[allow(dead_code)]
#[path = "../src/side_panels_ui.rs"]
mod side_panels_ui;
#[allow(dead_code)]
#[path = "../src/theme.rs"]
mod theme;
#[allow(dead_code)]
#[path = "../src/theme_palettes.rs"]
mod theme_palettes;

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use side_panels_model::{
    ActivityMessage, ActivityStore, CommitNode, ConversationMediaKind, ConversationWindow,
    DashboardGroupBy, DashboardItem, DashboardState, InlineReviewComment, NotesModel,
    SessionHistoryEntry, SessionHistoryScope, TaskHistoryFilter, TaskHistoryRecord,
    TaskHistorySort, TaskHistoryStore, build_conversation_threads, build_dashboard,
    build_git_history_lanes, filter_and_sort_task_history, filter_sessions,
    format_review_request_changes, history_csv, load_branch_review, load_git_commit_history,
    mask_transcript_secrets, merge_review_branch,
};
use side_panels_ui::{
    SidePanelsUiState, show_conversations_panel, show_dashboard_panel, show_notes_modal,
    show_review_modal, show_scm_history_section, show_session_history_panel, show_sessions_modal,
    show_task_history_panel,
};

fn unique_temp_dir(prefix: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "tessel-sidepanels-{prefix}-{}-{}",
        std::process::id(),
        side_panels_model::now_unix_ms()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

#[test]
fn history_error_retry_remains_visible_after_an_empty_page() {
    use eframe::egui::{self, Event, Modifiers, PointerButton, Rect, Shape, pos2, vec2};
    fn texts(shape: &Shape, result: &mut Vec<(String, Rect)>) {
        match shape {
            Shape::Text(text) => result.push((
                text.galley.job.text.clone(),
                Rect::from_min_size(text.pos, text.galley.size()),
            )),
            Shape::Vec(shapes) => {
                for shape in shapes {
                    texts(shape, result);
                }
            }
            _ => {}
        }
    }
    for french in [false, true] {
        for loaded in [false, true] {
            let ctx = egui::Context::default();
            let mut state = SidePanelsUiState::default();
            state.commits_open = true;
            state.history_error = Some("Synthetic history failure".into());
            let page = side_panels_model::CommitHistoryPage {
                loaded,
                ..Default::default()
            };
            let mut frame = |events| {
                let mut action = None;
                let output = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(600., 500.))),
                        events,
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            action =
                                show_scm_history_section(ui, &mut state, &page, french, |_, _| {
                                    None
                                });
                        });
                    },
                );
                (output, action)
            };
            frame(vec![]);
            let (output, _) = frame(vec![]);
            let mut labels = Vec::new();
            for shape in output.shapes {
                texts(&shape.shape, &mut labels);
            }
            assert!(labels.iter().any(|(s, _)| s == "Synthetic history failure"));
            let retry = if french { "Réessayer" } else { "Retry" };
            let pos = labels.iter().find(|(s, _)| s == retry).unwrap().1.center();
            let (_, action) = frame(vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                },
            ]);
            assert!(matches!(
                action,
                Some(side_panels_ui::SidePanelsAction::RefreshCommits)
            ));
        }
    }
}

#[test]
fn history_resize_keyboard_pointer_bounds_and_session_height() {
    use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Rect, pos2, vec2};
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let mut state = SidePanelsUiState::default();
    state.commits_open = true;
    let page = side_panels_model::CommitHistoryPage::from_probe(vec![]);
    let frame = |state: &mut SidePanelsUiState, events: Vec<Event>| {
        let modifiers = events
            .iter()
            .find_map(|event| match event {
                Event::Key { modifiers, .. } => Some(*modifiers),
                _ => None,
            })
            .unwrap_or_default();
        ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(600., 500.))),
                modifiers,
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    show_scm_history_section(ui, state, &page, false, |_, _| None);
                });
            },
        )
    };
    frame(&mut state, vec![]);
    let output = frame(&mut state, vec![]);
    let (_, node) = output
        .platform_output
        .accesskit_update
        .as_ref()
        .unwrap()
        .nodes
        .iter()
        .find(|(_, n)| n.role() == egui::accesskit::Role::Splitter)
        .unwrap();
    assert_eq!(node.min_numeric_value(), Some(96.));
    assert_eq!(node.max_numeric_value(), Some(520.));
    let b = node.bounds().unwrap();
    let pos = pos2(((b.x0 + b.x1) / 2.) as f32, ((b.y0 + b.y1) / 2.) as f32);
    let pointer = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    frame(
        &mut state,
        vec![
            Event::PointerMoved(pos),
            pointer(pos, true),
            pointer(pos, false),
        ],
    );
    for (key, shift, want) in [
        (Key::ArrowUp, false, 272.),
        (Key::ArrowDown, true, 240.),
        (Key::Home, false, 96.),
        (Key::ArrowDown, false, 96.),
        (Key::End, false, 520.),
        (Key::ArrowUp, true, 520.),
    ] {
        let modifiers = Modifiers {
            shift,
            ..Default::default()
        };
        frame(
            &mut state,
            vec![
                Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers,
                },
                Event::Key {
                    key,
                    physical_key: None,
                    pressed: false,
                    repeat: false,
                    modifiers,
                },
            ],
        );
        assert_eq!(state.history_height.pixels(), want, "{key:?}");
    }
    assert_eq!(state.history_height.visible(500.), 165.);
    assert_eq!(state.history_height.visible(2000.), 520.);
    // Move down 64 px from the top grip: the requested height shrinks by 64.
    frame(
        &mut state,
        vec![Event::PointerMoved(pos), pointer(pos, true)],
    );
    frame(&mut state, vec![Event::PointerMoved(pos + vec2(0., 600.))]);
    assert_eq!(state.history_height.pixels(), 96.);
    frame(&mut state, vec![Event::PointerMoved(pos + vec2(0., 500.))]);
    assert_eq!(state.history_height.pixels(), 96.);
    frame(&mut state, vec![Event::PointerMoved(pos + vec2(0., 64.))]);
    frame(&mut state, vec![pointer(pos + vec2(0., 64.), false)]);
    assert_eq!(state.history_height.pixels(), 456.);
    state.commits_open = false;
    frame(&mut state, vec![]);
    state.commits_open = true;
    frame(&mut state, vec![]);
    assert_eq!(state.history_height.pixels(), 456.);
}

#[test]
fn local_commit_history_shows_overflow_only_after_fifty_commits() {
    use side_panels_model::{COMMIT_PROBE_LIMIT, CommitHistoryPage};
    let temp = tempfile::tempdir().unwrap();
    let repo = temp.path();
    git::run(repo, &["init", "-b", "main"], None).unwrap();
    let mut stream = String::new();
    for i in 1..=52 {
        let subject = format!("commit {i}");
        stream.push_str(&format!("commit refs/heads/main\ncommitter Test <test@example.invalid> 1000000000 +0000\ndata {}\n{subject}\n\n", subject.len()));
    }
    git::run(repo, &["fast-import", "--quiet"], Some(stream.as_bytes())).unwrap();
    for (rev, first, count, label) in [
        ("main~3", 49, 49, "49"),
        ("main~2", 50, 50, "50"),
        ("main~1", 51, 50, "50+"),
        ("main", 52, 50, "50+"),
    ] {
        git::run(repo, &["checkout", "--detach", rev], None).unwrap();
        let probe = load_git_commit_history(repo, COMMIT_PROBE_LIMIT).unwrap();
        assert!(probe.len() <= COMMIT_PROBE_LIMIT);
        let page = CommitHistoryPage::from_probe(probe);
        assert_eq!(page.count_label(), label);
        assert_eq!(page.rows.len(), count);
        assert_eq!(page.rows[0].node.subject, format!("commit {first}"));
        assert_eq!(
            page.rows.last().unwrap().node.subject,
            format!("commit {}", first - count + 1)
        );
    }
}

#[test]
fn dashboard_groups_filters_and_identifies_sleepable_idle_panes() {
    let items = vec![
        DashboardItem {
            pane_id: 1,
            project_id: Some(10),
            project_name: "Alpha".into(),
            title: "Ada".into(),
            agent_kind: "claude".into(),
            branch: Some("main".into()),
            task_line: Some("Fixing auth".into()),
            state: DashboardState::Waiting,
            is_chat: true,
            is_focused: false,
        },
        DashboardItem {
            pane_id: 2,
            project_id: Some(10),
            project_name: "Alpha".into(),
            title: "Turing".into(),
            agent_kind: "codex".into(),
            branch: Some("feat/ui".into()),
            task_line: None,
            state: DashboardState::Idle,
            is_chat: false,
            is_focused: false,
        },
        DashboardItem {
            pane_id: 3,
            project_id: Some(20),
            project_name: "Beta".into(),
            title: "Hopper".into(),
            agent_kind: "gemini".into(),
            branch: None,
            task_line: None,
            state: DashboardState::Idle,
            is_chat: false,
            is_focused: true,
        },
    ];

    let vm = build_dashboard(&items, DashboardGroupBy::Status, None, "", false);
    assert_eq!(vm.total, 3);
    assert_eq!(vm.sleepable_pane_ids, vec![2]);
    assert_eq!(vm.groups.len(), 2);
    assert_eq!(vm.groups[0].heading, "Waiting");
    assert_eq!(vm.groups[1].heading, "Idle");

    let by_proj = build_dashboard(&items, DashboardGroupBy::Project, None, "alpha", true);
    assert_eq!(by_proj.groups.len(), 1);
    assert_eq!(by_proj.groups[0].heading, "Alpha");
    assert_eq!(by_proj.groups[0].items.len(), 2);
}

#[test]
fn task_history_store_filters_sorts_and_exports_formula_safe_csv() {
    let dir = unique_temp_dir("task-hist");
    let mut store = TaskHistoryStore::default();
    let now = 1_800_000_000_000_u64;
    store.record_completed(TaskHistoryRecord {
        id: 0,
        task_id: 11,
        title: "=CMD|' /C calc'!A0".into(),
        project_id: 1,
        project_name: "+DangerProj".into(),
        agent_name: "Ada".into(),
        agent_kind: "claude".into(),
        created_at_ms: now - 120_000,
        done_at_ms: now - 60_000,
        duration_ms: 0,
        tokens: 4_200,
        cost_usd: 0.125,
        ..Default::default()
    });
    store.record_completed(TaskHistoryRecord {
        id: 0,
        task_id: 12,
        title: "Normal task, with comma".into(),
        project_id: 2,
        project_name: "Safe".into(),
        agent_name: "Bohr".into(),
        agent_kind: "codex".into(),
        created_at_ms: now - 20_000,
        done_at_ms: now - 5_000,
        duration_ms: 15_000,
        tokens: 1_000,
        cost_usd: 0.025,
        ..Default::default()
    });
    store.save(&dir).expect("save history");

    let reloaded = TaskHistoryStore::load(&dir);
    assert_eq!(reloaded.records.len(), 2);
    assert_eq!(reloaded.records[0].duration_ms, 60_000);

    let (sorted_cost, totals) = filter_and_sort_task_history(
        &reloaded.records,
        None,
        TaskHistoryFilter::Today,
        TaskHistorySort::Cost,
        "",
        now,
    );
    assert_eq!(sorted_cost.len(), 2);
    assert_eq!(sorted_cost[0].task_id, 11);
    assert_eq!(totals.tokens, 5_200);

    let csv = history_csv(&sorted_cost);
    assert!(csv.starts_with("\u{feff}Title,Project,Agent"));
    assert!(csv.contains("'=CMD|' /C calc'!A0,'+DangerProj"));
    assert!(csv.contains("\"Normal task, with comma\""));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn session_history_opt_in_transcript_search_masks_secrets() {
    let dir = unique_temp_dir("sessions");
    let transcript = dir.join("sess-1.jsonl");
    fs::write(
        &transcript,
        "{\"cwd\":\"C:/repo\",\"summary\":\"Deploy worker\"}\n{\"message\":{\"content\":\"Leak sk-1234567890abcdefghijklmnop needle_token\"}}\n",
    )
    .expect("write jsonl");

    let entries = vec![SessionHistoryEntry {
        profile_label: String::new(),
        profile_binding: None,
        id: "sess-1".into(),
        agent_id: "claude".into(),
        title: "Deploy worker".into(),
        folder: PathBuf::from("C:/repo"),
        updated_at_ms: 100,
        file_path: Some(transcript),
        open_pane_id: None,
        transcript_snippet: None,
    }];

    let meta_only = filter_sessions(
        &entries,
        SessionHistoryScope::All,
        None,
        &[],
        None,
        "needle_token",
        false,
    );
    assert!(meta_only.is_empty());

    let with_transcripts = filter_sessions(
        &entries,
        SessionHistoryScope::All,
        None,
        &[],
        None,
        "needle_token",
        true,
    );
    assert_eq!(with_transcripts.len(), 1);
    let snippet = with_transcripts[0]
        .transcript_snippet
        .as_deref()
        .unwrap_or("");
    assert!(snippet.contains("needle_token"));
    assert!(!snippet.contains("sk-1234567890abcdef"));
    assert!(mask_transcript_secrets("key sk-1234567890abcdefghij").contains("••••••••"));
    assert!(
        !mask_transcript_secrets("AIza0123456789abcdefghijklmnopqrstuv").contains("0123456789")
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn notes_model_detects_external_disk_conflict_and_resolves_both_ways() {
    let dir = unique_temp_dir("notes");
    let mut notes = NotesModel::default();
    notes.load_project(Some(&dir)).expect("initial load");
    notes.text = "# Sprint plan\n- [x] Ship b169\n".into();
    assert!(notes.save(false).expect("first save"));

    // Local edit while external writer updates `.tessel/notes.md`
    notes.text.push_str("- [ ] Local item\n");
    std::thread::sleep(std::time::Duration::from_millis(20));
    fs::write(
        NotesModel::notes_path(&dir),
        "# Sprint plan\n- [x] External change\n",
    )
    .expect("external write");
    // Ensure mtime differs even on coarse filesystems
    notes.loaded_mtime_ms = Some(1);

    let saved = notes.save(false).expect("conflict check");
    assert!(!saved);
    assert!(notes.conflict.is_some());

    // Keep mine overwrites cleanly
    assert!(notes.save(true).expect("force save"));
    assert!(notes.conflict.is_none());
    let disk = fs::read_to_string(NotesModel::notes_path(&dir)).expect("read notes");
    assert!(disk.contains("Local item"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn git_swimlanes_and_branch_review_merge_guard_work_on_real_repo() {
    let repo = unique_temp_dir("git-review");
    let run = |args: &[&str]| {
        let out = Command::new("git")
            .current_dir(&repo)
            .args(args)
            .output()
            .expect("spawn git");
        assert!(
            out.status.success(),
            "git {:?} failed: {}",
            args,
            String::from_utf8_lossy(&out.stderr)
        );
    };

    run(&["init", "-b", "main"]);
    run(&["config", "user.email", "test@example.com"]);
    run(&["config", "user.name", "Test"]);
    fs::write(repo.join("README.md"), "hello\n").unwrap();
    run(&["add", "README.md"]);
    run(&["commit", "-m", "initial"]);

    run(&["checkout", "-b", "agent/task-1"]);
    fs::write(repo.join("feature.rs"), "pub fn answer() -> u32 { 42 }\n").unwrap();
    run(&["add", "feature.rs"]);
    run(&["commit", "-m", "feat: add answer"]);
    run(&["checkout", "main"]);

    let snap = load_branch_review(&repo, "main", "agent/task-1", None).expect("load review");
    assert_eq!(snap.ahead, 1);
    assert_eq!(snap.behind, 0);
    assert_eq!(snap.files.len(), 1);
    assert_eq!(snap.files[0].path, "feature.rs");
    assert!(snap.can_clean_merge());

    // Stale expectHead must refuse to merge
    let stale_err =
        merge_review_branch(&repo, "main", "agent/task-1", "0000000000000000").unwrap_err();
    assert!(stale_err.contains("moved"));

    // Matching expectHead merges cleanly with --no-ff
    merge_review_branch(&repo, "main", "agent/task-1", &snap.head_oid).expect("clean merge");

    let commits = load_git_commit_history(&repo, 20).expect("load history");
    assert!(commits.len() >= 3);
    assert!(commits[0].graph.geometry.merge);

    let synthetic = vec![
        CommitNode {
            message: String::new(),
            hash: "c3".into(),
            short_hash: "c3".into(),
            parents: vec!["c1".into(), "c2".into()],
            author: "Ada".into(),
            date_short: "2026-11-07".into(),
            refs: vec!["HEAD -> main".into()],
            subject: "Merge branch".into(),
        },
        CommitNode {
            message: String::new(),
            hash: "c2".into(),
            short_hash: "c2".into(),
            parents: vec!["c1".into()],
            author: "Ada".into(),
            date_short: "2026-11-07".into(),
            refs: vec![],
            subject: "Branch commit".into(),
        },
        CommitNode {
            message: String::new(),
            hash: "c1".into(),
            short_hash: "c1".into(),
            parents: vec![],
            author: "Ada".into(),
            date_short: "2026-11-07".into(),
            refs: vec![],
            subject: "Root".into(),
        },
    ];
    let lanes = build_git_history_lanes(&synthetic);
    assert_eq!(lanes.len(), 3);
    assert!(lanes[0].graph.output.len() >= 2);

    let feedback = format_review_request_changes(
        "agent/task-1",
        "Please add unit tests.",
        &[InlineReviewComment {
            file: "feature.rs".into(),
            line: 1,
            body: "Document return value".into(),
        }],
    );
    assert!(feedback.contains("`feature.rs:1`"));

    let _ = fs::remove_dir_all(&repo);
}

#[test]
fn side_panels_and_modals_render_headless_in_en_and_fr() {
    let ctx = eframe::egui::Context::default();
    theme::apply(&ctx, true, Some(theme_palettes::ThemeId::default()));

    let mut ui_state = SidePanelsUiState::new();
    ui_state.notes_modal_open = true;
    ui_state.notes.text = "# Heading\n- [x] Done\n```rust\nlet x = 1;\n```\n".into();
    ui_state.notes.preview_mode = true;
    ui_state.sessions_modal_open = true;
    ui_state.review_modal_open = true;

    let mut act_store = ActivityStore::default();
    act_store.push(ActivityMessage {
        id: 0,
        thread_key: "team:core".into(),
        thread_title: "Core Team".into(),
        pane_id: Some(1),
        sender: "Ada".into(),
        recipient: "Team".into(),
        body: "See https://example.com and ```rust\nfn main() {}\n``` in src/main.rs".into(),
        timestamp_ms: side_panels_model::now_unix_ms(),
    });
    let threads = build_conversation_threads(
        &act_store.messages,
        ConversationWindow::Days7,
        Some(ConversationMediaKind::Code),
        "",
        side_panels_model::now_unix_ms(),
    );
    assert_eq!(threads.len(), 1);

    for french in [false, true] {
        let _ = ctx.run(eframe::egui::RawInput::default(), |ctx| {
            eframe::egui::CentralPanel::default().show(ctx, |ui| {
                let _ = show_dashboard_panel(ui, &mut ui_state, &[], french);
                let _ = show_task_history_panel(ui, &mut ui_state, &[], Some(1), french);
                let _ = show_session_history_panel(ui, &mut ui_state, &[], None, &[], french);
                let _ = show_conversations_panel(ui, &mut ui_state, &act_store.messages, french);
                let _ = show_scm_history_section(
                    ui,
                    &mut ui_state,
                    &Default::default(),
                    french,
                    |_, _| None,
                );
            });
            let _ = show_notes_modal(ctx, &mut ui_state, "Demo", french);
            let _ = show_sessions_modal(ctx, &mut ui_state, &[], None, &[], french);
            let _ = show_review_modal(ctx, &mut ui_state, &[], french);
        });
    }
}

#[test]
fn local_and_ssh_history_topology_matches_pinned_vue_geometry() {
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/guest_graph_vue.json")).unwrap();
    let mut checked = 0;
    for case in fixture["cases"].as_array().unwrap() {
        let page = &case["page"];
        if !page["currentRef"].is_null()
            || !page["remoteRef"].is_null()
            || !page["baseRef"].is_null()
        {
            continue;
        }
        let nodes: Vec<CommitNode> = page["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| CommitNode {
                hash: item["id"].as_str().unwrap().into(),
                short_hash: String::new(),
                parents: serde_json::from_value(item["parentIds"].clone()).unwrap(),
                author: String::new(),
                date_short: String::new(),
                refs: vec![],
                subject: String::new(),
                message: String::new(),
            })
            .collect();
        let actual: Vec<_> = build_git_history_lanes(&nodes)
            .into_iter()
            .map(|r| r.graph)
            .collect();
        let expected: Vec<git_history_graph::Row> =
            serde_json::from_value(case["rows"].clone()).unwrap();
        assert_eq!(actual, expected, "{}", case["name"]);
        checked += 1;
    }
    assert_eq!(checked, 7);
}

#[test]
fn local_history_marks_attached_and_detached_head_without_inventing_remote_identity() {
    for reference in ["HEAD", "HEAD -> main"] {
        let nodes = side_panels_model::parse_git_log_output(&format!(
            "a\x1fa\x1fb\x1fAuthor\x1f2026-12-04\x1f{reference}, origin/unrelated\x1fCommit\nb\x1fb\x1f\x1fAuthor\x1f2026-12-04\x1f\x1fRoot"
        ));
        let rows = build_git_history_lanes(&nodes);
        assert!(rows[0].graph.head);
        assert!(!rows[1].graph.head);
        assert_eq!(
            rows[0].graph.geometry.color,
            if reference == "HEAD" {
                git_history_graph::Color::Lane1
            } else {
                git_history_graph::Color::Current
            }
        );
        assert_eq!(rows[0].graph.output, rows[1].graph.input);
        assert!(rows[1].graph.output.is_empty());
    }
}

#[test]
fn history_context_colors_match_vue_without_short_name_guessing() {
    use side_panels_model::history_refs::{Context, build};
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/guest_graph_vue.json")).unwrap();
    for name in ["reference-colors", "detached"] {
        let case = fixture["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["name"] == name)
            .unwrap();
        let page = &case["page"];
        let id = |key: &str| page[key]["id"].as_str().unwrap_or("").to_string();
        let context = Context {
            head: page["currentRef"]["revision"].as_str().unwrap().into(),
            current: id("currentRef"),
            upstream: id("remoteRef"),
            base: page["baseRef"]["id"].as_str().map(str::to_owned),
        };
        let nodes: Vec<CommitNode> = page["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| CommitNode {
                hash: item["id"].as_str().unwrap().into(),
                short_hash: String::new(),
                parents: serde_json::from_value(item["parentIds"].clone()).unwrap(),
                refs: item["references"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|r| r["id"].as_str().unwrap().into())
                    .collect(),
                author: String::new(),
                date_short: String::new(),
                subject: String::new(),
                message: String::new(),
            })
            .collect();
        let actual: Vec<_> = build(&nodes, &context)
            .into_iter()
            .map(|r| r.graph)
            .collect();
        let expected: Vec<git_history_graph::Row> =
            serde_json::from_value(case["rows"].clone()).unwrap();
        assert_eq!(actual, expected, "{name}");
    }
}

#[test]
fn local_history_uses_configured_upstream_and_explicit_base_on_real_git_refs() {
    use git_history_graph::Color;
    use side_panels_model::load_git_commit_history_with_base;
    let repo = tempfile::tempdir().unwrap();
    let run = |args: &[&str]| {
        let out = Command::new("git")
            .current_dir(repo.path())
            .args([
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=/nonexistent-tessel-no-hooks",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{:?}: {}",
            args,
            String::from_utf8_lossy(&out.stderr)
        );
    };
    run(&["init", "-b", "main"]);
    run(&["config", "user.name", "Test"]);
    run(&["config", "user.email", "test@example.invalid"]);
    for message in ["root", "base", "upstream", "head"] {
        run(&["commit", "--allow-empty", "-m", message]);
    }
    run(&["update-ref", "refs/remotes/origin/main", "HEAD~1"]);
    run(&["update-ref", "refs/remotes/origin/base", "HEAD~2"]);
    run(&["branch", "origin/main"]);
    run(&["branch", "comma,branch"]);
    run(&["tag", "main"]);
    run(&[
        "config",
        "remote.origin.url",
        "https://example.invalid/repo",
    ]);
    run(&[
        "config",
        "remote.origin.fetch",
        "+refs/heads/*:refs/remotes/origin/*",
    ]);
    run(&["config", "branch.main.remote", "origin"]);
    run(&["config", "branch.main.merge", "refs/heads/main"]);
    let rows = load_git_commit_history_with_base(repo.path(), 50, Some("origin/base")).unwrap();
    assert_eq!(rows[0].graph.geometry.color, Color::Current);
    assert_eq!(rows[1].graph.geometry.color, Color::Remote);
    assert_eq!(rows[2].graph.geometry.color, Color::Base);
    assert!(rows[0].graph.head);
    assert!(rows[0].node.refs.contains(&"comma,branch".into()));
    assert!(rows[0].node.refs.contains(&"tag: main".into()));
    let duplicate =
        load_git_commit_history_with_base(repo.path(), 50, Some("origin/main")).unwrap();
    assert_eq!(duplicate[1].graph.geometry.color, Color::Remote);
    for base in [
        "",
        "../main",
        "origin/main^{commit}",
        "origin/main\nother",
        "origin/*",
    ] {
        assert!(load_git_commit_history_with_base(repo.path(), 50, Some(base)).is_err());
    }
    run(&[
        "symbolic-ref",
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/base",
    ]);
    let automatic = load_git_commit_history(repo.path(), 50).unwrap();
    assert_eq!(automatic[2].graph.geometry.color, Color::Base);
    run(&["checkout", "--detach", "HEAD"]);
    let detached = load_git_commit_history(repo.path(), 50).unwrap();
    assert!(detached[0].graph.head);
    assert!(
        detached
            .iter()
            .all(|r| r.graph.geometry.color != Color::Remote)
    );
}

#[test]
fn compare_base_resolution_follows_vue_priority_without_fetching() {
    use side_panels_model::history_refs::resolve_base;
    let repo = tempfile::tempdir().unwrap();
    let run = |args: &[&str]| git::run(repo.path(), args, None);
    run(&["init", "-b", "work"]).unwrap();
    run(&[
        "-c",
        "user.name=Test",
        "-c",
        "user.email=test@example.invalid",
        "-c",
        "commit.gpgsign=false",
        "-c",
        "core.hooksPath=/nonexistent",
        "commit",
        "--allow-empty",
        "-m",
        "root",
    ])
    .unwrap();
    let resolve = || resolve_base("refs/heads/work", "refs/remotes/origin/work", run);
    assert_eq!(resolve(), None);
    for (name, expected) in [
        ("origin/work", "origin/work"),
        ("origin/master", "origin/master"),
        ("origin/main", "origin/main"),
    ] {
        run(&["update-ref", &format!("refs/remotes/{name}"), "HEAD"]).unwrap();
        assert_eq!(
            resolve().as_deref(),
            Some(format!("refs/remotes/{expected}").as_str())
        );
    }
    run(&[
        "symbolic-ref",
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/release",
    ])
    .unwrap();
    assert_eq!(resolve().as_deref(), Some("refs/remotes/origin/main"));
    run(&["update-ref", "refs/remotes/origin/release", "HEAD"]).unwrap();
    assert_eq!(resolve().as_deref(), Some("refs/remotes/origin/release"));
    for remote in ["partner", "semi;colon"] {
        run(&["config", "branch.work.remote", remote]).unwrap();
        run(&[
            "update-ref",
            &format!("refs/remotes/{remote}/master"),
            "HEAD",
        ])
        .unwrap();
        assert_eq!(
            resolve().as_deref(),
            Some(format!("refs/remotes/{remote}/master").as_str())
        );
    }
    for invalid in [".", "bad remote", "-option"] {
        run(&["config", "branch.work.remote", invalid]).unwrap();
        assert_eq!(resolve().as_deref(), Some("refs/remotes/origin/release"));
    }
    assert_eq!(
        resolve_base("", "", run).as_deref(),
        Some("refs/remotes/origin/release")
    );
}

#[test]
fn committed_branch_comparison_pins_revisions_and_preserves_renames_binary_and_literal_paths() {
    use side_panels_model::branch_compare::{load, patch};
    let repo = tempfile::tempdir().unwrap();
    let run = |args: &[&str]| git::run(repo.path(), args, None).unwrap();
    run(&["init", "-b", "main"]);
    run(&["config", "user.name", "Test"]);
    run(&["config", "user.email", "test@example.invalid"]);
    run(&["config", "commit.gpgsign", "false"]);
    run(&["config", "color.ui", "always"]);
    run(&["config", "core.hooksPath", "/nonexistent"]);
    fs::write(
        repo.path().join("old name"),
        "unchanged content for rename\n",
    )
    .unwrap();
    run(&["add", "--all"]);
    run(&["commit", "-m", "root"]);
    run(&["checkout", "-b", "feature"]);
    run(&["mv", "old name", "new name"]);
    fs::write(repo.path().join("[x].txt"), "literal patch\n").unwrap();
    fs::write(
        repo.path().join("x.txt"),
        "must not appear in literal patch\n",
    )
    .unwrap();
    fs::write(repo.path().join("binary.dat"), [0, 1, 2, 3]).unwrap();
    run(&["add", "--all"]);
    run(&["commit", "-m", "feature"]);
    run(&["checkout", "main"]);
    fs::write(repo.path().join("base-only"), "base advance\n").unwrap();
    run(&["add", "--all"]);
    run(&["commit", "-m", "base advance"]);
    run(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    run(&["checkout", "feature"]);
    fs::write(repo.path().join("[x].txt"), "dirty working tree\n").unwrap();
    fs::write(repo.path().join("untracked"), "not committed\n").unwrap();
    let snapshot = load(repo.path()).unwrap().unwrap();
    assert_eq!((snapshot.ahead, snapshot.behind), (1, 1));
    assert_eq!(snapshot.base, "origin/main");
    assert!(!snapshot.on_base);
    assert_eq!(snapshot.files.len(), 4);
    assert!(!snapshot.files_truncated);
    assert!(
        snapshot
            .files
            .iter()
            .all(|f| !matches!(f.path.as_str(), "untracked" | "base-only"))
    );
    let renamed = snapshot
        .files
        .iter()
        .find(|f| f.path == "new name")
        .unwrap();
    assert_eq!(renamed.old_path.as_deref(), Some("old name"));
    assert_eq!(renamed.status, "R");
    assert!(
        patch(&snapshot, renamed)
            .unwrap()
            .contains("rename from old name")
    );
    let binary = snapshot
        .files
        .iter()
        .find(|f| f.path == "binary.dat")
        .unwrap();
    assert!(binary.binary && binary.added.is_none() && binary.removed.is_none());
    let file = snapshot.files.iter().find(|f| f.path == "[x].txt").unwrap();
    let original = patch(&snapshot, file).unwrap();
    assert!(original.contains("+literal patch"));
    assert!(!original.contains('\u{1b}'));
    assert!(!original.contains("must not appear") && !original.contains("dirty working tree"));
    let mut forged = file.clone();
    forged.path = "../outside".into();
    assert!(patch(&snapshot, &forged).is_err());
    run(&["add", "--all"]);
    run(&["commit", "-m", "later"]);
    assert_eq!(patch(&snapshot, file).unwrap(), original);
    run(&["checkout", "main"]);
    let base = load(repo.path()).unwrap().unwrap();
    assert!(base.on_base && base.files.is_empty());
    assert_eq!((base.ahead, base.behind), (0, 0));
}

#[test]
fn local_commit_files_preserve_renames_stats_root_merge_and_literal_diffs() {
    use side_panels_model::{load_commit_file_diff, load_commit_files};
    let repo = tempfile::tempdir().unwrap();
    let run = |args: &[&str]| git::run(repo.path(), args, None).unwrap();
    run(&["init", "-b", "main"]);
    run(&["config", "user.name", "Fixture"]);
    run(&["config", "user.email", "fixture@example.invalid"]);
    run(&["config", "commit.gpgsign", "false"]);
    run(&["config", "core.hooksPath", "/nonexistent"]);
    fs::write(
        repo.path().join("old name.txt"),
        "unchanged rename content\n",
    )
    .unwrap();
    fs::write(repo.path().join(" leading.txt"), "one\ntwo\n").unwrap();
    run(&["add", "--all"]);
    run(&["commit", "-m", "root"]);
    let root = run(&["rev-parse", "HEAD"]).trim().to_owned();
    let details = side_panels_model::commit_info::load(repo.path(), &root).unwrap();
    assert_eq!(details.email, "fixture@example.invalid");
    assert_eq!((details.files, details.added, details.removed), (2, 3, 0));
    let files = load_commit_files(repo.path(), &root).unwrap();
    assert_eq!(files.len(), 2);
    assert!(
        load_commit_file_diff(repo.path(), &root, &files[0])
            .unwrap()
            .contains("new file mode")
    );
    assert!(
        files
            .iter()
            .any(|f| f.path == " leading.txt" && f.added == Some(2) && f.removed == Some(0))
    );
    run(&["mv", "old name.txt", "new name.txt"]);
    fs::write(repo.path().join("[x].txt"), "literal content\n").unwrap();
    fs::write(repo.path().join("x.txt"), "unrelated content\n").unwrap();
    fs::write(repo.path().join("binary.bin"), [0, 1, 2, 3]).unwrap();
    run(&["add", "--all"]);
    run(&["commit", "-m", "renames"]);
    let hash = run(&["rev-parse", "HEAD"]).trim().to_owned();
    let files = load_commit_files(repo.path(), &hash).unwrap();
    let rename = files.iter().find(|f| f.path == "new name.txt").unwrap();
    assert_eq!(rename.status, "R");
    assert_eq!(rename.old_path.as_deref(), Some("old name.txt"));
    assert_eq!((rename.added, rename.removed), (Some(0), Some(0)));
    let patch = load_commit_file_diff(repo.path(), &hash, rename).unwrap();
    assert!(patch.contains("rename from old name.txt") && patch.contains("rename to new name.txt"));
    let details = side_panels_model::commit_info::load(repo.path(), &hash).unwrap();
    assert_eq!((details.files, details.added, details.removed), (4, 2, 0));
    let binary = files.iter().find(|f| f.path == "binary.bin").unwrap();
    assert_eq!((binary.added, binary.removed), (None, None));
    let literal = files.iter().find(|f| f.path == "[x].txt").unwrap();
    fs::create_dir(repo.path().join("subdir")).unwrap();
    assert_eq!(
        side_panels_model::commit_files::repository_root(&repo.path().join("subdir")).unwrap(),
        dunce::canonicalize(repo.path()).unwrap()
    );
    run(&[
        "config",
        "diff.external",
        "tessel-test-command-must-not-run",
    ]);
    let patch = load_commit_file_diff(&repo.path().join("subdir"), &hash, literal).unwrap();
    assert!(patch.contains("literal content"));
    assert!(!patch.contains("unrelated content"));
    run(&["checkout", "-b", "side"]);
    fs::write(repo.path().join("side.txt"), "side branch\n").unwrap();
    run(&["add", "side.txt"]);
    run(&["commit", "-m", "side"]);
    run(&["checkout", "main"]);
    fs::write(repo.path().join(" leading.txt"), "main changed\n").unwrap();
    run(&["commit", "-am", "main"]);
    run(&["merge", "--no-ff", "side", "-m", "merge"]);
    let merge = run(&["rev-parse", "HEAD"]).trim().to_owned();
    let details = side_panels_model::commit_info::load(repo.path(), &merge).unwrap();
    let reference = run(&["show", "--format=", "--shortstat", &merge]);
    let count = |pattern| {
        regex::Regex::new(pattern)
            .unwrap()
            .captures(&reference)
            .map(|c| c[1].parse::<u64>().unwrap())
            .unwrap_or(0)
    };
    assert_eq!(
        (details.files as u64, details.added, details.removed),
        (
            count(r"(\d+) files? changed"),
            count(r"(\d+) insertions?\(\+\)"),
            count(r"(\d+) deletions?\(-\)")
        )
    );
    let files = load_commit_files(repo.path(), &merge).unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].path, "side.txt");
    assert_eq!(files[0].added, Some(1));
    assert!(
        load_commit_file_diff(repo.path(), &merge, &files[0])
            .unwrap()
            .contains("+side branch")
    );
    run(&["commit", "--allow-empty", "-m", "empty"]);
    let empty = run(&["rev-parse", "HEAD"]).trim().to_owned();
    assert!(load_commit_files(repo.path(), &empty).unwrap().is_empty());
    for bad in ["HEAD", "--all", "HEAD~1", "deadbeef"] {
        assert!(load_commit_files(repo.path(), bad).is_err());
    }
}

#[test]
fn local_commit_file_records_preserve_control_whitespace_and_reject_partial_data() {
    use side_panels_model::commit_files::parse;
    let files = parse(
        "R100\0old\tname\n\0 new\tname\n \0",
        "0\t0\t\0old\tname\n\0 new\tname\n \0",
    )
    .unwrap();
    assert_eq!(files[0].old_path.as_deref(), Some("old\tname\n"));
    assert_eq!(files[0].path, " new\tname\n ");
    for (names, stats) in [
        ("A\0x", "1\t0\tx\0"),
        ("A\0x\0", "1\t0\tx"),
        ("R100\0old\0", "0\t0\told\0"),
        ("A\0x\0", ""),
        ("A\0x\0", "-\t0\tx\0"),
        ("A\0../x\0", "1\t0\t../x\0"),
        ("A\0x\0A\0x\0", "1\t0\tx\0"),
        ("A\0x\0", "1\t0\tx\0\n"),
    ] {
        assert!(parse(names, stats).is_err(), "{names:?} {stats:?}");
    }
}

#[test]
fn committed_branch_file_parser_rejects_partial_data_and_bounds_the_list() {
    use side_panels_model::branch_compare::{FILE_LIMIT, parse_files};
    let (unknown, _) = parse_files("A\0a\0", "").unwrap();
    assert_eq!((unknown[0].added, unknown[0].removed), (None, None));
    let (files, truncated) = parse_files(
        "R100\0old\tname\0new\nname\0A\0binary\0",
        "0\t0\t\0old\tname\0new\nname\0-\t-\tbinary\0",
    )
    .unwrap();
    assert!(!truncated);
    assert_eq!(files[0].old_path.as_deref(), Some("old\tname"));
    assert_eq!(files[0].path, "new\nname");
    assert!(files[1].binary);
    for names in [
        "A\0missing terminator",
        "R100\0old\0",
        "R999\0old\0new\0",
        "M\0../escape\0",
        "A\0same\0D\0same\0",
    ] {
        assert!(parse_files(names, "").is_err(), "{names:?}");
    }
    for stats in ["x\t1\ta\0", "-\t1\ta\0", "1\t2\t\0old\0", "1\t2\ta"] {
        assert!(parse_files("A\0a\0", stats).is_err());
    }
    let names = (0..=FILE_LIMIT)
        .map(|n| format!("A\0file{n}\0"))
        .collect::<String>();
    let (files, truncated) = parse_files(&names, "").unwrap();
    assert_eq!(files.len(), FILE_LIMIT);
    assert!(truncated);
}

#[test]
fn branch_comparison_distinguishes_missing_base_from_unrelated_histories() {
    use side_panels_model::branch_compare::load;
    let repo = tempfile::tempdir().unwrap();
    let run = |args: &[&str]| git::run(repo.path(), args, None).unwrap();
    run(&["init", "-b", "feature"]);
    assert!(load(repo.path()).unwrap().is_none());
    run(&["config", "user.name", "Test"]);
    run(&["config", "user.email", "test@example.invalid"]);
    run(&["config", "commit.gpgsign", "false"]);
    run(&["config", "core.hooksPath", "/nonexistent"]);
    run(&["commit", "--allow-empty", "-m", "one"]);
    assert!(load(repo.path()).unwrap().is_none());
    let first = run(&["rev-parse", "HEAD"]);
    run(&["checkout", "--orphan", "unrelated"]);
    run(&["commit", "--allow-empty", "-m", "two"]);
    run(&["update-ref", "refs/remotes/origin/main", first.trim()]);
    let error = load(repo.path()).unwrap_err();
    assert!(error.contains("no common base"));
}

#[test]
fn history_ref_badges_preserve_identity_categories_colors_and_vue_deduplication() {
    use git_history_graph::Color;
    use side_panels_model::history_refs::{Context, badges};
    let mut context = Context {
        current: "refs/heads/main".into(),
        upstream: "refs/remotes/origin/main".into(),
        ..Default::default()
    };
    let refs = [
        "HEAD -> refs/heads/main",
        "refs/remotes/origin/main",
        "tag: refs/tags/main",
        "refs/heads/feature/topic",
        "refs/remotes/origin/feature/topic",
        "HEAD",
    ]
    .map(str::to_owned);
    let got = badges(&refs, &context);
    assert_eq!(
        got.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(),
        ["main", "main", "feature/topic", "origin/feature/topic"]
    );
    assert_eq!(got[0].tooltip(), "main (branches)");
    assert_eq!(got[0].color, Some(Color::Current));
    assert_eq!(got[1].tooltip(), "main (tags)");
    assert_eq!(got[1].color, None);
    assert_eq!(got[3].category, "remote branches");
    context.base = Some("refs/remotes/origin/main".into());
    let got = badges(&refs, &context);
    assert_eq!(got.len(), 5);
    assert_eq!(got[1].color, Some(Color::Remote));
    context.upstream.clear();
    assert_eq!(badges(&refs, &context)[1].color, Some(Color::Base));
    context.base = None;
    let multiple = [
        "refs/heads/main",
        "refs/remotes/origin/main",
        "refs/remotes/upstream/main",
    ]
    .map(str::to_owned);
    assert_eq!(badges(&multiple, &context).len(), 3);
    let tag_only = ["tag: refs/tags/main", "refs/remotes/origin/main"].map(str::to_owned);
    assert_eq!(badges(&tag_only, &context).len(), 2);
}

#[test]
fn history_ref_badges_compatibility_bounds_overflow_and_click() {
    use eframe::egui::{self, Event, Modifiers, PointerButton, Rect, Shape, pos2, vec2};
    fn texts(shape: &Shape, result: &mut Vec<(String, Rect)>) {
        match shape {
            Shape::Text(t) => result.push((
                t.galley.job.text.clone(),
                Rect::from_min_size(t.pos, t.galley.size()),
            )),
            Shape::Vec(shapes) => {
                for shape in shapes {
                    texts(shape, result);
                }
            }
            _ => {}
        }
    }
    let name = "feature/very-long-name-that-must-not-push-the-history-outside-its-panel";
    let node = CommitNode {
        message: "Subject".into(),
        hash: "a".repeat(40),
        short_hash: "aaaaaaa".into(),
        parents: vec![],
        author: "Fixture".into(),
        date_short: "Today".into(),
        refs: vec![
            format!("refs/heads/{name}"),
            "tag: refs/tags/v1".into(),
            "refs/heads/hidden".into(),
        ],
        subject: "Subject".into(),
    };
    let page = side_panels_model::CommitHistoryPage::from_probe(
        side_panels_model::history_refs::build(&[node], &Default::default()),
    );
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let mut state = SidePanelsUiState::default();
    state.commits_open = true;
    let mut frame = |events| {
        let mut action = None;
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(600., 500.))),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    action = show_scm_history_section(ui, &mut state, &page, false, |_, _| None);
                });
            },
        );
        let controls: Vec<_> = output
            .platform_output
            .accesskit_update
            .as_ref()
            .unwrap()
            .nodes
            .iter()
            .filter(|(_, n)| n.role() == egui::accesskit::Role::Button)
            .filter_map(|(_, n)| {
                let b = n.bounds()?;
                Some((
                    n.label()?.to_owned(),
                    egui::Rect::from_min_max(
                        pos2(b.x0 as f32, b.y0 as f32),
                        pos2(b.x1 as f32, b.y1 as f32),
                    ),
                ))
            })
            .collect();
        let mut labels = Vec::new();
        for shape in output.shapes {
            texts(&shape.shape, &mut labels);
        }
        (labels, action, controls)
    };
    frame(vec![]);
    let (labels, _, controls) = frame(vec![]);
    assert!(labels.iter().any(|(text, _)| text == "COMMITS 1"));
    let subject = labels.iter().find(|(text, _)| text == "Subject").unwrap().1;
    assert!(
        subject.left() < 70.,
        "short subjects must be left-aligned: {subject:?}"
    );
    assert!(controls.iter().any(|(text, _)| text == "What are refs?"));
    let refresh = controls
        .iter()
        .find(|(text, _)| text == "Refresh commits")
        .unwrap()
        .1
        .center();
    let badge = labels.iter().find(|(text, _)| text == name).unwrap().1;
    assert!(badge.width() <= 114.5);
    assert!(labels.iter().any(|(text, _)| text == "v1"));
    assert!(labels.iter().any(|(text, _)| text == "+1"));
    assert!(!labels.iter().any(|(text, _)| text == "hidden"));
    let pos = badge.center();
    let (_, action, _) = frame(vec![
        Event::PointerMoved(pos),
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        },
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        },
    ]);
    assert!(matches!(
        action,
        Some(side_panels_ui::SidePanelsAction::ToggleExpandCommit(_))
    ));
    let (_, action, _) = frame(vec![
        Event::PointerMoved(refresh),
        Event::PointerButton {
            pos: refresh,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        },
        Event::PointerButton {
            pos: refresh,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        },
    ]);
    assert!(matches!(
        action,
        Some(side_panels_ui::SidePanelsAction::RefreshCommits)
    ));
}
