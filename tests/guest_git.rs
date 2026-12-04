#![allow(dead_code)]
#[path = "../src/share/guest_rpc.rs"]
mod guest_rpc;
#[path = "../src/share/guest_text.rs"]
pub(crate) mod guest_text;
mod share {
    pub(crate) use crate::guest_rpc::{GuestRpcError, TASK_RESULT_NOT_AVAILABLE};
    pub(crate) use crate::guest_text;
}
#[path = "../src/git_history_graph.rs"]
mod git_history_graph;

#[path = "../src/guest_git.rs"]
mod guest_git;
#[path = "../src/guest_task_board.rs"]
mod guest_task_board;
#[path = "../src/saved_version_diff.rs"]
mod saved_version_diff;
use guest_git::*;
use guest_task_board::Scope;
use serde_json::{Value, json};
use std::{
    sync::mpsc,
    time::{Duration, Instant},
};
fn scope(project: u64) -> Scope {
    Scope {
        session: 1,
        project,
    }
}
fn start(c: &mut Controller, s: Scope, action: Action) -> mpsc::SyncSender<Reply> {
    let (tx, rx) = mpsc::sync_channel(1);
    assert!(c.start(s, action, Instant::now(), |v| {
        assert_eq!(v["projectId"], s.project);
        Ok(rx)
    }));
    tx
}
#[test]
fn late_git_status_cannot_cross_project_or_session() {
    let mut c = Controller::default();
    c.bind(Some(scope(1)), true);
    let tx = start(&mut c, scope(1), Action::Status);
    c.bind(Some(scope(2)), true);
    assert!(
        tx.send(Ok(json!({"status":"private old project"})))
            .is_err()
    );
    assert!(c.snapshot().status.is_none());
    let tx = start(&mut c, scope(2), Action::Status);
    c.bind(
        Some(Scope {
            session: 2,
            project: 2,
        }),
        true,
    );
    assert!(tx.send(Ok(json!({"status":"old session"}))).is_err());
    assert!(c.snapshot().status.is_none());
}
#[test]
fn commit_clears_only_matching_revision_after_true_ack() {
    let mut c = Controller::default();
    c.bind(Some(scope(1)), true);
    c.edit(scope(1), "first".into());
    let tx = start(&mut c, scope(1), Action::Commit);
    assert_eq!(c.snapshot().draft, "first");
    c.edit(scope(1), "newer".into());
    tx.send(Ok(json!({"ok":true}))).unwrap();
    c.poll(Instant::now());
    assert_eq!(c.snapshot().draft, "newer");
    let tx = start(&mut c, scope(1), Action::Commit);
    tx.send(Ok(json!({"ok":true}))).unwrap();
    c.poll(Instant::now());
    assert!(c.snapshot().draft.is_empty());
    assert_eq!(c.snapshot().notice, Some(Notice::Saved));
}
#[test]
fn commit_failure_or_malformed_ack_preserves_message_and_uncertainty() {
    for reply in [
        Ok(json!({"ok":false})),
        Ok(json!({"ok":"true"})),
        Err(guest_rpc::GuestRpcError::Transport("gone".into())),
        Err(guest_rpc::GuestRpcError::Host("git failed".into())),
    ] {
        let mut c = Controller::default();
        c.bind(Some(scope(1)), true);
        c.edit(scope(1), "keep".into());
        let tx = start(&mut c, scope(1), Action::Commit);
        tx.send(reply).unwrap();
        c.poll(Instant::now());
        assert_eq!(c.snapshot().draft, "keep");
        assert!(c.snapshot().uncertain);
        let tx = start(&mut c, scope(1), Action::Status);
        tx.send(Ok(json!({"status":""}))).unwrap();
        c.poll(Instant::now());
        assert!(
            c.snapshot().uncertain,
            "a clean status cannot prove that commit failed or succeeded"
        );
    }
}
#[test]
fn pending_commit_scope_change_keeps_origin_and_never_retries() {
    let mut c = Controller::default();
    c.bind(Some(scope(1)), true);
    c.edit(scope(1), "keep".into());
    let tx = start(&mut c, scope(1), Action::Commit);
    c.bind(Some(scope(2)), true);
    assert!(tx.send(Ok(json!({"ok":true}))).is_err());
    assert!(c.snapshot().uncertain);
    assert_eq!(c.snapshot().draft_scope, Some(scope(1)));
    assert!(
        !c.start(scope(2), Action::Commit, Instant::now(), |_| panic!(
            "wrong project"
        ))
    );
    assert!(!c.edit(scope(2), "overwrite".into()));
    c.bind(None, false);
    assert_eq!(c.snapshot().draft, "keep");
    c.bind(
        Some(Scope {
            session: 2,
            project: 1,
        }),
        true,
    );
    assert!(!c.snapshot().editable());
    assert!(c.discard());
    assert!(c.snapshot().editable());
}
#[test]
fn rights_revocation_blocks_mutations_and_pending_discard() {
    let mut c = Controller::default();
    c.bind(Some(scope(1)), true);
    c.edit(scope(1), "keep".into());
    let tx = start(&mut c, scope(1), Action::Commit);
    assert!(!c.discard());
    c.bind(Some(scope(1)), false);
    assert!(!c.edit(scope(1), "no".into()));
    tx.send(Err(guest_rpc::GuestRpcError::Host(
        "permission revoked".into(),
    )))
    .unwrap();
    c.poll(Instant::now());
    assert!(
        !c.start(scope(1), Action::Commit, Instant::now(), |_| panic!(
            "revoked"
        ))
    );
    assert_eq!(c.snapshot().draft, "keep");
}
#[test]
fn full_queue_and_timeout_return_without_consuming_draft() {
    let mut c = Controller::default();
    c.bind(Some(scope(1)), true);
    c.edit(scope(1), "keep".into());
    assert!(!c.start(scope(1), Action::Commit, Instant::now(), |_| Err(
        "full".into()
    )));
    assert!(!c.busy());
    assert_eq!(c.snapshot().notice, Some(Notice::Busy));
    let _tx = start(&mut c, scope(1), Action::Commit);
    assert!(
        !c.start(scope(1), Action::Status, Instant::now(), |_| panic!(
            "already pending"
        ))
    );
    c.poll(Instant::now() + Duration::from_secs(26));
    assert_eq!(c.snapshot().draft, "keep");
    assert!(c.snapshot().uncertain);
}
#[test]
fn oversized_or_invalid_messages_never_reach_host_and_are_not_truncated() {
    let mut c = Controller::default();
    c.bind(Some(scope(1)), true);
    for message in [" ".into(), "é".repeat(1001), "x\0y".into()] {
        c.edit(scope(1), message.clone());
        assert_eq!(c.snapshot().draft, message);
        assert!(
            !c.start(scope(1), Action::Commit, Instant::now(), |_| panic!(
                "invalid"
            ))
        );
    }
}
#[test]
fn status_requires_bounded_string_and_distinguishes_empty_repository() {
    let mut c = Controller::default();
    c.bind(Some(scope(1)), true);
    for value in [
        json!({"status":false}),
        json!({"status":"x".repeat(256*1024+1)}),
    ] {
        let tx = start(&mut c, scope(1), Action::Status);
        tx.send(Ok(value)).unwrap();
        c.poll(Instant::now());
        assert_eq!(c.snapshot().notice, Some(Notice::Invalid));
        assert!(c.snapshot().status.is_none());
    }
    let tx = start(&mut c, scope(1), Action::Status);
    tx.send(Ok(json!({"status":""}))).unwrap();
    c.poll(Instant::now());
    assert_eq!(c.snapshot().status, Some(String::new()));
}
#[test]
fn commit_payload_is_trimmed_and_contains_exact_project() {
    let mut c = Controller::default();
    c.bind(Some(scope(3)), true);
    c.edit(scope(3), "  message  ".into());
    let (_tx, rx) = mpsc::sync_channel(1);
    c.start(scope(3), Action::Commit, Instant::now(), |v: Value| {
        assert_eq!(
            v,
            json!({"op":"scm.commit","projectId":3,"message":"message"})
        );
        Ok(rx)
    });
    assert_eq!(c.snapshot().draft, "  message  ");
}

