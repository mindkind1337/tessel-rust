use super::*;
#[test]
fn claude_limit_distinguishes_denials_warnings_and_expired_windows() {
    let mut c = Chat::new(1, "synthetic".into(), None);
    let _rx = c.ready_sender_for_test();
    let epoch = c.review_identity().unwrap();
    let now = chrono::Utc::now().timestamp();
    let event = |info: Value| json!({"type":"rate_limit_event","session_id":"synthetic-session","rate_limit_info":info});
    c.frame(event(json!({"status":"allowed_warning","utilization":1.0})));
    assert!(c.can_take_task(epoch));
    assert!(c.task_limit_notice(false).is_none());
    c.frame(event(
        json!({"status":"rejected","resetsAt":now+60,"unifiedWindows":{
            "five_hour":{"utilization":1.0,"resetsAt":now+300},
            "seven_day":{"utilization":0.2,"resetsAt":now+1200}
        }}),
    ));
    assert_eq!(c.usage_limit.unwrap().reset_at, Some(now + 300));
    assert!(!c.can_take_task(epoch));
    assert!(
        c.task_limit_notice(true)
            .unwrap()
            .starts_with("Bloquée : limite d'utilisation · réinitialisation ")
    );
    c.frame(event(json!({"status":"rejected","resetsAt":now-1})));
    assert!(c.task_limit_notice(false).is_none());
    assert!(c.can_take_task(epoch));
    c.frame(event(json!({"status":"rejected"})));
    assert_eq!(
        c.task_limit_notice(false).as_deref(),
        Some("Blocked: usage limit")
    );
    c.frame(event(json!({"status":"allowed"})));
    assert!(c.task_limit_notice(false).is_none());
}

#[test]
fn claude_limit_expiry_restores_only_the_corresponding_failed_turn() {
    for unrelated_error in [false, true] {
        let mut c = Chat::new(1, "synthetic".into(), None);
        let _rx = c.ready_sender_for_test();
        let epoch = c.review_identity().unwrap();
        let end = chrono::Utc::now().timestamp() + 3600;
        c.active = true;
        c.frame(json!({"type":"rate_limit_event","rate_limit_info":{"status":"rejected","resetsAt":end}}));
        c.frame(json!({"type":"result","is_error":true,"subtype":"error_during_execution","errors":["Quota reached"]}));
        assert!(!c.can_take_task(epoch));
        if unrelated_error {
            c.error = "Connection lost".into();
        }
        assert!(!c.expire_usage_limit(end - 1));
        assert!(c.expire_usage_limit(end));
        assert_eq!(c.can_take_task(epoch), !unrelated_error);
        if unrelated_error {
            assert_eq!(c.error, "Connection lost");
        } else {
            assert_eq!(c.status, "Ready");
        }
    }
}

