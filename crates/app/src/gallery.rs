//! Gallery grid: virtualized masonry of animated previews, with copy actions and keyboard focus.
//! Spec: docs/spec/gallery.md (layout, actions, keyboard).
//! Only tiles near the viewport hold textures; the rest cost one rect in the layout.
//! The grid is one Tab stop: only the current tile is focusable, arrows move between tiles.

use crate::{pixel, theme};
use eframe::egui::{
    self, Align2, Color32, ColorImage, Key, Pos2, Rect, Sense, TextureHandle, TextureOptions, pos2,
    vec2,
};
use mdp_core::clipboard::Clipboard;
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
/// How long "Copied" (or an error) stays on a tile.
const FLASH: Duration = Duration::from_millis(1000);

struct Anim {
    frames: Vec<(TextureHandle, Duration)>,
    total: Duration,
}

/// Feedback shown on a tile after an action.
struct Flash {
    item: usize,
    text: &'static str,
    at: Instant,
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
    /// The grid's Tab stop: the last focused or clicked tile.
    current: Option<usize>,
    /// Arrow keys picked a new current tile; focus it once it is drawn.
    focus_pending: bool,
    flash: Option<Flash>,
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
            current: None,
            focus_pending: false,
            flash: None,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn show(&mut self, ui: &mut egui::Ui, clipboard: &mut dyn Clipboard) {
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
                let mut visible: Vec<usize> = (0..self.layout.len())
                    .filter(|&i| {
                        let r = self.layout[i];
                        r.max.y >= viewport.min.y - margin && r.min.y <= viewport.max.y + margin
                    })
                    .collect();
                // The current tile is always drawn, so it keeps focus while scrolled away.
                if let Some(c) = self.current.filter(|c| !visible.contains(c)) {
                    visible.push(c);
                }
                self.request(&visible, ui.ctx().pixels_per_point());

                let now = self.clock.elapsed();
                let mut next_change = Duration::MAX;
                let tab_stop = self.current.or(visible.first().copied());
                for &i in &visible {
                    let r = self.layout[i].translate(origin.to_vec2());
                    let (resp, after) = self.tile(ui, i, r, now, tab_stop == Some(i));
                    if let Some(after) = after {
                        next_change = next_change.min(after);
                    }
                    self.interact(ui, i, &resp, clipboard);
                }
                if next_change != Duration::MAX {
                    ui.ctx().request_repaint_after(next_change);
                }
            });
    }

    fn interact(
        &mut self,
        ui: &egui::Ui,
        i: usize,
        resp: &egui::Response,
        clipboard: &mut dyn Clipboard,
    ) {
        if resp.gained_focus() {
            self.current = Some(i);
        }
        if self.focus_pending && self.current == Some(i) {
            self.focus_pending = false;
            resp.request_focus();
            resp.scroll_to_me(None);
            // egui applies the arrow lock below only from the next frame on; make sure it runs.
            ui.ctx().request_repaint();
            // This frame's arrow key already moved focus here; acting on it again would cascade.
            return;
        }
        // Click or Enter (egui turns Enter on a focused widget into a click); Shift picks the URL.
        if resp.clicked() {
            self.current = Some(i);
            self.activate(i, ui.input(|inp| inp.modifiers.shift), clipboard);
        }
        if resp.has_focus() {
            // Arrows belong to the grid, not to egui's own focus movement.
            let filter = egui::EventFilter {
                horizontal_arrows: true,
                vertical_arrows: true,
                ..Default::default()
            };
            ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, filter));
            let arrows = [
                Key::ArrowUp,
                Key::ArrowDown,
                Key::ArrowLeft,
                Key::ArrowRight,
            ];
            let pressed = ui.input(|inp| arrows.into_iter().find(|k| inp.key_pressed(*k)));
            if let Some(next) = pressed.and_then(|key| neighbour(&self.layout, i, key)) {
                self.current = Some(next);
                self.focus_pending = true;
                ui.ctx().request_repaint();
            }
        }
    }

    fn activate(&mut self, i: usize, url: bool, clipboard: &mut dyn Clipboard) {
        let text = if url {
            "No URL" // hosting URLs arrive with the index; until then no item has one
        } else {
            match clipboard.copy_file(&self.items[i].path) {
                Ok(()) => "Copied",
                Err(e) => {
                    eprintln!("copy failed: {e}");
                    "Copy failed"
                }
            }
        };
        self.flash = Some(Flash {
            item: i,
            text,
            at: Instant::now(),
        });
    }

    fn relayout(&mut self, width: f32) {
        let (layout, height) = masonry(self.items.iter().map(|item| item.size), width);
        self.layout = layout;
        self.content_height = height;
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

    /// Draw one tile. Returns its response and how long until it next changes, if it does.
    fn tile(
        &self,
        ui: &mut egui::Ui,
        i: usize,
        r: Rect,
        now: Duration,
        tab_stop: bool,
    ) -> (egui::Response, Option<Duration>) {
        let label = &self.labels[i];
        let sense = if tab_stop {
            Sense::click()
        } else {
            Sense::CLICK
        };
        let resp = ui.interact(r, ui.scope_id().with(("tile", i)), sense);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
        // Spec: the name shows on hover or focus.
        let resp = if resp.has_focus() {
            resp.show_tooltip_text(label);
            resp
        } else {
            resp.on_hover_text(label)
        };
        let p = ui.painter().clone();
        if resp.hovered() {
            pixel::stepped_frame(&p, r.expand(4.0), 3.0, theme::DIM); // halo
            pixel::stepped_fill(&p, r.expand(3.0), 3.0, theme::ACCENT); // inversion
        }
        let mut until_next = match self.slots.get(&i) {
            Some(Slot::Ready(anim)) => {
                let (texture, until_next) = current_frame(anim, now);
                let uv = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
                p.image(texture.id(), r, uv, Color32::WHITE);
                until_next
            }
            Some(Slot::Failed) => {
                pixel::stepped_frame(&p, r, 2.0, theme::DIM);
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
                pixel::stepped_frame(&p, r, 2.0, theme::DIM);
                None
            }
        };
        if resp.has_focus() {
            pixel::brackets(&p, r, 4.0, theme::ACCENT);
        }
        if let Some(flash) = self.flash.as_ref().filter(|f| f.item == i) {
            let left = FLASH.saturating_sub(flash.at.elapsed());
            if !left.is_zero() {
                flash_label(ui, r, flash.text);
                until_next = Some(until_next.map_or(left, |u| u.min(left)));
            }
        }
        (resp, until_next)
    }
}

