//! Gallery grid: virtualized masonry of animated previews. Spec: docs/spec/gallery.md#layout.
//! Only tiles near the viewport hold textures; the rest cost one rect in the layout.

use crate::{pixel, theme};
use eframe::egui::{
    self, Align2, Color32, ColorImage, Pos2, Rect, Sense, TextureHandle, TextureOptions, pos2, vec2,
};
use mdp_core::library::Item;
use mdp_core::preview::Previews;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Column width in points.
const COL: f32 = 64.0;
const GAP: f32 = 6.0;
/// Room around tiles for the hover halo, which draws 4 points outside the tile.
const PAD: f32 = 4.0;
/// Decoded previews uploaded per frame, so a burst of results can't stall a frame.
const UPLOADS_PER_FRAME: usize = 6;

struct Anim {
    frames: Vec<(TextureHandle, Duration)>,
    total: Duration,
}

enum Slot {
    Pending,
    Failed,
    Ready(Anim),
}

pub struct Gallery {
    items: Vec<Item>,
    /// Tooltip and accessible name per item.
    labels: Vec<String>,
    /// Tile rect per item, relative to the grid's top-left corner.
    layout: Vec<Rect>,
    layout_width: Option<f32>,
    content_height: f32,
    slots: HashMap<usize, Slot>,
    previews: Previews,
    clock: Instant,
}

