use super::{
    Dialog, El, Mode, Paint, SCROLL, State, TextStyle, Tx, col, el,
    icons::{FONT_LARGER, FONT_SMALLER},
    row, spacer, text_input,
};
use crate::editor::{
    COMMANDS, Tab,
    index::{Block, Kind, Mark},
};
use crate::state::OutlineScroll;
use rune::{LineFill, Span};
use rune_kit::{Kit, Markdown, MarkdownStyle};
use std::collections::HashMap;

pub(super) fn input(tab: &Tab, p: Paint, i: usize, style: TextStyle) -> El {
    text_input(&tab.edit, style)
        .key("body")
        .label(p.lang.t("Markdown 正文", "Markdown body"))
        .w_full()
        .min_h(260.)
        .color(p.body)
        .placeholder(
            p.lang.t(
                "写下第一行，输入 / 插入内容…",
                "Start writing, or type / to insert…",
            ),
            p.body.alpha(0.45),
        )
        .caret(p.accent, p.accent.alpha(0.24))
        .return_inserts_newline(true)
        .reveal_caret_on_focus(true)
        .on_edit_opt(move |s: &mut State| s.tabs.get_mut(i).map(|t| &mut t.edit))
}

fn open_link(s: &mut State, index: usize, url: &str, tx: &mut Tx) {
    if url.starts_with("https://") || url.starts_with("http://") {
        if let Err(e) = tx.open_url(url) {
            s.message = e.to_string();
        }
    } else if let Some(parent) = s.tabs[index].path.parent() {
        let dest = parent.join(url.replace("%20", " "));
        if let Ok(path) = dest.canonicalize()
            && path.is_file()
            && path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("md") || e.eq_ignore_ascii_case("markdown"))
            && let Some(root) = s
                .libraries
                .iter()
                .find(|l| l.root.get(&s.tabs[index].path).is_some())
            && let Ok(base) = root.root.path.canonicalize()
            && let Ok(tail) = path.strip_prefix(base)
        {
            s.go(&root.root.path.join(tail));
        } else {
            s.message = s
                .lang()
                .t("无法打开此链接", "Unable to open this link")
                .into();
        }
    }
}

struct Page<'a> {
    state: &'a State,
    paint: Paint,
    index: usize,
    kit: Kit,
    style: MarkdownStyle,
    font: TextStyle,
}

