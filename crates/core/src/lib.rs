//! Editor domain layer. This crate is independent of Rune and any other UI
//! toolkit, so commands can be tested without a window.

use std::{
    io,
    ops::Range,
    path::{Path, PathBuf},
};

use easy_md_markdown::Document;
use easy_md_storage::{read_text, write_text_atomic};

/// A byte-indexed text buffer with undo and redo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextBuffer {
    text: String,
    cursor: usize,
    selection: Option<Range<usize>>,
    undo: Vec<Edit>,
    redo: Vec<Edit>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Edit {
    range: Range<usize>,
    before: String,
    after: String,
    cursor_before: usize,
    cursor_after: usize,
}

impl TextBuffer {
    /// Creates a buffer with the cursor at the end of the source.
    #[must_use]
    pub fn new(source: impl Into<String>) -> Self {
        let text = source.into();
        let cursor = text.len();
        Self {
            text,
            cursor,
            selection: None,
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    /// Returns the current source.
    #[must_use]
    pub fn source(&self) -> &str {
        &self.text
    }

    /// Returns the byte cursor position.
    #[must_use]
    pub const fn cursor(&self) -> usize {
        self.cursor
    }

    /// Returns the active selection.
    #[must_use]
    pub fn selection(&self) -> Option<Range<usize>> {
        self.selection.clone()
    }

    /// Moves the cursor to a valid UTF-8 boundary and clears the selection.
    pub fn set_cursor(&mut self, position: usize) {
        self.cursor = clamp_boundary(&self.text, position);
        self.selection = None;
    }

    /// Sets a selection, normalizing its endpoints to UTF-8 boundaries.
    pub fn set_selection(&mut self, range: Range<usize>) {
        let start = clamp_boundary(&self.text, range.start);
        let end = clamp_boundary(&self.text, range.end);
        self.selection = (start != end).then_some(start.min(end)..start.max(end));
        self.cursor = end;
    }

    /// Applies an editor command and reports whether it changed the source.
    pub fn apply(&mut self, command: Command) -> bool {
        match command {
            Command::Insert(text) | Command::ReplaceSelection(text) => {
                self.replace_selection(&text)
            }
            Command::Backspace => self.backspace(),
            Command::DeleteForward => self.delete_forward(),
            Command::DeleteSelection => self.delete_selection(),
            Command::MoveCursor {
                position,
                extend_selection,
            } => {
                if extend_selection {
                    let anchor = self.selection.as_ref().map_or(self.cursor, |r| {
                        if self.cursor == r.start {
                            r.end
                        } else {
                            r.start
                        }
                    });
                    self.cursor = clamp_boundary(&self.text, position);
                    self.selection = (anchor != self.cursor)
                        .then_some(anchor.min(self.cursor)..anchor.max(self.cursor));
                } else {
                    self.set_cursor(position);
                }
                false
            }
        }
    }

    /// Undoes the latest edit.
    pub fn undo(&mut self) -> bool {
        let Some(edit) = self.undo.pop() else {
            return false;
        };
        self.replace_raw(
            edit.range.start..edit.range.start + edit.after.len(),
            &edit.before,
        );
        self.cursor = edit.cursor_before;
        self.redo.push(edit);
        true
    }

    /// Redoes the latest undone edit.
    pub fn redo(&mut self) -> bool {
        let Some(edit) = self.redo.pop() else {
            return false;
        };
        self.replace_raw(
            edit.range.start..edit.range.start + edit.before.len(),
            &edit.after,
        );
        self.cursor = edit.cursor_after;
        self.undo.push(edit);
        true
    }

    fn backspace(&mut self) -> bool {
        if self.selection.is_some() {
            return self.delete_selection();
        }
        if self.cursor == 0 {
            return false;
        }
        let start = previous_boundary(&self.text, self.cursor);
        self.replace_range(start..self.cursor, "")
    }

    fn delete_forward(&mut self) -> bool {
        if self.selection.is_some() {
            return self.delete_selection();
        }
        if self.cursor == self.text.len() {
            return false;
        }
        let end = next_boundary(&self.text, self.cursor);
        self.replace_range(self.cursor..end, "")
    }

    fn delete_selection(&mut self) -> bool {
        let Some(selection) = self.selection.take() else {
            return false;
        };
        self.replace_range(selection, "")
    }

    fn replace_selection(&mut self, text: &str) -> bool {
        let range = self.selection.take().unwrap_or(self.cursor..self.cursor);
        self.replace_range(range, text)
    }

    fn replace_range(&mut self, range: Range<usize>, replacement: &str) -> bool {
        let range = clamp_range(&self.text, range);
        let before = self.text[range.clone()].to_owned();
        if before == replacement {
            return false;
        }
        let cursor_before = self.cursor;
        self.replace_raw(range.clone(), replacement);
        self.cursor = range.start + replacement.len();
        self.undo.push(Edit {
            range,
            before,
            after: replacement.to_owned(),
            cursor_before,
            cursor_after: self.cursor,
        });
        self.redo.clear();
        true
    }

    fn replace_raw(&mut self, range: Range<usize>, replacement: &str) {
        self.selection = None;
        self.text.replace_range(range, replacement);
    }
}

/// Commands emitted by keyboard shortcuts and UI actions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Inserts text at the cursor or replaces the selection.
    Insert(String),
    /// Removes the previous character or current selection.
    Backspace,
    /// Removes the next character or current selection.
    DeleteForward,
    /// Removes the current selection.
    DeleteSelection,
    /// Moves the cursor by byte position.
    MoveCursor {
        /// Target byte position.
        position: usize,
        /// Whether the current selection anchor should be preserved.
        extend_selection: bool,
    },
    /// Replaces the current selection.
    ReplaceSelection(String),
}

/// Markdown-oriented shortcut recognized at the beginning of a new line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkdownShortcut {
    /// Heading level.
    Heading(u8),
    /// Unordered list item.
    UnorderedList,
    /// Ordered list item.
    OrderedList,
    /// Task list item.
    TaskList,
    /// Block quote item.
    Quote,
}

