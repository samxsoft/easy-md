//! Local-first document storage.

use std::{
    collections::hash_map::DefaultHasher,
    fs::{self, File},
    hash::{Hash, Hasher},
    io::{self, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

mod assets;
pub use assets::{AssetFile, list_assets, rebase_relative_asset, remove_unused_assets};
pub use assets::{image_extension, store_picture};
mod catalog;
pub use catalog::{Entry, Library, create_child, is_pdf, relocate, relocate_between};

/// A Markdown file discovered in a workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileEntry {
    /// File path.
    pub path: PathBuf,
    /// File name.
    pub name: String,
    /// File size in bytes.
    pub size: u64,
}

/// A folder containing Markdown documents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Workspace {
    /// Workspace root directory.
    pub root: PathBuf,
}

impl Workspace {
    /// Creates a workspace handle.
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// Recursively scans Markdown files in lexical path order.
    /// # Errors
    /// Returns an error for inaccessible directories or file metadata.
    pub fn scan_markdown(&self) -> io::Result<Vec<FileEntry>> {
        let mut files = Vec::new();
        scan_dir(&self.root, &mut files)?;
        files.sort_by(|left, right| left.path.cmp(&right.path));
        Ok(files)
    }
}

fn scan_dir(path: &Path, files: &mut Vec<FileEntry>) -> io::Result<()> {
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let path = entry.path();
        let metadata = entry.metadata()?;
        if metadata.is_dir() {
            scan_dir(&path, files)?;
        } else if metadata.is_file()
            && path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("md"))
        {
            let name = path
                .file_name()
                .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
            files.push(FileEntry {
                path,
                name,
                size: metadata.len(),
            });
        }
    }
    Ok(())
}

/// Reads a UTF-8 document.
/// # Errors
/// Returns filesystem or decoding errors encountered while reading.
pub fn read_text(path: &Path) -> io::Result<String> {
    fs::read_to_string(path)
}

/// Writes a document through a temporary file and rename.
/// # Errors
/// Returns an error if writing, syncing or replacing the file fails.
pub fn write_text_atomic(path: &Path, source: &str) -> io::Result<()> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
    if let Ok(meta) = path.symlink_metadata() {
        if !meta.is_file() || meta.permissions().readonly() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "拒绝替换只读文件或链接",
            ));
        }
        temporary.as_file().set_permissions(meta.permissions())?;
    }
    temporary.write_all(source.as_bytes())?;
    temporary.as_file().sync_all()?;
    temporary.persist(path).map_err(|error| error.error)?;
    Ok(())
}
fn unique_suffix() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos())
}

/// A durable local history directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryStore {
    /// Root directory used for snapshots.
    pub root: PathBuf,
}

/// A small, durable recent-files list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentFiles {
    /// Text file used for the list.
    pub path: PathBuf,
    /// Maximum number of entries to retain.
    pub limit: usize,
}

impl RecentFiles {
    /// Creates a recent-files store.
    #[must_use]
    pub fn new(path: impl Into<PathBuf>, limit: usize) -> Self {
        Self {
            path: path.into(),
            limit: limit.max(1),
        }
    }

    /// Loads entries, newest first.
    /// # Errors
    /// Returns filesystem or decoding errors encountered while reading.
    pub fn list(&self) -> io::Result<Vec<PathBuf>> {
        if !self.path.exists() {
            return Ok(Vec::new());
        }
        Ok(fs::read_to_string(&self.path)?
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(PathBuf::from)
            .collect())
    }

    /// Records a path and writes the list atomically.
    /// # Errors
    /// Returns errors reading or persisting the recent list.
    pub fn record(&self, document: &Path) -> io::Result<()> {
        let mut entries = self.list()?;
        entries.retain(|entry| entry != document);
        entries.insert(0, document.to_path_buf());
        entries.truncate(self.limit);
        let source = entries
            .iter()
            .map(|entry| entry.to_string_lossy())
            .collect::<Vec<_>>()
            .join("\n");
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        write_text_atomic(&self.path, &source)
    }
}