#[test]
fn claude_limit_assistant_metadata_is_scoped_to_a_failed_turn() {
    let mut c = Chat::new(1, "synthetic".into(), None);
    let _rx = c.ready_sender_for_test();
    c.active = true;
    c.frame(
        json!({"type":"assistant","message":{"content":[{"type":"text","text":"rate_limit"}]}}),
    );
    assert!(c.usage_limit.is_none());
    c.frame(json!({"type":"assistant","error":"rate_limit","message":{"content":[]}}));
    assert!(c.task_limit_notice(false).is_none());
    c.frame(json!({"type":"result","is_error":true,"subtype":"error_during_execution"}));
    assert_eq!(
        c.task_limit_notice(false).as_deref(),
        Some("Blocked: usage limit")
    );
    c.begin_text_as("Retry", "User").unwrap();
    assert!(c.usage_limit.is_none());
    c.frame(json!({"type":"result","is_error":false,"subtype":"success"}));
    c.frame(json!({"type":"rate_limit_event","session_id":"wrong","rate_limit_info":{"status":"rejected"}}));
    assert!(c.task_limit_notice(false).is_none());
}
#[test]
fn native_review_claude_waits_without_consuming_draft_or_answering_permissions() {
    use crate::initial_turn::Phase;
    let mut c = Chat::new(1, "synthetic".into(), None);
    let rx = c.ready_sender_for_test();
    c.push("Claude", "Existing conversation");
    let epoch = c.review_identity().unwrap();
    c.gpui_set_composer("Owner draft".into());
    let draft = c.composer_state().0;
    assert_eq!(
        c.begin_review_turn("Review fixture", epoch).unwrap(),
        Phase::Pending
    );
    assert_eq!(c.composer_state(), (draft, "Owner draft"));
    c.gpui_set_composer(String::new());
    c.active = true;
    c.frame(approval("review-approval"));
    c.active = false;
    assert_eq!(
        c.begin_review_turn("Review fixture", epoch).unwrap(),
        Phase::Pending
    );
    assert_eq!(c.approvals.len(), 1);
    c.approvals.clear();
    c.active = true;
    c.frame(json!({"type":"control_request","request_id":"review-question","request":{"subtype":"can_use_tool","tool_name":"AskUserQuestion","input":{"questions":[{"question":"Which?","header":"Fixture","options":[{"label":"A"},{"label":"B"}]}]}}}));
    c.active = false;
    assert!(c.questions.is_some());
    assert_eq!(
        c.begin_review_turn("Review fixture", epoch).unwrap(),
        Phase::Pending
    );
    c.questions = None;
    c.active = true;
    assert_eq!(
        c.begin_review_turn("Review fixture", epoch).unwrap(),
        Phase::Pending
    );
    c.active = false;
    assert!(rx.try_recv().is_err());
    assert_eq!(
        c.begin_review_turn("Review fixture", epoch).unwrap(),
        Phase::Submitted
    );
    let wire = rx.try_recv().unwrap();
    assert_eq!(wire["type"], "user");
    assert_eq!(wire["message"]["content"][0]["text"], "Review fixture");
    assert_eq!(c.transcript.back().unwrap().0, "Tessel");
    assert_eq!(c.composer_state(), (draft, ""));
    assert_eq!(
        c.begin_review_turn("Duplicate", epoch).unwrap(),
        Phase::Pending
    );
    assert!(rx.try_recv().is_err());
    c.stop();
    let _new_rx = c.ready_sender_for_test();
    assert_eq!(
        c.begin_review_turn("Stale", epoch).unwrap(),
        Phase::Cancelled
    );
}
#[test]
fn task_completion_claude_reads_text_blocks_but_never_thinking() {
    use crate::initial_turn::Native;
    use crate::task_completion::Outcome;
    for text in ["TASK_COMPLETE", "Not finished"] {
        let mut c = Chat::new(1, "synthetic".into(), None);
        let rx = c.ready_sender_for_test();
        c.begin_task_turn("Fixture", false).unwrap();
        rx.try_recv().unwrap();
        let token = c.task_completion.token();
        c.frame(json!({"type":"assistant","session_id":"synthetic-session","message":{"id":"answer","content":[{"type":"thinking","thinking":"TASK_COMPLETE"},{"type":"text","text":text}]}}));
        c.frame(json!({"type":"result","session_id":"synthetic-session","is_error":false,"subtype":"success"}));
        assert!(
            c.task_completion.outcome(token)
                == if text == "TASK_COMPLETE" {
                    Outcome::Complete
                } else {
                    Outcome::Cancelled
                }
        );
    }
}
#[test]
fn task_completion_claude_ignores_tools_deltas_foreign_sessions_and_interruptions() {
    use crate::initial_turn::Native;
    use crate::task_completion::Outcome;
    for case in 0..6 {
        let mut c = Chat::new(1, "synthetic".into(), None);
        let rx = c.ready_sender_for_test();
        c.begin_task_turn("Fixture", false).unwrap();
        rx.try_recv().unwrap();
        let token = c.task_completion.token();
        if case == 0 {
            c.frame(json!({"type":"stream_event","session_id":"synthetic-session","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":"TASK_COMPLETE"}}}));
        } else {
            c.frame(json!({"type":if case == 1 {"user"} else {"assistant"},"session_id":if case == 2 {"foreign"} else {"synthetic-session"},"message":{"id":"answer","content":[{"type":if case == 3 {"tool_use"} else {"text"},"text":"TASK_COMPLETE"}]}}));
        }
        if case == 4 {
            c.gpui_interrupt();
        }
        if case == 5 {
            c.frame(json!({"type":"stream_event","session_id":"synthetic-session","event":{"type":"message_start","message":{"id":"next"}}}));
        }
        c.frame(json!({"type":"result","session_id":"synthetic-session","is_error":false,"subtype":"success"}));
        assert!(
            c.task_completion.outcome(token) == Outcome::Cancelled,
            "case {case}"
        );
    }
}
#[test]
fn native_task_first_turn_claude_preserves_draft_and_waits_for_permission() {
    use crate::initial_turn::{Native, Phase};
    let mut c = Chat::new(1, "synthetic".into(), None);
    let outgoing = c.ready_sender_for_test();
    c.gpui_set_composer("Unsent owner draft".into());
    let draft_id = c.composer_state().0;
    let prompt = "[Tessel task] Fixture\n\nExact synthetic instructions.";
    assert_eq!(c.begin_task_turn(prompt, false).unwrap(), Phase::Submitted);
    let frame = outgoing.try_recv().unwrap();
    assert_eq!(frame["type"], "user");
    assert_eq!(frame["session_id"], "synthetic-session");
    assert_eq!(frame["message"]["role"], "user");
    assert_eq!(frame["message"]["content"][0]["text"], prompt);
    assert!(valid_uuid(frame["uuid"].as_str().unwrap()));
    assert_eq!(c.composer_state(), (draft_id, "Unsent owner draft"));
    assert_eq!(c.begin_task_turn(prompt, true).unwrap(), Phase::Cancelled);
    c.frame(approval("task-write"));
    assert_eq!(c.approvals.len(), 1);
    assert!(
        outgoing.try_recv().is_err(),
        "no duplicate turn or automatic approval"
    );
}

