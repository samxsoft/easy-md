//! On-disk Notes hierarchy. Paths are the identity shared by tree, cards and tabs.
use std::{
    fs, io,
    path::{Component, Path, PathBuf},
    time::SystemTime,
};

/// Whether a file has a PDF extension, independent of case.
#[must_use]
pub fn is_pdf(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
}

/// A folder, Markdown file or PDF in the current library.
#[derive(Debug, Clone)]
pub struct Entry {
    /// Full path, preserving OS encoding.
    pub path: PathBuf,
    /// A folder can have zero children.
    pub folder: bool,
    /// Last disk modification, for ordering.
    pub modified: SystemTime,
    /// Creation time, falling back to modification time when unavailable.
    pub created: SystemTime,
    /// Immediate visible children.
    pub children: Vec<Entry>,
    /// Up to three note paths, newest first, including descendants.
    pub papers: Vec<PathBuf>,
}

impl Entry {
    /// A PDF document, excluding directories with a .pdf suffix.
    #[must_use]
    pub fn is_pdf(&self) -> bool {
        !self.folder && is_pdf(&self.path)
    }

    /// Sidebar label, omitting a document's extension.
    #[must_use]
    pub fn name(&self) -> String {
        let name = if self.folder {
            self.path.file_name()
        } else {
            self.path.file_stem()
        };
        name.unwrap_or(self.path.as_os_str())
            .to_string_lossy()
            .into_owned()
    }
    /// Locate an item by its exact path.
    #[must_use]
    pub fn get(&self, path: &Path) -> Option<&Self> {
        if path == self.path {
            return Some(self);
        }
        self.children
            .iter()
            .find(|e| path.starts_with(&e.path))?
            .get(path)
    }
    /// Flatten all descendants for workspace search.
    pub fn collect<'a>(&'a self, output: &mut Vec<&'a Self>) {
        for child in &self.children {
            output.push(child);
            child.collect(output);
        }
    }
}

/// A snapshot of a workspace with a separate list of inaccessible paths.
#[derive(Debug)]
pub struct Library {
    /// Top-level folder.
    pub root: Entry,
    /// Unreadable entries encountered during traversal.
    pub skipped: Vec<PathBuf>,
}

impl Library {
    /// Scan once and propagate the top three documents up the tree.
    /// # Errors
    /// Returns an error if the library root cannot be opened.
    pub fn scan(root: &Path, recent: &[PathBuf]) -> io::Result<Self> {
        let mut skipped = vec![];
        let (root, _) = visit(root, recent, &mut skipped)?;
        Ok(Self { root, skipped })
    }
}

type Rank = (usize, SystemTime, PathBuf);

fn visit(
    path: &Path,
    recent: &[PathBuf],
    skipped: &mut Vec<PathBuf>,
) -> io::Result<(Entry, Vec<Rank>)> {
    let meta = path.symlink_metadata()?;
    let folder = meta.is_dir();
    let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
    let mut children = Vec::new();
    let mut best = Vec::new();
    if folder {
        for result in fs::read_dir(path)? {
            let Ok(item) = result else {
                skipped.push(path.to_owned());
                continue;
            };
            let target = item.path();
            let name = item.file_name();
            let name = name.to_string_lossy();
            if (folder && name.ends_with(".assets"))
                || name.starts_with('.')
                || name.ends_with(".assets")
            {
                continue;
            }
            let Ok(kind) = item.file_type() else {
                skipped.push(target);
                continue;
            };
            if !(kind.is_dir()
                || kind.is_file()
                    && (is_pdf(&target)
                        || target.extension().is_some_and(|e| {
                            e.eq_ignore_ascii_case("md") || e.eq_ignore_ascii_case("markdown")
                        })))
            {
                continue;
            }
            match visit(&target, recent, skipped) {
                Ok((entry, top)) => {
                    children.push(entry);
                    best.extend(top);
                    best.sort_by(|a: &Rank, b| {
                        b.0.cmp(&a.0).then(b.1.cmp(&a.1)).then(a.2.cmp(&b.2))
                    });
                    best.truncate(3);
                }
                Err(_) => skipped.push(target),
            }
        }
        children.sort_by(|a, b| b.folder.cmp(&a.folder).then(a.path.cmp(&b.path)));
    } else if !is_pdf(path) {
        let score = recent
            .iter()
            .position(|p| p == path)
            .map_or(0, |i| recent.len() - i);
        best.push((score, modified, path.to_owned()));
    }
    let papers = best.iter().map(|x| x.2.clone()).collect();
    Ok((
        Entry {
            path: path.to_owned(),
            folder,
            modified,
            created: meta.created().unwrap_or(modified),
            children,
            papers,
        },
        best,
    ))
}