impl HistoryStore {
    /// Creates a history store.
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// Stores a snapshot and returns its path.
    /// # Errors
    /// Returns directory creation or snapshot write errors.
    pub fn snapshot(&self, document_path: &Path, source: &str) -> io::Result<PathBuf> {
        let directory = self.root.join(path_key(document_path));
        fs::create_dir_all(&directory)?;
        let snapshot = directory.join(format!("{}.md", unique_suffix()));
        let mut file = File::create(&snapshot)?;
        file.write_all(source.as_bytes())?;
        file.sync_all()?;
        Ok(snapshot)
    }

    /// Lists snapshots from newest to oldest.
    /// # Errors
    /// Returns filesystem or decoding errors encountered while reading.
    pub fn list(&self, document_path: &Path) -> io::Result<Vec<PathBuf>> {
        let directory = self.root.join(path_key(document_path));
        if !directory.exists() {
            return Ok(Vec::new());
        }
        let mut snapshots = fs::read_dir(directory)?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|extension| extension == "md"))
            .collect::<Vec<_>>();
        snapshots.sort_by(|left, right| right.file_name().cmp(&left.file_name()));
        Ok(snapshots)
    }

    /// Removes snapshots older than the requested limit.
    ///
    /// # Errors
    /// Returns an error when the history directory cannot be read or a snapshot cannot be removed.
    pub fn prune(&self, document_path: &Path, limit: usize) -> io::Result<usize> {
        let snapshots = self.list(document_path)?;
        let mut removed = 0;
        for path in snapshots.into_iter().skip(limit.max(1)) {
            fs::remove_file(path)?;
            removed += 1;
        }
        Ok(removed)
    }
}

fn path_key(path: &Path) -> String {
    let mut hasher = DefaultHasher::new();
    path.to_string_lossy().hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// Compatibility alias retained for the initial scaffold.
/// # Errors
/// Returns filesystem or decoding errors encountered while reading.
pub fn read_document(path: &Path) -> io::Result<String> {
    read_text(path)
}

#[cfg(test)]
mod tests {
    use super::{HistoryStore, RecentFiles, Workspace, read_text, write_text_atomic};

    #[test]
    fn scans_markdown_recursively() {
        let root = std::env::temp_dir().join(format!("easy-md-scan-{}", std::process::id()));
        let nested = root.join("nested");
        std::fs::create_dir_all(&nested).expect("create workspace");
        std::fs::write(root.join("a.md"), "a").expect("write markdown");
        std::fs::write(nested.join("b.MD"), "b").expect("write markdown");
        std::fs::write(root.join("ignore.txt"), "x").expect("write text");
        let files = Workspace::new(&root)
            .scan_markdown()
            .expect("scan workspace");
        assert_eq!(files.len(), 2);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn atomic_write_and_history_round_trip() {
        let root = std::env::temp_dir().join(format!("easy-md-storage-{}", std::process::id()));
        std::fs::create_dir_all(&root).expect("create temp directory");
        let document = root.join("note.md");
        write_text_atomic(&document, "你好").expect("write document");
        assert_eq!(read_text(&document).expect("read document"), "你好");
        let history = HistoryStore::new(root.join("history"));
        history
            .snapshot(&document, "第一版")
            .expect("write snapshot");
        assert_eq!(history.list(&document).expect("list snapshots").len(), 1);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn recent_files_are_deduplicated_and_capped() {
        let root = std::env::temp_dir().join(format!("easy-md-recent-{}", std::process::id()));
        std::fs::create_dir_all(&root).expect("create temp directory");
        let recent = RecentFiles::new(root.join("recent.txt"), 2);
        recent.record(&root.join("a.md")).expect("record a");
        recent.record(&root.join("b.md")).expect("record b");
        recent.record(&root.join("a.md")).expect("record a again");
        assert_eq!(
            recent.list().expect("list recent"),
            vec![root.join("a.md"), root.join("b.md")]
        );
        let _ = std::fs::remove_dir_all(root);
    }
}
