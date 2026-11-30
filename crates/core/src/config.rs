//! Device settings in `~/.config/mdp/config.json` (docs/spec/settings.md). Library settings
//! (the gallery name) join with multiple galleries. Format: docs/DECISIONS.md, "settings".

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
}

impl Default for Config {
    fn default() -> Self {
        Self {
            min_column_width: 140,
            allow_http: false,
        }
    }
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

pub fn save(path: &Path, config: &Config) -> io::Result<()> {
    crate::index::write_atomic(path, &serde_json::to_vec_pretty(config)?)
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
        };
        save(&path, &config).unwrap();
        assert_eq!(load(&path).unwrap(), config);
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
}