fn child_path(parent: &Path, name: &str, extension: Option<&str>) -> io::Result<PathBuf> {
    let name = name.trim();
    if (extension.is_none() && name.ends_with(".assets"))
        || name.starts_with('.')
        || name.ends_with('.')
        || name.contains(['/', '\\', ':', '\n', '\r'])
        || !matches!(
            Path::new(name).components().collect::<Vec<_>>()[..],
            [Component::Normal(_)]
        )
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "请输入有效名称，不能包含路径",
        ));
    }
    let mut dest = parent.join(name);
    if let Some(ext) = extension
        && !dest.extension().is_some_and(|e| {
            e.eq_ignore_ascii_case(ext) || (ext == "md" && e.eq_ignore_ascii_case("markdown"))
        })
    {
        dest.as_mut_os_string().push(format!(".{ext}"));
    }
    Ok(dest)
}

/// Create a new empty note or folder, never truncating an existing note.
/// # Errors
/// Returns invalid name, duplicate or filesystem errors.
pub fn create_child(parent: &Path, name: &str, folder: bool) -> io::Result<PathBuf> {
    let dest = child_path(parent, name, (!folder).then_some("md"))?;
    if folder {
        fs::create_dir(&dest)?;
    } else {
        fs::File::create_new(&dest)?;
    }
    Ok(dest)
}

/// Rename a library entry or move it to a different category.
/// # Errors
/// Rejects conflicting destinations, recursive moves and paths outside the library.
pub fn relocate(root: &Path, from: &Path, parent: &Path, name: &str) -> io::Result<PathBuf> {
    relocate_between(root, root, from, parent, name)
}

/// Move an item between registered libraries using a single filesystem rename.
/// # Errors
/// Rejects moves outside either root, cross-device moves, cycles and collisions.
pub fn relocate_between(
    root: &Path,
    destination: &Path,
    from: &Path,
    parent: &Path,
    name: &str,
) -> io::Result<PathBuf> {
    let base = root.canonicalize()?;
    let other = destination.canonicalize()?;
    let src = from.canonicalize()?;
    let dst = parent.canonicalize()?;
    if !src.starts_with(&base)
        || !dst.starts_with(&other)
        || from.symlink_metadata()?.is_symlink()
        || src == base
        || dst.starts_with(&src)
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "不能移至该文件夹",
        ));
    }
    let extension = if from.is_dir() {
        None
    } else if is_pdf(from) {
        from.extension().and_then(|e| e.to_str())
    } else {
        Some("md")
    };
    let target = child_path(parent, name, extension)?;
    if target.symlink_metadata().is_ok() {
        return Err(io::Error::new(io::ErrorKind::AlreadyExists, "已有同名项目"));
    }
    fs::rename(from, &target)?;
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pdf_is_listed_without_becoming_a_note_or_changing_extension() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let pdf = root.join("说明.PDF");
        fs::write(&pdf, [0xff, 0xfe]).unwrap();
        let folder = create_child(root, "资料.pdf", true).unwrap();
        let lib = Library::scan(root, std::slice::from_ref(&pdf)).unwrap();
        assert!(lib.root.get(&pdf).unwrap().is_pdf());
        assert!(!lib.root.get(&folder).unwrap().is_pdf());
        assert_eq!(lib.root.papers, [] as [PathBuf; 0]);
        let target = relocate(root, &pdf, &folder, "附件").unwrap();
        assert_eq!(target, folder.join("附件.PDF"));
        assert_eq!(fs::read(target).unwrap(), [0xff, 0xfe]);
    }

    #[test]
    fn cards_count_direct_entries_but_rank_nested_notes() {
        let dir = tempfile::tempdir().unwrap();
        let a = create_child(dir.path(), "自然", true).unwrap();
        let b = create_child(&a, "山", true).unwrap();
        let paths: Vec<_> = (0..5)
            .map(|i| create_child(&b, &format!("笔记{i}"), false).unwrap())
            .collect();
        create_child(&a, "空分类", true).unwrap();
        fs::write(a.join("ignored.txt"), "").unwrap();
        let library = Library::scan(dir.path(), &paths).unwrap();
        let entry = library.root.get(&a).unwrap();
        assert_eq!(entry.children.len(), 2);
        assert_eq!(entry.papers, paths[..3]);
        assert!(entry.children.iter().any(|e| e.papers.is_empty()));
    }
    #[test]
    fn moving_preserves_content_and_rejects_conflicts() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let a = create_child(root, "旧", true).unwrap();
        let b = create_child(&a, "新", true).unwrap();
        let note = create_child(&a, "草稿", false).unwrap();
        fs::write(&note, "正文").unwrap();
        assert!(create_child(&a, "../bad", false).is_err());
        assert!(relocate(root, &a, &b, "循环").is_err());
        let target = relocate(root, &note, &b, "新名").unwrap();
        assert!(create_child(&b, "新名", false).is_err());
        assert_eq!(fs::read_to_string(target).unwrap(), "正文");
    }
}
