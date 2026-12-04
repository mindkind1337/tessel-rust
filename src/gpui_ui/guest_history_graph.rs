use super::{TesselGpuiRoot, theme::GpuiThemeTokens};
use crate::{
    app::gpui_bridge::GpuiAction,
    guest_git::{History, graph::Row},
    guest_task_board::Scope,
    share_panel::ShareGpuiAction,
};
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, PathBuilder,
    StatefulInteractiveElement, Styled, canvas, div, point, px,
};

pub(super) fn graph(row: &Row, background: gpui::Rgba) -> AnyElement {
    let row = row.clone();
    let width = row.geometry.width;
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let g = &row.geometry;
            let p = |xy: [f32; 2]| point(bounds.origin.x + px(xy[0]), bounds.origin.y + px(xy[1]));
            for path in &g.paths {
                for points in path.polylines() {
                    let color = gpui::rgb(path.color.rgb());
                    let mut pb = PathBuilder::stroke(px(1.0));
                    for (i, xy) in points.into_iter().enumerate() {
                        if i == 0 {
                            pb.move_to(p(xy));
                        } else {
                            pb.line_to(p(xy));
                        }
                    }
                    if let Ok(path) = pb.build() {
                        window.paint_path(path, color);
                    }
                }
            }
            let mut circle = |radius: f32, color: gpui::Rgba| {
                let mut pb = PathBuilder::fill();
                for i in 0..64 {
                    let t = std::f32::consts::TAU * i as f32 / 64.0;
                    let xy = [g.cx + radius * t.cos(), g.cy + radius * t.sin()];
                    if i == 0 {
                        pb.move_to(p(xy));
                    } else {
                        pb.line_to(p(xy));
                    }
                }
                pb.close();
                if let Ok(path) = pb.build() {
                    window.paint_path(path, color);
                }
            };
            let color = gpui::rgb(g.color.rgb());
            if row.head {
                circle(7.25, background);
                circle(5.75, color);
                circle(1.5, background);
            } else if g.merge {
                circle(4.5, color);
                circle(2.0, background);
            } else {
                circle(3.5, color);
            }
        },
    )
    .w(px(width))
    .h(px(24.0))
    .flex_shrink_0()
    .into_any_element()
}

pub(super) fn render(
    history: &History,
    index: usize,
    scope: Scope,
    selected: bool,
    french: bool,
    tokens: &GpuiThemeTokens,
    cx: &mut Context<TesselGpuiRoot>,
) -> AnyElement {
    let commit = &history.items[index];
    let hash = commit.id.clone();
    let refs = history.display_refs(commit);
    let background = if selected {
        tokens.accent_soft
    } else {
        tokens.surface
    };
    let mut row = div()
        .id(("guest-history-commit", index))
        .debug_selector(move || format!("guest-history-commit-{index}"))
        .flex()
        .items_center()
        .h(px(24.0))
        .gap(px(5.0))
        .bg(background)
        .text_color(tokens.text)
        .hover(|s| s.bg(tokens.surface_2))
        .on_click(cx.listener(move |root, _, _, cx| {
            root.dispatch_action(
                GpuiAction::Share(ShareGpuiAction::GuestGitSelect(scope, hash.clone())),
                cx,
            )
        }));
    if !commit.outside
        && let Some(g) = history.graph.get(index)
    {
        row = row.child(
            div()
                .debug_selector(move || format!("guest-history-graph-{index}"))
                .child(graph(g, background)),
        );
    }
    for reference in refs.iter().take(2) {
        row = row.child(
            div()
                .px(px(3.0))
                .rounded(px(3.0))
                .border_1()
                .border_color(tokens.border)
                .text_size(px(10.0))
                .child(reference.label(french)),
        );
    }
    if refs.len() > 2 {
        row = row.child(format!("+{}", refs.len() - 2));
    }
    row = row.child(div().flex_1().min_w_0().truncate().child(format!(
        "{}  {}",
        &commit.id[..7],
        commit.subject
    )));
    let mut block = div().flex().flex_col().child(row);
    if selected && refs.len() > 2 {
        block = block.child(
            div().text_color(tokens.text_dim).child(
                refs.iter()
                    .skip(2)
                    .map(|r| r.label(french))
                    .collect::<Vec<_>>()
                    .join(" · "),
            ),
        );
    }
    block.into_any_element()
}
