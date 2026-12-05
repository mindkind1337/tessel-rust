//! Hidden-window synthetic captures; never operates the user's desktop pointer.
use super::TesselGpuiRoot;
use gpui::{AnyWindowHandle, App};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};

pub(super) fn capture(
    handle: AnyWindowHandle,
    path: PathBuf,
    errors: Arc<Mutex<Option<String>>>,
    cx: &mut App,
) {
    cx.spawn(async move |cx| {
        let hover = std::env::args().any(|a| a == "--history-hover-fixture");
        if hover {
            let started = handle.update(cx, |view, window, cx| -> Result<(), String> {
                window.draw(cx).clear(cx);
                window.draw(cx).clear(cx);
                let root = view.clone().downcast::<TesselGpuiRoot>().map_err(|_| "capture root mismatch".to_owned())?;
                let state = root.read(cx).scm_input.history_hover.borrow().clone()
                    .ok_or_else(|| "history hover controller missing".to_owned())?;
                let fixture: serde_json::Value = serde_json::from_str(include_str!("../../tests/fixtures/history_visual.json")).map_err(|e| e.to_string())?;
                let hash = fixture["items"][0]["id"].as_str().unwrap().to_owned();
                let anchor = state.update(cx, |state,_| state.anchor(hash).get());
                if anchor.size.width <= gpui::px(0.) { return Err("history row was not laid out".into()); }
                window.simulate_mouse_move(anchor.center(),cx);
                Ok(())
            }).map_err(|e| e.to_string()).and_then(|r|r);
            if let Err(error) = started {
                if let Ok(mut slot) = errors.lock() { *slot = Some(format!("GPUI hover capture failed: {error}")); }
                let _ = handle.update(cx, |_, window, cx| {
                    window.blur(cx);
                    window.draw(cx).clear(cx);
                    window.remove_window();
                });
                cx.update(|cx| cx.quit());
                return;
            }
            cx.background_executor().timer(Duration::from_millis(650)).await;
        }
        let saved = handle.update(cx, |view,window,cx| -> Result<(), String> {
            window.draw(cx).clear(cx);
            window.draw(cx).clear(cx);
            if hover {
                let root = view.clone().downcast::<TesselGpuiRoot>().map_err(|_| "capture root mismatch".to_owned())?;
                let state = root.read(cx).scm_input.history_hover.borrow().clone().unwrap();
                let (row,card) = state.read(cx).captured_geometry().ok_or_else(|| "history card did not open".to_owned())?;
                let rect = |r: gpui::Bounds<gpui::Pixels>| [f32::from(r.origin.x),f32::from(r.origin.y),f32::from(r.size.width),f32::from(r.size.height)];
                let report=serde_json::json!({"scale":window.scale_factor(),"row":rect(row),"card":rect(card)});
                std::fs::write(path.with_extension("json"),report.to_string()).map_err(|e| e.to_string())?;
            }
            window.render_to_image().map_err(|e| e.to_string())?.save(&path).map_err(|e| e.to_string())?;
            Ok(())
        }).map_err(|e| e.to_string()).and_then(|r|r);
        let _ = handle.update(cx, |_, window, cx| {
            window.blur(cx);
            window.draw(cx).clear(cx);
            window.remove_window();
        });
        if let Err(error) = saved && let Ok(mut slot) = errors.lock() {
            *slot = Some(format!("GPUI capture failed: {error}"));
        }
        cx.update(|cx| cx.quit());
    }).detach();
}