#[test]
fn native_task_first_turn_claude_rejects_stale_accounts_resumes_and_transport_failures() {
    use crate::initial_turn::{Native, Phase};
    let mut c = Chat::new(1, "synthetic".into(), None);
    c.require_profile = true;
    let outgoing = c.ready_sender_for_test();
    assert_eq!(c.begin_task_turn("fixture", false).unwrap(), Phase::Pending);
    assert!(c.begin_task_turn("fixture", true).is_err());
    assert!(outgoing.try_recv().is_err());
    c.require_profile = false;
    c.resume = "10000000-0000-4000-8000-000000000001".into();
    assert_eq!(
        c.begin_task_turn("fixture", false).unwrap(),
        Phase::Cancelled
    );
    c.resume.clear();
    for prompt in [String::new(), "x".repeat(65537), "null\0fixture".into()] {
        assert!(c.begin_task_turn(&prompt, false).is_err());
    }
    assert!(outgoing.try_recv().is_err());
    c.gpui_set_composer("Keep this".into());
    drop(outgoing);
    assert!(c.begin_task_turn("fixture", false).is_err());
    assert!(!c.active);
    assert!(c.transcript.is_empty());
    assert_eq!(c.composer_state().1, "Keep this");
    c.ready = false;
    assert!(c.begin_task_turn("fixture", true).is_err());
    assert!(!c.busy(), "failed connection is not restarted");
}

#[test]
fn owner_message_preserves_whitespace_on_send_and_the_draft_on_failure() {
    let mut c = Chat::new(1, "synthetic".into(), None);
    let outgoing = c.ready_sender_for_test();
    c.gpui_set_composer("  Owner message\n".into());
    c.gpui_send_message();
    let frame = outgoing.try_recv().unwrap();
    assert_eq!(frame["message"]["content"][0]["text"], "  Owner message\n");
    assert_eq!(c.transcript.back().unwrap().1, "  Owner message\n");
    assert!(c.composer_state().1.is_empty());
    let mut failed = Chat::new(1, "synthetic".into(), None);
    let outgoing = failed.ready_sender_for_test();
    drop(outgoing);
    failed.gpui_set_composer("  Keep failed draft\n".into());
    let draft_id = failed.composer_state().0;
    failed.gpui_send_message();
    assert_eq!(failed.composer_state(), (draft_id, "  Keep failed draft\n"));
    assert!(failed.transcript.is_empty());
    assert!(!failed.active);
}

