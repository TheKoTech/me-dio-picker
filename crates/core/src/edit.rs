//! Editing items: input rules (name, folder, tags, URL), and the [`Library`] methods that save
//! new and existing items and delete them. Spec: docs/spec/editor.md, docs/spec/library.md#items; name rules:
//! docs/DECISIONS.md, "index".

use crate::import::Staged;
use crate::index::{self, Entry};
use crate::library::{Item, Library};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Characters Windows rejects in file names; banned everywhere so the library stays portable.
const FORBIDDEN: &[char] = &['<', '>', ':', '"', '/', '\\', '|', '?', '*'];
const RESERVED: &[&str] = &[
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];
/// File names are limited to 255 bytes; leave room for the extension.
const MAX_NAME_BYTES: usize = 240;

/// What the editor saves for an item.
#[derive(Debug, Clone)]
pub struct Edit {
    pub name: String,
    pub tags: Vec<String>,
    pub url: Option<String>,
}

/// Why `name` can't be the name of an item in `folder`, if it can't. `except` is the item
/// being renamed, which may keep its own name.
fn name_error(
    name: &str,
    folder: &Path,
    items: &[Item],
    except: Option<usize>,
) -> Option<&'static str> {
    if name.is_empty() {
        return Some("Name can't be empty");
    }
    if let Some(e) = segment_error(name) {
        return Some(e);
    }
    let lower = name.to_lowercase();
    let clash = items.iter().enumerate().any(|(j, other)| {
        Some(j) != except && other.folder == folder && other.name.to_lowercase() == lower
    });
    clash.then_some("Another item in this folder has this name")
}

/// Why `folder` (a subpath typed by the user) can't hold a new item, if it can't. Empty is the root.
/// Spaces around the whole input are ignored.
pub fn folder_error(folder: &str) -> Option<String> {
    let folder = folder.trim().trim_end_matches('/');
    if folder.is_empty() {
        return None;
    }
    folder.split('/').find_map(|segment| {
        if segment.is_empty() || segment == "." || segment == ".." {
            return Some("Folder must stay inside the library".into());
        }
        // "Name can't …" becomes "Folder name can't …".
        segment_error(segment).map(|e| format!("Folder {}", e.replacen("Name", "name", 1)))
    })
}

/// `folder` as typed, as a library subpath.
pub fn folder_path(folder: &str) -> PathBuf {
    PathBuf::from(folder.trim().trim_end_matches('/'))
}

/// Rules shared by names and folder segments: portable on every major OS.
fn segment_error(name: &str) -> Option<&'static str> {
    if name
        .chars()
        .any(|c| c.is_control() || FORBIDDEN.contains(&c))
    {
        return Some(r#"Name can't contain < > : " / \ | ? *"#);
    }
    if name.starts_with('.') {
        return Some("Name can't start with a dot");
    }
    if name.ends_with(['.', ' ']) {
        return Some("Name can't end with a dot or a space");
    }
    let base = name.split('.').next().unwrap_or(name).trim_end();
    if RESERVED.contains(&base.to_lowercase().as_str()) {
        return Some("Name is reserved on Windows");
    }
    if name.len() > MAX_NAME_BYTES {
        return Some("Name is too long");
    }
    None
}

/// Comma-separated tags, trimmed, lowercase, spaces inside a tag turned into `_`, empty and
/// repeated ones dropped. Spec: `Cat, funny , cat,,` becomes `cat, funny`.
pub fn parse_tags(text: &str) -> Vec<String> {
    let mut tags: Vec<String> = Vec::new();
    for tag in text.split(',') {
        let tag = tag
            .split_whitespace()
            .collect::<Vec<_>>()
            .join("_")
            .to_lowercase();
        if !tag.is_empty() && !tags.contains(&tag) {
            tags.push(tag);
        }
    }
    tags
}

/// An empty input means no URL; otherwise it must be an http(s) link.
pub fn parse_url(text: &str) -> Result<Option<String>, &'static str> {
    let url = text.trim();
    if url.is_empty() {
        return Ok(None);
    }
    let lower = url.to_lowercase();
    let rest = ["https://", "http://"]
        .iter()
        .find_map(|scheme| lower.strip_prefix(scheme));
    match rest {
        Some(rest) if !rest.is_empty() && !url.contains(char::is_whitespace) => {
            Ok(Some(url.to_owned()))
        }
        _ => Err("URL must start with http:// or https://"),
    }
}

