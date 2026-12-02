//! Settings (docs/spec/settings.md): device settings in `~/.config/mdp/config.json`, with this
//! device's gallery list (docs/spec/galleries.md); library settings (the gallery name) in
//! `.me-dio-picker/settings.json` inside each gallery. Format: docs/DECISIONS.md, "settings".

use crate::index;
use serde::{Deserialize, Serialize};
use std::io;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};

/// Allowed minimum column widths in points (spec).
pub const COLUMN_WIDTHS: RangeInclusive<u32> = 80..=400;

/// What this device remembers. Missing fields take their default, so older files still load.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Narrowest grid column in points, within [`COLUMN_WIDTHS`].
    pub min_column_width: u32,
    /// Download `http://` links too, not only `https://`.
    pub allow_http: bool,
    /// Galleries known on this device, in the order they were added.
    pub galleries: Vec<Gallery>,
    /// The folder of the gallery opened last, which opens on start.
    pub last: Option<PathBuf>,
    /// The browser integration is on: the local endpoint listens (docs/spec/integrations.md).
    pub integration: bool,
    /// What integrations send with every request ([`new_key`]); empty until first switched on.
    pub integration_key: String,
}

/// A gallery in the device list. The name is a copy of the library settings' name, kept so the
/// list can show galleries whose folder is missing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Gallery {
    pub path: PathBuf,
    pub name: String,
}

/// What a gallery remembers inside its own folder, so it travels with it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LibrarySettings {
    pub name: String,
}

const LIBRARY_FILE: &str = "settings.json";

impl Default for Config {
    fn default() -> Self {
        Self {
            min_column_width: 140,
            allow_http: false,
            galleries: Vec::new(),
            last: None,
            integration: false,
            integration_key: String::new(),
        }
    }
}

impl Config {
    pub fn gallery(&self, path: &Path) -> Option<&Gallery> {
        self.galleries.iter().find(|g| g.path == path)
    }

    /// Add the gallery at `path`, or rename it when it is listed already.
    pub fn add(&mut self, path: &Path, name: &str) {
        match self.galleries.iter_mut().find(|g| g.path == path) {
            Some(g) => g.name = name.to_owned(),
            None => self.galleries.push(Gallery {
                path: path.to_owned(),
                name: name.to_owned(),
            }),
        }
    }

    pub fn remove(&mut self, path: &Path) {
        self.galleries.retain(|g| g.path != path);
    }

    /// The folder of the listed gallery `arg` names: a folder path, else a name (spec:
    /// docs/spec/cli.md, `--gallery`).
    pub fn find(&self, arg: &str) -> Result<PathBuf, String> {
        let path = folder_path(Path::new(arg));
        if self.gallery(&path).is_some() {
            return Ok(path);
        }
        let named: Vec<&Gallery> = self.galleries.iter().filter(|g| g.name == arg).collect();
        match named[..] {
            [g] => Ok(g.path.clone()),
            [] => Err(format!("No gallery named {arg}")),
            _ => Err(format!(
                "Several galleries are named {arg}; use the folder path"
            )),
        }
    }
}

/// `path` as the gallery list stores it: absolute, with links resolved when the folder exists.
pub fn folder_path(path: &Path) -> PathBuf {
    std::fs::canonicalize(path)
        .or_else(|_| std::path::absolute(path))
        .unwrap_or_else(|_| path.to_owned())
}

/// A gallery name as typed, trimmed; `None` when empty (spec: the only rule).
pub fn clean_name(text: &str) -> Option<&str> {
    Some(text.trim()).filter(|t| !t.is_empty())
}

/// The default name for a gallery in `folder`: the folder's name.
pub fn folder_name(folder: &Path) -> String {
    folder
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| folder.display().to_string())
}

/// The library settings in `root`, if it has any.
pub fn load_library(root: &Path) -> io::Result<Option<LibrarySettings>> {
    match std::fs::read(root.join(index::DIR).join(LIBRARY_FILE)) {
        Ok(bytes) => serde_json::from_slice(&bytes).map(Some).map_err(|e| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("damaged gallery settings: {e}"),
            )
        }),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

pub fn save_library(root: &Path, settings: &LibrarySettings) -> io::Result<()> {
    let path = root.join(index::DIR).join(LIBRARY_FILE);
    index::write_atomic(&path, &serde_json::to_vec_pretty(settings)?)
}