fn chat() -> Chat {
    let mut c = Chat::new(1, PathBuf::from("."), None);
    c.session = "10000000-0000-4000-8000-000000000001".into();
    c.active = true;
    c.ready = true;
    c
}
fn approval(id: &str) -> Value {
    json!({"type":"control_request","request_id":id,"request":{"subtype":"can_use_tool","tool_name":"Write","input":{"file_path":"example.txt","content":"synthetic"}}})
}
#[test]
fn permissions_are_explicit_scoped_cancelled_and_refused_after_interrupt() {
    let mut c = chat();
    c.frame(approval("one"));
    assert_eq!(c.approvals.len(), 1);
    c.frame(approval("one"));
    assert_eq!(c.approvals.len(), 1);
    c.frame(json!({"type":"control_cancel_request","request_id":"one"}));
    assert!(c.approvals.is_empty());
    c.interrupting = true;
    c.frame(approval("two"));
    assert!(c.approvals.is_empty());
    c.interrupting = false;
    let mut other = approval("three");
    other["session_id"] = json!("other-session");
    c.frame(other);
    assert!(!c.active);
    assert!(c.approvals.is_empty());
}
#[test]
fn streaming_final_message_is_not_duplicated_and_ids_are_saved_only_after_response() {
    let mut c = chat();
    assert!(c.saved_session.is_none());
    c.frame(json!({"type":"stream_event","event":{"type":"message_start","message":{"id":"message-1"}}}));
    c.frame(json!({"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":"Bonjour"}}}));
    c.frame(json!({"type":"assistant","message":{"id":"message-1","content":[{"type":"text","text":"Bonjour Québec"}]}}));
    assert_eq!(c.transcript.len(), 1);
    assert_eq!(c.transcript[0].1, "Bonjour Québec");
    assert_eq!(c.saved_session.as_deref(), Some(c.session.as_str()));
    c.frame(json!({"type":"result","subtype":"success","is_error":false}));
    assert!(!c.active);
    assert!(c.approvals.is_empty());
    c.frame(json!({"type":"assistant","message":{"id":"stale","content":[{"type":"text","text":"stale"}]}}));
    assert_eq!(c.transcript.len(), 1);
}
#[test]
fn failed_turn_and_unsafe_permissions_never_look_successful() {
    let mut malformed = chat();
    malformed.frame(json!({"type":"result"}));
    assert_eq!(malformed.status, "Failed");
    let mut c = chat();
    c.frame(json!({"type":"result","subtype":"error_during_execution","is_error":true,"errors":["Synthetic failure"]}));
    assert_eq!(c.status, "Failed");
    assert!(!c.active);
    assert_eq!(c.error, "Synthetic failure");
    let mut c = chat();
    c.frame(json!({"type":"system","subtype":"init","permissionMode":"bypassPermissions"}));
    assert!(!c.ready);
    assert!(!c.error.is_empty());
    assert!(valid_uuid(&uuid().unwrap()));
    assert!(!valid_uuid("--resume"));
}
#[test]
fn metadata_roundtrips_without_connecting() {
    let mut state = crate::workspace::Workspace::default();
    let id = uuid().unwrap();
    state.claude_threads.insert(1, id.clone());
    let bytes = serde_json::to_vec(&state).unwrap();
    let restored: crate::workspace::Workspace = serde_json::from_slice(&bytes).unwrap();
    restored.validate().unwrap();
    let c = Chat::new(
        1,
        PathBuf::from("."),
        restored.claude_threads.get(&1).cloned(),
    );
    assert!(c.transport.is_none());
    assert_eq!(c.resume, id);
}

#[test]
fn questions_are_cancelled_and_cannot_arrive_after_turn_completion() {
    let mut c = chat();
    let request = json!({"type":"control_request","request_id":"question-1","request":{
        "subtype":"can_use_tool","tool_name":"AskUserQuestion","input":{"questions":[{
            "question":"Which output?","header":"Output","options":[{"label":"PDF"},{"label":"HTML"}]
        }]}
    }});
    c.frame(request.clone());
    assert!(c.questions.is_some());
    assert!(c.approvals.is_empty());
    c.frame(json!({"type":"control_cancel_request","request_id":"question-1"}));
    assert!(c.questions.is_none());
    c.frame(request.clone());
    assert!(c.questions.is_none());
    c.seen.clear();
    c.frame(request.clone());
    assert!(c.questions.is_some());
    c.frame(json!({"type":"result","subtype":"success","is_error":false}));
    assert!(c.questions.is_none());
    c.frame(request);
    assert!(c.questions.is_none());
}