#[test]
fn returning_to_draft_project_restores_editing_without_wrong_project_notice() {
    let mut c = Controller::default();
    c.bind(Some(scope(1)), true);
    c.edit(scope(1), "draft".into());
    c.bind(Some(scope(2)), true);
    assert!(!c.snapshot().editable());
    c.bind(Some(scope(1)), true);
    assert!(c.snapshot().editable());
    assert_eq!(c.snapshot().notice, None);
    assert_eq!(c.snapshot().draft, "draft");
}

#[test]
fn hidden_and_partial_status_remain_explicit() {
    let mut c = Controller::default();
    c.bind(Some(scope(1)), true);
    let tx = start(&mut c, scope(1), Action::Status);
    tx.send(Ok(json!({"status":"","hidden":2,"truncated":true})))
        .unwrap();
    c.poll(Instant::now());
    assert_eq!(c.snapshot().hidden, 2);
    assert!(c.snapshot().limited);
    c.bind(Some(scope(2)), true);
    assert_eq!(c.snapshot().hidden, 0);
    assert!(!c.snapshot().limited);
}

fn history_reply(id: &str, limit: u16) -> Value {
    json!({"items":[{"id":id,"subject":"Fixture","author":"Author","message":"Body","timestamp":1}],"hasMore":false,"limit":limit})
}
fn history_ref(id: &str, name: &str, category: &str) -> Value {
    let prefix = match category {
        "branches" => "refs/heads/",
        "tags" => "refs/tags/",
        _ => "refs/remotes/",
    };
    json!({"id":format!("{prefix}{name}"),"name":name,"category":category,"revision":id})
}
fn read_history(page: Value) -> Snapshot {
    let mut c = Controller::default();
    c.bind(Some(scope(1)), false);
    start(&mut c, scope(1), Action::History(50))
        .send(Ok(page))
        .unwrap();
    c.poll(Instant::now());
    c.snapshot()
}
#[test]
fn guest_history_graph_matches_pinned_vue_topology_and_svg_geometry() {
    let fixture: Value =
        serde_json::from_str(include_str!("fixtures/guest_graph_vue.json")).unwrap();
    assert_eq!(
        fixture["reference"],
        "36f02babd0c4b948ec04caf279cc704101472418"
    );
    for case in fixture["cases"].as_array().unwrap() {
        let view = read_history(case["page"].clone());
        let history = view.history.expect("valid graph fixture");
        let expected: Vec<graph::Row> = serde_json::from_value(case["rows"].clone()).unwrap();
        assert_eq!(history.graph, expected, "{}", case["name"]);
        for row in &history.graph {
            for path in &row.geometry.paths {
                for line in path.polylines() {
                    assert!(line.iter().flatten().all(|n| n.is_finite()));
                }
            }
        }
    }
}
#[test]
fn guest_history_graph_rejects_invalid_or_excessive_parent_ids() {
    let id = "ab".repeat(20);
    for parents in [
        json!(["HEAD"]),
        json!(["../private"]),
        json!(vec![id.clone(); 17]),
    ] {
        let mut page = history_reply(&id, 50);
        page["items"][0]["parentIds"] = parents;
        assert_eq!(read_history(page).notice, Some(Notice::Invalid));
    }
}
#[test]
fn guest_graph_arcs_preserve_endpoints_direction_and_disjoint_subpaths() {
    use git_history_graph::{Color, Op, Path};
    for clockwise in [true, false] {
        let p = Path {
            color: Color::Current,
            ops: vec![
                Op::Move { x: 1.0, y: 0.0 },
                Op::Arc {
                    radius: 1.0,
                    x: 0.0,
                    y: 1.0,
                    clockwise,
                },
                Op::Move { x: 4.0, y: 5.0 },
                Op::Line { x: 6.0, y: 7.0 },
            ],
        };
        let lines = p.polylines();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].first(), Some(&[1.0, 0.0]));
        assert_eq!(lines[0].last(), Some(&[0.0, 1.0]));
        assert_eq!(lines[1], vec![[4.0, 5.0], [6.0, 7.0]]);
        let mid = lines[0][lines[0].len() / 2];
        assert_eq!(mid[0] + mid[1] > 1.0, clockwise);
    }
}
#[test]
fn guest_history_refs_preserve_base_and_ambiguous_remotes_and_prioritize_current() {
    let id = "ab".repeat(20);
    let mut page = history_reply(&id, 50);
    let branch = history_ref(&id, "main", "branches");
    let remote = history_ref(&id, "origin/main", "remote branches");
    let tag = history_ref(&id, "v1", "tags");
    page["currentRef"] = branch.clone();
    page["remoteRef"] = remote.clone();
    page["items"][0]["references"] = json!([tag, remote, branch]);
    let view = read_history(page.clone());
    let history = view.history.unwrap();
    let refs = history.display_refs(&history.items[0]);
    assert_eq!(
        refs.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(),
        ["main", "v1"]
    );
    assert_eq!(refs[0].label(true), "Branche: main");
    page["baseRef"] = page["remoteRef"].clone();
    let history = read_history(page.clone()).history.unwrap();
    assert_eq!(history.display_refs(&history.items[0]).len(), 3);
    page["baseRef"] = Value::Null;
    page["items"][0]["references"]
        .as_array_mut()
        .unwrap()
        .push(history_ref(&id, "other/main", "remote branches"));
    let history = read_history(page.clone()).history.unwrap();
    assert_eq!(history.display_refs(&history.items[0]).len(), 4);
    page["items"][0]["references"] = json!([
        history_ref(&id, "feature/test", "branches"),
        history_ref(&id, "origin/feature/test", "remote branches")
    ]);
    let history = read_history(page).history.unwrap();
    assert_eq!(history.display_refs(&history.items[0]).len(), 2);
}
#[test]
fn guest_history_refs_reject_spoofed_revision_category_and_unbounded_lists() {
    let id = "ab".repeat(20);
    let valid = history_ref(&id, "main", "branches");
    for (key, value) in [
        ("revision", json!("cd".repeat(20))),
        ("category", json!("unknown")),
        ("name", json!("spoof")),
        ("id", json!("refs/heads/a\nb")),
    ] {
        let mut reference = valid.clone();
        reference[key] = value;
        let mut page = history_reply(&id, 50);
        page["items"][0]["references"] = json!([reference]);
        assert_eq!(read_history(page).notice, Some(Notice::Invalid));
    }
    let mut page = history_reply(&id, 50);
    page["items"][0]["references"] = json!(vec![valid; 51]);
    assert_eq!(read_history(page).notice, Some(Notice::Invalid));
    let mut page = history_reply(&id, 50);
    page["currentRef"] = json!({"id":id,"revision":id,"name":&id[..7],"category":"commits"});
    assert!(read_history(page).history.is_some());
    assert!(read_history(history_reply(&id, 50)).history.is_some());
}
#[test]
fn guest_history_keeps_selection_and_rejects_malformed_refresh() {
    let mut c = Controller::default();
    let scope = scope(1);
    let id = "ab".repeat(20);
    c.bind(Some(scope), false);
    start(&mut c, scope, Action::History(50))
        .send(Ok(history_reply(&id, 50)))
        .unwrap();
    c.poll(Instant::now());
    assert!(c.select_commit(scope, &id));
    start(&mut c, scope, Action::History(100))
        .send(Ok(history_reply(&id, 100)))
        .unwrap();
    c.poll(Instant::now());
    assert_eq!(c.snapshot().selected_commit.as_deref(), Some(id.as_str()));
    for invalid in [
        history_reply("../../secret", 100),
        history_reply(&id, 50),
        json!({"items":[],"hasMore":"yes","limit":100}),
    ] {
        start(&mut c, scope, Action::History(100))
            .send(Ok(invalid))
            .unwrap();
        c.poll(Instant::now());
        assert_eq!(c.snapshot().notice, Some(Notice::Invalid));
        assert_eq!(c.snapshot().history.unwrap().items[0].id, id);
    }
    assert!(!c.select_commit(scope, "unknown"));
}
#[test]
fn guest_history_drops_results_on_project_session_change_and_timeout() {
    let mut c = Controller::default();
    let original = scope(1);
    c.bind(Some(original), false);
    let tx = start(&mut c, original, Action::History(50));
    c.bind(Some(scope(2)), false);
    assert!(tx.send(Ok(history_reply(&"ab".repeat(20), 50))).is_err());
    let tx = start(&mut c, scope(2), Action::History(50));
    c.bind(
        Some(Scope {
            session: 2,
            project: 2,
        }),
        false,
    );
    assert!(tx.send(Ok(history_reply(&"ab".repeat(20), 50))).is_err());
    assert!(c.snapshot().history.is_none());
    let _tx = start(
        &mut c,
        Scope {
            session: 2,
            project: 2,
        },
        Action::History(50),
    );
    c.poll(Instant::now() + Duration::from_secs(30));
    assert_eq!(c.snapshot().notice, Some(Notice::Unavailable));
    assert!(!c.snapshot().pending);
}

