//! Editing items: input rules (name, tags, URL), saving and deleting. Spec: docs/spec/editor.md,
//! docs/spec/library.md#items; name rules: docs/DECISIONS.md, "index".

use crate::index::{self, Entry};
use crate::library::Item;
use std::path::Path;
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

/// Why `name` can't be the name of `items[i]`, if it can't.
pub fn name_error(name: &str, items: &[Item], i: usize) -> Option<&'static str> {
    if name.is_empty() {
        return Some("Name can't be empty");
    }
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
    let lower = name.to_lowercase();
    let clash = items.iter().enumerate().any(|(j, other)| {
        j != i && other.folder == items[i].folder && other.name.to_lowercase() == lower
    });
    clash.then_some("Another item in this folder has this name")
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

/// Save `edit` to `items[i]`: rename its file when the name changed, then store tags and URL
/// in the index. Returns the updated item.
pub fn save(root: &Path, items: &[Item], i: usize, edit: &Edit) -> Result<Item, String> {
    let item = &items[i];
    let mut saved = item.clone();
    if edit.name != item.name {
        if let Some(e) = name_error(&edit.name, items, i) {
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
    let stored = store(root, item, &saved);
    if let Err(e) = stored {
        if saved.path != item.path {
            let _ = std::fs::rename(&saved.path, &item.path); // keep file and index in step
        }
        return Err(format!("Can't save the index: {e}"));
    }
    Ok(saved)
}

/// Replace `old`'s index entry with one for `new` (none when it has neither tags nor URL).
fn store(root: &Path, old: &Item, new: &Item) -> std::io::Result<()> {
    let mut index = index::load(root)?;
    let old_path = index::relative(root, &old.path);
    let previous = index.entries.iter().position(|e| e.path == old_path);
    let previous = previous.map(|p| index.entries.remove(p));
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

/// Delete the item's file and index entry, permanently (spec: no trash in the MVP).
pub fn delete(root: &Path, item: &Item) -> Result<(), String> {
    if !item.missing {
        std::fs::remove_file(&item.path).map_err(|e| format!("Can't delete: {e}"))?;
    }
    let mut index = index::load(root).map_err(|e| e.to_string())?;
    let path = index::relative(root, &item.path);
    let before = index.entries.len();
    index.entries.retain(|e| e.path != path);
    if index.entries.len() != before {
        index::save(root, &index).map_err(|e| format!("Can't save the index: {e}"))?;
    }
    Ok(())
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
    fn names_must_be_portable_and_unique_in_their_folder() {
        let items = [item("", "cat"), item("", "dog"), item("memes", "Dog")];
        assert_eq!(name_error("kitty", &items, 0), None);
        assert_eq!(name_error("Cat", &items, 0), None, "own name in other case");
        assert_eq!(name_error("Dog", &items, 2), None, "own name");
        assert_eq!(
            name_error("dog", &items, 2),
            None,
            "same name in another folder"
        );
        for bad in [
            "DOG", "", "a/b", "a:b", "what?", ".hidden", "end.", "end ", "con", "Nul.x",
        ] {
            assert!(name_error(bad, &items, 0).is_some(), "{bad:?} accepted");
        }
    }
}
