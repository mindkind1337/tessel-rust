use super::{TesselGpuiRoot, icons::GpuiIcon, theme::GpuiThemeTokens};
use crate::app::gpui_bridge::{GpuiAction, GpuiBrowserSnapshot};
use gpui::StyledImage as _;
use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    div, px,
};

pub(super) fn render(
    id: u64,
    page: &GpuiBrowserSnapshot,
    french: bool,
    tokens: &GpuiThemeTokens,
    cx: &mut Context<TesselGpuiRoot>,
) -> impl IntoElement {
    let mut tray = div()
        .id(("browser-screenshot-tray", id as usize))
        .max_h(px(144.))
        .overflow_y_scroll()
        .flex_shrink_0();
    for (index, (path, width, height)) in page.screenshots.iter().enumerate() {
        let remove = path.clone();
        let copy = path.clone();
        tray = tray.child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .px(px(8.))
                .py(px(3.))
                .child(
                    gpui::img(path.as_path())
                        .w(px(48.))
                        .h(px(34.))
                        .object_fit(gpui::ObjectFit::Contain),
                )
                .child(div().flex_1().text_size(px(11.)).child(format!(
                    "{} · {width} × {height}",
                    if french {
                        "Capture de page"
                    } else {
                        "Page screenshot"
                    }
                )))
                .child(
                    div()
                        .id(("copy-page-capture", index))
                        .debug_selector(move || format!("copy-page-capture-{index}"))
                        .cursor_pointer()
                        .aria_label(if french {
                            "Copier l’image"
                        } else {
                            "Copy image"
                        })
                        .on_click(cx.listener(move |_, _, _, cx| {
                            copy_image(copy.clone(), french, cx);
                        }))
                        .child(GpuiIcon::CopyPath.render(14., tokens.text)),
                )
                .child(
                    div()
                        .id(("remove-page-capture", index))
                        .debug_selector(move || format!("remove-page-capture-{index}"))
                        .cursor_pointer()
                        .aria_label(if french {
                            "Supprimer la capture"
                        } else {
                            "Remove screenshot"
                        })
                        .on_click(cx.listener(move |root, _, _, cx| {
                            root.dispatch(GpuiAction::BrowserRemoveCapture(id, remove.clone()), cx)
                        }))
                        .child(GpuiIcon::Trash2.render(14., tokens.text)),
                ),
        );
    }

    tray
}

fn copy_image(path: std::path::PathBuf, french: bool, cx: &mut Context<TesselGpuiRoot>) {
    cx.spawn(async move |root, cx| {
        let bytes = cx
            .background_executor()
            .spawn(async move {
                use std::io::Read as _;
                let mut bytes = Vec::new();
                std::fs::File::open(path)?
                    .take(8 * 1024 * 1024 + 1)
                    .read_to_end(&mut bytes)?;
                Ok::<_, std::io::Error>(bytes)
            })
            .await;
        let _ = root.update(cx, |root, cx| {
            if let Ok(bytes) = bytes
                && bytes.len() <= 8 * 1024 * 1024
                && bytes.starts_with(b"\x89PNG\r\n\x1a\n")
            {
                cx.write_to_clipboard(gpui::ClipboardItem::new_image(&gpui::Image::from_bytes(
                    gpui::ImageFormat::Png,
                    bytes,
                )));
            } else {
                root.app.gpui_report_error(if french {
                    "Impossible de copier l’image."
                } else {
                    "Could not copy the image."
                });
                cx.notify();
            }
        });
    })
    .detach();
}