impl Library {
    /// Why `name` can't be the name of an item in `folder`, if it can't. `except` is the item
    /// being renamed, which may keep its own name.
    pub fn name_error(
        &self,
        name: &str,
        folder: &Path,
        except: Option<usize>,
    ) -> Option<&'static str> {
        name_error(name, folder, &self.items, except)
    }

    /// Save `edit` to item `i`: rename its file when the name changed, then store tags and URL
    /// in the index.
    pub fn save(&mut self, i: usize, edit: &Edit) -> Result<(), String> {
        let item = &self.items[i];
        let mut saved = item.clone();
        if edit.name != item.name {
            if let Some(e) = self.name_error(&edit.name, &item.folder, Some(i)) {
                return Err(e.into());
            }
            if item.missing {
                return Err("The file is missing, so it can't be renamed".into());
            }
            let mut file_name = edit.name.clone();
            if let Some(ext) = item.path.extension() {
                file_name = format!("{file_name}.{}", ext.to_string_lossy());
            }
            let to = item.path.with_file_name(file_name);
            // Another file (not a library item, or a case-only rename on a case-insensitive disk).
            let same_file =
                to.to_string_lossy().to_lowercase() == item.path.to_string_lossy().to_lowercase();
            if to.exists() && !same_file {
                return Err("A file with this name already exists".into());
            }
            std::fs::rename(&item.path, &to).map_err(|e| format!("Can't rename: {e}"))?;
            saved.path = to;
            saved.name = edit.name.clone();
        }
        saved.tags = edit.tags.clone();
        saved.url = edit.url.clone();
        let stored = store(&self.root, Some(item), &saved);
        if let Err(e) = stored {
            if saved.path != item.path {
                let _ = std::fs::rename(&saved.path, &item.path); // keep file and index in step
            }
            return Err(format!("Can't save the index: {e}"));
        }
        self.items[i] = saved;
        Ok(())
    }

    /// Copy `staged` into `folder` (created when missing) as a new item named by `edit`.
    /// Returns its index: 0, as the newest item.
    pub fn add(&mut self, staged: &Staged, folder: &str, edit: &Edit) -> Result<usize, String> {
        if let Some(e) = folder_error(folder) {
            return Err(e);
        }
        let folder = folder_path(folder);
        if let Some(e) = self.name_error(&edit.name, &folder, None) {
            return Err(e.into());
        }
        let dir = self.root.join(&folder);
        std::fs::create_dir_all(&dir).map_err(|e| format!("Can't create the folder: {e}"))?;
        let path = dir.join(format!("{}.{}", edit.name, staged.ext));
        if path.exists() {
            return Err("A file with this name already exists".into());
        }
        std::fs::copy(&staged.path, &path).map_err(|e| format!("Can't copy the file: {e}"))?;
        let item = Item {
            name: edit.name.clone(),
            folder,
            modified: std::fs::metadata(&path)
                .and_then(|m| m.modified())
                .unwrap_or_else(|_| SystemTime::now()),
            size: staged.size.or_else(|| crate::media::dimensions(&path)),
            tags: edit.tags.clone(),
            url: edit.url.clone(),
            missing: false,
            path,
        };
        if let Err(e) = store(&self.root, None, &item) {
            let _ = std::fs::remove_file(&item.path); // keep file and index in step
            return Err(format!("Can't save the index: {e}"));
        }
        self.items.insert(0, item);
        Ok(0)
    }

    /// Delete item `i`'s file and index entry, permanently (spec: no trash in the MVP).
    pub fn delete(&mut self, i: usize) -> Result<(), String> {
        let item = &self.items[i];
        if !item.missing {
            std::fs::remove_file(&item.path).map_err(|e| format!("Can't delete: {e}"))?;
        }
        let mut index = index::load(&self.root).map_err(|e| e.to_string())?;
        let path = index::relative(&self.root, &item.path);
        let before = index.entries.len();
        index.entries.retain(|e| e.path != path);
        if index.entries.len() != before {
            index::save(&self.root, &index).map_err(|e| format!("Can't save the index: {e}"))?;
        }
        self.items.remove(i);
        Ok(())
    }
}