/// Inverted text centred on the tile. A real label, so screen readers (and tests) see it.
fn flash_label(ui: &mut egui::Ui, r: Rect, text: &str) {
    let width = ui
        .painter()
        .layout_no_wrap(text.into(), theme::font(), theme::BG)
        .size()
        .x
        .round()
        + 8.0;
    let pos = pos2(
        (r.center().x - width / 2.0).round(),
        (r.center().y - 7.0).round(),
    );
    let rect = Rect::from_min_size(pos, vec2(width, 13.0));
    pixel::stepped_fill(ui.painter(), rect, 2.0, theme::ACCENT);
    let label = egui::Label::new(egui::RichText::new(text).color(theme::BG))
        .selectable(false)
        .sense(Sense::empty());
    ui.put(rect.shrink2(vec2(4.0, 1.0)), label);
}

/// Masonry: each tile goes into the currently shortest column (the leftmost on a tie).
/// Returns tile rects and the content height. Sizes are whole points.
fn masonry(sizes: impl Iterator<Item = Option<[u32; 2]>>, width: f32) -> (Vec<Rect>, f32) {
    let cols = ((width + GAP) / (COL + GAP)).floor().max(1.0) as usize;
    let mut heights = vec![0.0f32; cols];
    let layout = sizes
        .map(|size| {
            let [w, h] = size.unwrap_or([1, 1]);
            let height = (COL * h as f32 / w as f32).round().max(8.0);
            let c = (0..cols)
                .min_by(|a, b| heights[*a].total_cmp(&heights[*b]))
                .unwrap_or(0);
            let r =
                Rect::from_min_size(pos2(c as f32 * (COL + GAP), heights[c]), vec2(COL, height));
            heights[c] += height + GAP;
            r
        })
        .collect();
    (layout, heights.iter().copied().fold(0.0, f32::max))
}