/// Recognizes the short prefixes used for fast Markdown entry.
#[must_use]
pub fn markdown_shortcut(prefix: &str) -> Option<MarkdownShortcut> {
    match prefix {
        "-" | "*" => Some(MarkdownShortcut::UnorderedList),
        "1." => Some(MarkdownShortcut::OrderedList),
        "- [ ]" => Some(MarkdownShortcut::TaskList),
        ">" => Some(MarkdownShortcut::Quote),
        value
            if (1..=6).contains(&value.chars().filter(|character| *character == '#').count())
                && value.chars().all(|character| character == '#') =>
        {
            Some(MarkdownShortcut::Heading(u8::try_from(value.len()).ok()?))
        }
        _ => None,
    }
}

/// A search hit in the current document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchMatch {
    /// Byte range in the source.
    pub range: Range<usize>,
    /// One-based line number.
    pub line: usize,
    /// One-based column in characters.
    pub column: usize,
}

/// Searches all non-overlapping matches.
#[must_use]
pub fn find_matches(source: &str, query: &str, case_sensitive: bool) -> Vec<SearchMatch> {
    find_matches_with_options(source, query, case_sensitive, false)
}

/// Searches all non-overlapping matches with optional whole-word matching.
#[must_use]
pub fn find_matches_with_options(
    source: &str,
    query: &str,
    case_sensitive: bool,
    whole_word: bool,
) -> Vec<SearchMatch> {
    find_matches_with_search_options(source, query, case_sensitive, whole_word, false)
}

/// Searches with case, whole-word and regular-expression options.
#[must_use]
pub fn find_matches_with_search_options(
    source: &str,
    query: &str,
    case_sensitive: bool,
    whole_word: bool,
    regular_expression: bool,
) -> Vec<SearchMatch> {
    if query.is_empty() {
        return Vec::new();
    }
    let pattern_source = if regular_expression {
        query.to_owned()
    } else {
        regex::escape(query)
    };
    let Ok(pattern) = regex::RegexBuilder::new(&pattern_source)
        .case_insensitive(!case_sensitive)
        .build()
    else {
        return vec![];
    };
    let mut line = 1;
    let mut column = 1;
    let mut previous = 0;
    pattern
        .find_iter(source)
        .filter(|m| {
            !whole_word
                || (!is_word_character(source[..m.start()].chars().next_back())
                    && !is_word_character(source[m.end()..].chars().next()))
        })
        .map(|m| {
            for ch in source[previous..m.start()].chars() {
                if ch == '\n' {
                    line += 1;
                    column = 1;
                } else {
                    column += 1;
                }
            }
            previous = m.start();
            SearchMatch {
                range: m.range(),
                line,
                column,
            }
        })
        .collect()
}

fn is_word_character(character: Option<char>) -> bool {
    character.is_some_and(|value| value == '_' || value.is_alphanumeric())
}

/// Replaces all matches and returns the number of replacements.
#[must_use]
pub fn replace_all(
    source: &str,
    query: &str,
    replacement: &str,
    case_sensitive: bool,
) -> (String, usize) {
    replace_all_with_options(source, query, replacement, case_sensitive, false)
}

/// Replaces all matches with optional whole-word matching.
#[must_use]
pub fn replace_all_with_options(
    source: &str,
    query: &str,
    replacement: &str,
    case_sensitive: bool,
    whole_word: bool,
) -> (String, usize) {
    replace_all_with_search_options(
        source,
        query,
        replacement,
        case_sensitive,
        whole_word,
        false,
    )
}

/// Replaces all matches with case, whole-word and regular-expression options.
#[must_use]
pub fn replace_all_with_search_options(
    source: &str,
    query: &str,
    replacement: &str,
    case_sensitive: bool,
    whole_word: bool,
    regular_expression: bool,
) -> (String, usize) {
    let matches = find_matches_with_search_options(
        source,
        query,
        case_sensitive,
        whole_word,
        regular_expression,
    );
    if matches.is_empty() {
        return (source.to_owned(), 0);
    }
    let mut output = String::with_capacity(source.len());
    let mut cursor = 0;
    for hit in &matches {
        output.push_str(&source[cursor..hit.range.start]);
        output.push_str(replacement);
        cursor = hit.range.end;
    }
    output.push_str(&source[cursor..]);
    (output, matches.len())
}

