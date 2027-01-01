//! Visual editing keeps untouched table bytes, including separator alignment and CRLF.
use super::{Dialog, El, Paint, State, Tx, col, row, spacer};
use rune_kit::{Kit, Markdown, ScrollBar, ScrollBarStyle};
use std::ops::Range;

fn cells(line: &str, base: usize) -> Vec<Range<usize>> {
    let mut pipes = vec![];
    let mut escape = false;
    for (offset, c) in line.char_indices() {
        if c == '|' && !escape {
            pipes.push(offset);
        }
        escape = c == '\\' && !escape;
    }
    let mut start = 0;
    let mut ranges = vec![];
    for end in pipes.iter().copied().chain([line.len()]) {
        let raw = &line[start..end];
        if !(raw.trim().is_empty() && (start == 0 || end == line.len())) {
            let a = base + start + raw.len() - raw.trim_start().len();
            ranges.push(a..a + raw.trim().len());
        }
        start = end + 1;
    }
    ranges
}

pub(crate) fn escape_cell(text: &str) -> String {
    let mut out = String::new();
    let mut escaped = false;
    for c in text.chars() {
        if c == '|' && !escaped {
            out.push('\\');
        }
        out.push(c);
        escaped = c == '\\' && !escaped;
    }
    out
}

fn add_column(src: &str, header: &str) -> String {
    let mut result = String::new();
    for (i, line) in src.split_inclusive('\n').enumerate() {
        let body = line.trim_end_matches(['\r', '\n']);
        result.push_str(body);
        if !body.trim_end().ends_with('|') || body.trim_end().ends_with("\\|") {
            result.push_str(" |");
        }
        match i {
            0 => {
                result.push(' ');
                result.push_str(header);
                result.push_str(" |");
            }
            1 => result.push_str(" --- |"),
            _ => result.push_str("   |"),
        }
        result.push_str(&line[body.len()..]);
    }
    result
}

pub(super) fn grid(s: &State, index: usize, range: Range<usize>, p: Paint, kit: &Kit) -> El {
    let tab = &s.tabs[index];
    let source = &tab.source()[range.clone()];
    let revision = tab.edit.content_revision();
    let mut rows = col().w_full();
    let mut at = range.start;
    let mut count = 0;
    for (n, line) in source.split_inclusive('\n').enumerate() {
        let line_start = at;
        at += line.len();
        if n == 1 {
            continue;
        }
        let parts = cells(line.trim_end_matches(['\r', '\n']), line_start);
        if n == 0 {
            count = parts.len();
        }
        let mut band = row().key(format!("tr-{n}")).w_full();
        for (j, cell) in parts.into_iter().enumerate() {
            let text = &tab.source()[cell.clone()];
            let content = if text.is_empty() {
                p.label(" ", 14., 450.)
            } else {
                Markdown::new(text).build(kit)
            };
            band = band.child(
                col()
                    .key(format!("cell-{n}-{j}"))
                    .grow(1.)
                    .w(120.)
                    .min_w(120.)
                    .min_h(34.)
                    .fill(p.body.alpha(if n == 0 { 0.065 } else { 0. }))
                    .border(0.5, p.body.alpha(0.15))
                    .hover(p.accent.alpha(0.09))
                    .padding(8.)
                    .role("button")
                    .label(format!("{} {text}", p.lang.t("编辑单元格", "Edit cell")))
                    .child(content)
                    .on_press(move |s: &mut State, tx: &mut Tx| {
                        s.prompt(Dialog::Cell(index, revision, cell.clone()), tx);
                    }),
            );
        }
        rows = rows.child(band);
    }
    let end = range.end;
    let column = range.clone();
    let l = p.lang;
    let toolbar = row()
        .w_full()
        .center_y()
        .gap(4.)
        .child(
            p.button("add-row", l.t("＋ 行", "+ Row"), false, move |s, _| {
                let tab = &mut s.tabs[index];
                let line = format!("{}|{}", tab.newline(), "   |".repeat(count));
                tab.change(end..end, &line);
                tab.finish();
            }),
        )
        .child(p.button(
            "add-column",
            l.t("＋ 列", "+ Column"),
            false,
            move |s, _| {
                let header = s.lang().t("新列", "Column");
                let tab = &mut s.tabs[index];
                let updated = add_column(&tab.source()[column.clone()], header);
                tab.change(column.clone(), &updated);
                tab.finish();
            },
        ))
        .child(spacer())
        .child(p.button(
            "table-markdown",
            l.t("编辑源码", "Edit source"),
            false,
            move |s, tx| {
                s.tabs[index].activate(range.clone());
                tx.focus_when_shown("body", false);
            },
        ));
    col()
        .w_full()
        .gap(4.)
        .child(
            col()
                .scroll_x()
                .w_full()
                .child(rows)
                .scroll_bar_styled(ScrollBarStyle::native(p.muted, p.ink).horizontal().inside()),
        )
        .child(toolbar)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn escaped_pipes_and_alignment_survive() {
        let row = " | 甲\\|乙 |  | C | ";
        let spans = cells(row, 0);
        assert_eq!(
            spans.iter().map(|r| &row[r.clone()]).collect::<Vec<_>>(),
            ["甲\\|乙", "", "C"]
        );
        assert_eq!(escape_cell("一|二\\|三"), "一\\|二\\|三");
        assert_eq!(
            add_column("a | b\r\n:-- | --:\r\nx | y", "新列"),
            "a | b | 新列 |\r\n:-- | --: | --- |\r\nx | y |   |"
        );
    }
}