fn selected_history() -> (Controller, Scope, String, String) {
    let mut c = Controller::default();
    let scope = scope(1);
    let first = "ab".repeat(20);
    let second = "cd".repeat(20);
    c.bind(Some(scope), false);
    let mut page = history_reply(&first, 50);
    let other = history_reply(&second, 50)["items"][0].clone();
    page["items"].as_array_mut().unwrap().push(other);
    start(&mut c, scope, Action::History(50))
        .send(Ok(page))
        .unwrap();
    c.poll(Instant::now());
    assert!(c.select_commit(scope, &first));
    (c, scope, first, second)
}
fn files_reply(hash: &str) -> Value {
    json!({"commit":hash,"entries":[{"status":"R","path":"new.txt","oldPath":"old.txt","added":2,"removed":1}],"hidden":1,"truncated":true})
}
fn navigate(c: &mut Controller, scope: Scope, hash: &str) -> mpsc::Sender<Reply> {
    let (tx, rx) = mpsc::channel();
    assert!(c.navigate_commit(scope, hash, Instant::now(), |req| {
        assert_eq!(req["op"], "scm.commitFiles");
        assert_eq!(req["commit"], hash);
        assert_eq!(req["projectId"], scope.project);
        Ok(rx)
    }));
    tx
}
#[test]
fn guest_commit_navigation_outside_page_survives_refresh_and_reconciles_metadata() {
    let (mut c, scope, first, _) = selected_history();
    let old = "ef".repeat(20);
    navigate(&mut c, scope, &old[..7])
        .send(Ok(files_reply(&old)))
        .unwrap();
    c.poll(Instant::now());
    let v = c.snapshot();
    assert_eq!(v.selected_commit.as_deref(), Some(old.as_str()));
    assert_eq!(v.files.as_ref().unwrap().commit, old);
    let displayed = v.history_for_display().unwrap();
    assert_eq!(displayed.items[0].id, old);
    assert!(displayed.items[0].outside);
    assert!(displayed.items[0].author.is_empty());
    assert!(std::sync::Arc::ptr_eq(
        &displayed,
        &v.history_for_display().unwrap()
    ));
    start(&mut c, scope, Action::History(50))
        .send(Ok(history_reply(&first, 50)))
        .unwrap();
    c.poll(Instant::now());
    assert_eq!(c.snapshot().selected_commit.as_deref(), Some(old.as_str()));
    assert!(c.snapshot().files.is_some());
    start(&mut c, scope, Action::History(50))
        .send(Ok(history_reply(&old, 50)))
        .unwrap();
    c.poll(Instant::now());
    let v = c.snapshot();
    assert!(v.outside.is_none());
    assert_eq!(v.history_for_display().unwrap().items.len(), 1);
    assert_eq!(v.history.unwrap().items[0].author, "Author");
}
#[test]
fn guest_commit_navigation_cancels_previous_scope_and_manual_selection() {
    let (mut c, scope, first, second) = selected_history();
    let old = navigate(&mut c, scope, &first[..7]);
    let new = navigate(&mut c, scope, &second[..7]);
    assert!(old.send(Ok(files_reply(&first))).is_err());
    assert!(
        c.navigate_commit(scope, &second[..7], Instant::now(), |_| panic!(
            "duplicate request"
        ))
    );
    assert!(c.select_commit(scope, &first));
    assert!(new.send(Ok(files_reply(&second))).is_err());
    let old = navigate(&mut c, scope, &second[..7]);
    c.bind(
        Some(Scope {
            session: scope.session + 1,
            project: scope.project,
        }),
        false,
    );
    assert!(old.send(Ok(files_reply(&second))).is_err());
    assert!(c.snapshot().outside.is_none());
    assert!(c.snapshot().history_for_display().is_none());
}
#[test]
fn guest_commit_navigation_rejects_spoofing_unsafe_files_and_expressions() {
    let (mut c, scope, first, second) = selected_history();
    for hash in ["HEAD", "abc123", "../../file", "abc1234^", "--all"] {
        assert!(!c.navigate_commit(scope, hash, Instant::now(), |_| panic!("invalid request")));
    }
    assert!(!c.navigate_commit(
        Scope {
            project: 99,
            ..scope
        },
        &first[..7],
        Instant::now(),
        |_| panic!("wrong scope")
    ));
    let mut unsafe_page = files_reply(&first);
    unsafe_page["entries"][0]["path"] = json!("../private");
    for page in [
        files_reply(&second),
        unsafe_page,
        json!({"commit":&first[..7],"entries":[],"hidden":0,"truncated":false}),
    ] {
        navigate(&mut c, scope, &first[..7]).send(Ok(page)).unwrap();
        c.poll(Instant::now());
        assert_eq!(c.snapshot().link_notice, Some(Notice::Invalid));
        assert!(c.snapshot().outside.is_none());
    }
}
#[test]
fn guest_commit_navigation_timeout_queue_failure_and_concurrent_history_keep_state_consistent() {
    let (mut c, scope, first, second) = selected_history();
    let old = navigate(&mut c, scope, &first[..7]);
    assert!(!c.navigate_commit(scope, &second[..7], Instant::now(), |_| Err("full".into())));
    assert!(old.send(Ok(files_reply(&first))).is_err());
    assert_eq!(c.snapshot().link_notice, Some(Notice::Busy));
    assert!(!c.snapshot().link_pending);
    let _tx = navigate(&mut c, scope, &first[..7]);
    c.poll(Instant::now() + Duration::from_secs(30));
    assert_eq!(c.snapshot().link_notice, Some(Notice::Unavailable));
    let history = start(&mut c, scope, Action::History(50));
    let old = "ef".repeat(20);
    navigate(&mut c, scope, &old[..7])
        .send(Ok(files_reply(&old)))
        .unwrap();
    history.send(Ok(history_reply(&first, 50))).unwrap();
    c.poll(Instant::now());
    assert_eq!(c.snapshot().selected_commit.as_deref(), Some(old.as_str()));
    assert!(c.snapshot().outside.is_some());
}
fn start_files(c: &mut Controller, scope: Scope, hash: &str) -> mpsc::Sender<Reply> {
    let (tx, rx) = mpsc::channel();
    assert!(c.start_files(scope, Instant::now(), |req| {
        assert_eq!(req["commit"], hash);
        assert_eq!(req["projectId"], scope.project);
        Ok(rx)
    }));
    tx
}
#[test]
fn guest_commit_files_cancel_old_selection_and_scope_replies() {
    let (mut c, scope, first, second) = selected_history();
    let tx = start_files(&mut c, scope, &first);
    assert!(c.select_commit(scope, &second));
    assert!(tx.send(Ok(files_reply(&first))).is_err());
    let tx = start_files(&mut c, scope, &second);
    tx.send(Ok(files_reply(&second))).unwrap();
    assert!(c.poll(Instant::now()));
    let page = c.snapshot().files.unwrap();
    assert_eq!(page.commit, second);
    assert_eq!(page.entries[0].label(), "R  old.txt → new.txt  +2 −1");
    assert_eq!(page.hidden, 1);
    assert!(page.truncated);
    let tx = start_files(&mut c, scope, &second);
    c.bind(
        Some(Scope {
            session: 2,
            project: scope.project,
        }),
        false,
    );
    assert!(tx.send(Ok(files_reply(&second))).is_err());
    assert!(c.snapshot().files.is_none());
    assert!(!c.snapshot().files_pending);
}
#[test]
fn guest_commit_files_reject_wrong_commit_and_unsafe_path_and_allow_retry() {
    let (mut c, scope, first, second) = selected_history();
    let mut unsafe_path = files_reply(&first);
    unsafe_path["entries"][0]["path"] = json!("../private.txt");
    let mut missing_origin = files_reply(&first);
    missing_origin["entries"][0]
        .as_object_mut()
        .unwrap()
        .remove("oldPath");
    for value in [files_reply(&second), unsafe_path, missing_origin] {
        start_files(&mut c, scope, &first).send(Ok(value)).unwrap();
        c.poll(Instant::now());
        assert!(c.snapshot().files.is_none());
        assert_eq!(c.snapshot().files_notice, Some(Notice::Invalid));
    }
    let _tx = start_files(&mut c, scope, &first);
    c.poll(Instant::now() + Duration::from_secs(30));
    assert_eq!(c.snapshot().files_notice, Some(Notice::Unavailable));
    start_files(&mut c, scope, &first)
        .send(Ok(files_reply(&first)))
        .unwrap();
    c.poll(Instant::now());
    assert!(c.snapshot().files.is_some());
    assert!(c.snapshot().files_notice.is_none());
    c.select_commit(scope, &first);
    assert!(c.snapshot().files.is_none());
    assert!(!c.start_files(scope, Instant::now(), |_| panic!(
        "collapsed commit must not request files"
    )));
}

