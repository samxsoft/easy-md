//! Markdown parsing and rendering primitives.
//!
//! The first implementation intentionally keeps the AST small and source
//! mapped. It can be replaced by a full `CommonMark` parser later without
//! changing the editor session or UI contracts.

use std::fmt::Write as _;
mod notes;
pub use notes::{Cover, blocks, cover, image_sources};

/// A byte range in the original Markdown source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceRange {
    /// Inclusive start byte.
    pub start: usize,
    /// Exclusive end byte.
    pub end: usize,
}

/// Inline Markdown node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inline {
    /// Source range of the inline syntax.
    pub range: SourceRange,
    /// Parsed inline kind.
    pub kind: InlineKind,
}

/// Supported inline constructs.
#[allow(missing_docs)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InlineKind {
    /// Plain text.
    Text(String),
    /// Strong emphasis.
    Strong(String),
    /// Emphasis.
    Emphasis(String),
    /// Inline code.
    Code(String),
    /// Hyperlink with label and destination.
    Link { label: String, destination: String },
    /// Image with alt text and source.
    Image { alt: String, source: String },
}

/// A list item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListItem {
    /// Source range of the item.
    pub range: SourceRange,
    /// Optional task checkbox state.
    pub checked: Option<bool>,
    /// Item text without the list marker.
    pub text: String,
    /// Parsed inline content.
    pub inlines: Vec<Inline>,
}

/// Block-level Markdown node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    /// Source range of the block.
    pub range: SourceRange,
    /// Parsed block kind.
    pub kind: BlockKind,
}

/// Supported block constructs.
#[allow(missing_docs)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockKind {
    /// Heading with a level from 1 to 6.
    Heading {
        level: u8,
        text: String,
        inlines: Vec<Inline>,
    },
    /// Paragraph text.
    Paragraph { text: String, inlines: Vec<Inline> },
    /// Ordered or unordered list.
    List { ordered: bool, items: Vec<ListItem> },
    /// Block quote text.
    BlockQuote { text: String, inlines: Vec<Inline> },
    /// Fenced code block.
    CodeBlock {
        language: Option<String>,
        code: String,
    },
    /// Horizontal rule.
    HorizontalRule,
    /// Table with header and body rows.
    Table {
        headers: Vec<String>,
        rows: Vec<Vec<String>>,
    },
}

/// Parsed Markdown document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    /// Original source text.
    pub source: String,
    /// Source-mapped blocks.
    pub blocks: Vec<Block>,
}