#[test]
fn model_draft_and_invalid_inherited_effort_are_explicit_without_connecting() {
    let mut chat = Chat::new(1, PathBuf::from("."), None);
    chat.options.model = "unfinished invalid".into();
    chat.commit_options();
    assert!(!chat.options_commit);
    assert!(!chat.error.is_empty());
    chat.options.model = "  model@20250929  ".into();
    chat.commit_options();
    assert!(chat.options_commit);
    assert!(chat.error.is_empty());
    assert_eq!(chat.options.model, "model@20250929");
    chat.options = Default::default();
    chat.defaults = Some(json!({"model":"inherited-model", "effort":"none"}));
    let error = chat.connect().unwrap_err();
    assert!(error.contains("inherited-model"));
    assert!(error.contains("none"));
    assert!(chat.transport.is_none());
}

#[test]
fn claude_gallery_tracks_messages_tool_results_and_evicted_rows() {
    let mut chat = Chat::new(1, "synthetic".into(), None);
    chat.active = true;
    let data = "R0lGODlhAQABAIAAAAAAAP///ywAAAAAAQABAAACAUwAOw==";
    let native =
        json!({"type":"image","source":{"type":"base64","media_type":"image/gif","data":data}});
    let mcp = json!({"type":"image","mimeType":"image/gif","data":data});
    let duplicate = json!({"type":"image","mimeType":"image/png","data":data});
    let remote = json!({"type":"image","source":{"type":"url","url":"https://example.invalid/never-fetched"}});
    chat.frame(json!({"type":"user","message":{"content":[{"type":"text","text":"user caption"},native,{"type":"tool_result","content":[mcp,duplicate,remote,{"type":"text","text":"tool caption"}]}]}}));
    chat.frame(
        json!({"type":"stream_event","event":{"type":"message_start","message":{"id":"a"}}}),
    );
    chat.frame(json!({"type":"assistant","message":{"id":"a","content":[native]}}));
    let snapshot = chat.gpui_snapshot();
    assert_eq!(snapshot.messages.len(), 3);
    assert_eq!(snapshot.messages[0].1, "user caption");
    assert_eq!(
        snapshot.messages[1].1,
        format!("tool caption\n+1 {}", tr("additional images"))
    );
    assert_eq!(snapshot.images[&1][0].label, "image.gif");
    assert_eq!(snapshot.images.len(), 3);
    assert!(
        snapshot
            .images
            .values()
            .all(|images| images.len() == 1 && images[0].available)
    );
    let id = snapshot.images[&1][0].id;
    chat.gallery.apply(crate::chat::images::Action::Open(id));
    for _ in 0..500 {
        chat.poll();
        if chat.gallery.viewer.as_ref().unwrap().pixels.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert_eq!(
        chat.gallery
            .viewer
            .as_ref()
            .unwrap()
            .pixels
            .as_ref()
            .unwrap()
            .size,
        [1, 1]
    );
    for _ in 0..498 {
        chat.push("Claude", "new");
    }
    assert_eq!(chat.gpui_snapshot().images[&0][0].id, id);
    chat.push("Claude", "next");
    assert!(chat.gallery.viewer.is_none());
    assert_eq!(chat.gpui_snapshot().images.len(), 1);
}

#[test]
fn claude_gallery_egui_opens_tool_thumbnail_by_click() {
    let mut chat = Chat::new(1, "synthetic".into(), None);
    chat.active = true;
    use base64::Engine;
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(64, 32, image::Rgba([160, 30, 60, 255]))
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    let data = base64::engine::general_purpose::STANDARD.encode(png.into_inner());
    chat.frame(json!({"type":"user","message":{"content":[{"type":"tool_result","content":[{"type":"image","data":data,"mimeType":"image/png"}]}]}}));
    let until = Instant::now() + std::time::Duration::from_secs(5);
    while chat.gpui_snapshot().images[&0][0].thumbnail.is_none() {
        chat.poll();
        assert!(Instant::now() < until);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let ctx = egui::Context::default();
    let mut frame = |events| {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(960., 640.),
                )),
                events,
                ..Default::default()
            },
            |cx| {
                egui::CentralPanel::default().show(cx, |ui| {
                    chat.show(ui, None, &mut Default::default());
                });
            },
        )
    };
    for _ in 0..3 {
        frame(Vec::new());
    }
    let output = frame(Vec::new());
    let point = ctx
        .tessellate(output.shapes, output.pixels_per_point)
        .into_iter()
        .find_map(|p| {
            let egui::epaint::Primitive::Mesh(mesh) = p.primitive else {
                return None;
            };
            (mesh.texture_id != egui::TextureId::default()).then(|| mesh.calc_bounds().center())
        })
        .expect("tool thumbnail on screen");
    frame(vec![egui::Event::PointerMoved(point)]);
    for pressed in [true, false] {
        frame(vec![egui::Event::PointerButton {
            pos: point,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        }]);
    }
    assert_eq!(chat.gallery.viewer.unwrap().chip.label, "image.png");
}