/// Replace `old`'s index entry with one for `new` (none when it has neither tags nor URL).
fn store(root: &Path, old: Option<&Item>, new: &Item) -> std::io::Result<()> {
    let mut index = index::load(root)?;
    let previous = old.and_then(|old| {
        let old_path = index::relative(root, &old.path);
        let p = index.entries.iter().position(|e| e.path == old_path)?;
        Some(index.entries.remove(p))
    });
    if !new.tags.is_empty() || new.url.is_some() {
        // A missing file can't be hashed again; its entry keeps the old identity.
        let mut entry = match previous {
            Some(entry) if new.missing => entry,
            _ => {
                let meta = std::fs::metadata(&new.path)?;
                let since_1970 = meta
                    .modified()?
                    .duration_since(SystemTime::UNIX_EPOCH)
                    .unwrap_or_default();
                Entry {
                    path: String::new(),
                    len: meta.len(),
                    hash: index::hash(&new.path)?,
                    modified: since_1970.as_secs(),
                    tags: Vec::new(),
                    url: None,
                }
            }
        };
        entry.path = index::relative(root, &new.path);
        entry.tags = new.tags.clone();
        entry.url = new.url.clone();
        index.entries.push(entry);
    }
    index::save(root, &index)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn item(folder: &str, name: &str) -> Item {
        Item {
            path: PathBuf::from(folder).join(format!("{name}.gif")),
            name: name.into(),
            folder: folder.into(),
            modified: SystemTime::UNIX_EPOCH,
            size: None,
            tags: Vec::new(),
            url: None,
            missing: false,
        }
    }

    #[test]
    fn tags_are_cleaned_up() {
        assert_eq!(parse_tags("Cat, funny , cat,,"), ["cat", "funny"]);
        assert_eq!(parse_tags(" Happy  Dance ,meme"), ["happy_dance", "meme"]);
        assert!(parse_tags(" , ").is_empty());
    }

    #[test]
    fn urls_must_be_http_links() {
        assert_eq!(parse_url("  "), Ok(None));
        assert_eq!(
            parse_url(" https://tenor.com/x "),
            Ok(Some("https://tenor.com/x".into()))
        );
        assert!(parse_url("HTTP://a.b").unwrap().is_some());
        for bad in ["tenor.com/x", "ftp://a", "https://", "https://a b"] {
            assert!(parse_url(bad).is_err(), "{bad:?} accepted");
        }
    }

    #[test]
    fn folders_must_stay_inside_the_library() {
        for ok in ["", "memes", "memes/cats/", "Reaction GIFs", " memes/cats "] {
            assert_eq!(folder_error(ok), None, "{ok:?} rejected");
        }
        assert_eq!(folder_path(" memes/cats/ "), PathBuf::from("memes/cats"));
        for bad in ["/abs", "a/../b", "..", "a//b", ".hidden", "a/con", "a:b"] {
            assert!(folder_error(bad).is_some(), "{bad:?} accepted");
        }
    }

    #[test]
    fn names_must_be_portable_and_unique_in_their_folder() {
        let items = [item("", "cat"), item("", "dog"), item("memes", "Dog")];
        let error = |name, i: usize| name_error(name, &items[i].folder, &items, Some(i));
        assert_eq!(error("kitty", 0), None);
        assert_eq!(error("Cat", 0), None, "own name in other case");
        assert_eq!(error("Dog", 2), None, "own name");
        assert_eq!(error("dog", 2), None, "same name in another folder");
        assert!(
            name_error("cat", Path::new(""), &items, None).is_some(),
            "new item clash"
        );
        for bad in [
            "DOG", "", "a/b", "a:b", "what?", ".hidden", "end.", "end ", "con", "Nul.x",
        ] {
            assert!(error(bad, 0).is_some(), "{bad:?} accepted");
        }
    }
}