fn compared_controller() -> (Controller, Scope, String, String) {
    let (mut c, scope, first, second) = selected_history();
    start_files(&mut c, scope, &first)
        .send(Ok(files_reply(&first)))
        .unwrap();
    c.poll(Instant::now());
    (c, scope, first, second)
}
fn compare_reply(hash: &str) -> Value {
    json!({"commit":hash,"rel":"new.txt","exists":true,"original":"before\n","modified":"after\n"})
}
fn compare(c: &mut Controller, scope: Scope) -> mpsc::Sender<Reply> {
    let (tx, rx) = mpsc::channel();
    assert!(c.start_comparison(scope, "new.txt", Instant::now(), |req| {
        assert_eq!(req["op"], "scm.versions");
        assert_eq!(req["area"], "commit");
        assert_eq!(req["path"], "new.txt");
        Ok(rx)
    }));
    tx
}
fn wait_comparison(c: &mut Controller) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while c.snapshot().comparison.pending {
        c.poll(Instant::now());
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    }
}
#[test]
fn guest_commit_comparison_validates_reply_and_supports_binary_retry() {
    let (mut c, scope, first, second) = compared_controller();
    for value in [
        compare_reply(&second),
        json!({"commit":first,"rel":"elsewhere","exists":true}),
        json!({"commit":first,"rel":"new.txt","exists":true,"original":"","modified":"x\u{0}"}),
    ] {
        compare(&mut c, scope).send(Ok(value)).unwrap();
        wait_comparison(&mut c);
        assert_eq!(c.snapshot().comparison.notice, Some(Notice::Invalid));
    }
    compare(&mut c, scope)
        .send(Ok(compare_reply(&first)))
        .unwrap();
    wait_comparison(&mut c);
    let result = c.snapshot().comparison.result.unwrap();
    assert!(!result.binary);
    let lines: Vec<_> = (0..result.patch.line_count())
        .map(|i| result.patch.line(i))
        .collect();
    assert!(lines.contains(&"-before"));
    assert!(lines.contains(&"+after"));
    compare(&mut c, scope)
        .send(Ok(
            json!({"commit":first,"rel":"new.txt","exists":true,"binary":true}),
        ))
        .unwrap();
    wait_comparison(&mut c);
    assert!(c.snapshot().comparison.result.unwrap().binary);
    assert!(
        !c.start_comparison(scope, "../private", Instant::now(), |_| panic!(
            "unlisted path"
        ))
    );
}
#[test]
fn guest_commit_comparison_discards_late_reply_after_selection_and_scope_changes() {
    let (mut c, scope, first, second) = compared_controller();
    let tx = compare(&mut c, scope);
    c.select_commit(scope, &second);
    let _ = tx.send(Ok(compare_reply(&first)));
    std::thread::sleep(Duration::from_millis(120));
    c.poll(Instant::now());
    assert!(c.snapshot().comparison.result.is_none());
    assert!(c.snapshot().comparison.path.is_none());
    c.select_commit(scope, &first);
    start_files(&mut c, scope, &first)
        .send(Ok(files_reply(&first)))
        .unwrap();
    c.poll(Instant::now());
    let tx = compare(&mut c, scope);
    c.bind(None, false);
    let _ = tx.send(Ok(compare_reply(&first)));
    std::thread::sleep(Duration::from_millis(120));
    c.poll(Instant::now());
    assert!(c.snapshot().comparison.result.is_none());
    assert!(!c.snapshot().comparison.pending);
}