#[test]
fn resumed_claude_history_pages_preserve_images_profile_and_live_boundary() {
    use std::io::Write;
    let id = "12345678-1234-4234-8234-123456789abc";
    let data = "R0lGODlhAQABAIAAAAAAAP///ywAAAAAAQABAAACAUwAOw==";
    let tmp = tempfile::tempdir().unwrap();
    let folder = tmp.path().join("account/projects/test");
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join(format!("{id}.jsonl"));
    let mut file = std::fs::File::create(&path).unwrap();
    let mut write = |record: Value| writeln!(file, "{record}").unwrap();
    write(
        json!({"type":"user","message":{"content":[{"type":"text","text":"first image"},{"type":"image","source":{"type":"base64","media_type":"image/gif","data":data}}]}}),
    );
    for n in 0..65 {
        write(
            json!({"type":"assistant","sessionId":id,"message":{"content":[{"type":"text","text":format!("reply {n}")}]}}),
        );
    }
    write(
        json!({"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"read","content":"tool caption"}]},"toolUseResult":{"type":"image","file":{"type":"image/gif","base64":data}}}),
    );
    write(json!({"type":"assistant","isSidechain":true,"message":{"content":"hidden sidechain"}}));
    write(json!({"type":"user","isMeta":true,"message":{"content":"hidden metadata"}}));
    write(json!({"type":"user","sessionId":"wrong","message":{"content":"foreign"}}));
    write(json!({"type":"user","message":"malformed"}));
    drop(file);
    let profile = crate::session_profile::NativeLaunch::new(
        "claude",
        crate::session_profile::Binding::Default,
        tmp.path().join("account"),
        None,
    )
    .unwrap();
    let other = crate::session_profile::NativeLaunch::new(
        "claude",
        crate::session_profile::Binding::Default,
        tmp.path().join("other"),
        None,
    )
    .unwrap();
    assert!(other.open_claude_history(tmp.path(), id).is_err());
    let mut chat = Chat::new(1, tmp.path().into(), Some(id.into()));
    chat.history_reader = Some(
        history::Reader::new(
            profile.open_claude_history(tmp.path(), id).unwrap(),
            id.into(),
        )
        .unwrap(),
    );
    let duplicate = tmp.path().join("account/projects/duplicate");
    std::fs::create_dir(&duplicate).unwrap();
    std::fs::write(duplicate.join(format!("{id}.jsonl")), "different project").unwrap();
    assert!(profile.open_claude_history(tmp.path(), id).is_err());
    let preferred = profile
        .open_claude_history(std::path::Path::new("test"), id)
        .unwrap();
    assert!(preferred.metadata().unwrap().len() > 100);
    let mut append = std::fs::OpenOptions::new().append(true).open(path).unwrap();
    writeln!(
        append,
        "{}",
        json!({"type":"assistant","message":{"content":"live duplicate"}})
    )
    .unwrap();
    chat.push("Claude", "live");
    let until = Instant::now() + Duration::from_secs(8);
    chat.load_older();
    loop {
        chat.poll();
        if chat.history_page.is_none() {
            break;
        }
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(2));
    }
    let first = chat.gpui_snapshot();
    assert!(first.can_load_older);
    assert_eq!(first.messages.len(), 41);
    let tool_id = first.images[&39][0].id;
    chat.load_older();
    loop {
        chat.poll();
        if chat.history_page.is_none() {
            break;
        }
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(2));
    }
    let all = chat.gpui_snapshot();
    assert_eq!(all.messages.len(), 68);
    assert!(!all.can_load_older);
    assert_eq!(all.messages[0].1, "first image");
    for n in 0..65 {
        assert_eq!(all.messages[1 + n].1, format!("reply {n}"));
    }
    assert_eq!(all.messages[66].1, "tool caption");
    assert_eq!(all.messages[67].1, "live");
    assert_eq!(all.images[&66][0].id, tool_id);
    assert!(all.images[&0][0].available);
    chat.gallery
        .apply(crate::chat::images::Action::Open(tool_id));
    loop {
        chat.poll();
        if let Some(doc) = chat.gallery.document(tool_id) {
            use base64::Engine;
            assert_eq!(
                std::fs::read(doc.unwrap().path.as_path()).unwrap(),
                base64::engine::general_purpose::STANDARD
                    .decode(data)
                    .unwrap()
            );
            break;
        }
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(2));
    }
    chat.gpui_new_conversation();
    assert!(chat.gpui_snapshot().messages.is_empty());
    assert!(chat.gpui_snapshot().images.is_empty());
}

