//! Standalone HTML and print-ready document export.

use crate::state::State;
use easy_md_markdown::{Document as MarkdownDocument, image_sources};
use easy_md_storage::write_text_atomic;
use easy_md_theme::DocTheme;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

fn escaped_url(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn local_source(note: &Path, value: &str) -> Option<PathBuf> {
    if value.contains(':') || value.starts_with(['/', '\\']) {
        return None;
    }
    let parent = note.parent()?;
    let path = parent.join(value.replace("%20", " ")).canonicalize().ok()?;
    path.is_file().then_some(path)
}

/// Writes a standalone HTML export using the default light document theme.
#[cfg(test)]
pub fn write_html_export(
    note: &Path,
    source: &str,
    destination: &Path,
    print: bool,
) -> io::Result<()> {
    write_html_export_with_theme(
        note,
        source,
        destination,
        print,
        &DocTheme::resolve(1, false),
    )
}

/// Writes a standalone HTML export styled with `theme` and copies local image resources next to it.
pub fn write_html_export_with_theme(
    note: &Path,
    source: &str,
    destination: &Path,
    print: bool,
    theme: &DocTheme,
) -> io::Result<()> {
    let mut body = MarkdownDocument::parse(source).render_html();
    let asset_dir_name = format!(
        "{}.assets",
        destination
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
    );
    let asset_dir = destination
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(&asset_dir_name);
    let mut copied = false;
    for reference in image_sources(source) {
        let Some(source_path) = local_source(note, &reference) else {
            continue;
        };
        let Some(name) = source_path.file_name() else {
            continue;
        };
        let target_dir = &asset_dir;
        if !copied {
            fs::create_dir_all(target_dir)?;
            copied = true;
        }
        let target = target_dir.join(name);
        fs::copy(&source_path, &target)?;
        let original = format!("src=\"{}\"", escaped_url(&reference));
        let replacement = format!("src=\"{asset_dir_name}/{}\"", name.to_string_lossy());
        body = body.replace(&original, &replacement);
    }
    let title = note.file_stem().unwrap_or_default().to_string_lossy();
    let outer_bg = if theme.dark { "#090d16" } else { "#eef1f5" };
    let print_css = if print {
        format!(
            "@media print {{ html, body {{ background: {}; -webkit-print-color-adjust: exact; print-color-adjust: exact; }} .page {{ box-shadow: none; padding: 0; max-width: none; }} }}",
            theme.page
        )
    } else {
        String::new()
    };
    let html = format!(
        "<!doctype html><html lang=\"zh-CN\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{title}</title><style>body {{ margin: 0; padding: 40px 24px; background: {outer_bg}; color: {body_col}; font: {size}px/{lh} {family}; }} .page {{ max-width: {max_w}px; margin: auto; padding: 48px 64px; background: {page}; border: 1px solid {border}; border-radius: 12px; box-shadow: 0 16px 48px rgba(0,0,0,.14); }} h1, h2, h3, h4, h5, h6 {{ color: {heading}; }} a {{ color: {accent}; }} blockquote {{ border-left: 4px solid {accent}; margin-left: 0; padding-left: 16px; color: {muted}; }} img {{ max-width: 100%; border-radius: 6px; }} pre {{ overflow: auto; padding: 16px; background: {code_bg}; border: 1px solid {border}; border-radius: 8px; }} code {{ background: {code_bg}; padding: 1px 5px; border-radius: 4px; }} pre code {{ background: transparent; padding: 0; }} hr {{ border: 0; border-top: 1px solid {border}; }} table {{ border-collapse: collapse; width: 100%; }} th, td {{ border: 1px solid {border}; padding: 8px 12px; text-align: left; }} th {{ background: {code_bg}; }} {print_css}</style></head><body><main class=\"page\">{body}</main></body></html>",
        body_col = theme.body,
        size = theme.font_size,
        lh = theme.line_height,
        family = theme.font_family,
        max_w = theme.max_width,
        page = theme.page,
        border = theme.border,
        heading = theme.heading,
        accent = theme.accent,
        muted = theme.muted,
        code_bg = theme.code_bg,
    );
    write_text_atomic(destination, &html)
}

impl State {
    pub fn export_current(&mut self, print: bool) {
        let l = self.lang();
        let Some(i) = self.active else {
            self.message = l
                .t(
                    "请先打开一个 Markdown 文件",
                    "Please open a Markdown file first",
                )
                .into();
            return;
        };
        let note = self.tabs[i].path.clone();
        let default_name = format!(
            "{}.html",
            note.file_stem().unwrap_or_default().to_string_lossy()
        );
        let Some(destination) = rfd::FileDialog::new()
            .add_filter("HTML", &["html"])
            .set_file_name(default_name)
            .save_file()
        else {
            return;
        };
        let source = self.tabs[i].source().to_owned();
        let theme = self.active_doc_theme();
        if let Some(waker) = self.waker.clone() {
            let bg_tx = self.bg_tx.clone();
            self.dialog = None;
            self.message = l.t("正在导出 HTML…", "Exporting HTML…").into();
            std::thread::spawn(move || {
                let message =
                    match write_html_export_with_theme(&note, &source, &destination, print, &theme)
                    {
                        Ok(()) if print => l
                            .t(
                                "打印版 HTML 已导出，可在浏览器中选择另存为 PDF",
                                "Print HTML exported. Open it in a browser and choose Save as PDF.",
                            )
                            .into(),
                        Ok(()) => format!(
                            "{} · {}",
                            l.t("HTML 已导出", "HTML exported"),
                            destination.display()
                        ),
                        Err(e) => format!("{} · {e}", l.t("导出失败", "Export failed")),
                    };
                let _ = bg_tx.send(crate::state::BgEvent::ExportDone(message));
                waker();
            });
            return;
        }
        match write_html_export_with_theme(&note, &source, &destination, print, &theme) {
            Ok(()) => {
                self.dialog = None;
                self.message = if print {
                    l.t(
                        "打印版 HTML 已导出，可在浏览器中选择另存为 PDF",
                        "Print HTML exported. Open it in a browser and choose Save as PDF.",
                    )
                    .into()
                } else {
                    format!(
                        "{} · {}",
                        l.t("HTML 已导出", "HTML exported"),
                        destination.display()
                    )
                };
            }
            Err(e) => self.message = format!("{} · {e}", l.t("导出失败", "Export failed")),
        }
    }

    pub fn export_pdf_current(&mut self) {
        let l = self.lang();
        let Some(i) = self.active else {
            self.message = l
                .t(
                    "请先打开一个 Markdown 文件",
                    "Please open a Markdown file first",
                )
                .into();
            return;
        };
        let note = self.tabs[i].path.clone();
        let default_name = format!(
            "{}.pdf",
            note.file_stem().unwrap_or_default().to_string_lossy()
        );
        let Some(destination) = rfd::FileDialog::new()
            .add_filter("PDF", &["pdf"])
            .set_file_name(default_name)
            .save_file()
        else {
            return;
        };
        let theme = self.active_doc_theme();
        match crate::pdf::write_pdf_export_with_theme(
            &note,
            self.tabs[i].source(),
            &destination,
            &theme,
        ) {
            Ok(()) => {
                self.dialog = None;
                self.message = format!(
                    "{} · {}",
                    l.t("PDF 已导出", "PDF exported"),
                    destination.display()
                );
            }
            Err(e) => self.message = format!("{} · {e}", l.t("PDF 导出失败", "PDF export failed")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::write_html_export;
    use std::fs;

    #[test]
    fn exports_html_and_copies_local_images() {
        let dir = tempfile::tempdir().unwrap();
        let note = dir.path().join("note.md");
        let image = dir.path().join("picture.png");
        let destination = dir.path().join("out.html");
        fs::write(&note, "# 标题\n\n![图](picture.png)").unwrap();
        fs::write(&image, [1, 2, 3]).unwrap();
        write_html_export(
            &note,
            &fs::read_to_string(&note).unwrap(),
            &destination,
            false,
        )
        .unwrap();
        let html = fs::read_to_string(destination).unwrap();
        assert!(html.contains("out.assets/picture.png"));
        assert!(dir.path().join("out.assets/picture.png").exists());
    }
}
