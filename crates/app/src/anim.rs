//! Decoded preview frames as textures, played on a looping clock that stops while the window is
//! unfocused (spec: docs/spec/gallery.md#layout). Used by the gallery tiles and the editor's media view.

use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use mdp_core::media::Frame;
use std::time::{Duration, Instant};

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

/// Play time for media: runs while the window has focus, stands still while it hasn't.
pub struct Clock {
    start: Instant,
    stopped_at: Option<Instant>,
}

impl Clock {
    pub fn new() -> Self {
        Self {
            start: Instant::now(),
            stopped_at: None,
        }
    }

    /// Follow the window focus and return the play time and whether it runs. Losing focus stops
    /// the clock; regaining it continues from the same time, so media resumes where it stopped.
    pub fn tick(&mut self, focused: bool) -> (Duration, bool) {
        match (focused, self.stopped_at) {
            (false, None) => self.stopped_at = Some(Instant::now()),
            (true, Some(at)) => {
                self.start += at.elapsed();
                self.stopped_at = None;
            }
            _ => {}
        }
        let now = self.stopped_at.unwrap_or_else(Instant::now);
        (now - self.start, focused)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread::sleep;

    #[test]
    fn the_clock_stands_still_while_unfocused_and_resumes_where_it_stopped() {
        let mut clock = Clock::new();
        sleep(Duration::from_millis(20));
        let (stopped, running) = clock.tick(false);
        assert!(!running && stopped >= Duration::from_millis(20));
        sleep(Duration::from_millis(50));
        assert_eq!(clock.tick(false).0, stopped, "time passed while unfocused");
        let (resumed, running) = clock.tick(true);
        assert!(running);
        assert!(
            resumed - stopped < Duration::from_millis(20),
            "resumed at {resumed:?}, not near {stopped:?}"
        );
    }
}
