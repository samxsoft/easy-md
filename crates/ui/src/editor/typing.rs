use super::{Key, KeyEvent, Mode, Range, Tab};

pub const COMMANDS: &[(&str, &str)] = &[
    ("一级标题", "# "),
    ("二级标题", "## "),
    ("列表", "- "),
    ("待办", "- [ ] "),
    ("引用", "> "),
    ("代码", "```rust\n\n```"),
    ("表格", "| 列一 | 列二 |\n| --- | --- |\n| 内容 | 内容 |"),
    ("公式", "$$\nx^2 + y^2 = r^2\n$$"),
    (
        "流程图",
        "```mermaid\nflowchart LR\n  A[开始] --> B[完成]\n```",
    ),
];

pub const COMMAND_LABELS_EN: &[&str] = &[
    "Heading 1",
    "Heading 2",
    "Bullet List",
    "Task List",
    "Blockquote",
    "Code Block",
    "Table",
    "Math Block",
    "Flowchart",
];

impl Tab {
    pub fn newline(&self) -> &'static str {
        if self.source().contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        }
    }
    pub fn slash_range(&self) -> Option<Range<usize>> {
        let edit = &self.edit;
        if !self.editing
            || self.mode != Mode::Live
            || edit.is_composing()
            || edit.focus != edit.anchor
            || self.dismissed == Some((edit.content_revision(), edit.focus))
        {
            return None;
        }
        let prefix = &edit.text[..edit.focus];
        if !prefix.ends_with('/') || prefix.rsplit('\n').next()?.trim() != "/" {
            return None;
        }
        if self
            .index()
            .items
            .iter()
            .any(|b| b.kind == super::index::Kind::Code && b.range.contains(&(edit.focus - 1)))
        {
            return None;
        }
        Some(edit.focus - 1..edit.focus)
    }
    pub fn dismiss_slash(&mut self) {
        self.dismissed = Some((self.edit.content_revision(), self.edit.focus));
    }
    pub fn command(&mut self, index: usize) {
        if let Some(range) = self.slash_range() {
            let text = COMMANDS[index].1.replace('\n', self.newline());
            let pos = range.start;
            self.change(range, &text);
            if text.starts_with("```rust") {
                self.edit.set_caret(pos + 7 + self.newline().len());
            }
            self.slash = 0;
        }
    }
    pub fn key(&mut self, event: &KeyEvent) -> bool {
        if self.edit.is_composing() || self.mode == Mode::Read {
            return false;
        }
        if self.slash_range().is_some() {
            match event.key {
                Key::Up => self.slash = (self.slash + COMMANDS.len() - 1) % COMMANDS.len(),
                Key::Down => self.slash = (self.slash + 1) % COMMANDS.len(),
                Key::Enter | Key::Tab => self.command(self.slash),
                _ => return self.typing(event),
            }
            return true;
        }
        self.typing(event)
    }
    fn typing(&mut self, event: &KeyEvent) -> bool {
        let (a, b) = self.edit.range();

        let e = &mut self.edit;
        let (left, right) = match &event.key {
            Key::Command('z') => {
                if event.mods.shift {
                    e.redo();
                } else {
                    e.undo();
                }
                return true;
            }
            Key::Command('y') => {
                e.redo();
                return true;
            }
            Key::Command('b') => ("**", "**"),
            Key::Command('i') => ("*", "*"),
            Key::Text(t) => {
                if a == b
                    && matches!(
                        t.as_str(),
                        ")" | "]" | "}" | "\"" | "'" | "`" | "*" | "_" | "~"
                    )
                    && e.text[b..].starts_with(t.as_str())
                {
                    e.set_caret(b + t.len());
                    return true;
                }
                match t.as_str() {
                    "(" => ("(", ")"),
                    "[" => ("[", "]"),
                    "{" => ("{", "}"),
                    "\"" => ("\"", "\""),
                    "'" if !e.text[..a].ends_with(char::is_alphanumeric) => ("'", "'"),
                    "`" => ("`", "`"),
                    "*" | "_" | "~" if a != b => (t.as_str(), t.as_str()),
                    " " if a == b && e.text[..a].rsplit('\n').next() == Some("[]") => {
                        self.change(a - 2..a, "- [ ] ");
                        return true;
                    }
                    _ => return false,
                }
            }
            Key::Backspace
                if a == b
                    && a > 0
                    && b < e.text.len()
                    && matches!(
                        (e.text.as_bytes()[a - 1], e.text.as_bytes()[b]),
                        (b'(', b')')
                            | (b'[', b']')
                            | (b'{', b'}')
                            | (b'"', b'"')
                            | (b'\'', b'\'')
                            | (b'`', b'`')
                    ) =>
            {
                self.change(a - 1..b + 1, "");
                return true;
            }
            Key::Tab => {
                self.indent(event.mods.shift);
                return true;
            }
            Key::Enter if !event.mods.cmd && !event.mods.shift => {
                self.enter();
                return true;
            }
            _ => return false,
        };
        let text = format!("{left}{}{right}", e.selected());
        e.undo_group(|e| {
            e.insert(&text);
            e.set_selection(a + left.len(), b + left.len());
        });
        true
    }
    fn enter(&mut self) {
        let nl = self.newline();
        let e = &mut self.edit;
        let (a, b) = e.range();
        let line = e.text[..a].rsplit('\n').next().unwrap_or_default();
        let pad = &line[..line.len() - line.trim_start().len()];
        let start = line.trim_start();
        let mut marker = ["- [ ] ", "- [x] ", "- [X] ", "- ", "* ", "+ ", "> "]
            .into_iter()
            .find(|m| start.starts_with(m))
            .map(|m| (m.len(), m.replace("[x]", "[ ]").replace("[X]", "[ ]")));
        if marker.is_none()
            && let Some((number, _)) = start.split_once(". ")
            && let Ok(n) = number.parse::<u32>()
        {
            marker = Some((number.len() + 2, format!("{}. ", n.saturating_add(1))));
        }
        if let Some((len, m)) = marker {
            if start.len() == len
                && e.text[b..]
                    .chars()
                    .next()
                    .is_none_or(|c| matches!(c, '\n' | '\r'))
            {
                let first = a - line.len();
                self.change(first..b, "");
            } else {
                e.insert(&format!("{nl}{pad}{m}"));
            }
        } else {
            e.insert(&format!("{nl}{pad}"));
        }
    }
    fn indent(&mut self, back: bool) {
        let e = &self.edit;
        let (a, b) = e.range();
        let start = e.text[..a].rfind('\n').map_or(0, |p| p + 1);
        let end = if b > a && e.text[..b].ends_with('\n') {
            b
        } else {
            e.text[b..].find('\n').map_or(e.text.len(), |n| b + n)
        };
        let mut result = String::new();
        for line in e.text[start..end].split_inclusive('\n') {
            if back {
                let n = line.bytes().take(4).take_while(|b| *b == b' ').count();
                result.push_str(line.strip_prefix('\t').unwrap_or(&line[n..]));
            } else {
                result.push_str("    ");
                result.push_str(line);
            }
        }
        if result.is_empty() && start == end && !back {
            result.push_str("    ");
        }
        let caret = if result.len() >= end - start {
            a + result.len() - (end - start)
        } else {
            a.saturating_sub(end - start - result.len()).max(start)
        };
        self.change(start..end, &result);
        if a == b {
            self.edit.set_caret(caret);
        } else {
            self.edit.set_selection(start, start + result.len());
        }
    }
}