impl Document {
    /// Parses a Markdown source into a source-mapped AST.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "Each match arm handles a distinct legacy HTML block."
    )]
    pub fn parse(source: impl Into<String>) -> Self {
        let source = source.into();
        let lines = source_lines(&source);
        let mut blocks = Vec::new();
        let mut index = 0;
        while index < lines.len() {
            let line = &lines[index];
            if line.text.trim().is_empty() {
                index += 1;
                continue;
            }

            if let Some((fence, language)) = fence_start(&line.text) {
                let start = line.start;
                let mut code = String::new();
                index += 1;
                while index < lines.len() && !lines[index].text.trim_start().starts_with(fence) {
                    if !code.is_empty() {
                        code.push('\n');
                    }
                    code.push_str(&lines[index].text);
                    index += 1;
                }
                let end = lines.get(index).map_or(source.len(), |closing| closing.end);
                if index < lines.len() {
                    index += 1;
                }
                blocks.push(Block {
                    range: SourceRange { start, end },
                    kind: BlockKind::CodeBlock { language, code },
                });
                continue;
            }

            if let Some((level, text)) = heading(&line.text) {
                blocks.push(Block {
                    range: SourceRange {
                        start: line.start,
                        end: line.end,
                    },
                    kind: BlockKind::Heading {
                        level,
                        inlines: parse_inlines(
                            &text,
                            line.start + line.text.find(&text).unwrap_or(0),
                        ),
                        text,
                    },
                });
                index += 1;
                continue;
            }

            if is_horizontal_rule(&line.text) {
                blocks.push(Block {
                    range: SourceRange {
                        start: line.start,
                        end: line.end,
                    },
                    kind: BlockKind::HorizontalRule,
                });
                index += 1;
                continue;
            }

            if line.text.trim_start().starts_with('>') {
                let start = line.start;
                let mut text = String::new();
                let mut end = line.end;
                while index < lines.len() && lines[index].text.trim_start().starts_with('>') {
                    let value = lines[index]
                        .text
                        .trim_start()
                        .trim_start_matches('>')
                        .trim_start();
                    if !text.is_empty() {
                        text.push('\n');
                    }
                    text.push_str(value);
                    end = lines[index].end;
                    index += 1;
                }
                blocks.push(Block {
                    range: SourceRange { start, end },
                    kind: BlockKind::BlockQuote {
                        inlines: parse_inlines(&text, start),
                        text,
                    },
                });
                continue;
            }

            if let Some((ordered, _item)) = list_item(&line.text) {
                let start = line.start;
                let mut items = Vec::new();
                let mut end = line.end;
                while index < lines.len() {
                    let current = &lines[index];
                    let Some((current_ordered, item)) = list_item(&current.text) else {
                        break;
                    };
                    if current_ordered != ordered {
                        break;
                    }
                    let text_offset = current.text.find(&item.1).unwrap_or(0);
                    let item_range = SourceRange {
                        start: current.start,
                        end: current.end,
                    };
                    items.push(ListItem {
                        range: item_range,
                        checked: item.0,
                        inlines: parse_inlines(&item.1, current.start + text_offset),
                        text: item.1,
                    });
                    end = current.end;
                    index += 1;
                }
                blocks.push(Block {
                    range: SourceRange { start, end },
                    kind: BlockKind::List { ordered, items },
                });
                continue;
            }

            if index + 1 < lines.len()
                && line.text.contains('|')
                && is_table_separator(&lines[index + 1].text)
            {
                let start = line.start;
                let headers = split_table_row(&line.text);
                index += 2;
                let mut rows = Vec::new();
                let mut end = lines[index - 1].end;
                while index < lines.len()
                    && lines[index].text.contains('|')
                    && !lines[index].text.trim().is_empty()
                {
                    rows.push(split_table_row(&lines[index].text));
                    end = lines[index].end;
                    index += 1;
                }
                blocks.push(Block {
                    range: SourceRange { start, end },
                    kind: BlockKind::Table { headers, rows },
                });
                continue;
            }

            let start = line.start;
            let mut text = line.text.clone();
            let mut end = line.end;
            index += 1;
            while index < lines.len()
                && !lines[index].text.trim().is_empty()
                && !starts_block(&lines[index].text)
            {
                text.push('\n');
                text.push_str(&lines[index].text);
                end = lines[index].end;
                index += 1;
            }
            let inlines = parse_inlines(&text, start);
            blocks.push(Block {
                range: SourceRange { start, end },
                kind: BlockKind::Paragraph { text, inlines },
            });
        }
        Self { source, blocks }
    }

    /// Renders the document to safe, standalone HTML fragments.
    #[must_use]
    pub fn render_html(&self) -> String {
        let mut html = String::new();
        for block in &self.blocks {
            match &block.kind {
                BlockKind::Heading { level, inlines, .. } => {
                    let _ = writeln!(html, "<h{level}>{}</h{level}>", render_inlines(inlines));
                }
                BlockKind::Paragraph { inlines, .. } => {
                    let _ = writeln!(html, "<p>{}</p>", render_inlines(inlines));
                }
                BlockKind::BlockQuote { inlines, .. } => {
                    let _ = writeln!(html, "<blockquote>{}</blockquote>", render_inlines(inlines));
                }
                BlockKind::HorizontalRule => html.push_str("<hr>\n"),
                BlockKind::CodeBlock { language, code } => {
                    let class = language.as_ref().map_or(String::new(), |value| {
                        format!(" class=\"language-{}\"", escape_html(value))
                    });
                    let _ = writeln!(html, "<pre><code{class}>{}</code></pre>", escape_html(code));
                }
                BlockKind::List { ordered, items } => {
                    let tag = if *ordered { "ol" } else { "ul" };
                    let _ = writeln!(html, "<{tag}>");
                    for item in items {
                        let checkbox = item.checked.map_or(String::new(), |checked| {
                            format!(
                                "<input type=\"checkbox\"{} disabled> ",
                                if checked { " checked" } else { "" }
                            )
                        });
                        let _ = writeln!(
                            html,
                            "<li>{}{}</li>",
                            checkbox,
                            render_inlines(&item.inlines)
                        );
                    }
                    let _ = writeln!(html, "</{tag}>");
                }
                BlockKind::Table { headers, rows } => {
                    html.push_str("<table><thead><tr>");
                    for cell in headers {
                        let _ = write!(html, "<th>{}</th>", escape_html(cell));
                    }
                    html.push_str("</tr></thead><tbody>\n");
                    for row in rows {
                        html.push_str("<tr>");
                        for cell in row {
                            let _ = write!(html, "<td>{}</td>", escape_html(cell));
                        }
                        html.push_str("</tr>\n");
                    }
                    html.push_str("</tbody></table>\n");
                }
            }
        }
        html
    }
}

