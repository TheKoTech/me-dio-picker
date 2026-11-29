//! Decoded preview frames as textures, played on a looping clock. Used by the gallery tiles and
//! the editor's media view.

use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use mdp_core::media::Frame;
use std::time::Duration;

pub struct Anim {
    frames: Vec<(TextureHandle, Duration)>,
    total: Duration,
}

impl Anim {
    /// Upload `frames` (not empty) as textures named `name-<n>`.
    pub fn upload(ctx: &egui::Context, name: &str, frames: Vec<Frame>) -> Self {
        let frames: Vec<_> = frames
            .into_iter()
            .enumerate()
            .map(|(n, f)| {
                let size = [f.size[0] as usize, f.size[1] as usize];
                let img = ColorImage::from_rgba_unmultiplied(size, &f.rgba);
                (
                    ctx.load_texture(format!("{name}-{n}"), img, TextureOptions::NEAREST),
                    f.delay,
                )
            })
            .collect();
        let total = frames.iter().map(|f| f.1).sum();
        Self { frames, total }
    }

    /// The frame showing at `now`, and how long it stays (`None` for a still image).
    pub fn frame_at(&self, now: Duration) -> (&TextureHandle, Option<Duration>) {
        if self.frames.len() < 2 || self.total.is_zero() {
            return (&self.frames[0].0, None);
        }
        let mut at = Duration::from_nanos((now.as_nanos() % self.total.as_nanos()) as u64);
        for (texture, delay) in &self.frames {
            if at < *delay {
                return (texture, Some(*delay - at));
            }
            at -= *delay;
        }
        (&self.frames[0].0, Some(Duration::ZERO))
    }
}
