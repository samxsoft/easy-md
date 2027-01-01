//! Local images are copied into the note directory, never linked to a temporary drop path.
use std::{
    fs, io,
    path::{Path, PathBuf},
};

/// A local attachment discovered beside a Markdown note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetFile {
    /// Absolute path of the attachment.
    pub path: PathBuf,
    /// File size in bytes.
    pub size: u64,
}

/// Return the normalized extension for a supported dropped picture.
#[must_use]
pub fn image_extension(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?;
    ["png", "jpg", "jpeg", "gif", "webp"]
        .into_iter()
        .find(|v| ext.eq_ignore_ascii_case(v))
}

/// Store a new attachment without overwriting an existing picture and return its relative URL.
/// # Errors
/// Returns an error for unsupported, inaccessible or linked files and directories.
pub fn store_picture(note: &Path, file: &Path) -> io::Result<String> {
    let extension = image_extension(file).ok_or_else(|| io::Error::other("不支持的图片格式"))?;
    let parent = note
        .parent()
        .ok_or_else(|| io::Error::other("无法确定笔记位置"))?;
    let dir = parent.join("media.assets");
    if !file.symlink_metadata()?.is_file() {
        return Err(io::Error::other("请使用普通图片文件"));
    }
    if !dir.try_exists()? {
        fs::create_dir(&dir)?;
    }
    let meta = dir.symlink_metadata()?;
    if meta.is_symlink()
        || !meta.is_dir()
        || dir.canonicalize()?.parent() != Some(parent.canonicalize()?.as_path())
    {
        return Err(io::Error::other("图片目录不可用"));
    }
    let mut input = fs::File::open(file)?;
    let mut target = tempfile::Builder::new()
        .prefix("image-")
        .suffix(&format!(".{extension}"))
        .tempfile_in(&dir)?;
    io::copy(&mut input, &mut target)?;
    target.as_file().sync_all()?;
    let (_, path) = target.keep().map_err(|e| e.error)?;
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    Ok(format!("media.assets/{name}"))
}

/// Lists supported files in a note's shared `media.assets` directory.
///
/// # Errors
/// Returns an error when the asset directory cannot be read or is unsafe.
pub fn list_assets(note: &Path) -> io::Result<Vec<AssetFile>> {
    let parent = note
        .parent()
        .ok_or_else(|| io::Error::other("无法确定笔记位置"))?;
    let dir = parent.join("media.assets");
    if !dir.try_exists()? {
        return Ok(Vec::new());
    }
    let metadata = dir.symlink_metadata()?;
    if metadata.is_symlink() || !metadata.is_dir() {
        return Err(io::Error::other("图片目录不可用"));
    }
    let mut assets = fs::read_dir(&dir)?
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let path = entry.path();
            let metadata = path.symlink_metadata().ok()?;
            if metadata.is_file() && image_extension(&path).is_some() {
                Some(AssetFile {
                    path,
                    size: metadata.len(),
                })
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    assets.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(assets)
}

/// Removes unreferenced files from a note's local asset directory.
///
/// # Errors
/// Returns an error when the asset directory cannot be read or a file cannot be removed.
pub fn remove_unused_assets(note: &Path, referenced: &[PathBuf]) -> io::Result<Vec<PathBuf>> {
    let assets = list_assets(note)?;
    let mut removed = Vec::new();
    for asset in assets {
        if !referenced.iter().any(|path| path == &asset.path) {
            fs::remove_file(&asset.path)?;
            removed.push(asset.path);
        }
    }
    Ok(removed)
}

/// Re-bases a local relative asset URL when its Markdown file moves.
#[must_use]
pub fn rebase_relative_asset(from_dir: &Path, to_dir: &Path, reference: &str) -> Option<String> {
    if reference.contains(':') || reference.starts_with(['/', '\\']) {
        return None;
    }
    let target = from_dir
        .join(reference.replace("%20", " "))
        .canonicalize()
        .ok()?;
    let from = to_dir.canonicalize().ok()?;
    let from_components = from.components().collect::<Vec<_>>();
    let target_components = target.components().collect::<Vec<_>>();
    let common = from_components
        .iter()
        .zip(&target_components)
        .take_while(|(left, right)| left == right)
        .count();
    if common == 0 {
        return None;
    }
    let mut relative = PathBuf::new();
    for _ in common..from_components.len() {
        relative.push("..");
    }
    for component in target_components.iter().skip(common) {
        relative.push(component.as_os_str());
    }
    Some(relative.to_string_lossy().replace('\\', "/"))
}

#[cfg(test)]
mod tests {
    use super::{list_assets, rebase_relative_asset, remove_unused_assets};
    use std::fs;

    #[test]
    fn lists_and_removes_only_unreferenced_assets() {
        let dir = tempfile::tempdir().unwrap();
        let note = dir.path().join("note.md");
        let assets = dir.path().join("media.assets");
        fs::create_dir(&assets).unwrap();
        fs::write(assets.join("keep.png"), [1, 2, 3]).unwrap();
        fs::write(assets.join("unused.jpg"), [4, 5]).unwrap();
        fs::write(assets.join("ignore.txt"), [6]).unwrap();

        let listed = list_assets(&note).unwrap();
        assert_eq!(listed.len(), 2);
        let removed = remove_unused_assets(&note, &[assets.join("keep.png")]).unwrap();
        assert_eq!(removed, vec![assets.join("unused.jpg")]);
        assert!(assets.join("keep.png").exists());
        assert!(!assets.join("unused.jpg").exists());
    }

    #[test]
    fn rebases_relative_asset_when_a_note_moves() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("old");
        let new = dir.path().join("new");
        fs::create_dir_all(old.join("media.assets")).unwrap();
        fs::create_dir(&new).unwrap();
        fs::write(old.join("media.assets/picture.png"), [1]).unwrap();
        assert_eq!(
            rebase_relative_asset(&old, &new, "media.assets/picture.png").as_deref(),
            Some("../old/media.assets/picture.png")
        );
    }
}
