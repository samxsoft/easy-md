use super::{El, Paint, State, TextStyle, col, row, spacer};
use crate::editor::{
    Tab,
    index::{Block, Kind},
};
use rune::Span;
use rune_kit::{
    Kit,
    syntax::{Highlighter, SyntaxTheme},
};

pub(super) fn code_spans(tab: &Tab, block: &Block, kit: &Kit, night: bool) -> Vec<Span> {
    tab.cached_code_spans(block, night, || {
        let src = &tab.source()[block.range.clone()];
        let Some((opening, rest)) = src.split_once('\n') else {
            return vec![];
        };
        let lang = opening
            .trim()
            .trim_start_matches(['~', '`'])
            .split_whitespace()
            .next();
        let code = rest
            .rsplit_once('\n')
            .filter(|(_, last)| {
                last.trim_start().starts_with("```") || last.trim_start().starts_with("~~~")
            })
            .map_or(rest, |(body, _)| body);
        let pieces = Highlighter::builtin().highlight(lang, code);
        SyntaxTheme::from_kit(kit).spans(&pieces, block.range.start + opening.len() + 1)
    })
}

pub(super) fn find_spans(s: &State, tab: &Tab, p: Paint) -> Vec<Span> {
    if !s.searching || s.query.text.is_empty() {
        return vec![];
    }
    let start = tab.edit.anchor.min(tab.edit.focus);
    let end = tab.edit.anchor.max(tab.edit.focus);
    tab.find_matches(&s.query.text, s.search_options())
        .into_iter()
        .map(|range| {
            let active = range.start == start && range.end == end;
            Span::new(range.start, range.end)
                .bg(p.accent.alpha(if active { 0.44 } else { 0.20 }), 2.)
        })
        .collect()
}

pub(super) fn source(s: &State, tab: &Tab, items: &[Block], kit: &Kit, p: Paint, i: usize) -> El {
    let mut spans: Vec<_> = items
        .iter()
        .filter(|b| b.kind == Kind::Code)
        .flat_map(|b| code_spans(tab, b, kit, p.night))
        .collect();
    spans.extend(find_spans(s, tab, p));
    let size = (p.size - 2.).max(12.);
    super::writing::input(tab, p, i, TextStyle::new(size, 410.).mono().lh(size * 1.6)).spans(spans)
}

#[allow(
    clippy::cast_precision_loss,
    reason = "Image pixel sizes are converted to Rune layout points."
)]
pub(super) fn picture(el: El, src: &str, width: u32, zoom: u16, index: usize, p: Paint) -> El {
    let mut tools = row().w_full().center_y().child(spacer());
    for (key, title, next) in [
        ("smaller", "−", zoom.saturating_sub(25).max(25)),
        ("natural", &*format!("{zoom}%"), 100),
        ("larger", "＋", (zoom + 25).min(300)),
    ] {
        let url = src.to_owned();
        tools = tools.child(
            p.button(key, title, false, move |s, _| {
                s.tabs[index].zoom.insert(url.clone(), next);
            })
            .h(24.),
        );
    }
    col()
        .w_full()
        .hover_group()
        .child(el.max_w(width as f32 * f32::from(zoom) / 100.))
        .child(tools.group_opacity(0.3, 1.))
}
