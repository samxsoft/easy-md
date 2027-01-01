//! Print-ready HTML adapted from quiet-md's document export pipeline.
//!
//! quiet-md renders a document as one self-contained HTML page and lets the
//! platform web view paginate that page. The editor uses the same boundary,
//! while its small Markdown AST supplies the document body.
//!
//! The page boundary, self-contained image handling, and print CSS are adapted
//! from `references/quiet-md/src/html.rs` under quiet-md's MIT license.

use easy_md_markdown::{Document, image_sources};
use easy_md_theme::DocTheme;
use std::{fs, path::Path};

fn build_style(theme: &DocTheme) -> String {
    format!(
        r"
* {{ box-sizing: border-box; }}
html {{ -webkit-print-color-adjust: exact; print-color-adjust: exact; background: {page}; }}
body {{ margin: 0; background: {page}; color: {body};
  font: {size}px/{lh} {family};
  word-wrap: break-word; }}
h1, h2, h3, h4, h5, h6 {{ color: {heading}; line-height: 1.25; }}
h1 {{ font-size: 28px; margin: 0 0 22px; padding-bottom: 14px;
  border-bottom: 1px solid {border}; }}
h2 {{ font-size: 22px; margin: 34px 0 12px; }}
h3 {{ font-size: 18px; margin: 26px 0 10px; }}
p, blockquote, ul, ol, pre, table, hr {{ margin: 13px 0; }}
blockquote {{ border-left: 4px solid {accent}; padding-left: 14px; color: {muted}; }}
ul, ol {{ padding-left: 28px; }}
li {{ margin: 4px 0; }}
pre {{ padding: 13px 16px; overflow: hidden; white-space: pre-wrap; word-break: break-word;
  background: {code_bg}; border: 1px solid {border}; border-radius: 7px;
  font: 13px/20px ui-monospace, SFMono-Regular, Consolas, monospace; }}
code {{ padding: 1px 4px; border: 1px solid {border}; border-radius: 4px;
  background: {code_bg}; font: .9em ui-monospace, SFMono-Regular, Consolas, monospace; }}
pre code {{ padding: 0; border: 0; background: transparent; }}
img {{ max-width: 100%; height: auto; border-radius: 5px; }}
.mathb {{ margin: 13px 0; text-align: center; }}
.math-inline {{ white-space: nowrap; }}
math {{ font-size: 1.05em; }}
table {{ width: 100%; border-collapse: collapse; table-layout: fixed; }}
th, td {{ border: 1px solid {border}; padding: 8px 10px; vertical-align: top; text-align: left; }}
th {{ background: {code_bg}; font-weight: 600; }}
hr {{ border: 0; border-top: 1px solid {border}; }}
a {{ color: {accent}; text-decoration: underline; text-underline-offset: 2px; }}
",
        page = theme.page,
        body = theme.body,
        size = (theme.font_size - 2.0).max(13.0),
        lh = theme.line_height,
        family = theme.font_family,
        heading = theme.heading,
        border = theme.border,
        accent = theme.accent,
        muted = theme.muted,
        code_bg = theme.code_bg,
    )
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let a = chunk[0];
        let b = *chunk.get(1).unwrap_or(&0);
        let c = *chunk.get(2).unwrap_or(&0);
        out.push(ALPHABET[(a >> 2) as usize] as char);
        out.push(ALPHABET[(((a & 3) << 4) | (b >> 4)) as usize] as char);
        out.push(if chunk.len() > 1 {
            ALPHABET[(((b & 15) << 2) | (c >> 6)) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            ALPHABET[(c & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn mime(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "avif" => "image/avif",
        _ => "image/png",
    }
}

fn local_source(note: &Path, reference: &str) -> Option<std::path::PathBuf> {
    if reference.starts_with("data:")
        || reference.contains(':')
        || reference.starts_with(['/', '\\'])
    {
        return None;
    }
    let parent = note.parent()?;
    let path = parent
        .join(reference.replace("%20", " "))
        .canonicalize()
        .ok()?;
    path.is_file().then_some(path)
}

fn inline_images(note: &Path, source: &str, mut html: String) -> String {
    for reference in image_sources(source) {
        let Some(path) = local_source(note, &reference) else {
            continue;
        };
        let Ok(bytes) = fs::read(&path) else { continue };
        let old = format!("src=\"{}\"", escape_html(&reference));
        let replacement = format!("src=\"data:{};base64,{}\"", mime(&path), base64(&bytes));
        html = html.replace(&old, &replacement);
    }
    html
}

thread_local! {
    static KATEX_CONTEXT: katex::KatexContext = katex::KatexContext::default();
}

/// Render a LaTeX expression as `MathML`, following quiet-md's export path.
/// `KaTeX` errors are deliberately converted into `None` so one malformed
/// expression cannot prevent the rest of the document from being exported.
fn mathml(source: &str, display: bool) -> Option<String> {
    let expression = format!("\\displaystyle {}", source.trim());
    let settings = katex::types::Settings {
        display_mode: display || is_block_math(source),
        output: katex::types::OutputFormat::Mathml,
        throw_on_error: true,
        ..katex::types::Settings::default()
    };

    KATEX_CONTEXT.with(|context| {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            katex::core::render_to_string(context, &expression, &settings)
        }))
        .ok()?
        .ok()
    })
}

fn is_block_math(source: &str) -> bool {
    if source.contains('\n') || source.contains("\\tag") {
        return true;
    }
    let mut rest = source;
    while let Some(index) = rest.find("\\begin") {
        let after = rest[index + 6..].trim_start_matches('\n');
        if let Some(body) = after.strip_prefix('{')
            && ["equation", "split", "align", "gather", "alignat", "CD"]
                .iter()
                .any(|environment| {
                    body.strip_prefix(environment)
                        .is_some_and(|rest| rest.starts_with('}'))
                })
        {
            return true;
        }
        rest = &rest[index + 6..];
    }
    false
}

fn math_html(source: &str, display: bool) -> String {
    let body = mathml(source, display)
        .unwrap_or_else(|| format!("<code>{}</code>", escape_html(source.trim())));
    if display {
        format!("<div class=\"mathb\">{body}</div>")
    } else {
        format!("<span class=\"math-inline\">{body}</span>")
    }
}

fn line_parts(segment: &str) -> (&str, &str) {
    if let Some(line) = segment.strip_suffix("\r\n") {
        (line, "\r\n")
    } else if let Some(line) = segment.strip_suffix('\n') {
        (line, "\n")
    } else {
        (segment, "")
    }
}

fn escaped_at(value: &str, index: usize) -> bool {
    let mut slashes = 0;
    let mut cursor = index;
    while cursor > 0 && value.as_bytes()[cursor - 1] == b'\\' {
        slashes += 1;
        cursor -= 1;
    }
    slashes % 2 == 1
}

fn next_dollar(value: &str, start: usize) -> Option<usize> {
    value[start..]
        .char_indices()
        .find_map(|(offset, character)| {
            let index = start + offset;
            (character == '$' && !escaped_at(value, index)).then_some(index)
        })
}

fn replace_inline_math(
    line: &str,
    replacements: &mut Vec<(String, String)>,
    counter: &mut usize,
) -> String {
    let mut output = String::with_capacity(line.len());
    let mut cursor = 0;
    let mut code_span = false;
    while cursor < line.len() {
        let character = line[cursor..].chars().next().unwrap_or_default();
        let width = character.len_utf8();
        if character == '`' {
            code_span = !code_span;
            output.push(character);
            cursor += width;
            continue;
        }
        if character != '$'
            || code_span
            || escaped_at(line, cursor)
            || line[cursor..].starts_with("$$")
        {
            output.push(character);
            cursor += width;
            continue;
        }
        let end = next_dollar(line, cursor + width);
        let Some(end) = end else {
            output.push(character);
            cursor += width;
            continue;
        };
        let expression = &line[cursor + width..end];
        if expression.trim().is_empty() {
            output.push(character);
            cursor += width;
            continue;
        }
        let token = format!("QUIET_MD_MATH_INLINE_{counter}");
        *counter += 1;
        replacements.push((token.clone(), math_html(expression, false)));
        output.push_str(&token);
        cursor = end + 1;
    }
    output
}

/// Replace supported `$...$` and `$$...$$` source spans with safe tokens.
/// The Markdown AST can then render all ordinary content, after which tokens
/// are replaced by the `MathML` generated by `KaTeX`.
fn replace_math(source: &str) -> (String, Vec<(String, String)>) {
    let segments: Vec<&str> = source.split_inclusive('\n').collect();
    let mut transformed = String::with_capacity(source.len());
    let mut replacements = Vec::new();
    let mut counter = 0;
    let mut index = 0;
    let mut in_fence: Option<&str> = None;

    let push_block = |output: &mut String, token: &str| {
        if !output.is_empty() && !output.ends_with("\n\n") {
            if !output.ends_with('\n') {
                output.push('\n');
            }
            output.push('\n');
        }
        output.push_str(token);
        output.push_str("\n\n");
    };

    while index < segments.len() {
        let (line, ending) = line_parts(segments[index]);
        let trimmed = line.trim();
        if let Some(marker) = in_fence {
            transformed.push_str(line);
            transformed.push_str(ending);
            if trimmed.starts_with(marker) {
                in_fence = None;
            }
            index += 1;
            continue;
        }
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            let marker = if trimmed.starts_with("```") {
                "```"
            } else {
                "~~~"
            };
            in_fence = Some(marker);
            transformed.push_str(line);
            transformed.push_str(ending);
            index += 1;
            continue;
        }

        if trimmed == "$$" {
            let mut close = None;
            for (candidate, segment) in segments.iter().enumerate().skip(index + 1) {
                let (candidate_line, _) = line_parts(segment);
                if candidate_line.trim() == "$$" {
                    close = Some(candidate);
                    break;
                }
            }
            if let Some(close) = close {
                let expression = segments[index + 1..close]
                    .iter()
                    .map(|segment| line_parts(segment).0)
                    .collect::<Vec<_>>()
                    .join("\n");
                let token = format!("QUIET_MD_MATH_BLOCK_{counter}");
                counter += 1;
                replacements.push((token.clone(), math_html(&expression, true)));
                push_block(&mut transformed, &token);
                index = close + 1;
                continue;
            }
        }

        if trimmed.len() > 4 && trimmed.starts_with("$$") && trimmed.ends_with("$$") {
            let expression = trimmed[2..trimmed.len() - 2].trim();
            let token = format!("QUIET_MD_MATH_BLOCK_{counter}");
            counter += 1;
            replacements.push((token.clone(), math_html(expression, true)));
            push_block(&mut transformed, &token);
        } else {
            transformed.push_str(&replace_inline_math(line, &mut replacements, &mut counter));
            transformed.push_str(ending);
        }
        index += 1;
    }
    (transformed, replacements)
}

/// Generate the self-contained page using the default light document theme.
#[cfg(test)]
pub(crate) fn render(note: &Path, source: &str) -> String {
    render_with_theme(note, source, &DocTheme::resolve(1, false))
}

/// Generate the self-contained page styled with `theme` for `WebView2` printing.
pub(crate) fn render_with_theme(note: &Path, source: &str, theme: &DocTheme) -> String {
    let (markdown, math) = replace_math(source);
    let mut body = Document::parse(markdown).render_html();
    for (token, replacement) in math {
        if token.contains("_BLOCK_") {
            body = body.replace(&format!("<p>{token}</p>"), &replacement);
        } else {
            body = body.replace(&token, &replacement);
        }
    }
    let body = inline_images(note, source, body);
    let title = note.file_stem().map_or_else(
        || "Markdown".to_owned(),
        |value| value.to_string_lossy().into_owned(),
    );
    let style = build_style(theme);
    format!(
        "<!doctype html><html lang=\"zh-CN\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><meta http-equiv=\"Content-Security-Policy\" content=\"script-src 'none'; object-src 'none'; base-uri 'none'\"><title>{}</title><style>{style}</style></head><body><main>{body}</main></body></html>",
        escape_html(&title)
    )
}

#[cfg(test)]
mod tests {
    use super::render;
    use std::fs;

    #[test]
    fn renders_quiet_style_html_and_inlines_local_images() {
        let directory = tempfile::tempdir().unwrap();
        let note = directory.path().join("note.md");
        let image = directory.path().join("image.png");
        fs::write(&image, [137, 80, 78, 71]).unwrap();
        let source = "# 标题\n\n![图片](image.png)";
        fs::write(&note, source).unwrap();
        let html = render(&note, source);
        assert!(html.contains("body { margin: 0;"));
        assert!(html.contains("data:image/png;base64,iVBORw=="));
    }

    #[test]
    fn renders_inline_and_block_math_as_mathml() {
        let directory = tempfile::tempdir().unwrap();
        let note = directory.path().join("formula.md");
        let source = "Inline $x^2 + y^2 = r^2$.\n\n$$\n\\frac{a}{b}\n$$\nAfter the equation.";
        fs::write(&note, source).unwrap();
        let html = render(&note, source);
        assert!(html.contains("class=\"math-inline\""));
        assert!(html.contains("class=\"mathb\""));
        assert!(!html.contains("<p><div class=\"mathb\">"));
        assert!(html.contains("</div>\n<p>After the equation."));
        assert!(html.matches("<math").count() >= 2, "{html}");
    }

    #[test]
    fn preserves_math_like_text_in_code_and_falls_back_for_invalid_math() {
        let directory = tempfile::tempdir().unwrap();
        let note = directory.path().join("formula.md");
        let source = "```text\n$x$\n```\n\nBroken $\\frac{x$";
        fs::write(&note, source).unwrap();
        let html = render(&note, source);
        assert!(html.contains("<pre><code class=\"language-text\">$x$"));
        assert!(html.contains("<code>\\frac{x</code>"), "{html}");
    }
}
