//! Source-preserving block boundaries for live editing and folder thumbnails.
use rune_markdown::{Event, Options, Parser, Tag, TagEnd};
use std::ops::Range;

const GFM: Options = Options::ENABLE_TABLES
    .union(Options::ENABLE_TASKLISTS)
    .union(Options::ENABLE_STRIKETHROUGH);

/// A cover derived from the actual Markdown, never persisted in the note.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Cover {
    /// First heading or file stem.
    pub title: String,
    /// Beginning of the body, without Markdown punctuation.
    pub excerpt: String,
    /// First image destination, resolved locally by the reader.
    pub image: Option<String>,
}

/// Summarize a bounded prefix of the note.
#[must_use]
pub fn cover(source: &str, fallback: &str) -> Cover {
    let mut result = Cover::default();
    let mut heading = false;
    let mut alt = false;
    for e in Parser::new_ext(source, GFM) {
        match e {
            Event::Start(Tag::Heading { .. }) => heading = result.title.is_empty(),
            Event::End(TagEnd::Heading(_)) => heading = false,
            Event::Start(Tag::Image { dest_url, .. }) => {
                alt = true;
                result.image.get_or_insert_with(|| dest_url.into_owned());
            }
            Event::End(TagEnd::Image) => alt = false,
            Event::Text(t) | Event::Code(t) if !alt => {
                if heading {
                    result.title.push_str(&t);
                } else if result.excerpt.len() < 800 {
                    result.excerpt.extend(t.chars().take(260));
                }
            }
            Event::End(TagEnd::Paragraph | TagEnd::Item) | Event::SoftBreak | Event::HardBreak => {
                result.excerpt.push(' ');
            }
            _ => {}
        }
    }
    if result.title.is_empty() {
        fallback.clone_into(&mut result.title);
    }
    result.excerpt = result
        .excerpt
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    result
}

/// Top-level block spans excluding inter-block whitespace and trailing line breaks.
#[must_use]
pub fn blocks(source: &str) -> Vec<Range<usize>> {
    let mut depth = 0usize;
    let mut start = 0;
    let mut output = Vec::new();
    for (event, span) in Parser::new_ext(source, GFM).into_offset_iter() {
        match event {
            Event::Start(_) => {
                if depth == 0 {
                    start = span.start;
                }
                depth += 1;
            }
            Event::End(_) => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    let end = start + source[start..span.end].trim_end_matches(['\r', '\n']).len();
                    output.push(start..end);
                }
            }
            _ if depth == 0 => output.push(span),
            _ => {}
        }
    }
    output
}

/// Collect image references in a displayed Markdown range.
#[must_use]
pub fn image_sources(source: &str) -> Vec<String> {
    Parser::new_ext(source, GFM)
        .filter_map(|event| match event {
            Event::Start(Tag::Image { dest_url, .. }) => Some(dest_url.into_owned()),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cover_uses_real_heading_and_image() {
        let p = cover("# 海 **边**\n\n漫步 *栈桥*。\n\n![图](图.png)", "x");
        assert_eq!(p.title, "海 边");
        assert_eq!(p.excerpt, "漫步 栈桥。");
        assert_eq!(p.image.as_deref(), Some("图.png"));
    }
    #[test]
    fn live_ranges_preserve_crlf_and_nested_lists() {
        let s = "# A\r\n\r\n- 例子\r\n  - 内层\r\n\r\n> end";
        assert_eq!(
            blocks(s).iter().map(|r| &s[r.clone()]).collect::<Vec<_>>(),
            vec!["# A", "- 例子\r\n  - 内层", "> end"]
        );
    }
}
