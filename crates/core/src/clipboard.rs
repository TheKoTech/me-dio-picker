//! The OS clipboard: copy actions (docs/spec/gallery.md#actions) and reading what to import or
//! paste (docs/spec/editor.md#add-dialog). Why arboard and `text/uri-list`: docs/DECISIONS.md,
//! "copy actions".

use std::path::{Path, PathBuf};

/// What the clipboard holds, in the order it is checked: files win over image data (file
/// managers), image data over text.
#[derive(Debug, Clone, PartialEq)]
pub enum Content {
    Files(Vec<PathBuf>),
    /// Pixels (e.g. "Copy image" in a browser), with the image's link when the copy offered one.
    Image {
        rgba: Vec<u8>,
        size: [u32; 2],
        source: Option<String>,
    },
    Text(String),
    Empty,
}

/// Where copy actions go and pastes come from. The app uses [`System`]; tests pass a fake so
/// they never touch the real clipboard.
pub trait Clipboard {
    /// Put a file on the clipboard the way file managers do, so pasting it keeps the original
    /// file (animation included) instead of a still image.
    fn copy_file(&mut self, path: &Path) -> Result<(), String>;
    /// Put text on the clipboard (hosting URLs).
    fn copy_text(&mut self, text: &str) -> Result<(), String>;
    fn read(&mut self) -> Content;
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

    fn read(&mut self) -> Content {
        let Ok(clipboard) = self.0.as_mut() else {
            return Content::Empty;
        };
        if let Ok(files) = clipboard.get().file_list()
            && !files.is_empty()
        {
            return Content::Files(files);
        }
        if let Ok(image) = clipboard.get().image() {
            let source = clipboard.get().html().ok().and_then(|h| image_source(&h));
            return Content::Image {
                rgba: image.bytes.into_owned(),
                size: [image.width as u32, image.height as u32],
                source,
            };
        }
        match clipboard.get().text() {
            Ok(text) if !text.is_empty() => Content::Text(text),
            _ => Content::Empty,
        }
    }
}

/// The `src` of the first `<img>` in copied HTML: browsers put it next to copied image data.
fn image_source(html: &str) -> Option<String> {
    let img = &html[html.find("<img")?..];
    let src = &img[img.find("src=")? + 4..];
    let quote = src.chars().next().filter(|c| *c == '"' || *c == '\'')?;
    let src = &src[1..];
    let src = &src[..src.find(quote)?];
    let src = src.replace("&amp;", "&");
    (src.starts_with("https://") || src.starts_with("http://")).then_some(src)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copied_html_gives_the_image_link() {
        let html = r#"<meta charset="utf-8"><img src="https://media.tenor.com/a/cat.gif?x=1&amp;y=2" alt="cat">"#;
        assert_eq!(
            image_source(html).as_deref(),
            Some("https://media.tenor.com/a/cat.gif?x=1&y=2")
        );
        assert_eq!(image_source("<img src='data:image/png;base64,AAA'>"), None);
        assert_eq!(image_source("<p>no image</p>"), None);
    }
}