impl Page<'_> {
    fn rendered(&self, block: &Block) -> El {
        let range = block.range.clone();
        if block.kind == Kind::Table && self.state.tabs[self.index].mode == Mode::Live {
            return col()
                .key(format!("block-{}", range.start))
                .w_full()
                .child(super::table::grid(
                    self.state, self.index, range, self.paint, &self.kit,
                ));
        }
        let s = self.state;
        let index = self.index;
        let p = self.paint;
        let tab = &s.tabs[index];
        let src = &tab.source()[range.clone()];
        let mut images = HashMap::new();
        if src.contains("![") {
            for url in easy_md_markdown::image_sources(src) {
                if let Some(image) = s.image(&tab.path, &url) {
                    images.insert(url, image);
                }
            }
        }
        let zoom = if images.is_empty() {
            HashMap::new()
        } else {
            tab.zoom.clone()
        };
        let mut md = Markdown::new(src)
            .style(self.style.clone())
            .images(move |url| images.get(url).cloned())
            .image_frame(move |el, frame| {
                let percent = zoom.get(frame.src).copied().unwrap_or(100);
                let width = frame.image.size().map_or(600, |[w, _]| w);
                super::media::picture(el, frame.src, width, percent, index, p)
            })
            .on_link_tx(move |s: &mut State, url, tx| open_link(s, index, url, tx));
        let start = range.start;
        let node = col().key(format!("block-{start}")).w_full();
        if tab.mode == Mode::Read {
            return node.child(md.selectable(true).build(&self.kit));
        }
        md = md.on_task(move |s: &mut State, _, offset, checked| {
            let at = start + offset + 1;
            let t = &mut s.tabs[index];
            if matches!(t.source().get(at..at + 1), Some(" " | "x" | "X" | "~")) {
                t.change(at..at + 1, if checked { "x" } else { " " });
            }
        });
        node.radius(7.)
            .hover(p.body.alpha(0.035))
            .child(md.build(&self.kit))
            .on_press(move |s: &mut State, tx: &mut Tx| {
                s.tabs[index].activate(range.clone());
                tx.focus_when_shown("body", false);
            })
    }

    fn live(&self, tab: &Tab, items: &[Block]) -> El {
        let p = self.paint;
        let i = self.index;
        let mut body = input(tab, p, i, self.font);
        let mut spans = vec![];
        let mut hidden = vec![];
        let mut replacements = vec![];
        let mut links = vec![];
        let mut fills = vec![];
        let caret = tab.edit.focus;
        for block in items {
            let r = &block.range;
            let current = (r.start..=r.end).contains(&caret);
            let preview = matches!(
                block.kind,
                Kind::Image | Kind::Table | Kind::Code | Kind::Math | Kind::Rich
            );
            if preview && !current {
                hidden.push(r.clone());
                body = body.line_widget_auto(r.start, self.rendered(block));
                continue;
            }
            let span = Span::new(r.start, r.end);
            if current {
                fills.push(LineFill::new(r.start, r.end).bg(p.accent.alpha(0.055)));
            } else if self.state.prefs.writing.focus_mode {
                spans.push(span.clone().color(p.body.alpha(0.36)));
            }
            match block.kind {
                Kind::Heading(n) => spans.push(
                    span.size(
                        p.size
                            * match n {
                                1 => 1.78,
                                2 => 1.42,
                                3 => 1.23,
                                _ => 1.06,
                            },
                    )
                    .weight(700.)
                    .color(p.doc_heading),
                ),
                Kind::Code => {
                    spans.push(span.mono().size(p.size * 0.92));
                    spans.extend(super::media::code_spans(tab, block, &self.kit, p.night));
                }
                Kind::Quote => spans.push(span.italic().color(p.body.alpha(0.75))),
                _ => {}
            }
            for (range, mark) in &block.marks {
                let absolute = r.start + range.start..r.start + range.end;
                let style = Span::new(absolute.start, absolute.end);
                match mark {
                    Mark::Hide if !current => hidden.push(absolute),
                    Mark::Replace(t) if !current => replacements.push((absolute, *t)),
                    Mark::Hide | Mark::Replace(_) => spans.push(style.color(p.body.alpha(0.48))),
                    Mark::Bold => spans.push(style.weight(700.)),
                    Mark::Italic => spans.push(style.italic()),
                    Mark::Code => spans.push(style.mono().bg(p.body.alpha(0.07), 1.)),
                    Mark::Link(url) => {
                        links.push((absolute, url.clone()));
                        spans.push(style.color(p.doc_accent).underline(p.doc_accent));
                    }
                }
            }
        }
        spans.extend(super::media::find_spans(self.state, tab, p));
        if tab.slash_range().is_some() {
            body = body.line_widget_auto(caret, commands(tab, p, i));
        }
        body.spans(spans)
            .line_fills(fills)
            .conceal(hidden)
            .replace_ranges(replacements)
            .on_input_press(move |s: &mut State, press, tx| {
                if press.mods().cmd
                    && let Some(at) = press.glyph_offset()
                    && let Some((_, url)) = links.iter().find(|(r, _)| r.contains(&at))
                {
                    open_link(s, i, url, tx);
                    return true;
                }
                false
            })
    }

    fn document(&self, tab: &Tab, items: &[Block], mut page: El) -> El {
        let i = self.index;
        if tab.editing {
            let mut field = if tab.mode == Mode::Source {
                super::media::source(self.state, tab, items, &self.kit, self.paint, i)
            } else {
                self.live(tab, items)
            };
            if self.state.prefs.writing.typewriter {
                let at = tab.edit.focus;
                field = field.line_widget(
                    at,
                    0.5,
                    el().key(format!("line-{at}"))
                        .h(0.5)
                        .on_mount(move |_: &mut State, tx| {
                            tx.scroll_center(format!("line-{at}"));
                            tx.live_only();
                        }),
                );
            }
            return page.child(field);
        }
        for item in items {
            page = page.child(self.rendered(item));
        }
        if tab.mode == Mode::Live {
            page = page.child(
                el().key("append")
                    .w_full()
                    .h(145.)
                    .label(self.paint.lang.t("继续写作", "Continue writing"))
                    .on_press(move |s: &mut State, tx: &mut Tx| {
                        let tab = &mut s.tabs[i];
                        let end = tab.source().len();
                        tab.activate(end..end);
                        tx.focus_when_shown("body", false);
                    }),
            );
        }
        page
    }
}

fn commands(tab: &Tab, p: Paint, i: usize) -> El {
    let mut choices = col()
        .key("slash-menu")
        .w(224.)
        .padding(7.)
        .radius(12.)
        .border(1., p.line)
        .fill(p.paper);
    for (n, (name, _)) in COMMANDS.iter().enumerate() {
        let label = if p.lang.is_en() {
            crate::editor::COMMAND_LABELS_EN
                .get(n)
                .copied()
                .unwrap_or(name)
        } else {
            name
        };
        choices = choices.child(
            p.button(
                &format!("command-{n}"),
                label,
                tab.slash == n,
                move |s, tx| {
                    s.tabs[i].command(n);
                    tx.focus_when_shown("body", false);
                },
            )
            .w_full()
            .h(26.),
        );
    }
    choices
}