/// A document currently open in the editor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditorSession {
    /// Document path.
    pub path: PathBuf,
    /// Editable text buffer.
    pub buffer: TextBuffer,
    /// Whether the document differs from the last saved version.
    pub dirty: bool,
}

impl EditorSession {
    /// Opens a document from disk and parses its initial Markdown model.
    /// # Errors
    /// Returns read and UTF-8 decoding errors.
    pub fn open(path: impl AsRef<Path>) -> io::Result<Self> {
        let path = path.as_ref().to_path_buf();
        let source = read_text(&path)?;
        let _document = Document::parse(&source);
        Ok(Self {
            path,
            buffer: TextBuffer::new(source),
            dirty: false,
        })
    }

    /// Creates a new unsaved session.
    #[must_use]
    pub fn new(path: PathBuf, source: String) -> Self {
        Self {
            path,
            buffer: TextBuffer::new(source),
            dirty: false,
        }
    }

    /// Applies a command and marks the session dirty when text changed.
    pub fn apply(&mut self, command: Command) -> bool {
        let changed = self.buffer.apply(command);
        self.dirty |= changed;
        changed
    }

    /// Saves the current source atomically.
    /// # Errors
    /// Returns the write error and keeps the session dirty.
    pub fn save(&mut self) -> io::Result<()> {
        write_text_atomic(&self.path, self.buffer.source())?;
        self.dirty = false;
        Ok(())
    }

    /// Returns the current source.
    #[must_use]
    pub fn source(&self) -> &str {
        self.buffer.source()
    }
}

fn clamp_boundary(text: &str, position: usize) -> usize {
    let mut position = position.min(text.len());
    while position > 0 && !text.is_char_boundary(position) {
        position -= 1;
    }
    position
}

fn clamp_range(text: &str, range: Range<usize>) -> Range<usize> {
    let start = clamp_boundary(text, range.start);
    let end = clamp_boundary(text, range.end).max(start);
    start..end
}

fn previous_boundary(text: &str, position: usize) -> usize {
    let mut position = position.saturating_sub(1);
    while position > 0 && !text.is_char_boundary(position) {
        position -= 1;
    }
    position
}

fn next_boundary(text: &str, position: usize) -> usize {
    let mut position = position.saturating_add(1).min(text.len());
    while position < text.len() && !text.is_char_boundary(position) {
        position += 1;
    }
    position
}

#[cfg(test)]
mod tests {
    use super::{
        Command, EditorSession, MarkdownShortcut, TextBuffer, find_matches,
        find_matches_with_options, find_matches_with_search_options, markdown_shortcut,
        replace_all,
    };

    #[test]
    fn edits_utf8_and_round_trips_undo_redo() {
        let mut buffer = TextBuffer::new("你好");
        buffer.set_cursor(3);
        assert!(buffer.apply(Command::Insert("，世界".into())));
        assert_eq!(buffer.source(), "你，世界好");
        assert!(buffer.undo());
        assert_eq!(buffer.source(), "你好");
        assert!(buffer.redo());
        assert_eq!(buffer.source(), "你，世界好");
    }

    #[test]
    fn finds_and_replaces_with_line_information() {
        assert_eq!(replace_all("İ中文\u{212a}", "k", "!", false).0, "İ中文!");
        let source = "one\nTwo two";
        let hits = find_matches(source, "two", false);
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].line, 2);
        let (updated, count) = replace_all(source, "two", "X", false);
        assert_eq!((updated, count), ("one\nX X".into(), 2));
    }

    #[test]
    fn whole_word_search_does_not_match_inside_words() {
        let hits = find_matches_with_options("cat scatter 猫猫 猫", "cat", false, true);
        assert_eq!(hits.len(), 1);
        let hits = find_matches_with_options("cat scatter 猫猫 猫", "猫", false, true);
        assert_eq!(hits.len(), 1);
        let hits =
            find_matches_with_search_options("item-1 item-22", r"item-\d+", true, false, true);
        assert_eq!(hits.len(), 2);
    }

    #[test]
    fn session_tracks_dirty_state() {
        let mut session = EditorSession::new("note.md".into(), "# Title".into());
        assert!(!session.dirty);
        assert!(session.apply(Command::Insert("!".into())));
        assert!(session.dirty);
    }

    #[test]
    fn recognizes_markdown_shortcuts() {
        assert_eq!(markdown_shortcut("###"), Some(MarkdownShortcut::Heading(3)));
        assert_eq!(markdown_shortcut("- [ ]"), Some(MarkdownShortcut::TaskList));
        assert_eq!(markdown_shortcut("x"), None);
    }
}
