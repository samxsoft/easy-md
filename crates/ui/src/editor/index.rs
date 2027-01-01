//! Per-document layout index. Non-structural typing reparses just one paragraph.
use easy_md_markdown::blocks;
use rune_markdown::{Event, Options, Parser, Tag};
use std::ops::Range;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Text,
    Heading(u8),
    List,
    Quote,
    Code,
    Table,
    Image,
    Math,
    Rich,
}

#[derive(Clone)]
pub enum Mark {
    Bold,
    Italic,
    Link(String),
    Code,
    Hide,
    Replace(&'static str),
}

pub struct Block {
    pub range: Range<usize>,
    pub kind: Kind,
    pub title: String,
    // Local byte offsets allow shifting later blocks without reparsing them.
    pub marks: Vec<(Range<usize>, Mark)>,
}

impl Block {
    fn parse(doc: &str, range: Range<usize>) -> Self {
        let src = &doc[range.clone()];
        let mut kind = Kind::Text;
        let mut title = String::new();
        let mut marks = vec![];
        let opts =
            Options::ENABLE_TABLES | Options::ENABLE_TASKLISTS | Options::ENABLE_STRIKETHROUGH;
        for (event, r) in Parser::new_ext(src, opts).into_offset_iter() {
            let value = &src[r.clone()];
            match event {
                Event::Start(Tag::Heading { level, .. }) if r.start == 0 => {
                    kind = Kind::Heading(level as u8);
                    let n = value.len() - value.trim_start_matches('#').trim_start().len();
                    if n > 0 {
                        marks.push((0..n, Mark::Hide));
                    }
                }
                Event::Start(Tag::CodeBlock(_)) if r.start == 0 => kind = Kind::Code,
                Event::Start(Tag::Table(_)) => kind = Kind::Table,
                Event::Start(Tag::BlockQuote(_)) => kind = Kind::Quote,
                Event::Start(Tag::List(_)) => kind = Kind::List,
                Event::Start(Tag::Image { .. }) => kind = Kind::Image,
                Event::Start(Tag::Item)
                    if ["- ", "+ ", "* "].iter().any(|m| value.starts_with(m)) =>
                {
                    marks.push((r.start..r.start + 1, Mark::Replace("•")));
                }
                Event::TaskListMarker(done) => {
                    marks.push((r, Mark::Replace(if done { "☑" } else { "☐" })));
                }
                Event::Start(Tag::Link { dest_url, .. }) => {
                    if value.starts_with('[')
                        && let Some(end) = value.rfind("](")
                    {
                        marks.push((r.start..r.start + 1, Mark::Hide));
                        marks.push((r.start + end..r.end, Mark::Hide));
                    }
                    marks.push((r, Mark::Link(dest_url.into_owned())));
                }
                Event::Start(Tag::Strong) => delimited(&mut marks, r, 2, Mark::Bold),
                Event::Start(Tag::Emphasis) => delimited(&mut marks, r, 1, Mark::Italic),
                Event::Code(t) => {
                    if matches!(kind, Kind::Heading(_)) {
                        title.push_str(&t);
                    }
                    let ticks = value.bytes().take_while(|b| *b == 96).count();
                    delimited(&mut marks, r, ticks, Mark::Code);
                }
                Event::Text(t) if matches!(kind, Kind::Heading(_)) => title.push_str(&t),
                Event::Rule => kind = Kind::Rich,
                _ => {}
            }
        }
        if kind == Kind::Text && src.contains('$') && src.matches('$').count() >= 2 {
            kind = Kind::Math;
        }
        Self {
            range,
            kind,
            title,
            marks,
        }
    }
}

fn delimited(marks: &mut Vec<(Range<usize>, Mark)>, r: Range<usize>, n: usize, mark: Mark) {
    if n > 0 && r.len() > 2 * n {
        marks.push((r.start..r.start + n, Mark::Hide));
        marks.push((r.end - n..r.end, Mark::Hide));
    }
    marks.push((r, mark));
}

pub type Heading = (usize, u8, usize, String);

#[derive(Default)]
pub struct Index {
    pub items: Vec<Block>,
    pub headings: Vec<Heading>,
    pub characters: usize,
    text: String,
    pub(super) revision: Option<u64>,
}

fn is_plain_inline_char(c: char) -> bool {
    !matches!(
        c,
        '\n' | '\r'
            | '#'
            | '>'
            | '*'
            | '_'
            | '`'
            | '~'
            | '['
            | ']'
            | '('
            | ')'
            | '!'
            | '|'
            | '$'
            | '\\'
            | '-'
            | '+'
            | '<'
    )
}

fn collect_headings(items: &[Block]) -> Vec<Heading> {
    items
        .iter()
        .filter_map(|b| match b.kind {
            Kind::Heading(level) => Some((b.range.start, level, b.range.end, b.title.clone())),
            _ => None,
        })
        .collect()
}

impl Index {
    pub fn update(&mut self, src: &str, revision: u64) {
        if self.revision == Some(revision) {
            return;
        }
        if !self.patch(src) {
            self.items = blocks(src)
                .into_iter()
                .map(|r| Block::parse(src, r))
                .collect();
            self.characters = src.chars().filter(|c| !c.is_whitespace()).count();
        }
        self.headings = collect_headings(&self.items);
        src.clone_into(&mut self.text);
        self.revision = Some(revision);
    }
    fn patch(&mut self, src: &str) -> bool {
        let old = &self.text;
        if old.is_empty() || src.is_empty() {
            return false;
        }
        let mut start = old
            .bytes()
            .zip(src.bytes())
            .take_while(|(a, b)| a == b)
            .count();
        while !old.is_char_boundary(start) || !src.is_char_boundary(start) {
            start -= 1;
        }
        let mut tail = old[start..]
            .bytes()
            .rev()
            .zip(src[start..].bytes().rev())
            .take_while(|(a, b)| a == b)
            .count();
        while !old.is_char_boundary(old.len() - tail) || !src.is_char_boundary(src.len() - tail) {
            tail -= 1;
        }
        let removed = &old[start..old.len() - tail];
        let added = &src[start..src.len() - tail];
        if !removed
            .chars()
            .chain(added.chars())
            .all(is_plain_inline_char)
        {
            return false;
        }
        let i = self.items.partition_point(|b| b.range.end < start);
        let Some(block) = self.items.get(i) else {
            return false;
        };
        if block.kind != Kind::Text
            || start <= block.range.start
            || old.len() - tail > block.range.end
            || old[block.range.start..start].ends_with('\n')
            || !old[block.range.clone()].starts_with(char::is_alphabetic)
        {
            return false;
        }
        let end = block.range.end - removed.len() + added.len();
        self.items[i] = Block::parse(src, block.range.start..end);
        for b in &mut self.items[i + 1..] {
            b.range = b.range.start - removed.len() + added.len()
                ..b.range.end - removed.len() + added.len();
        }
        let removed_non_ws = removed.chars().filter(|c| !c.is_whitespace()).count();
        let added_non_ws = added.chars().filter(|c| !c.is_whitespace()).count();
        self.characters = self.characters - removed_non_ws + added_non_ws;
        true
    }
}
