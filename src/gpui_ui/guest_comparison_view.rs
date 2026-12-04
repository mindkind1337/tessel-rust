use super::{
    TesselGpuiRoot,
    theme::{GpuiThemeTokens, mono_font_family},
};
use crate::{app::gpui_bridge::GpuiAction, guest_git::ComparisonTab, share_panel::ShareGpuiAction};
use gpui::{prelude::*, *};

pub(super) fn render(
    tab: &ComparisonTab,
    side: bool,
    french: bool,
    width: f32,
    tokens: &GpuiThemeTokens,
    cx: &mut Context<TesselGpuiRoot>,
) -> AnyElement {
    let result = tab.result.clone();
    let mut body = div()
        .id("guest-comparison-workspace")
        .debug_selector(|| "guest-comparison-workspace".into())
        .size_full()
        .flex()
        .flex_col()
        .min_h_0()
        .gap(px(6.))
        .child(tab.key.title());
    if result.binary {
        return body
            .child(if french {
                "Fichier binaire"
            } else {
                "Binary file"
            })
            .into_any_element();
    }
    body = body.child(
        div()
            .id("guest-comparison-layout")
            .debug_selector(|| "guest-comparison-layout".into())
            .cursor_pointer()
            .px(px(8.))
            .py(px(4.))
            .bg(tokens.surface_2)
            .child(if side {
                if french {
                    "Vue unifiée"
                } else {
                    "Unified view"
                }
            } else if french {
                "Côte à côte"
            } else {
                "Side by side"
            })
            .on_click(cx.listener(|root, _, _, cx| {
                root.dispatch(
                    GpuiAction::Share(ShareGpuiAction::GuestGitToggleComparisonLayout),
                    cx,
                )
            })),
    );
    if side && let Some(aligned) = &result.aligned {
        let widths = aligned
            .columns
            .map(|n| (n as f32 * 8. + 72.).max((width / 2. - 12.).max(120.)));
        let count = aligned.line_count();
        let palette = *tokens;
        let header = div()
            .flex()
            .child(div().w(px(widths[0])).flex_shrink_0().child(if french {
                "Avant"
            } else {
                "Before"
            }))
            .child(div().w(px(widths[1])).flex_shrink_0().child(if french {
                "Après"
            } else {
                "After"
            }));
        let mut scroll = div()
            .id("guest-comparison-split")
            .debug_selector(|| "guest-comparison-split".into())
            .overflow_x_scroll()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(header);
        if count > 0 {
            scroll = scroll.child(
                uniform_list(
                    "guest-comparison-split-lines",
                    count,
                    cx.processor(move |_, rows: std::ops::Range<usize>, _, _| {
                        let aligned = result.aligned.as_ref().unwrap();
                        rows.map(|i| {
                            let line = aligned.line(i);
                            let mut row = div()
                                .flex()
                                .h(px(20.))
                                .font_family(mono_font_family())
                                .text_size(px(12.));
                            for (index, cell) in [line.old, line.new].into_iter().enumerate() {
                                let color = if line.changed && cell.is_some() {
                                    if index == 0 {
                                        palette.danger
                                    } else {
                                        palette.ok_green
                                    }
                                } else {
                                    palette.text
                                };
                                let text = cell.map_or_else(String::new, |(n, text)| {
                                    format!("{n:>5}  {}", text.replace('\t', "    "))
                                });
                                row = row.child(
                                    div()
                                        .w(px(widths[index]))
                                        .flex_shrink_0()
                                        .whitespace_nowrap()
                                        .overflow_hidden()
                                        .text_color(color)
                                        .child(text),
                                );
                            }
                            row
                        })
                        .collect::<Vec<_>>()
                    }),
                )
                .w(px(widths[0] + widths[1]))
                .flex_1()
                .min_h_0(),
            );
        }
        return body.child(scroll).into_any_element();
    }
    if result.patch.line_count() == 0 {
        return body
            .child(if french {
                "Contenu identique"
            } else {
                "Identical content"
            })
            .into_any_element();
    }
    body.child(
        uniform_list(
            "guest-comparison-workspace-lines",
            result.patch.line_count(),
            cx.processor(move |_, rows: std::ops::Range<usize>, _, _| {
                rows.map(|i| {
                    div()
                        .font_family(mono_font_family())
                        .child(result.patch.line(i).to_owned())
                })
                .collect::<Vec<_>>()
            }),
        )
        .flex_1()
        .min_h_0(),
    )
    .into_any_element()
}
