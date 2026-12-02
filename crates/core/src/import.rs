//! Getting new media ready for the editor: from a file, clipboard image data or a URL
//! (direct media links, web pages via their Open Graph tags, Discord CDN). Nothing enters the
//! library until the editor saves (see [`Library::add`]). Spec: docs/spec/editor.md#add-dialog;
//! HTTP and page reader choices: docs/DECISIONS.md, "import".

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

/// Download the media `url` points to. A web page (see [`is_page`]) gives its Open Graph
/// media (see [`page_media`]), unless it answers with media itself. Setting `cancel` stops it.
/// Only `https://` links unless `allow_http` (the setting of that name).
pub fn download(url: &str, allow_http: bool, cancel: &AtomicBool) -> Result<Staged, String> {
    let url = url.trim();
    check_scheme(url, allow_http)?;
    let mut response = get(url)?;
    if !is_page(url) || ext_for_mime(&mime(&response)).is_some() {
        return save(response, url, url, name_from_url(url), cancel);
    }
    let page = response
        .body_mut()
        .with_config()
        .limit(MAX_PAGE)
        .read_to_string()
        .map_err(|e| format!("Can't load the page: {e}"))?;
    let (media, name) = page_media(&page).ok_or("No image or video found on this page")?;
    check_scheme(&media, allow_http)?;
    save(get(&media)?, &media, url, name, cancel)
}

/// Download `media` (a direct file link) and keep `url` as the item's hosting URL, for
/// integrations that know both.
pub fn download_as(
    media: &str,
    url: &str,
    allow_http: bool,
    cancel: &AtomicBool,
) -> Result<Staged, String> {
    let media = media.trim();
    check_scheme(media, allow_http)?;
    save(get(media)?, media, url.trim(), name_from_url(media), cancel)
}

fn check_scheme(url: &str, allow_http: bool) -> Result<(), String> {
    let lower = url.to_lowercase();
    if lower.starts_with("https://") || allow_http && lower.starts_with("http://") {
        Ok(())
    } else {
        Err("Only https:// links can be downloaded".into())
    }
}

fn get(url: &str) -> Result<ureq::http::Response<ureq::Body>, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .user_agent("me-dio-picker")
        .build()
        .into();
    agent
        .get(url)
        .call()
        .map_err(|e| format!("Download failed: {e}"))
}

fn mime(response: &ureq::http::Response<ureq::Body>) -> String {
    response
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_owned()
}

/// Save the body of `response` (from `media_url`) as a temporary [`Staged`] with hosting URL
/// `url`.
fn save(
    mut response: ureq::http::Response<ureq::Body>,
    media_url: &str,
    url: &str,
    name: Option<String>,
    cancel: &AtomicBool,
) -> Result<Staged, String> {
    let mime = mime(&response);
    let ext = ext_for_mime(&mime)
        .map(str::to_owned)
        .or_else(|| url_extension(media_url))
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

    /// The items whose hosting URL is exactly `url` (both trimmed).
    pub fn find_by_url(&self, url: &str) -> Vec<usize> {
        let url = url.trim();
        (0..self.items.len())
            .filter(|&i| self.items[i].url.as_deref().map(str::trim) == Some(url))
            .collect()
    }
}

/// A cancel flag to share with a running import.
pub fn cancel_flag() -> Arc<AtomicBool> {
    Arc::new(AtomicBool::new(false))
}

/// A web page link: http(s) with no media extension.
fn is_page(url: &str) -> bool {
    is_link(url) && url_extension(url).is_none()
}

/// The media link and title of a web page: `og:image` when it is a GIF (plays inline in
/// chats), else `og:video`, else `og:image`. The title is the full `og:title`.
fn page_media(page: &str) -> Option<(String, Option<String>)> {
    let image = meta(page, "og:image");
    let media = image
        .clone()
        .filter(|u| url_extension(u).as_deref() == Some("gif"))
        .or_else(|| meta(page, "og:video"))
        .or(image)?;
    let title = meta(page, "og:title")
        .map(|t| t.trim().to_owned())
        .filter(|t| !t.is_empty());
    Some((media, title))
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

    /// A page head with these `og:` properties.
    fn page(tags: &[(&str, &str)]) -> String {
        tags.iter()
            .map(|(p, c)| format!(r#"<meta class="x" property="og:{p}" content="{c}">"#))
            .collect()
    }

    #[test]
    fn pages_give_their_media_and_title() {
        let media = |tags: &[(&str, &str)]| page_media(&page(tags)).map(|(m, _)| m);

        // Section: a GIF image is preferred over the video
        let (gif, title) = page_media(&page(&[
            ("title", "Cat &amp; Dog Dance GIF - Discover &amp; Share"),
            ("video", "https://media.example/a/cat.mp4"),
            ("image", "https://media.example/a/cat.GIF?x=1"),
        ]))
        .unwrap();
        assert_eq!(gif, "https://media.example/a/cat.GIF?x=1");
        assert_eq!(
            title.as_deref(),
            Some("Cat & Dog Dance GIF - Discover & Share"),
            "title not kept whole"
        );

        // Section: otherwise the video, then a plain image
        let video = [
            ("image", "https://media.example/a/still.png"),
            ("video", "https://media.example/a/cat.mp4"),
        ];
        assert_eq!(
            media(&video).as_deref(),
            Some("https://media.example/a/cat.mp4")
        );
        let image = [("image", "https://media.example/a/still.png")];
        assert_eq!(
            media(&image).as_deref(),
            Some("https://media.example/a/still.png")
        );

        // Section: no media, no result; a missing title is no name
        assert_eq!(page_media(&page(&[("title", "Nothing")])), None);
        assert_eq!(page_media(&page(&image)).unwrap().1, None);

        // Section: any http(s) link without a media extension is a page
        assert!(is_page("https://example.com/view/cat-dance-123"));
        assert!(is_page("http://example.com/"));
        assert!(!is_page("https://media.example/a/cat.gif?x=1"));
        assert!(!is_page("ftp://example.com/view"));
    }

    #[test]
    fn links_find_every_item_saved_with_them() {
        let item = |name: &str, url: Option<&str>| crate::library::Item {
            path: PathBuf::from(format!("/lib/{name}.gif")),
            name: name.into(),
            folder: PathBuf::new(),
            modified: std::time::SystemTime::UNIX_EPOCH,
            size: None,
            tags: vec![],
            url: url.map(str::to_owned),
            missing: false,
        };
        let library = Library {
            root: PathBuf::from("/lib"),
            items: vec![
                item("a", Some("https://example.com/view/1")),
                item("b", None),
                item("c", Some("https://example.com/view/2")),
                item("d", Some("https://example.com/view/2")),
            ],
        };
        assert_eq!(library.find_by_url(" https://example.com/view/1 "), [0]);
        assert_eq!(library.find_by_url("https://example.com/view/2"), [2, 3]);
        assert!(library.find_by_url("https://example.com/view").is_empty());
        assert!(library.find_by_url("https://EXAMPLE.com/view/1").is_empty());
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
        let flag = AtomicBool::new(false);
        let err = download_as(
            "http://example.com/a.gif",
            "https://example.com/a",
            false,
            &flag,
        );
        assert_eq!(err.unwrap_err(), "Only https:// links can be downloaded");
        // The setting lets it through to the download, which fails here (nothing listens).
        let err = download("http://127.0.0.1:1/a.gif", true, &AtomicBool::new(false)).unwrap_err();
        assert!(err.starts_with("Download failed"), "{err}");
    }
}