use super::outline::{Heading, jump_to_heading, pinned_outline, popover};

#[allow(
    clippy::cast_precision_loss,
    clippy::too_many_arguments,
    reason = "Source offsets are used only for a visual minimap position."
)]
fn outline_rail(
    list: &[Heading],
    p: Paint,
    i: usize,
    width: f32,
    height: f32,
    source_len: usize,
    hover: bool,
    scroll: OutlineScroll,
) -> El {
    let rail_h = (height - 96.).clamp(240., 420.);
    let rail_top = ((height - rail_h) * 0.5).max(24.);
    let track_h = (rail_h - 42.).max(1.);
    let progress = if scroll.max > 0. {
        (scroll.offset / scroll.max).clamp(0., 1.)
    } else {
        0.
    };
    let total = source_len.max(1) as f32;
    let active = list
        .iter()
        .enumerate()
        .filter(|(_, (start, _, _, _))| (*start as f32 / total) <= progress)
        .map(|(n, _)| n)
        .next_back()
        .unwrap_or(0);
    let mark_width = |level: u8| match level {
        1 => 20.,
        2 => 15.,
        3 => 11.,
        _ => 8.,
    };
    let active_length = list
        .get(active)
        .map_or(8., |(_, level, _, _)| mark_width(*level));
    // Keep a stable visual interval between marks and center the complete
    // group in the rail instead of stretching it to the rail's full height.
    let count = list.len().saturating_sub(1) as f32;
    let fixed_gap = 15.;
    let mark_span = (count * fixed_gap).min(track_h);
    let mark_top = 21. + (track_h - mark_span) * 0.5;
    let mark_step = if count > 0. { mark_span / count } else { 0. };
    let active_y = mark_top + active as f32 * mark_step;
    let mut rail = el()
        .key("outline-rail")
        .absolute((width - 44.).max(4.), rail_top)
        .size(32., rail_h)
        .on_hover_change(|s: &mut State, inside, _| s.outline_hover = inside);
    rail = rail.child(
        el().key("outline-viewport")
            .absolute(32. - active_length, active_y - 0.25)
            .size(active_length, 2.5)
            .radius(1.25)
            .fill(p.accent),
    );
    let hover_color = p.body.alpha(if p.night { 0.56 } else { 0.46 });
    for (n, (start, level, _, _)) in list.iter().enumerate() {
        let start = *start;
        let end = list[n].2;
        let y = mark_top + n as f32 * mark_step;
        let length = mark_width(*level);
        let alpha = match (*level, p.night) {
            (1, true) => 0.36,
            (2, true) => 0.26,
            (_, true) => 0.19,
            (1, false) => 0.28,
            (2, false) => 0.21,
            (_, false) => 0.16,
        };
        let mark = el()
            .key(format!("outline-mark-{n}"))
            .absolute(32. - length, y)
            .size(length, 2.)
            .radius(1.)
            .fill(if n == active {
                p.paper.alpha(0.)
            } else {
                p.body.alpha(alpha)
            })
            .hover(if n == active { p.accent } else { hover_color })
            .on_press(move |s: &mut State, tx: &mut Tx| {
                jump_to_heading(s, tx, i, start, end);
            });
        rail = rail.child(mark);
    }
    if hover {
        rail = rail.child(popover(list, p, i, height, rail_top));
    }
    rail
}

