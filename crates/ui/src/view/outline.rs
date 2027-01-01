//! Outline panel and floating outline controls.

use super::icons::PIN;
use super::{Color, El, Paint, SCROLL, State, Tx, col, row, spacer};
pub(super) use crate::editor::index::Heading;

pub(super) fn jump_to_heading(s: &mut State, tx: &mut Tx, i: usize, start: usize, end: usize) {
    let tab = &mut s.tabs[i];
    if tab.editing {
        tab.edit.set_caret(end);
        tx.focus_when_shown("body", false);
    } else {
        tx.scroll_center(format!("block-{start}"));
    }
}

fn outline_list(list: &[Heading], p: Paint, i: usize, pinned: bool) -> El {
    let mut tree = col()
        .key(if pinned {
            "outline-panel-list"
        } else {
            "outline-popover-list"
        })
        .w_full()
        .grow(1.)
        .min_h(0.)
        .scroll(SCROLL)
        .gap(3.);
    for (n, (_, level, end, title)) in list.iter().enumerate() {
        let start = list[n].0;
        let end = *end;
        let title = if title.is_empty() {
            p.lang.t("未命名章节", "Untitled section").to_owned()
        } else {
            title.clone()
        };
        tree = tree.child(
            row()
                .key(format!("heading-{n}"))
                .w_full()
                .h(30.)
                .radius(8.)
                .pl(8. + f32::from(level.saturating_sub(1)) * 14.)
                .hover(p.hover)
                .center_y()
                .child(
                    p.label(&title, 13., if *level == 1 { 620. } else { 500. })
                        .min_w(0.)
                        .shrink()
                        .help_when_truncated(title),
                )
                .on_press(move |s: &mut State, tx: &mut Tx| {
                    jump_to_heading(s, tx, i, start, end);
                }),
        );
    }
    if list.is_empty() {
        tree = tree.child(
            p.label(p.lang.t("暂无标题", "No headings"), 13., 450.)
                .color(p.muted),
        );
    }
    tree
}

fn outline_header(p: Paint, pinned: bool) -> El {
    row()
        .w_full()
        .h(32.)
        .center_y()
        .child(p.label(p.lang.t("大纲", "Outline"), 16., 680.))
        .child(spacer())
        .child(p.tool(
            "outline-pin",
            if pinned {
                p.lang.t("取消钉住大纲", "Unpin outline")
            } else {
                p.lang.t("钉住大纲", "Pin outline")
            },
            &PIN,
            |s, _| {
                s.outline = !s.outline;
                s.outline_hover = false;
            },
        ))
}

pub(super) fn pinned_outline(list: &[Heading], p: Paint, i: usize, height: f32) -> El {
    col()
        .key("outline-panel")
        .w(232.)
        .h(height)
        .shrink()
        .mt(4.)
        // Match the editor column's 4px inset on the right so the left and
        // right gutters around the pinned panel have the same width.
        .mr(4.)
        .padding(14.)
        .gap(8.)
        .radius(14.)
        .border(1., p.line)
        .fill(p.paper.alpha(0.96))
        .clip_rounded(14.)
        .child(outline_header(p, true))
        .child(outline_list(list, p, i, true))
}

pub(super) fn popover(list: &[Heading], p: Paint, i: usize, height: f32, rail_top: f32) -> El {
    let count = u16::try_from(list.len()).unwrap_or(u16::MAX);
    let card_h = (f32::from(count) * 38. + 104.)
        .clamp(260., 720.)
        .min((height - 48.).max(260.));
    // Position relative to the complete editor height, rather than the rail,
    // so the floating outline stays vertically centered even when its dynamic
    // height grows beyond the rail itself.
    let card_top = (height - card_h) * 0.5 - rail_top;
    col()
        .key("outline-popover")
        .absolute(-322., card_top)
        .size(320., card_h)
        .padding(18.)
        .gap(10.)
        .radius(17.)
        .border(1., p.line)
        .shadow(8., 24., Color::BLACK.alpha(0.22))
        .fill(p.paper.alpha(0.98))
        .on_hover_change(|s: &mut State, inside, _| s.outline_hover = inside)
        .child(outline_header(p, false))
        .child(outline_list(list, p, i, false))
}
