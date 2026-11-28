//! The library: one self-contained folder holding the media, its subfolders and the index.
//! Spec: docs/spec/library.md.

use std::path::PathBuf;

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
