//! The library: one self-contained folder holding the media, its subfolders and the index.
//! Spec: docs/spec/library.md.

use crate::media;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Folder name inside the user's pictures directory.
const DEFAULT_DIR_NAME: &str = "Me Dio Gallery";

/// Default library location: `<pictures dir>/Me Dio Gallery` (`~/Pictures/Me Dio Gallery` on Linux).
/// Falls back to `~/Pictures` when the platform reports no pictures directory.
pub fn default_dir() -> Option<PathBuf> {
    let user = directories::UserDirs::new()?;
    let pictures = user
        .picture_dir()
        .map(PathBuf::from)
        .unwrap_or_else(|| user.home_dir().join("Pictures"));
    Some(pictures.join(DEFAULT_DIR_NAME))
}

/// One media file found in the library.
#[derive(Debug, Clone)]
pub struct Item {
    pub path: PathBuf,
    /// File name without its extension.
    pub name: String,
    /// Subpath relative to the library root; empty for the root.
    pub folder: PathBuf,
    /// Stands in for "date added" until the index exists.
    pub modified: SystemTime,
    /// Pixel size; `None` when it can't be read (videos for now, broken files).
    pub size: Option<[u32; 2]>,
}

/// Create the library folder if needed (spec: created silently on startup), then scan it.
pub fn open(root: &Path) -> std::io::Result<Vec<Item>> {
    std::fs::create_dir_all(root)?;
    Ok(scan(root))
}

/// Every supported media file under `root`, recursively, newest first.
/// Hidden entries (`.name`) are skipped: the app keeps its own data in one (docs/DECISIONS.md).
pub fn scan(root: &Path) -> Vec<Item> {
    let mut items = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            if entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            let path = entry.path();
            let Ok(meta) = std::fs::metadata(&path) else {
                continue;
            };
            if meta.is_dir() {
                stack.push(path);
                continue;
            }
            let Some(kind) = media::kind(&path) else {
                continue;
            };
            items.push(Item {
                name: path
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into(),
                folder: dir.strip_prefix(root).unwrap_or(&dir).to_path_buf(),
                modified: meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                size: match kind {
                    media::Kind::Image => media::dimensions(&path),
                    media::Kind::Video => None,
                },
                path,
            });
        }
    }
    items.sort_by(|a, b| {
        b.modified
            .cmp(&a.modified)
            .then_with(|| a.path.cmp(&b.path))
    });
    items
}
