//! Clipboard output for the copy actions. Spec: docs/spec/gallery.md#actions.
//! Why arboard and `text/uri-list`: docs/DECISIONS.md, "copy actions".

use std::path::Path;

/// Where copy actions go. The app uses [`System`]; tests pass a fake so they never touch the real clipboard.
pub trait Clipboard {
    /// Put a file on the clipboard the way file managers do, so pasting it keeps the original
    /// file (animation included) instead of a still image.
    fn copy_file(&mut self, path: &Path) -> Result<(), String>;
    /// Put text on the clipboard (hosting URLs).
    fn copy_text(&mut self, text: &str) -> Result<(), String>;
}

/// The OS clipboard. On Wayland the copied data lives as long as the app does.
pub struct System(Result<arboard::Clipboard, String>);

impl System {
    pub fn new() -> Self {
        Self(arboard::Clipboard::new().map_err(|e| e.to_string()))
    }
}

impl Default for System {
    fn default() -> Self {
        Self::new()
    }
}

impl Clipboard for System {
    fn copy_file(&mut self, path: &Path) -> Result<(), String> {
        let clipboard = self.0.as_mut().map_err(|e| e.clone())?;
        clipboard
            .set()
            .file_list(&[path])
            .map_err(|e| e.to_string())
    }

    fn copy_text(&mut self, text: &str) -> Result<(), String> {
        let clipboard = self.0.as_mut().map_err(|e| e.clone())?;
        clipboard.set_text(text).map_err(|e| e.to_string())
    }
}