#[test]
fn guest_commit_comparison_tabs_preserve_history_selection_and_clear_with_scope() {
    let (mut c, scope, first, second) = compared_controller();
    compare(&mut c, scope)
        .send(Ok(compare_reply(&first)))
        .unwrap();
    wait_comparison(&mut c);
    assert!(c.open_comparison_tab(scope));
    assert!(c.open_comparison_tab(scope));
    let view = c.snapshot();
    assert_eq!(view.tabs.len(), 1);
    let key = view.active_tab.unwrap();
    assert_eq!(key.title(), format!("new.txt ({})", &first[..7]));
    c.select_commit(scope, &second);
    assert!(c.snapshot().comparison.result.is_none());
    assert_eq!(c.snapshot().tabs.len(), 1);
    c.deactivate_comparison_tab();
    assert!(c.snapshot().active_comparison_tab().is_none());
    assert!(c.select_comparison_tab(&key));
    assert!(c.snapshot().active_comparison_tab().is_some());
    let mut wrong = key.clone();
    wrong.scope.session += 1;
    assert!(!c.select_comparison_tab(&wrong));
    c.close_comparison_tab(&key);
    assert!(c.snapshot().tabs.is_empty());
    assert!(c.snapshot().active_tab.is_none());
    assert!(!c.select_comparison_tab(&key));
    c.select_commit(scope, &first);
    start_files(&mut c, scope, &first)
        .send(Ok(files_reply(&first)))
        .unwrap();
    c.poll(Instant::now());
    compare(&mut c, scope)
        .send(Ok(compare_reply(&first)))
        .unwrap();
    wait_comparison(&mut c);
    assert!(c.open_comparison_tab(scope));
    c.bind(
        Some(Scope {
            session: scope.session + 1,
            project: scope.project,
        }),
        false,
    );
    assert!(c.snapshot().tabs.is_empty());
    assert!(c.snapshot().active_tab.is_none());
}