/// The tile an arrow key moves to from tile `i`. Up/down: the next tile in the same column.
/// Left/right: in the next column, the topmost tile beside this one (vertically overlapping),
/// else the vertically closest tile.
fn neighbour(layout: &[Rect], i: usize, key: Key) -> Option<usize> {
    let r = layout[i];
    let col = |r: &Rect| (r.min.x / (COL + GAP)).round() as i32;
    let others = layout.iter().enumerate().filter(|&(j, _)| j != i);
    let found = match key {
        Key::ArrowUp => others
            .filter(|(_, o)| col(o) == col(&r) && o.min.y < r.min.y)
            .max_by(|a, b| a.1.min.y.total_cmp(&b.1.min.y)),
        Key::ArrowDown => others
            .filter(|(_, o)| col(o) == col(&r) && o.min.y > r.min.y)
            .min_by(|a, b| a.1.min.y.total_cmp(&b.1.min.y)),
        _ => {
            let target = col(&r) + if key == Key::ArrowLeft { -1 } else { 1 };
            let column: Vec<_> = others.filter(|(_, o)| col(o) == target).collect();
            let beside = |o: &Rect| o.min.y < r.max.y && o.max.y > r.min.y;
            let dist = |o: &Rect| (o.center().y - r.center().y).abs();
            column
                .iter()
                .filter(|(_, o)| beside(o))
                .min_by(|a, b| a.1.min.y.total_cmp(&b.1.min.y))
                .or_else(|| column.iter().min_by(|a, b| dist(a.1).total_cmp(&dist(b.1))))
                .copied()
        }
    };
    found.map(|(j, _)| j)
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Two columns: a tall tile 1 beside five short tiles 2-6, then 7 beside 8 (1-based, as drawn):
    /// ```text
    /// 1 2
    /// 1 3
    /// 1 4
    /// 1 5
    /// 1 6
    /// 7 8
    /// ```
    fn tall_beside_short() -> Vec<Rect> {
        let short = Some([64, 8]); // the minimum tile height
        let tall = Some([64, 5 * 8 + 4 * GAP as u32]); // exactly as high as five short tiles
        let sizes = [tall, short, short, short, short, short, short, short];
        let (layout, _) = masonry(sizes.into_iter(), 2.0 * COL + GAP);
        layout
    }

    /// Item number as drawn (1-based) after pressing `key` on item `from`.
    fn press(layout: &[Rect], from: usize, key: Key) -> Option<usize> {
        neighbour(layout, from - 1, key).map(|i| i + 1)
    }

    #[test]
    fn masonry_fills_the_shortest_column() {
        let layout = tall_beside_short();
        let column = |r: &Rect| if r.min.x == 0.0 { 1 } else { 2 };
        let columns: Vec<_> = layout.iter().map(column).collect();
        assert_eq!(
            columns,
            [1, 2, 2, 2, 2, 2, 1, 2],
            "items landed in the wrong columns"
        );
    }

    #[test]
    fn moving_right_from_a_tall_tile_goes_to_the_top_tile_beside_it() {
        assert_eq!(press(&tall_beside_short(), 1, Key::ArrowRight), Some(2));
    }

    #[test]
    fn moving_left_from_any_tile_beside_a_tall_tile_goes_to_it() {
        let layout = tall_beside_short();
        for from in 2..=6 {
            assert_eq!(press(&layout, from, Key::ArrowLeft), Some(1), "from {from}");
        }
    }

    #[test]
    fn moving_sideways_below_a_tall_tile_stays_on_that_row() {
        let layout = tall_beside_short();
        assert_eq!(press(&layout, 7, Key::ArrowRight), Some(8), "right from 7");
        assert_eq!(press(&layout, 8, Key::ArrowLeft), Some(7), "left from 8");
    }

    #[test]
    fn moving_up_and_down_stays_in_the_column() {
        let layout = tall_beside_short();
        assert_eq!(press(&layout, 1, Key::ArrowDown), Some(7), "down from 1");
        assert_eq!(press(&layout, 6, Key::ArrowDown), Some(8), "down from 6");
        assert_eq!(press(&layout, 3, Key::ArrowUp), Some(2), "up from 3");
        assert_eq!(press(&layout, 2, Key::ArrowUp), None, "up from the top row");
    }
}
