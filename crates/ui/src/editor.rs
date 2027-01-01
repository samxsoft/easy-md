pub mod index;
mod typing;
use easy_md_core::{find_matches_with_search_options, replace_all_with_search_options};
use easy_md_storage::{read_text, write_text_atomic};
use rune::{Key, KeyEvent, Span, TextEdit};
use std::{
    cell::{Cell, Ref, RefCell},
    collections::HashMap,
    io,
    ops::Range,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
pub use typing::{COMMAND_LABELS_EN, COMMANDS};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Live,
    Source,
    Read,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SearchOptions {
    pub case_sensitive: bool,
    pub whole_word: bool,
    pub regular_expression: bool,
}

#[derive(Default)]
struct FindCache {
    revision: u64,
    query: String,
    options: SearchOptions,
    hits: Vec<Range<usize>>,
    valid: bool,
}

#[derive(Default)]
struct HighlightCache {
    revision: u64,
    night: bool,
    by_block: HashMap<usize, Vec<Span>>,
    valid: bool,
}

pub struct Tab {
    pub path: PathBuf,
    pub pdf: Option<crate::preview::Pdf>,
    saved: String,
    saved_revision: Cell<Option<u64>>,
    pub editing: bool,
    pub edit: TextEdit,
    pub mode: Mode,
    pub due: Option<Instant>,
    observed: u64,
    layout: RefCell<index::Index>,
    find_cache: RefCell<FindCache>,
    highlight_cache: RefCell<HighlightCache>,
    pub zoom: std::collections::HashMap<String, u16>,
    pub slash: usize,
    pub dismissed: Option<(u64, usize)>,
}

impl Tab {
    pub fn open(path: &Path) -> io::Result<Self> {
        let pdf = easy_md_storage::is_pdf(path);
        let saved = if pdf {
            std::fs::File::open(path)?;
            String::new()
        } else {
            read_text(path)?
        };
        let edit = TextEdit::new(&saved);
        let initial_rev = edit.content_revision();
        Ok(Self {
            path: path.to_owned(),
            pdf: pdf.then(crate::preview::Pdf::default),
            editing: !pdf && saved.is_empty(),
            observed: initial_rev,
            saved_revision: Cell::new(Some(initial_rev)),
            edit,
            saved,
            mode: if pdf { Mode::Read } else { Mode::Live },
            due: None,
            layout: RefCell::default(),
            find_cache: RefCell::default(),
            highlight_cache: RefCell::default(),
            zoom: std::collections::HashMap::new(),
            slash: 0,
            dismissed: None,
        })
    }
    pub fn source(&self) -> &str {
        &self.edit.text
    }
    pub fn saved_source(&self) -> &str {
        &self.saved
    }
    pub fn index(&self) -> Ref<'_, index::Index> {
        let rev = self.edit.content_revision();
        if self.layout.borrow().revision != Some(rev) {
            self.layout.borrow_mut().update(self.source(), rev);
        }
        self.layout.borrow()
    }
    pub fn dirty(&self) -> bool {
        if self.pdf.is_some() {
            return false;
        }
        let rev = self.edit.content_revision();
        if self.saved_revision.get() == Some(rev) {
            return false;
        }
        if self.saved == self.edit.text {
            self.saved_revision.set(Some(rev));
            return false;
        }
        true
    }
    pub fn finish(&mut self) {
        self.editing = false;
    }
    pub fn restore_source(&mut self, source: &str) {
        self.edit.replace_text_recorded(source.to_owned());
        self.editing = true;
    }
    pub fn replace_sources(&mut self, current: &str, saved: &str) {
        self.edit.replace_text_recorded(current.to_owned());
        saved.clone_into(&mut self.saved);
        let rev = self.edit.content_revision();
        self.observed = rev;
        self.saved_revision
            .set((self.saved == self.edit.text).then_some(rev));
        self.due = None;
    }
    pub fn activate(&mut self, range: Range<usize>) {
        self.editing = true;
        self.edit.set_caret(range.end);
    }
    pub fn switch(&mut self, mode: Mode) {
        if self.pdf.is_some() {
            return;
        }
        self.mode = mode;
        self.editing = mode != Mode::Read;
    }
    pub fn change(&mut self, range: Range<usize>, value: &str) {
        self.edit.undo_group(|edit| {
            edit.set_selection(range.start, range.end);
            edit.insert(value);
        });
    }
    pub fn save(&mut self, dest: &Path) -> io::Result<()> {
        if self.pdf.is_some() || easy_md_storage::is_pdf(dest) {
            return Err(io::Error::other("PDF 仅支持只读预览"));
        }
        if self.edit.is_composing() {
            return Err(io::Error::other("请先完成输入法选词"));
        }
        if self.path == dest {
            if !self.dirty() {
                return Ok(());
            }
            if read_text(dest)? != self.saved {
                return Err(io::Error::other(
                    "磁盘文件已更改，按 Ctrl+Shift+S 另存为以保留修改",
                ));
            }
        }
        let value = self.edit.text.clone();
        write_text_atomic(dest, &value)?;
        self.saved = value;
        self.saved_revision.set(Some(self.edit.content_revision()));
        dest.clone_into(&mut self.path);
        self.due = None;
        Ok(())
    }
    pub fn mark_saved(&mut self, written: String) {
        self.saved = written;
        let rev = self.edit.content_revision();
        self.saved_revision
            .set((self.saved == self.edit.text).then_some(rev));
    }
    pub fn take_autosave_request(&mut self, now: Instant) -> Option<(PathBuf, String, String)> {
        if self.pdf.is_some() || self.edit.is_composing() {
            return None;
        }
        if self.observed != self.edit.content_revision() {
            self.observed = self.edit.content_revision();
            self.due = self.dirty().then_some(now + Duration::from_millis(1200));
        }
        if self.due.is_some_and(|d| d <= now) {
            self.due = None;
            return Some((
                self.path.clone(),
                self.saved.clone(),
                self.edit.text.clone(),
            ));
        }
        None
    }
    pub fn autosave(&mut self, now: Instant) -> io::Result<bool> {
        if self.edit.is_composing() {
            return Ok(false);
        }
        if self.observed != self.edit.content_revision() {
            self.observed = self.edit.content_revision();
            self.due = self.dirty().then_some(now + Duration::from_millis(1200));
        }
        if self.due.is_some_and(|d| d <= now) {
            self.due = None;
            self.save(&self.path.clone())?;
            return Ok(true);
        }
        Ok(false)
    }
    #[allow(dead_code)]
    pub fn search(&mut self, query: &str, replacement: Option<&str>) -> usize {
        self.search_with_options(query, replacement, SearchOptions::default(), true)
    }
    pub fn cached_code_spans(
        &self,
        block: &index::Block,
        night: bool,
        compute: impl FnOnce() -> Vec<Span>,
    ) -> Vec<Span> {
        let rev = self.edit.content_revision();
        let mut cache = self.highlight_cache.borrow_mut();
        if !cache.valid || cache.revision != rev || cache.night != night {
            cache.by_block.clear();
            cache.revision = rev;
            cache.night = night;
            cache.valid = true;
        }
        cache
            .by_block
            .entry(block.range.start)
            .or_insert_with(compute)
            .clone()
    }
    pub fn find_matches(&self, query: &str, options: SearchOptions) -> Vec<Range<usize>> {
        if query.is_empty() {
            return vec![];
        }
        let rev = self.edit.content_revision();
        {
            let cache = self.find_cache.borrow();
            if cache.valid
                && cache.revision == rev
                && cache.options == options
                && cache.query == query
            {
                return cache.hits.clone();
            }
        }
        let hits: Vec<Range<usize>> = find_matches_with_search_options(
            &self.edit.text,
            query,
            options.case_sensitive,
            options.whole_word,
            options.regular_expression,
        )
        .into_iter()
        .map(|m| m.range)
        .collect();
        let mut cache = self.find_cache.borrow_mut();
        cache.revision = rev;
        query.clone_into(&mut cache.query);
        cache.options = options;
        cache.hits.clone_from(&hits);
        cache.valid = true;
        hits
    }
    pub fn search_with_options(
        &mut self,
        query: &str,
        replacement: Option<&str>,
        options: SearchOptions,
        forward: bool,
    ) -> usize {
        self.search_internal(query, replacement, options, forward, false)
    }
    pub fn search_incremental(&mut self, query: &str, options: SearchOptions) -> usize {
        self.search_internal(query, None, options, true, true)
    }
    fn search_internal(
        &mut self,
        query: &str,
        replacement: Option<&str>,
        options: SearchOptions,
        forward: bool,
        stay_on_current: bool,
    ) -> usize {
        if query.is_empty() {
            return 0;
        }
        self.switch(Mode::Source);
        if let Some(replace) = replacement {
            let (value, n) = replace_all_with_search_options(
                &self.edit.text,
                query,
                replace,
                options.case_sensitive,
                options.whole_word,
                options.regular_expression,
            );
            if n > 0 {
                self.edit.replace_text_recorded(value);
            }
            return n;
        }
        let hits = self.find_matches(query, options);
        let selection_start = self.edit.anchor.min(self.edit.focus);
        let selection_end = self.edit.anchor.max(self.edit.focus);
        let hit = if forward {
            let from = if stay_on_current || selection_start == selection_end {
                selection_start
            } else {
                selection_end
            };
            hits.iter().find(|r| r.start >= from).or(hits.first())
        } else {
            let before = if selection_start == selection_end {
                self.edit.focus
            } else {
                selection_start
            };
            hits.iter().rev().find(|r| r.end <= before).or(hits.last())
        };
        if let Some(hit) = hit {
            self.edit.set_selection(hit.start, hit.end);
        }
        hits.len()
    }

    pub fn replace_current_with_options(
        &mut self,
        query: &str,
        replacement: &str,
        options: SearchOptions,
    ) -> bool {
        self.switch(Mode::Source);
        let hits = find_matches_with_search_options(
            &self.edit.text,
            query,
            options.case_sensitive,
            options.whole_word,
            options.regular_expression,
        );
        let selection_start = self.edit.anchor.min(self.edit.focus);
        let selection_end = self.edit.anchor.max(self.edit.focus);
        let range = hits
            .iter()
            .find(|hit| hit.range.start == selection_start && hit.range.end == selection_end)
            .map(|hit| hit.range.clone())
            .or_else(|| {
                self.search_with_options(query, None, options, true);
                let start = self.edit.anchor.min(self.edit.focus);
                let end = self.edit.anchor.max(self.edit.focus);
                (start != end).then_some(start..end)
            });
        let Some(range) = range else {
            return false;
        };
        self.edit.set_selection(range.start, range.end);
        self.edit.insert(replacement);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn switching_live_blocks_preserves_source_and_conflicts() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.md");
        std::fs::write(&path, "# 标题\r\n\r\n末尾").unwrap();
        let mut tab = Tab::open(&path).unwrap();
        tab.activate(0..8);
        tab.edit.insert("！");
        tab.activate(15..21);
        tab.edit.insert("。");
        tab.switch(Mode::Read);
        assert_eq!(tab.source(), "# 标题！\r\n\r\n末尾。");
        tab.edit.undo();
        assert_eq!(tab.source(), "# 标题！\r\n\r\n末尾");
        tab.edit.redo();
        assert_eq!(tab.source(), "# 标题！\r\n\r\n末尾。");
        std::fs::write(&path, "外部修改").unwrap();
        assert!(tab.save(&path).is_err());
        assert!(tab.dirty());
        assert_eq!(read_text(&path).unwrap(), "外部修改");
    }

    #[test]
    fn search_moves_in_both_directions_and_supports_whole_words() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("search.md");
        std::fs::write(&path, "cat scatter cat").unwrap();
        let mut tab = Tab::open(&path).unwrap();
        let whole_word = SearchOptions {
            whole_word: true,
            ..SearchOptions::default()
        };
        assert_eq!(tab.search_with_options("cat", None, whole_word, true), 2);
        assert_eq!((tab.edit.anchor, tab.edit.focus), (0, 3));
        assert_eq!(tab.search_with_options("cat", None, whole_word, true), 2);
        assert_eq!((tab.edit.anchor, tab.edit.focus), (12, 15));
        assert_eq!(tab.search_with_options("cat", None, whole_word, false), 2);
        assert_eq!((tab.edit.anchor, tab.edit.focus), (0, 3));
        assert!(tab.replace_current_with_options("cat", "dog", whole_word));
        assert_eq!(tab.source(), "dog scatter cat");
    }
}
