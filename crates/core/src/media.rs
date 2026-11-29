//! Media formats and decoding into preview frames. Spec: docs/spec/library.md#formats-mvp.
//! Decoders: docs/DECISIONS.md, "library scan and gallery grid" (images) and "video tiles".

use image::{AnimationDecoder, ImageFormat, ImageReader, RgbaImage};
use std::path::Path;
use std::process::Command;
use std::time::Duration;

/// Video previews cover at most this much of the start of a video (spec: docs/spec/gallery.md#layout).
pub const VIDEO_PREVIEW_SECS: u32 = 10;
/// Video previews always play at this rate: slower sources repeat frames, faster ones drop some.
pub const VIDEO_PREVIEW_FPS: u32 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Image,
    Video,
}

/// Supported file extensions (spec: docs/spec/library.md#formats-mvp), lowercase.
pub const EXTENSIONS: &[(&str, Kind)] = &[
    ("gif", Kind::Image),
    ("png", Kind::Image),
    ("jpg", Kind::Image),
    ("jpeg", Kind::Image),
    ("webp", Kind::Image),
    ("mp4", Kind::Video),
    ("webm", Kind::Video),
];

/// Media kind by file extension; `None` for unsupported files.
pub fn kind(path: &Path) -> Option<Kind> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    EXTENSIONS
        .iter()
        .find(|(e, _)| *e == ext)
        .map(|(_, kind)| *kind)
}

/// Pixel size from the file header, without decoding.
/// Video rotation metadata is ignored: a rotated phone video reports its stored shape.
pub fn dimensions(path: &Path) -> Option<[u32; 2]> {
    let (w, h) = match kind(path)? {
        Kind::Image => ImageReader::open(path)
            .ok()?
            .with_guessed_format()
            .ok()?
            .into_dimensions()
            .ok()?,
        Kind::Video => {
            use nom_exif::{EntryValue::U32, TrackInfoTag};
            let track = nom_exif::read_track(path).ok()?;
            match (
                track.get(TrackInfoTag::Width)?,
                track.get(TrackInfoTag::Height)?,
            ) {
                (U32(w), U32(h)) => (*w, *h),
                _ => return None,
            }
        }
    };
    (w > 0 && h > 0).then_some([w, h])
}

/// Whether the `ffmpeg` program that decodes videos is on the `PATH`.
pub fn ffmpeg_available() -> bool {
    std::env::var_os("PATH")
        .is_some_and(|paths| std::env::split_paths(&paths).any(|dir| dir.join("ffmpeg").is_file()))
}

/// One preview frame: straight (unmultiplied) sRGBA pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    pub size: [u32; 2],
    pub rgba: Vec<u8>,
    /// How long the frame stays on screen; zero for a still image.
    pub delay: Duration,
}

/// Decode every frame of an image, or the start of a video, scaled to `w` x `h` pixels.
pub fn decode_preview(path: &Path, w: u32, h: u32) -> Option<Vec<Frame>> {
    if kind(path)? == Kind::Video {
        return decode_video(path, w, h);
    }
    let reader = ImageReader::open(path).ok()?.with_guessed_format().ok()?;
    let frames = match reader.format()? {
        ImageFormat::Gif => {
            animation(image::codecs::gif::GifDecoder::new(reader.into_inner()).ok()?)?
        }
        ImageFormat::WebP => {
            let decoder = image::codecs::webp::WebPDecoder::new(reader.into_inner()).ok()?;
            if decoder.has_animation() {
                animation(decoder)?
            } else {
                still(
                    image::DynamicImage::from_decoder(decoder)
                        .ok()?
                        .into_rgba8(),
                )
            }
        }
        _ => still(reader.decode().ok()?.into_rgba8()),
    };
    Some(
        frames
            .into_iter()
            .map(|(img, delay)| {
                let small =
                    image::imageops::resize(&img, w, h, image::imageops::FilterType::Triangle);
                Frame {
                    size: [w, h],
                    rgba: small.into_raw(),
                    delay,
                }
            })
            .collect(),
    )
}

/// The first [`VIDEO_PREVIEW_SECS`] of a video at [`VIDEO_PREVIEW_FPS`], through the `ffmpeg` program.
/// Runs with the calling thread's (low) priority and one decoding thread.
fn decode_video(path: &Path, w: u32, h: u32) -> Option<Vec<Frame>> {
    let output = Command::new("ffmpeg")
        .args(["-v", "error", "-nostdin", "-noautorotate", "-threads", "1"])
        .args(["-t", &VIDEO_PREVIEW_SECS.to_string(), "-i"])
        .arg(path)
        .args(["-an", "-vf"])
        .arg(format!("fps={VIDEO_PREVIEW_FPS},scale={w}:{h}:flags=area"))
        .args(["-f", "rawvideo", "-pix_fmt", "rgba", "-"])
        .output()
        .ok()?;
    let frame_bytes = (w * h * 4) as usize;
    if !output.status.success() || output.stdout.is_empty() || frame_bytes == 0 {
        return None;
    }
    // Whole milliseconds, so frames read back from the preview cache are identical.
    let delay = Duration::from_millis((1000 / VIDEO_PREVIEW_FPS).into());
    Some(
        output
            .stdout
            .chunks_exact(frame_bytes)
            .map(|rgba| Frame {
                size: [w, h],
                rgba: rgba.to_vec(),
                delay,
            })
            .collect(),
    )
}

fn still(img: RgbaImage) -> Vec<(RgbaImage, Duration)> {
    vec![(img, Duration::ZERO)]
}

fn animation<'a>(decoder: impl AnimationDecoder<'a>) -> Option<Vec<(RgbaImage, Duration)>> {
    decoder
        .into_frames()
        .map(|frame| {
            let frame = frame.ok()?;
            let (num, den) = frame.delay().numer_denom_ms();
            let ms = num / den.max(1);
            // Browsers treat 0-10 ms delays as 100 ms.
            let ms = if ms <= 10 { 100 } else { ms };
            Some((frame.into_buffer(), Duration::from_millis(ms.into())))
        })
        .collect()
}