#[test]
fn resumed_claude_history_joins_split_replies_across_pages() {
    use std::io::Write;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("split.jsonl");
    let mut out = std::fs::File::create(&path).unwrap();
    for i in 0..45 {
        let text = if i == 3 {
            "a".repeat(70000)
        } else {
            format!("part{i}")
        };
        writeln!(out,"{}",json!({"type":"assistant","message":{"id":"split","content":[{"type":"text","text":text}]}})).unwrap();
    }
    drop(out);
    let mut chat = Chat::new(1, dir.path().into(), None);
    chat.history_reader =
        Some(history::Reader::new(std::fs::File::open(path).unwrap(), "test".into()).unwrap());
    let deadline = Instant::now() + Duration::from_secs(5);
    while chat.history_reader.is_some() {
        chat.load_older();
        while chat.history_page.is_some() {
            chat.poll();
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    assert_eq!(chat.earlier.len(), 1);
    let text = &chat.earlier[0].1;
    assert!(text.starts_with("part0\n\npart1\n\npart2\n\n"));
    assert!(text.contains(&"a".repeat(70000)));
    assert!(text.ends_with("part43\n\npart44"));
}

#[test]
fn resumed_claude_history_connects_through_the_normal_cli_handshake() {
    use std::process::Command;
    const ID: &str = "12345678-1234-4234-8234-123456789abc";
    const CHILD: &str = "TESSEL_TEST_CLAUDE_HISTORY_PEER_DIR";
    let exe_name = format!("claude{}", std::env::consts::EXE_SUFFIX);
    if let Some(folder) = std::env::var_os(CHILD) {
        let folder = PathBuf::from(folder);
        assert_eq!(transport::executable().unwrap(), folder.join(exe_name));
        let account = folder.join("account");
        let project = account.join("projects/synthetic");
        std::fs::create_dir_all(&project).unwrap();
        let data = "R0lGODlhAQABAIAAAAAAAP///ywAAAAAAQABAAACAUwAOw==";
        let record = json!({"type":"user","sessionId":ID,"message":{"content":[{"type":"text","text":"saved prompt"},{"type":"image","source":{"type":"base64","media_type":"image/gif","data":data}}]}});
        std::fs::write(project.join(format!("{ID}.jsonl")), record.to_string()).unwrap();
        let mut chat = Chat::new(7, folder, Some(ID.to_owned()));
        chat.profile = Some(
            crate::session_profile::NativeLaunch::new(
                "claude",
                crate::session_profile::Binding::Default,
                account,
                None,
            )
            .unwrap(),
        );
        chat.require_profile = true;
        chat.gpui_connect();
        let until = Instant::now() + Duration::from_secs(10);
        loop {
            chat.poll();
            let view = chat.gpui_snapshot();
            assert!(view.error.is_empty(), "{}", view.error);
            if view.ready
                && view
                    .images
                    .get(&0)
                    .is_some_and(|v| v[0].thumbnail.is_some())
            {
                assert_eq!(
                    view.messages,
                    vec![("You".to_owned(), "saved prompt".to_owned())]
                );
                break;
            }
            assert!(Instant::now() < until);
            std::thread::sleep(Duration::from_millis(5));
        }
        chat.gpui_stop();
        return;
    }
    // Give only the isolated test child the fake CLI on PATH.
    let temp = tempfile::tempdir().unwrap();
    let compiled = Command::new("rustc")
        .arg("--edition=2024")
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/claude_resume_peer.rs"
        ))
        .arg("-o")
        .arg(temp.path().join(exe_name))
        .status()
        .unwrap();
    assert!(compiled.success());
    let run = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "claude::tests::resumed_claude_history_connects_through_the_normal_cli_handshake",
            "--nocapture",
        ])
        .env(CHILD, temp.path())
        .env("PATH", temp.path())
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
}
