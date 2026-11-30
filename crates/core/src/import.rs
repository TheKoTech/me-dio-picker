//! Getting new media ready for the editor: from a file, clipboard image data or a URL
//! (direct media links, Tenor pages, Discord CDN). Nothing enters the library until the editor
//! saves (see [`Library::add`]). Spec: docs/spec/editor.md#add-dialog; HTTP and Tenor
//! choices: docs/DECISIONS.md, "import".

use crate::clipboard::Content;
use crate::library::Library;
use crate::{index, media};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

/// Spec: larger downloads are refused.
const MAX_DOWNLOAD: u64 = 100 * 1024 * 1024;
const MAX_PAGE: u64 = 5 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(60);

/// Media chosen for import, waiting for the editor to save it.
#[derive(Debug)]
pub struct Staged {
    /// The user's own file, or a temporary file (download, clipboard image) removed on drop.
    pub path: PathBuf,
    temporary: bool,
    /// Suggested item name.
    pub name: String,
    /// Lowercase extension without the dot.
    pub ext: String,
    /// Hosting URL to save with the item.
    pub url: Option<String>,
    pub size: Option<[u32; 2]>,
}

impl Drop for Staged {
    fn drop(&mut self) {
        if self.temporary {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

/// A local file, imported as a copy (the original stays).
pub fn from_file(path: &Path) -> Result<Staged, String> {
    if media::kind(path).is_none() {
        return Err("Unsupported format".into());
    }
    if !path.is_file() {
        return Err(format!("{} is not a file", path.display()));
    }
    Ok(Staged {
        name: path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into(),
        ext: extension(path),
        url: None,
        size: media::dimensions(path),
        path: path.to_path_buf(),
        temporary: false,
    })
}

/// Clipboard image data, saved as PNG (lossless). Named `clip-<local date and time>` unless
/// `name` is given.
pub fn from_image(rgba: &[u8], size: [u32; 2], name: Option<String>) -> Result<Staged, String> {
    let path = temp_file("png")?;
    image::save_buffer(
        &path,
        rgba,
        size[0],
        size[1],
        image::ExtendedColorType::Rgba8,
    )
    .map_err(|e| format!("Can't save the image: {e}"))?;
    let name = name.unwrap_or_else(|| {
        chrono::Local::now()
            .format("clip-%Y-%m-%d-%H%M")
            .to_string()
    });
    Ok(Staged {
        name,
        ext: "png".into(),
        url: None,
        size: Some(size),
        path,
        temporary: true,
    })
}

/// What the clipboard holds, ready for the editor. An image that came with its link is
/// downloaded from it, which keeps a GIF animated; the pixels are the fallback.
/// `allow_http` is the setting of that name (see [`download`]).
pub fn from_clipboard(
    content: Content,
    allow_http: bool,
    cancel: &AtomicBool,
) -> Result<Staged, String> {
    match content {
        Content::Files(files) => from_file(&files[0]),
        Content::Image { rgba, size, source } => {
            if let Some(url) = &source
                && let Ok(staged) = download(url, allow_http, cancel)
            {
                return Ok(staged);
            }
            let name = source.as_deref().and_then(name_from_url);
            from_image(&rgba, size, name)
        }
        Content::Text(text) if is_link(text.trim()) => download(text.trim(), allow_http, cancel),
        Content::Text(_) | Content::Empty => Err("The clipboard has no file, image or link".into()),
    }
}

/// Whether `text` starts like a web link.
pub fn is_link(text: &str) -> bool {
    let lower = text.to_lowercase();
    lower.starts_with("https://") || lower.starts_with("http://")
}

/// Download the media `url` points to. Tenor pages give their GIF. Setting `cancel` stops it.
/// Only `https://` links unless `allow_http` (the setting of that name).
pub fn download(url: &str, allow_http: bool, cancel: &AtomicBool) -> Result<Staged, String> {
    let url = url.trim();
    let lower = url.to_lowercase();
    if !(lower.starts_with("https://") || allow_http && lower.starts_with("http://")) {
        return Err("Only https:// links can be downloaded".into());
    }
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .user_agent("me-dio-picker")
        .build()
        .into();
    let (media_url, name) = if is_tenor_page(url) {
        let page = agent
            .get(url)
            .call()
            .map_err(|e| format!("Can't load the page: {e}"))?
            .body_mut()
            .with_config()
            .limit(MAX_PAGE)
            .read_to_string()
            .map_err(|e| format!("Can't load the page: {e}"))?;
        tenor_gif(&page).ok_or("No GIF found on this Tenor page")?
    } else {
        (url.to_owned(), name_from_url(url))
    };
    let mut response = agent
        .get(&media_url)
        .call()
        .map_err(|e| format!("Download failed: {e}"))?;
    let mime = response
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    let ext = ext_for_mime(&mime)
        .map(str::to_owned)
        .or_else(|| url_extension(&media_url))
        .filter(|ext| media::EXTENSIONS.iter().any(|(e, _)| e == ext))
        .ok_or("Unsupported format")?;
    if response.body().content_length().unwrap_or(0) > MAX_DOWNLOAD {
        return Err("Files over 100 MB are not downloaded".into());
    }
    let path = temp_file(&ext)?;
    let staged = Staged {
        name: name.unwrap_or_else(|| "download".into()),
        ext,
        url: Some(url.to_owned()),
        size: None,
        path,
        temporary: true, // from here on, dropping it cleans up
    };
    let mut reader = response
        .body_mut()
        .with_config()
        .limit(MAX_DOWNLOAD + 1)
        .reader();
    let mut file = std::fs::File::create(&staged.path).map_err(|e| e.to_string())?;
    let (mut buf, mut total) = (vec![0u8; 64 * 1024], 0u64);
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("Cancelled".into());
        }
        let n = reader.read(&mut buf).map_err(|e| {
            if total >= MAX_DOWNLOAD {
                "Files over 100 MB are not downloaded".to_owned()
            } else {
                format!("Download failed: {e}")
            }
        })?;
        if n == 0 {
            break;
        }
        total += n as u64;
        file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
    }
    drop(file);
    let mut staged = staged;
    staged.size = media::dimensions(&staged.path);
    Ok(staged)
}

impl Library {
    /// The item with the same content as `staged`, if any (spec: such an import is skipped).
    /// Compares lengths first, so only same-length files are hashed.
    pub fn find_duplicate(&self, staged: &Staged) -> Option<usize> {
        let len = std::fs::metadata(&staged.path).ok()?.len();
        let mut hash = None;
        self.items.iter().position(|item| {
            if item.missing || std::fs::metadata(&item.path).map(|m| m.len()).ok() != Some(len) {
                return false;
            }
            let staged_hash = hash.get_or_insert_with(|| index::hash(&staged.path).ok());
            staged_hash.is_some() && index::hash(&item.path).ok() == *staged_hash
        })
    }
}

/// A cancel flag to share with a running import.
pub fn cancel_flag() -> Arc<AtomicBool> {
    Arc::new(AtomicBool::new(false))
}

fn is_tenor_page(url: &str) -> bool {
    let rest = url
        .split_once("://")
        .map(|(_, r)| r)
        .unwrap_or_default()
        .to_lowercase();
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    (host == "tenor.com" || host == "www.tenor.com") && url_extension(url).is_none()
}

/// The GIF (`og:image`) and title of a Tenor page. The title reads "Cat Dance GIF - …".
fn tenor_gif(page: &str) -> Option<(String, Option<String>)> {
    let gif = meta(page, "og:image").filter(|u| u.ends_with(".gif"))?;
    let title = meta(page, "og:title")
        .map(|t| t.split(" GIF").next().unwrap_or(&t).trim().to_owned())
        .filter(|t| !t.is_empty());
    Some((gif, title))
}

/// The `content` of `<meta property="{property}">`, with basic entities decoded.
fn meta(page: &str, property: &str) -> Option<String> {
    let needle = format!(r#"property="{property}""#);
    let tag_start = page[..page.find(&needle)?].rfind('<')?;
    let tag = &page[tag_start..];
    let tag = &tag[..tag.find('>')?];
    let content = &tag[tag.find(r#"content=""#)? + 9..];
    let content = &content[..content.find('"')?];
    Some(
        content
            .replace("&quot;", "\"")
            .replace("&#39;", "'")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&amp;", "&"),
    )
}

/// A name from the last path segment of a URL: `…/Cat%20Dance.gif?x` becomes `Cat Dance`.
fn name_from_url(url: &str) -> Option<String> {
    let path = url.split(['?', '#']).next()?;
    // `https:`, ``, host, then the path.
    let path = path.splitn(4, '/').nth(3)?;
    let last = path.trim_end_matches('/').rsplit('/').next()?;
    let last = percent_encoding::percent_decode_str(last).decode_utf8_lossy();
    let stem = last.rsplit_once('.').map_or(&*last, |(stem, _)| stem);
    let name: String = stem
        .chars()
        .filter(|c| !c.is_control() && !"<>:\"/\\|?*".contains(*c))
        .collect();
    let name = name.trim().trim_matches('.').trim();
    (!name.is_empty()).then(|| name.to_owned())
}

fn url_extension(url: &str) -> Option<String> {
    let path = url.split(['?', '#']).next()?;
    let last = path.rsplit('/').next()?;
    let (_, ext) = last.rsplit_once('.')?;
    let ext = ext.to_lowercase();
    media::EXTENSIONS
        .iter()
        .any(|(e, _)| *e == ext)
        .then_some(ext)
}

fn ext_for_mime(mime: &str) -> Option<&'static str> {
    let mime = mime.split(';').next()?.trim().to_lowercase();
    Some(match mime.as_str() {
        "image/gif" => "gif",
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/webp" => "webp",
        "video/mp4" => "mp4",
        "video/webm" => "webm",
        _ => return None,
    })
}

fn extension(path: &Path) -> String {
    path.extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase()
}

/// A fresh file path in the system temp folder, for media not yet saved to the library.
fn temp_file(ext: &str) -> Result<PathBuf, String> {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join("me-dio-picker");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let n = COUNT.fetch_add(1, Ordering::Relaxed);
    Ok(dir.join(format!("import-{}-{n}.{ext}", std::process::id())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tenor_pages_give_their_gif_and_title() {
        let page = r#"<head><meta class="dynamic" property="og:title" content="Cat &amp; Dog Dance GIF - Cat - Discover &amp; Share GIFs">
            <meta class="dynamic" property="og:image" content="https://media1.tenor.com/m/abc/cat-dance.gif">
            <meta class="dynamic" property="og:video" content="https://media.tenor.com/abc/cat-dance.mp4">"#;
        assert_eq!(
            tenor_gif(page),
            Some((
                "https://media1.tenor.com/m/abc/cat-dance.gif".into(),
                Some("Cat & Dog Dance".into())
            ))
        );
        assert!(is_tenor_page("https://tenor.com/view/cat-dance-gif-123"));
        assert!(is_tenor_page("https://tenor.com/de/view/cat-dance-gif-123"));
        assert!(!is_tenor_page("https://media.tenor.com/abc/cat.gif"));
        assert!(!is_tenor_page("https://example.com/view/cat"));
    }

    #[test]
    fn names_come_from_the_link() {
        let name = |u| name_from_url(u);
        assert_eq!(
            name("https://cdn.discordapp.com/attachments/1/2/Cat%20Jam.gif?ex=1&hm=2").as_deref(),
            Some("Cat Jam")
        );
        assert_eq!(name("https://x.com/a/b.c.webp").as_deref(), Some("b.c"));
        assert_eq!(name("https://x.com/"), None);
        assert_eq!(
            url_extension("https://x.com/a/b.GIF?x=1").as_deref(),
            Some("gif")
        );
        assert_eq!(url_extension("https://x.com/a/b.txt"), None);
    }

    #[test]
    fn plain_http_is_not_downloaded() {
        let err = download("http://example.com/a.gif", false, &AtomicBool::new(false)).unwrap_err();
        assert_eq!(err, "Only https:// links can be downloaded");
        // The setting lets it through to the download, which fails here (nothing listens).
        let err = download("http://127.0.0.1:1/a.gif", true, &AtomicBool::new(false)).unwrap_err();
        assert!(err.starts_with("Download failed"), "{err}");
    }
}
