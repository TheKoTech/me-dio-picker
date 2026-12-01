//! The library: one self-contained folder holding the media, its subfolders and the index.
//! [`Library`] owns the folder and its items; changes to items go through its methods (saving,
//! adding, deleting in [`crate::edit`], duplicates in [`crate::import`]) so disk and memory stay
//! in step. Spec: docs/spec/library.md.

use crate::index::{self, Index};
use crate::media;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// One media file found in the library.
#[derive(Debug, Clone)]
pub struct Item {
    pub path: PathBuf,
    /// File name without its extension.
    pub name: String,
    /// Subpath relative to the library root; empty for the root.
    pub folder: PathBuf,
    /// Orders items, newest first: the file's modification time, which importing sets to the
    /// time it was added.
    pub modified: SystemTime,
    /// Pixel size; `None` when it can't be read (broken or missing files).
    pub size: Option<[u32; 2]>,
    /// Lowercase, no spaces (see [`crate::edit::parse_tags`]).
    pub tags: Vec<String>,
    /// Hosting URL.
    pub url: Option<String>,
    /// Indexed, but its file is gone (spec: kept with a "missing image" placeholder).
    pub missing: bool,
}

/// An open library: its folder and every item, newest first.
#[derive(Debug)]
pub struct Library {
    pub(crate) root: PathBuf,
    pub(crate) items: Vec<Item>,
}

impl Library {
    /// Create the library folder if needed (spec: created silently on startup), scan it and add
    /// what the index knows: tags and URLs, and indexed items whose file is gone.
    /// Scan the folder `root`. A missing folder is a `NotFound` error and is never recreated
    /// (spec: docs/spec/galleries.md#missing-galleries).
    pub fn open(root: &Path) -> std::io::Result<Self> {
        if !root.is_dir() {
            return Err(std::io::ErrorKind::NotFound.into());
        }
        let mut index = index::load(root)?;
        let mut items = scan(root);
        if attach(root, &mut index, &mut items) {
            index::save(root, &index)?;
        }
        sort_newest_first(&mut items);
        Ok(Self {
            root: root.to_path_buf(),
            items,
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Newest first.
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    /// Every tag in the library with the number of items using it, sorted by tag.
    pub fn tag_counts(&self) -> Vec<(String, usize)> {
        let mut counts: HashMap<&str, usize> = HashMap::new();
        for tag in self.items.iter().flat_map(|i| &i.tags) {
            *counts.entry(tag).or_default() += 1;
        }
        let mut tags: Vec<(String, usize)> =
            counts.into_iter().map(|(t, n)| (t.to_owned(), n)).collect();
        tags.sort();
        tags
    }
}

/// Give `items` their tags and URL from `index`. An entry whose path has no file follows a file
/// with the same content elsewhere (renamed or moved outside the app); the remaining ones are
/// added as missing items. Returns whether any entry moved, so the index needs saving.
fn attach(root: &Path, index: &mut Index, items: &mut Vec<Item>) -> bool {
    let at: HashMap<String, usize> = items
        .iter()
        .enumerate()
        .map(|(i, item)| (index::relative(root, &item.path), i))
        .collect();
    let mut item_of: Vec<Option<usize>> = index
        .entries
        .iter()
        .map(|e| at.get(&e.path).copied())
        .collect();
    let mut moved = false;
    let orphans: Vec<usize> = (0..item_of.len())
        .filter(|&e| item_of[e].is_none())
        .collect();
    if !orphans.is_empty() {
        let claimed: HashSet<usize> = item_of.iter().flatten().copied().collect();
        let lens: HashSet<u64> = orphans.iter().map(|&e| index.entries[e].len).collect();
        for (i, item) in items.iter().enumerate() {
            if claimed.contains(&i) {
                continue;
            }
            // Only files with an orphan's length are worth hashing.
            let Some(len) = std::fs::metadata(&item.path).ok().map(|m| m.len()) else {
                continue;
            };
            if !lens.contains(&len) {
                continue;
            }
            let Ok(hash) = index::hash(&item.path) else {
                continue;
            };
            let found = orphans.iter().copied().find(|&e| {
                item_of[e].is_none() && index.entries[e].len == len && index.entries[e].hash == hash
            });
            if let Some(e) = found {
                index.entries[e].path = index::relative(root, &item.path);
                item_of[e] = Some(i);
                moved = true;
            }
        }
    }
    for (entry, i) in index.entries.iter().zip(item_of) {
        match i {
            Some(i) => {
                items[i].tags = entry.tags.clone();
                items[i].url = entry.url.clone();
            }
            None => {
                let path = root.join(&entry.path);
                let folder = Path::new(&entry.path).parent().unwrap_or(Path::new(""));
                items.push(Item {
                    name: stem(&path),
                    folder: folder.to_path_buf(),
                    modified: SystemTime::UNIX_EPOCH + Duration::from_secs(entry.modified),
                    size: None,
                    tags: entry.tags.clone(),
                    url: entry.url.clone(),
                    missing: true,
                    path,
                });
            }
        }
    }
    moved
}

fn stem(path: &Path) -> String {
    path.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into()
}

fn sort_newest_first(items: &mut [Item]) {
    items.sort_by(|a, b| {
        b.modified
            .cmp(&a.modified)
            .then_with(|| a.path.cmp(&b.path))
    });
}

/// Every supported media file under `root`, recursively, newest first, without index data.
pub fn scan(root: &Path) -> Vec<Item> {
    let mut items = Vec::new();
    walk(root, |dir, path, meta| {
        items.push(Item {
            name: stem(&path),
            folder: dir.strip_prefix(root).unwrap_or(dir).to_path_buf(),
            modified: meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
            size: media::dimensions(&path),
            tags: Vec::new(),
            url: None,
            missing: false,
            path,
        });
    });
    sort_newest_first(&mut items);
    items
}

/// How many media files the library in `root` has, without opening them (the switcher's count).
pub fn count(root: &Path) -> usize {
    let mut n = 0;
    walk(root, |_, _, _| n += 1);
    n
}

/// Call `visit` with the folder, path and metadata of every supported media file under `root`.
/// Hidden entries (`.name`) are skipped: the app keeps its own data in one (docs/DECISIONS.md).
fn walk(root: &Path, mut visit: impl FnMut(&Path, PathBuf, std::fs::Metadata)) {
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
            } else if media::kind(&path).is_some() {
                visit(&dir, path, meta);
            }
        }
    }
}