/// A new endpoint key: 32 random bytes from the OS, as hex.
pub fn new_key() -> io::Result<String> {
    let mut bytes = [0u8; 32];
    io::Read::read_exact(&mut std::fs::File::open("/dev/urandom")?, &mut bytes)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// `~/.config/mdp/config.json` (the platform's config folder elsewhere).
pub fn default_path() -> Option<PathBuf> {
    let dirs = directories::ProjectDirs::from("", "", "mdp")?;
    Some(dirs.config_dir().join("config.json"))
}

/// The config at `path`; the defaults when there is none yet. A damaged file is an error, so the
/// app can say so instead of silently replacing what the user wrote.
pub fn load(path: &Path) -> io::Result<Config> {
    let mut config: Config = match std::fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| {
            io::Error::new(io::ErrorKind::InvalidData, format!("damaged settings: {e}"))
        })?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => Config::default(),
        Err(e) => return Err(e),
    };
    config.min_column_width = config
        .min_column_width
        .clamp(*COLUMN_WIDTHS.start(), *COLUMN_WIDTHS.end());
    Ok(config)
}

/// Only the user can read the file: it holds the endpoint key.
pub fn save(path: &Path, config: &Config) -> io::Result<()> {
    index::write_atomic_mode(path, &serde_json::to_vec_pretty(config)?, 0o600)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_gives_defaults_and_saved_settings_load_back() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("mdp/config.json");
        assert_eq!(load(&path).unwrap(), Config::default());
        let config = Config {
            min_column_width: 200,
            allow_http: true,
            galleries: vec![Gallery {
                path: "/m/memes".into(),
                name: "Memes".into(),
            }],
            last: Some("/m/memes".into()),
            integration: true,
            integration_key: "k".into(),
        };
        save(&path, &config).unwrap();
        assert_eq!(load(&path).unwrap(), config);
        // The key is a secret: others can't read the file.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o077, 0, "mode {mode:o}");
        }
    }

    #[test]
    fn missing_fields_take_defaults_and_widths_are_kept_in_range() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("config.json");
        std::fs::write(&path, r#"{"min_column_width": 9000}"#).unwrap();
        let config = load(&path).unwrap();
        assert_eq!(config.min_column_width, 400);
        assert!(!config.allow_http);
    }

    #[test]
    fn a_damaged_file_is_an_error() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("config.json");
        std::fs::write(&path, "{ not json").unwrap();
        assert!(load(&path).is_err());
    }

    #[test]
    fn galleries_are_found_by_path_or_by_a_name_only_one_has() {
        let tmp = tempfile::tempdir().unwrap();
        let (a, b, c) = (
            tmp.path().join("a"),
            tmp.path().join("b"),
            tmp.path().join("c"),
        );
        for dir in [&a, &b, &c] {
            std::fs::create_dir(dir).unwrap();
        }
        let mut config = Config::default();
        config.add(&folder_path(&a), "Memes");
        config.add(&folder_path(&b), "Cats");
        config.add(&folder_path(&c), "Cats");
        assert_eq!(config.find("Memes").unwrap(), folder_path(&a));
        assert_eq!(config.find(c.to_str().unwrap()).unwrap(), folder_path(&c));
        assert_eq!(
            config.find("Cats").unwrap_err(),
            "Several galleries are named Cats; use the folder path"
        );
        assert_eq!(config.find("Dogs").unwrap_err(), "No gallery named Dogs");

        // Adding a listed folder renames it instead of listing it twice.
        config.add(&folder_path(&a), "Reactions");
        assert_eq!(config.galleries.len(), 3);
        assert_eq!(config.find("Reactions").unwrap(), folder_path(&a));
    }

    #[test]
    fn library_settings_live_in_the_library_folder() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(load_library(tmp.path()).unwrap(), None);
        let settings = LibrarySettings {
            name: "Memes".into(),
        };
        save_library(tmp.path(), &settings).unwrap();
        assert_eq!(load_library(tmp.path()).unwrap(), Some(settings));
        assert!(tmp.path().join(".me-dio-picker/settings.json").is_file());
    }

    #[test]
    fn names_are_trimmed_and_not_empty() {
        assert_eq!(clean_name("  Memes "), Some("Memes"));
        assert_eq!(clean_name("   "), None);
    }
}
