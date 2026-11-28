//! Media formats and decoding into preview frames. Spec: docs/spec/library.md#formats-mvp.
//! Decoders: docs/DECISIONS.md, "library scan and gallery grid".

use image::{AnimationDecoder, ImageFormat, ImageReader, RgbaImage};
use std::path::Path;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Image,
    Video,
}

/// Media kind by file extension; `None` for unsupported files.
pub fn kind(path: &Path) -> Option<Kind> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "gif" | "png" | "jpg" | "jpeg" | "webp" => Some(Kind::Image),
        "mp4" | "webm" => Some(Kind::Video),
        _ => None,
    }
}

/// Pixel size from the file header, without decoding.
pub fn dimensions(path: &Path) -> Option<[u32; 2]> {
    let (w, h) = ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?
        .into_dimensions()
        .ok()?;
    (w > 0 && h > 0).then_some([w, h])
}

/// One preview frame: straight (unmultiplied) sRGBA pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    pub size: [u32; 2],
    pub rgba: Vec<u8>,
    /// How long the frame stays on screen; zero for a still image.
    pub delay: Duration,
}

/// Decode every frame of an image, scaled to `w` x `h` pixels.
pub fn decode_preview(path: &Path, w: u32, h: u32) -> Option<Vec<Frame>> {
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
