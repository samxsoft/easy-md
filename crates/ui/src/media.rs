use crate::{editor::Mode, state::State};
use easy_md_storage::{image_extension, store_picture};
use rune::Tx;
use std::path::PathBuf;

impl State {
    pub fn drop_files(&mut self, files: &[PathBuf], tx: &mut Tx) {
        if self.dialog.is_some() {
            return;
        }
        if files
            .iter()
            .any(|file| image_extension(file).is_some() && file.is_file())
        {
            let l = self.lang();
            let Some(i) = self.active else {
                self.message = l
                    .t(
                        "请先打开一个 Markdown 文件，再拖入图片",
                        "Please open a Markdown file before dropping images",
                    )
                    .into();
                return;
            };
            let tab = &mut self.tabs[i];
            if tab.mode == Mode::Read || tab.edit.is_composing() {
                self.message = l
                    .t(
                        "请在编辑模式下完成选词后插入图片",
                        "Finish IME composition in edit mode before inserting images",
                    )
                    .into();
                return;
            }
            let nl = tab.newline();
            let mut links = vec![];
            for file in files.iter().filter(|p| image_extension(p).is_some()) {
                match store_picture(&tab.path, file) {
                    Ok(url) => {
                        let name = file
                            .file_stem()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .replace(['[', ']', '\r', '\n', '\\'], " ");
                        links.push(format!("![{name}]({url})"));
                    }
                    Err(e) => {
                        self.message =
                            format!("{} · {e}", l.t("图片导入失败", "Image import failed"));
                    }
                }
            }
            if !links.is_empty() {
                let (start, end) = if tab.editing {
                    tab.edit.range()
                } else {
                    let n = tab.source().len();
                    (n, n)
                };
                let gap = nl.repeat(2);
                let before = if start == 0 || tab.source()[..start].ends_with(&gap) {
                    ""
                } else {
                    &gap
                };
                let text = format!("{before}{}{gap}", links.join(&gap));
                tab.change(start..end, &text);
                tab.editing = true;
                self.clear_image_resolution_cache();
                tx.focus_when_shown("body", false);
            }
            return;
        }
        for path in files {
            if path.is_dir()
                || easy_md_storage::is_pdf(path)
                || path.extension().is_some_and(|e| {
                    e.eq_ignore_ascii_case("md") || e.eq_ignore_ascii_case("markdown")
                })
            {
                self.add(path);
            }
        }
    }
}