impl Gallery {
    pub fn new(ctx: &egui::Context, items: Vec<Item>, cache_dir: Option<PathBuf>) -> Self {
        let ctx = ctx.clone();
        Self {
            labels: labels(&items),
            items,
            layout: Vec::new(),
            layout_width: None,
            content_height: 0.0,
            slots: HashMap::new(),
            previews: Previews::new(cache_dir, move || ctx.request_repaint()),
            clock: Instant::now(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        self.upload(ui.ctx());
        let width = (ui.available_width() - 2.0 * PAD).floor();
        if self.layout_width != Some(width) {
            self.relayout(width);
        }
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show_viewport(ui, |ui, viewport| {
                ui.set_height(self.content_height + 2.0 * PAD);
                let origin = ui.min_rect().min.round() + vec2(PAD, PAD);
                // Preload half a screen above and below.
                let margin = viewport.height() * 0.5;
                let visible: Vec<usize> = (0..self.layout.len())
                    .filter(|&i| {
                        let r = self.layout[i];
                        r.max.y >= viewport.min.y - margin && r.min.y <= viewport.max.y + margin
                    })
                    .collect();
                self.request(&visible, ui.ctx().pixels_per_point());

                let now = self.clock.elapsed();
                let mut next_change = Duration::MAX;
                for &i in &visible {
                    let r = self.layout[i].translate(origin.to_vec2());
                    if let Some(after) = self.tile(ui, i, r, now) {
                        next_change = next_change.min(after);
                    }
                }
                if next_change != Duration::MAX {
                    ui.ctx().request_repaint_after(next_change);
                }
            });
    }

    /// Masonry: each tile goes into the currently shortest column. Sizes are whole points.
    fn relayout(&mut self, width: f32) {
        let cols = ((width + GAP) / (COL + GAP)).floor().max(1.0) as usize;
        let mut heights = vec![0.0f32; cols];
        self.layout = self
            .items
            .iter()
            .map(|item| {
                let [w, h] = item.size.unwrap_or([1, 1]);
                let height = (COL * h as f32 / w as f32).round().max(8.0);
                let c = (0..cols)
                    .min_by(|a, b| heights[*a].total_cmp(&heights[*b]))
                    .unwrap_or(0);
                let r = Rect::from_min_size(
                    pos2(c as f32 * (COL + GAP), heights[c]),
                    vec2(COL, height),
                );
                heights[c] += height + GAP;
                r
            })
            .collect();
        self.content_height = heights.iter().copied().fold(0.0, f32::max);
        self.layout_width = Some(width);
    }

    /// Keep previews for `visible` tiles only (dropping a texture frees its GPU memory) and queue missing ones.
    fn request(&mut self, visible: &[usize], pixels_per_point: f32) {
        let keep: HashSet<usize> = visible.iter().copied().collect();
        self.slots.retain(|i, _| keep.contains(i));
        self.previews.set_wanted(keep);
        for &i in visible {
            if self.slots.contains_key(&i) {
                continue;
            }
            let r = self.layout[i];
            let (w, h) = (
                (r.width() * pixels_per_point).round() as u32,
                (r.height() * pixels_per_point).round() as u32,
            );
            self.slots.insert(i, Slot::Pending);
            self.previews.request(i, self.items[i].path.clone(), w, h);
        }
    }

    fn upload(&mut self, ctx: &egui::Context) {
        for _ in 0..UPLOADS_PER_FRAME {
            let Some(loaded) = self.previews.try_recv() else {
                return;
            };
            if !matches!(self.slots.get(&loaded.id), Some(Slot::Pending)) {
                continue; // scrolled away meanwhile
            }
            let slot = match loaded.frames.filter(|f| !f.is_empty()) {
                None => Slot::Failed,
                Some(frames) => {
                    let frames: Vec<_> = frames
                        .into_iter()
                        .enumerate()
                        .map(|(n, f)| {
                            let size = [f.size[0] as usize, f.size[1] as usize];
                            let img = ColorImage::from_rgba_unmultiplied(size, &f.rgba);
                            let name = format!("tile-{}-{n}", loaded.id);
                            (
                                ctx.load_texture(name, img, TextureOptions::NEAREST),
                                f.delay,
                            )
                        })
                        .collect();
                    let total = frames.iter().map(|f| f.1).sum();
                    Slot::Ready(Anim { frames, total })
                }
            };
            self.slots.insert(loaded.id, slot);
        }
        ctx.request_repaint(); // more results may be waiting
    }

    /// Draw one tile. Returns how long until it next changes, if it animates.
    fn tile(&self, ui: &mut egui::Ui, i: usize, r: Rect, now: Duration) -> Option<Duration> {
        let label = &self.labels[i];
        let resp = ui.interact(r, ui.scope_id().with(("tile", i)), Sense::hover());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, label));
        let p = ui.painter();
        let hovered = resp.hovered();
        resp.on_hover_text(label);
        if hovered {
            pixel::stepped_frame(p, r.expand(4.0), 3.0, theme::DIM); // halo
            pixel::stepped_fill(p, r.expand(3.0), 3.0, theme::ACCENT); // inversion
        }
        match self.slots.get(&i) {
            Some(Slot::Ready(anim)) => {
                let (texture, until_next) = current_frame(anim, now);
                let uv = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
                p.image(texture.id(), r, uv, Color32::WHITE);
                until_next
            }
            Some(Slot::Failed) => {
                pixel::stepped_frame(p, r, 2.0, theme::DIM);
                p.text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    "?",
                    theme::font(),
                    theme::DIM,
                );
                None
            }
            Some(Slot::Pending) | None => {
                pixel::stepped_frame(p, r, 2.0, theme::DIM);
                None
            }
        }
    }
}

/// The frame showing at `now` on a looping clock, and how long it stays (`None` for a still image).
fn current_frame(anim: &Anim, now: Duration) -> (&TextureHandle, Option<Duration>) {
    if anim.frames.len() < 2 || anim.total.is_zero() {
        return (&anim.frames[0].0, None);
    }
    let mut at = Duration::from_nanos((now.as_nanos() % anim.total.as_nanos()) as u64);
    for (texture, delay) in &anim.frames {
        if at < *delay {
            return (texture, Some(*delay - at));
        }
        at -= *delay;
    }
    (&anim.frames[0].0, Some(Duration::ZERO))
}

/// The item name, plus its folder when another item has the same name (spec: tooltip).
fn labels(items: &[Item]) -> Vec<String> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for item in items {
        *counts.entry(item.name.to_lowercase()).or_default() += 1;
    }
    items
        .iter()
        .map(|item| {
            if counts[&item.name.to_lowercase()] < 2 {
                return item.name.clone();
            }
            let folder = item.folder.to_string_lossy();
            let folder = if folder.is_empty() {
                "root".into()
            } else {
                folder
            };
            format!("{} ({folder})", item.name)
        })
        .collect()
}