#[test]
fn guest_commit_navigation_replaces_preview_but_preserves_pinned_tabs() {
    let (mut c, scope, first, _) = compared_controller();
    let navigate = |c: &mut Controller, hash: &str, pinned: bool| {
        let (tx, rx) = mpsc::channel();
        assert!(c.navigate_comparison(scope, "new.txt", pinned, Instant::now(), |_| Ok(rx)));
        tx.send(Ok(compare_reply(hash))).unwrap();
        wait_comparison(c);
        assert!(c.take_comparison_navigation());
        assert!(!c.take_comparison_navigation());
    };
    navigate(&mut c, &first, false);
    assert!(c.snapshot().tabs[0].preview);
    let first_key = c.snapshot().active_tab.unwrap();
    c.pin_comparison_tab(&first_key);
    assert!(!c.snapshot().tabs[0].preview);
    for hash in [&"cd".repeat(20), &"ef".repeat(20)] {
        start(&mut c, scope, Action::History(50))
            .send(Ok(history_reply(hash, 50)))
            .unwrap();
        c.poll(Instant::now());
        c.select_commit(scope, hash);
        start_files(&mut c, scope, hash)
            .send(Ok(files_reply(hash)))
            .unwrap();
        c.poll(Instant::now());
        navigate(&mut c, hash, false);
        assert_eq!(c.snapshot().tabs.len(), 2);
        assert_eq!(c.snapshot().tabs[0].key, first_key);
        assert!(c.snapshot().tabs[1].preview);
    }
    assert!(
        c.navigate_comparison(scope, "new.txt", true, Instant::now(), |_| panic!(
            "cached result"
        ))
    );
    assert!(!c.snapshot().tabs[1].preview);
    assert!(c.take_comparison_navigation());
}
#[test]
fn guest_commit_navigation_pending_double_click_does_not_duplicate_request() {
    let (mut c, scope, first, second) = compared_controller();
    let (tx, rx) = mpsc::channel();
    assert!(c.navigate_comparison(scope, "new.txt", false, Instant::now(), |_| Ok(rx)));
    assert!(
        c.navigate_comparison(scope, "new.txt", true, Instant::now(), |_| panic!(
            "duplicate request"
        ))
    );
    tx.send(Ok(compare_reply(&first))).unwrap();
    wait_comparison(&mut c);
    assert!(c.take_comparison_navigation());
    assert!(!c.snapshot().tabs[0].preview);
    c.select_commit(scope, &second);
    start_files(&mut c, scope, &second)
        .send(Ok(files_reply(&second)))
        .unwrap();
    c.poll(Instant::now());
    let (tx, rx) = mpsc::channel();
    assert!(c.navigate_comparison(scope, "new.txt", false, Instant::now(), |_| Ok(rx)));
    c.bind(None, false);
    let _ = tx.send(Ok(compare_reply(&second)));
    std::thread::sleep(Duration::from_millis(120));
    c.poll(Instant::now());
    assert!(!c.take_comparison_navigation());
    assert!(c.snapshot().tabs.is_empty());
}