#[derive(Debug, Clone)]
struct SourceLine {
    start: usize,
    end: usize,
    text: String,
}

fn source_lines(source: &str) -> Vec<SourceLine> {
    let mut result = Vec::new();
    let mut start = 0;
    for segment in source.split_inclusive('\n') {
        let raw_end = start + segment.len();
        let text = segment.trim_end_matches(['\r', '\n']).to_owned();
        result.push(SourceLine {
            start,
            end: start + text.len(),
            text,
        });
        start = raw_end;
    }
    if source.is_empty() || !source.ends_with('\n') {
        if source.is_empty() {
            result.clear();
        } else if start == 0 {
            result.push(SourceLine {
                start: 0,
                end: source.len(),
                text: source.to_owned(),
            });
        }
    }
    result
}

fn heading(line: &str) -> Option<(u8, String)> {
    let hashes = line
        .chars()
        .take_while(|character| *character == '#')
        .count();
    if (1..=6).contains(&hashes) && line.chars().nth(hashes).is_some_and(char::is_whitespace) {
        Some((u8::try_from(hashes).ok()?, line[hashes..].trim().to_owned()))
    } else {
        None
    }
}

fn fence_start(line: &str) -> Option<(&'static str, Option<String>)> {
    let trimmed = line.trim_start();
    ["```", "~~~"].into_iter().find_map(|marker| {
        trimmed
            .strip_prefix(marker)
            .map(|rest| (marker, non_empty(rest.trim())))
    })
}

fn non_empty(value: &str) -> Option<String> {
    (!value.is_empty()).then(|| value.to_owned())
}

fn is_horizontal_rule(line: &str) -> bool {
    let compact = line.replace(' ', "");
    compact.len() >= 3
        && (compact.chars().all(|character| character == '-')
            || compact.chars().all(|character| character == '*')
            || compact.chars().all(|character| character == '_'))
}

fn list_item(line: &str) -> Option<(bool, (Option<bool>, String))> {
    let trimmed = line.trim_start();
    let (ordered, rest) = if let Some(body) = trimmed.strip_prefix(['-', '*', '+']) {
        (false, body)
    } else {
        let (digits, body) = trimmed.split_once('.')?;
        if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        (true, body)
    };
    let body = rest.strip_prefix(' ')?.trim_start();
    let (state, text) = if let Some(t) = body.strip_prefix("[ ]") {
        (Some(false), t)
    } else if let Some(t) = body
        .strip_prefix("[x]")
        .or_else(|| body.strip_prefix("[X]"))
    {
        (Some(true), t)
    } else {
        (None, body)
    };
    Some((ordered, (state, text.trim_start().to_owned())))
}

fn is_table_separator(line: &str) -> bool {
    line.split('|')
        .filter(|cell| !cell.trim().is_empty())
        .all(|cell| {
            cell.trim()
                .chars()
                .all(|character| character == '-' || character == ':')
                && cell.trim().len() >= 3
        })
}

fn split_table_row(line: &str) -> Vec<String> {
    line.trim()
        .trim_matches('|')
        .split('|')
        .map(|cell| cell.trim().to_owned())
        .collect()
}

fn starts_block(line: &str) -> bool {
    heading(line).is_some()
        || fence_start(line).is_some()
        || is_horizontal_rule(line)
        || line.trim_start().starts_with('>')
        || list_item(line).is_some()
}

