//! Reversible folder operations. Keep deleted files on the same volume.
use crate::state::State;
use easy_md_markdown::image_sources;
use easy_md_storage::{rebase_relative_asset, relocate_between, write_text_atomic};
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

fn rebase_image_links(source: &str, from_dir: &Path, to_dir: &Path) -> String {
    let mut rewritten = source.to_owned();
    for reference in image_sources(source) {
        let Some(next) = rebase_relative_asset(from_dir, to_dir, &reference) else {
            continue;
        };
        let old = format!("]({reference})");
        let replacement = format!("]({next})");
        rewritten = rewritten.replace(&old, &replacement);
    }
    rewritten
}

impl State {
    pub fn forget(&mut self, path: &Path) {
        if self.libraries.len() < 2 {
            self.message = self
                .lang()
                .t(
                    "请先添加另一个 Markdown 工作区",
                    "Please add another Markdown workspace first",
                )
                .into();
            return;
        }
        if !self.flush() {
            return;
        }
        self.prefs.roots.retain(|r| r != path);
        self.detach(path);
        self.refresh();
        self.persist();
    }
    fn detach(&mut self, path: &Path) {
        let open = self.active.map(|i| self.tabs[i].path.clone());
        self.moves
            .retain(|(a, b)| !a.starts_with(path) && !b.starts_with(path));
        self.tabs.retain(|t| !t.path.starts_with(path));
        self.active = open.and_then(|p| self.tabs.iter().position(|t| t.path == p));
        self.prefs.recent.retain(|p| !p.starts_with(path));
        self.prefs.pins.retain(|p| !p.starts_with(path));
        self.dialog = None;
    }
    fn trash_dir(&self, path: &Path) -> io::Result<PathBuf> {
        let l = self.lang();
        let root = self
            .libraries
            .iter()
            .find(|lib| path.starts_with(&lib.root.path) && path != lib.root.path)
            .ok_or_else(|| {
                io::Error::other(l.t(
                    "不可删除 Markdown 工作区根目录",
                    "Cannot delete a Markdown workspace root",
                ))
            })?;
        let dir = root.root.path.join(".notes-trash");
        if !dir.try_exists()? {
            fs::create_dir(&dir)?;
        }
        if dir.symlink_metadata()?.file_type().is_symlink() || !dir.is_dir() {
            return Err(io::Error::other(
                l.t("回收站路径不可用", "Trash directory is unavailable"),
            ));
        }
        Ok(dir)
    }
    pub fn trash(&mut self, path: &Path) {
        let l = self.lang();
        if self.entry(path).is_none() || self.prefs.roots.iter().any(|p| p.starts_with(path)) {
            self.message = l
                .t(
                    "无法移除 Markdown 工作区或工作区外文件",
                    "Cannot remove a workspace root or files outside the workspace",
                )
                .into();
            return;
        }
        if !self.flush() {
            return;
        }
        let result = self.trash_dir(path).and_then(|dir| {
            let root = dir
                .parent()
                .ok_or_else(|| {
                    io::Error::other(l.t("Markdown 工作区不存在", "Markdown workspace not found"))
                })?
                .canonicalize()?;
            let src = path.canonicalize()?;
            if !src.starts_with(&root) || src == root || path.symlink_metadata()?.is_symlink() {
                return Err(io::Error::other(
                    l.t("路径已变更，请重新扫描", "Path changed, please rescan"),
                ));
            }
            let id = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(io::Error::other)?
                .as_nanos();
            let target = dir.join(format!(
                "{id}-{}",
                path.file_name().unwrap_or_default().to_string_lossy()
            ));
            if target.try_exists()? {
                return Err(io::Error::other(l.t(
                    "回收站存在同名项目",
                    "An item with the same name exists in Trash",
                )));
            }
            fs::rename(path, &target)?;
            Ok(target)
        });
        match result {
            Ok(dest) => {
                self.prefs.trash.insert(0, (path.to_owned(), dest));
                self.detach(path);
                self.refresh();
                self.persist();
            }
            Err(e) => self.message = e.to_string(),
        }
    }
    pub fn restore(&mut self, index: usize) {
        let l = self.lang();
        let (path, stored) = self.prefs.trash[index].clone();
        let result = self.trash_dir(&path).and_then(|dir| {
            let source_ok = self.libraries.iter().any(|l| {
                let trash = l.root.path.join(".notes-trash");
                stored.parent() == Some(&trash)
                    && trash
                        .symlink_metadata()
                        .is_ok_and(|m| m.is_dir() && !m.is_symlink())
            });
            if !source_ok || !stored.try_exists()? || path.symlink_metadata().is_ok() {
                return Err(io::Error::other(l.t(
                    "回收站项目不存在，或原位置已有同名项目",
                    "Trash item is missing, or an item with the same name already exists",
                )));
            }
            let parent = path.parent().ok_or_else(|| {
                io::Error::other(l.t("原目录不存在", "Original folder does not exist"))
            })?;
            let root = dir.parent().ok_or_else(|| {
                io::Error::other(l.t("Markdown 工作区不存在", "Markdown workspace not found"))
            })?;
            if !parent.canonicalize()?.starts_with(root.canonicalize()?) {
                return Err(io::Error::other(l.t(
                    "原目录不在 Markdown 工作区内",
                    "Original folder is outside the Markdown workspace",
                )));
            }
            fs::rename(&stored, &path)
        });
        match result {
            Ok(()) => {
                self.prefs.trash.remove(index);
                self.dialog = None;
                self.message.clear();
                self.refresh();
                self.persist();
            }
            Err(e) => self.message = e.to_string(),
        }
    }
    pub fn undo_move(&mut self) {
        if let Some((from, to)) = self.moves.pop()
            && let (Some(parent), Some(name)) = (from.parent(), from.file_name())
            && let Err(err) = self.transfer(&to, parent, &name.to_string_lossy())
        {
            self.message = err.to_string();
            self.moves.push((from, to));
        }
    }
    pub fn move_to(&mut self, path: &Path, parent: &Path, name: &str) {
        match self.transfer(path, parent, name) {
            Ok(dest) => self.moves.push((path.to_path_buf(), dest)),
            Err(e) => self.message = e.to_string(),
        }
    }
    #[allow(
        clippy::too_many_lines,
        reason = "Move bookkeeping and attachment rebasing stay transactional together."
    )]
    fn transfer(&mut self, path: &Path, parent: &Path, name: &str) -> io::Result<PathBuf> {
        let l = self.lang();
        if self.prefs.roots.iter().any(|p| p.starts_with(path)) || self.entry(path).is_none() {
            return Err(io::Error::other(l.t(
                "不能移动 Markdown 工作区或已移除的项目",
                "Cannot move a Markdown workspace root or a removed item",
            )));
        }
        let lib = self
            .libraries
            .iter()
            .find(|l| path.starts_with(&l.root.path))
            .ok_or_else(|| io::Error::other(l.t("文件已移除", "File has been removed")))?;
        let target = self
            .libraries
            .iter()
            .find(|l| l.root.get(parent).is_some_and(|e| e.folder))
            .ok_or_else(|| {
                io::Error::other(l.t("目标文件夹不可用", "Destination folder is unavailable"))
            })?;
        let disk_source = if path.is_file()
            && path.extension().is_some_and(|extension| {
                extension.eq_ignore_ascii_case("md") || extension.eq_ignore_ascii_case("markdown")
            }) {
            fs::read_to_string(path).ok()
        } else {
            None
        };
        let dest = relocate_between(&lib.root.path, &target.root.path, path, parent, name)?;
        let rewritten_disk = disk_source.as_deref().map(|source| {
            rebase_image_links(
                source,
                path.parent().unwrap_or(path),
                dest.parent().unwrap_or(&dest),
            )
        });
        if let Some(source) = &rewritten_disk
            && disk_source.as_deref() != Some(source.as_str())
        {
            write_text_atomic(&dest, source)?;
        }
        let update = |p: &mut PathBuf| {
            if let Ok(relative) = p.strip_prefix(path) {
                *p = if relative.as_os_str().is_empty() {
                    dest.clone()
                } else {
                    dest.join(relative)
                };
            }
        };
        self.expanded = self
            .expanded
            .drain()
            .map(|mut p| {
                update(&mut p);
                p
            })
            .collect();
        for tab in &mut self.tabs {
            let old_tab_path = tab.path.clone();
            update(&mut tab.path);
            if disk_source.is_some() && old_tab_path == path {
                let current = rebase_image_links(
                    tab.source(),
                    path.parent().unwrap_or(path),
                    dest.parent().unwrap_or(&dest),
                );
                let saved = rebase_image_links(
                    tab.saved_source(),
                    path.parent().unwrap_or(path),
                    dest.parent().unwrap_or(&dest),
                );
                if current != tab.source() || saved != tab.saved_source() {
                    tab.replace_sources(&current, &saved);
                }
            }
        }
        for p in self.prefs.recent.iter_mut().chain(&mut self.prefs.pins) {
            update(p);
        }
        for (p, _) in &mut self.prefs.trash {
            update(p);
        }
        self.prefs.folder_covers = self
            .prefs
            .folder_covers
            .drain()
            .map(|(mut p, mut choice)| {
                update(&mut p);
                if let crate::state::FolderCover::Picture(file) = &mut choice {
                    update(file);
                }
                (p, choice)
            })
            .collect();
        for (p, _) in &mut self.prefs.folder_sorts {
            update(p);
        }
        update(&mut self.prefs.current);
        if let Some(i) = self.active
            && let Some(p) = self.tabs[i].path.parent()
        {
            p.clone_into(&mut self.prefs.current);
        }
        self.dialog = None;
        self.refresh();
        self.persist();
        Ok(dest)
    }
}