#[allow(
    clippy::too_many_lines,
    reason = "Keep the editor shell and its responsive layout together."
)]
pub(super) fn editor(s: &State, p: Paint, index: usize, width: f32, height: f32) -> El {
    let tab = &s.tabs[index];
    let kit = Kit::neutral(p.night);
    let family = p.editor_family();
    let font = TextStyle::new(p.size, 410.)
        .family(family)
        .lh(p.size * p.line_height);
    let style = MarkdownStyle::from_kit(&kit)
        .body_font(font)
        .text(p.body)
        .link(p.doc_accent)
        .heading_font(
            1,
            TextStyle::new(p.size * 1.93, 720.)
                .family(family)
                .lh(p.size * 2.6),
        )
        .heading_font(
            2,
            TextStyle::new(p.size * 1.41, 660.)
                .family(family)
                .lh(p.size * 2.),
        );
    let doc = Page {
        state: s,
        paint: p,
        index,
        kit,
        style,
        font,
    };
    let pinned = s.outline && width >= 510.;
    let available = width - if pinned { 232. } else { 0. };
    let pad = if s.prefs.writing.typewriter && tab.editing {
        (height - 110.).max(0.) * 0.5
    } else {
        32.
    };
    let page = col()
        .key(format!("page-{}-{index}", tab.path.display()))
        .grow(1.)
        .min_w(0.)
        .h_full()
        .min_h(0.)
        .shrink()
        .radius(14.)
        .fill(p.page)
        .border(1., p.line)
        .clip_rounded(14.)
        .scroll(SCROLL)
        .on_scroll_offset_state({
            let path = tab.path.clone();
            move |state: &mut State, pos, _tx| {
                let next = OutlineScroll {
                    offset: pos.offset[1].max(0.),
                    max: pos.max[1].max(0.),
                    viewport: pos.viewport[1].max(0.),
                };
                if state.outline_scroll.get(&path).copied() != Some(next) {
                    state.outline_scroll.insert(path.clone(), next);
                }
            }
        })
        // The previous 756px cap made the central frame feel narrow on wide
        // windows. Keep a readable inset while allowing the editor to widen.
        .px(((available - p.max_width) * 0.5).max(32.))
        .pt(pad)
        .pb(pad.max(100.))
        .gap(14.);
    let parsed = tab.index();
    let heading_list = &parsed.headings;
    let mut section = row()
        .key("editor-section")
        .w_full()
        .grow(1.)
        .min_h(0.)
        .shrink();
    section = section.child(
        col()
            .key("editor-page-wrap")
            .grow(1.)
            .min_w(0.)
            .min_h(0.)
            .padding(4.)
            .child(doc.document(tab, &parsed.items, page)),
    );
    if pinned {
        section = section.child(pinned_outline(
            heading_list,
            p,
            index,
            (height - 38.).max(220.),
        ));
    }
    let l = p.lang;
    let mut footer = row()
        .key("editor-footer")
        .w_full()
        .h(30.)
        .px(14.)
        .gap(3.)
        .center_y()
        .child(
            p.button(
                "outline-toggle",
                l.t("大纲", "Outline"),
                pinned,
                |s, _| {
                    s.outline = !s.outline;
                    s.outline_hover = false;
                },
            )
            .h(26.),
        )
        .child(
            p.button(
                "focus-toggle",
                l.t("专注", "Focus"),
                s.prefs.writing.focus_mode,
                |s, _| {
                    s.prefs.writing.focus_mode = !s.prefs.writing.focus_mode;
                    s.persist();
                },
            )
            .h(26.),
        )
        .child(
            p.button(
                "typewriter",
                l.t("打字机", "Typewriter"),
                s.prefs.writing.typewriter,
                move |s, tx| {
                    s.prefs.writing.typewriter = !s.prefs.writing.typewriter;
                    if s.prefs.writing.typewriter && s.tabs[index].mode != Mode::Read {
                        s.tabs[index].editing = true;
                        tx.focus_when_shown("body", false);
                    }
                    s.persist();
                },
            )
            .h(26.),
        )
        .child(
            p.button(
                "doc-theme",
                &format!(
                    "{}{}",
                    l.t("主题：", "Theme: "),
                    l.doc_theme_label(s.prefs.paper)
                ),
                s.prefs.paper != 0,
                |s, tx| s.prompt(Dialog::DocTheme, tx),
            )
            .h(26.),
        )
        .child(
            p.tool(
                "font-smaller",
                l.t("减小字号", "Decrease font size"),
                &FONT_SMALLER,
                |s, _| {
                    s.adjust_font_size(-1);
                },
            )
            .size(26., 26.),
        )
        .child(
            p.tool(
                "font-larger",
                l.t("增大字号", "Increase font size"),
                &FONT_LARGER,
                |s, _| {
                    s.adjust_font_size(1);
                },
            )
            .size(26., 26.),
        )
        .child(spacer());
    let status = if tab.dirty() {
        l.t("未保存", "Unsaved")
    } else {
        l.t("已保存", "Saved")
    };
    let summary = if l.is_en() {
        format!("{status}  ·  {} chars  ·  UTF-8", parsed.characters)
    } else {
        format!("{status}  ·  {} 字  ·  UTF-8", parsed.characters)
    };
    footer = footer.child(
        p.label(summary, 12., 450.)
            .color(p.muted)
            .help(tab.path.display().to_string()),
    );
    let mut root = col()
        .key("editor-view")
        .w_full()
        .grow(1.)
        .shrink()
        .min_h(0.)
        .child(section)
        .child(footer);
    if !pinned && !heading_list.is_empty() {
        let scroll = s.outline_scroll.get(&tab.path).copied().unwrap_or_default();
        root = root.child(outline_rail(
            heading_list,
            p,
            index,
            width,
            (height - 34.).max(220.),
            tab.source().len(),
            s.outline_hover,
            scroll,
        ));
    }
    root
}
