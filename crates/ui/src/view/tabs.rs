//! The tab viewport takes only the space left by the fixed toolbar actions.
use super::{CLOSE, Dialog, El, Paint, State, Tx, row};
use rune_kit::{ScrollBar, ScrollBarStyle};

const VIEWPORT: &str = "tabs";
const SELECTED: &str = "active-tab";

fn tab(s: &State, p: Paint, index: usize, selected: bool) -> El {
    let doc = &s.tabs[index];
    let name = doc.path.file_name().unwrap_or_default().to_string_lossy();
    let path = doc.path.clone();
    let menu_path = path.clone();
    let title = format!("{}{name}", if doc.dirty() { "• " } else { "" });
    let label = p
        .label(title.clone(), 13., if selected { 580. } else { 460. })
        .color(if selected { p.ink } else { p.ink.alpha(0.78) })
        .min_w(62.)
        .max_w(140.)
        .elide_middle();
    let select = row()
        .key(format!("tab-{index}"))
        .role("button")
        .label(title)
        .help(path.display().to_string())
        .focusable(true)
        .pl(10.)
        .pr(4.)
        .h(26.)
        .center_y()
        .child(label)
        .on_press(move |s: &mut State, tx: &mut Tx| {
            s.go(&path);
            tx.scroll_into_view_in(VIEWPORT, SELECTED);
        })
        .on_secondary_press(move |s: &mut State, pt, tx| {
            s.prompt_at(Dialog::Tab(menu_path.clone()), (pt.x, pt.y), tx);
        });
    let item = row()
        .key(format!("tab-row-{index}"))
        .h(28.)
        .pr(3.)
        .radius(8.)
        .center_y()
        .clip_rounded(8.)
        .hover_group()
        .fill(p.ink.alpha(if selected { 0.085 } else { 0. }))
        .hover(p.hover)
        .child(select)
        .child(
            p.tool(
                &format!("close-{index}"),
                &format!("{} {name}", p.lang.t("关闭", "Close")),
                &CLOSE,
                move |s, _| {
                    s.close(index);
                },
            )
            .size(20., 20.)
            .group_opacity(if selected { 1. } else { 0. }, 1.),
        );
    if selected {
        // Reveal only on selection, never on every repaint during manual scrolling.
        row()
            .key(format!("selection-{index}-{}", doc.path.display()))
            .child(item.key(SELECTED))
            .on_mount(|_: &mut State, tx| {
                tx.scroll_into_view_in(VIEWPORT, SELECTED);
                tx.live_only();
            })
    } else {
        item
    }
}

pub(super) fn strip(s: &State, p: Paint, active: usize) -> El {
    let track = ScrollBarStyle::native(p.ink.alpha(0.27), p.ink.alpha(0.48))
        .top()
        .inside()
        .always_visible()
        .webkit_parts(7., 2., 0.)
        .min_thumb(32.);
    let items = row()
        .key("tab-items")
        .center_y()
        .pt(4.)
        .gap(4.)
        .children((0..s.tabs.len()).map(|i| tab(s, p, i, i == active)));
    row()
        .key(VIEWPORT)
        .grow(1.)
        .shrink()
        .min_w(0.)
        .h(32.)
        .ml(4.)
        .mr(10.)
        .scroll_x()
        .scroll_x_wheel(true)
        .scroll_edge_fade(16.)
        .scroll_margin(16.)
        .on_layout_tx(|_: &mut State, _, tx| {
            tx.scroll_into_view_in(VIEWPORT, SELECTED);
            tx.live_only();
        })
        .child(items)
        .scroll_bar_styled(track)
}