fn parse_inlines(text: &str, offset: usize) -> Vec<Inline> {
    let mut result = Vec::new();
    let mut cursor = 0;
    while cursor < text.len() {
        let rest = &text[cursor..];
        let next_marker = rest.find(['!', '[', '*', '`']).unwrap_or(rest.len());
        if next_marker > 0 {
            result.push(Inline {
                range: SourceRange {
                    start: offset + cursor,
                    end: offset + cursor + next_marker,
                },
                kind: InlineKind::Text(rest[..next_marker].to_owned()),
            });
            cursor += next_marker;
            continue;
        }
        if let Some(code) = rest.strip_prefix('`')
            && let Some(end) = code.find('`').map(|value| value + 1)
        {
            result.push(Inline {
                range: SourceRange {
                    start: offset + cursor,
                    end: offset + cursor + end + 1,
                },
                kind: InlineKind::Code(rest[1..end].to_owned()),
            });
            cursor += end + 1;
            continue;
        }
        if rest.starts_with("![") || rest.starts_with('[') {
            let image = rest.starts_with("![");
            let label_start = if image { 2 } else { 1 };
            if let Some(label_end) = rest[label_start..]
                .find("](")
                .map(|value| value + label_start)
                && let Some(dest_end) = rest[label_end + 2..]
                    .find(')')
                    .map(|value| value + label_end + 2)
            {
                let kind = if image {
                    InlineKind::Image {
                        alt: rest[label_start..label_end].to_owned(),
                        source: rest[label_end + 2..dest_end].to_owned(),
                    }
                } else {
                    InlineKind::Link {
                        label: rest[label_start..label_end].to_owned(),
                        destination: rest[label_end + 2..dest_end].to_owned(),
                    }
                };
                result.push(Inline {
                    range: SourceRange {
                        start: offset + cursor,
                        end: offset + cursor + dest_end + 1,
                    },
                    kind,
                });
                cursor += dest_end + 1;
                continue;
            }
        }
        if rest.starts_with("**") || rest.starts_with('*') {
            let marker = if rest.starts_with("**") { "**" } else { "*" };
            if let Some(end) = rest[marker.len()..]
                .find(marker)
                .map(|value| value + marker.len())
            {
                let kind = if marker == "**" {
                    InlineKind::Strong(rest[marker.len()..end].to_owned())
                } else {
                    InlineKind::Emphasis(rest[marker.len()..end].to_owned())
                };
                result.push(Inline {
                    range: SourceRange {
                        start: offset + cursor,
                        end: offset + cursor + end + marker.len(),
                    },
                    kind,
                });
                cursor += end + marker.len();
                continue;
            }
        }
        let next = rest
            .char_indices()
            .nth(1)
            .map_or(rest.len(), |(index, _)| index);
        result.push(Inline {
            range: SourceRange {
                start: offset + cursor,
                end: offset + cursor + next,
            },
            kind: InlineKind::Text(rest[..next].to_owned()),
        });
        cursor += next;
    }
    result
}

fn render_inlines(inlines: &[Inline]) -> String {
    let mut output = String::new();
    for inline in inlines {
        match &inline.kind {
            InlineKind::Text(value) => output.push_str(&escape_html(value)),
            InlineKind::Strong(value) => {
                let _ = write!(output, "<strong>{}</strong>", escape_html(value));
            }
            InlineKind::Emphasis(value) => {
                let _ = write!(output, "<em>{}</em>", escape_html(value));
            }
            InlineKind::Code(value) => {
                let _ = write!(output, "<code>{}</code>", escape_html(value));
            }
            InlineKind::Link { label, destination } => {
                let _ = write!(
                    output,
                    "<a href=\"{}\">{}</a>",
                    safe_url(destination),
                    escape_html(label)
                );
            }
            InlineKind::Image { alt, source } => {
                let _ = write!(
                    output,
                    "<img alt=\"{}\" src=\"{}\">",
                    escape_html(alt),
                    safe_url(source)
                );
            }
        }
    }
    output
}

fn safe_url(value: &str) -> String {
    let url = value.trim();
    if url.chars().any(char::is_control)
        || url
            .split_once(':')
            .is_some_and(|(scheme, _)| !matches!(scheme, "http" | "https" | "mailto"))
    {
        String::new()
    } else {
        escape_html(url)
    }
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::{BlockKind, Document, InlineKind};

    #[test]
    fn parses_common_blocks_and_source_ranges() {
        let document =
            Document::parse("# 标题\n\n- [x] 完成\n- 待办\n\n```rust\nlet x = 1;\n```\n");
        assert_eq!(document.blocks.len(), 3);
        assert!(matches!(
            document.blocks[0].kind,
            BlockKind::Heading { level: 1, .. }
        ));
        assert!(matches!(document.blocks[1].kind, BlockKind::List { .. }));
        assert!(matches!(
            document.blocks[2].kind,
            BlockKind::CodeBlock { .. }
        ));
        assert_eq!(
            &document.source[document.blocks[0].range.start..document.blocks[0].range.end],
            "# 标题"
        );
    }

    #[test]
    fn parses_inline_nodes_and_renders_safe_html() {
        let document =
            Document::parse("**bold** and *em* with [link](https://example.com) and `code`\n");
        let html = document.render_html();
        assert!(html.contains("<strong>bold</strong>"));
        assert!(html.contains("<a href=\"https://example.com\">link</a>"));
        assert!(html.contains("<code>code</code>"));
        assert_eq!(document.blocks.len(), 1);
        assert!(document.blocks.iter().any(|block| matches!(&block.kind, BlockKind::Paragraph { inlines, .. } if inlines.iter().any(|inline| matches!(inline.kind, InlineKind::Strong(_))))));
    }

    #[test]
    fn parses_tables_and_escapes_html() {
        let document = Document::parse("| A | B |\n| --- | --- |\n| <x> | two |\n");
        assert!(matches!(document.blocks[0].kind, BlockKind::Table { .. }));
        assert!(document.render_html().contains("&lt;x&gt;"));
    }
}
