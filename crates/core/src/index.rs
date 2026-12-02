//! The index: what the app knows about items beyond their files (tags, hosting URL), stored in a
//! hidden folder inside the library so it moves with it. Spec: docs/spec/library.md;
//! format and rename detection: docs/DECISIONS.md, "index".

use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Component, Path};

/// Hidden, so the scan skips it. Library settings live here too (`crate::config`).
pub(crate) const DIR: &str = ".me-dio-picker";
const FILE: &str = "index.json";

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Index {
    pub entries: Vec<Entry>,
}

/// One item with tags or a URL. Items without either have no entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    /// Path relative to the library root, `/`-separated.
    pub path: String,
    /// File length and BLAKE3 hash, to find the file again after it is renamed or moved outside the app.
    pub len: u64,
    pub hash: String,
    /// File modification time (seconds since 1970) when saved; orders the item while its file is missing.
    pub modified: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// The library's index; empty when there is none yet. A damaged index is an error, never
/// silently replaced, so the user's tags are not lost.
pub fn load(root: &Path) -> io::Result<Index> {
    match std::fs::read(root.join(DIR).join(FILE)) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("damaged index: {e}"))),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Index::default()),
        Err(e) => Err(e),
    }
}

pub fn save(root: &Path, index: &Index) -> io::Result<()> {
    write_atomic(
        &root.join(DIR).join(FILE),
        &serde_json::to_vec_pretty(index)?,
    )
}

/// Write then rename, so a crash never leaves a half-written file. Creates missing folders.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    write_atomic_mode(path, bytes, 0o666)
}

/// [`write_atomic`] with Unix permissions `mode` (before the umask), set when the file is
/// created, so a secret is never readable by others, not even for a moment.
pub(crate) fn write_atomic_mode(path: &Path, bytes: &[u8], mode: u32) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(format!(".tmp{}", std::process::id()));
    // A leftover from a crash would keep its own permissions.
    let _ = std::fs::remove_file(&tmp);
    let mut options = std::fs::File::options();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, mode);
    #[cfg(not(unix))]
    let _ = mode;
    io::Write::write_all(&mut options.open(&tmp)?, bytes)?;
    std::fs::rename(tmp, path)
}

pub fn hash(path: &Path) -> io::Result<String> {
    Ok(blake3::Hasher::new()
        .update_reader(std::fs::File::open(path)?)?
        .finalize()
        .to_hex()
        .to_string())
}

/// `path` relative to `root`, `/`-separated, as entries store it.
pub fn relative(root: &Path, path: &Path) -> String {
    let rel = path.strip_prefix(root).unwrap_or(path);
    rel.components()
        .filter_map(|c| match c {
            Component::Normal(s) => Some(s.to_string_lossy()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/")
}
