//! Gallery grid: virtualized masonry of animated previews, filtered by the search query,
//! with copy actions and keyboard focus. Spec: docs/spec/gallery.md (layout, search, actions, keyboard).
//! Grid positions (layout, focus) index `shown`; previews, labels and flashes use item indices,
//! so they survive a new query.
//! Only tiles near the viewport hold textures; the rest cost one rect in the layout.
//! The grid is one Tab stop: only the current tile is focusable, arrows move between tiles.

use crate::{pixel, theme};
use eframe::egui::{
    self, Align2, Color32, ColorImage, Key, Pos2, Rect, Sense, TextureHandle, TextureOptions, pos2,
    vec2,
};
use mdp_core::clipboard::Clipboard;
use mdp_core::library::Item;
use mdp_core::media;
use mdp_core::preview::Previews;
use mdp_core::search;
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
    /// File name with extension per item: what the search matches.
    file_names: Vec<String>,
    /// The query `shown` was filtered with.
    query: String,
    /// Items matching `query`, best match first; one grid position each.
    shown: Vec<usize>,
    /// Tile rect per grid position, relative to the grid's top-left corner.
    layout: Vec<Rect>,
    layout_width: Option<f32>,
    content_height: f32,
    slots: HashMap<usize, Slot>,
    previews: Previews,
    clock: Instant,
    /// The grid's Tab stop (a grid position): the last focused or clicked tile.
    current: Option<usize>,
    /// Arrow keys picked a new current tile; focus it once it is drawn.
    focus_pending: bool,
    /// Remembered horizontal line for left/right moves (see [`step`]).
    line: Option<Line>,
    flash: Option<Flash>,
    /// The library has videos but ffmpeg, which decodes them, is missing.
    needs_ffmpeg: bool,
}

impl Gallery {
    pub fn new(ctx: &egui::Context, items: Vec<Item>, cache_dir: Option<PathBuf>) -> Self {
        let ctx = ctx.clone();
        Self {
            labels: labels(&items),
            file_names: items
                .iter()
                .map(|item| {
                    item.path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into()
                })
                .collect(),
            query: String::new(),
            shown: (0..items.len()).collect(),
            needs_ffmpeg: items
                .iter()
                .any(|item| media::kind(&item.path) == Some(media::Kind::Video))
                && !media::ffmpeg_available(),
            items,
            layout: Vec::new(),
            layout_width: None,
            content_height: 0.0,
            slots: HashMap::new(),
            previews: Previews::new(cache_dir, move || ctx.request_repaint()),
            clock: Instant::now(),
            current: None,
            focus_pending: false,
            line: None,
            flash: None,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn needs_ffmpeg(&self) -> bool {
        self.needs_ffmpeg
    }

    pub fn show(&mut self, ui: &mut egui::Ui, query: &str, clipboard: &mut dyn Clipboard) {
        let new_query = self.query != query;
        if new_query {
            self.filter(query);
        }
        if self.shown.is_empty() {
            if !self.items.is_empty() {
                ui.colored_label(theme::DIM, "No matches");
            }
            return;
        }
        self.upload(ui.ctx());
        let width = (ui.available_width() - 2.0 * PAD).floor();
        if self.layout_width != Some(width) {
            self.relayout(width);
        }
        let mut area = egui::ScrollArea::vertical().auto_shrink(false);
        if new_query {
            area = area.vertical_scroll_offset(0.0);
        }
        area.show_viewport(ui, |ui, viewport| {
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

    /// Show the items matching `query`, from the top, with the best match as the Tab stop.
    fn filter(&mut self, query: &str) {
        self.query = query.to_owned();
        self.shown = search::rank(query, &self.file_names);
        self.layout_width = None;
        self.current = None;
        self.focus_pending = false;
        self.line = None;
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
            self.activate(
                self.shown[i],
                ui.input(|inp| inp.modifiers.shift),
                clipboard,
            );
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
            if let Some((next, line)) =
                pressed.and_then(|key| step(&self.layout, i, key, self.line))
            {
                self.current = Some(next);
                self.line = line;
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
        let sizes = self.shown.iter().map(|&i| self.items[i].size);
        let (layout, height) = masonry(sizes, width);
        self.layout = layout;
        self.content_height = height;
        self.layout_width = Some(width);
    }

    /// Keep previews for `visible` grid positions only (dropping a texture frees its GPU memory)
    /// and queue missing ones.
    fn request(&mut self, visible: &[usize], pixels_per_point: f32) {
        let keep: HashSet<usize> = visible.iter().map(|&p| self.shown[p]).collect();
        self.slots.retain(|i, _| keep.contains(i));
        self.previews.set_wanted(keep);
        for &p in visible {
            let i = self.shown[p];
            if self.slots.contains_key(&i) {
                continue;
            }
            let r = self.layout[p];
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

    /// Draw the tile at grid position `p`. Returns its response and how long until it next changes, if it does.
    fn tile(
        &self,
        ui: &mut egui::Ui,
        p: usize,
        r: Rect,
        now: Duration,
        tab_stop: bool,
    ) -> (egui::Response, Option<Duration>) {
        let i = self.shown[p];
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

/// A horizontal line (content y) that left/right moves follow, and the tile it was last used on.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Line {
    tile: usize,
    y: f32,
}

/// Where an arrow key moves from tile `from`, and the line to remember afterwards.
/// Spec: docs/spec/gallery.md#keyboard.
///
/// - Up/down: the next tile in the same column. This drops the line.
/// - Left/right: the tile in the next column that crosses the line, else the closest one.
///   The line is the vertical centre of the tile where the last up/down move, click or Tab
///   landed; it is kept across left/right moves only (it belongs to the tile it led to),
///   so going back and forth never drifts.
fn step(
    layout: &[Rect],
    from: usize,
    key: Key,
    line: Option<Line>,
) -> Option<(usize, Option<Line>)> {
    let r = layout[from];
    let col = |r: &Rect| (r.min.x / (COL + GAP)).round() as i32;
    let others = layout.iter().enumerate().filter(|&(j, _)| j != from);
    let vertical = |down: bool| {
        others
            .clone()
            .filter(|(_, o)| col(o) == col(&r) && (o.min.y > r.min.y) == down)
            .min_by(|a, b| {
                let (a, b) = (a.1.min.y, b.1.min.y);
                if down {
                    a.total_cmp(&b)
                } else {
                    b.total_cmp(&a)
                }
            })
            .map(|(j, _)| (j, None))
    };
    match key {
        Key::ArrowDown => vertical(true),
        Key::ArrowUp => vertical(false),
        _ => {
            let y = line
                .filter(|l| l.tile == from)
                .map_or(r.center().y, |l| l.y);
            let target = col(&r) + if key == Key::ArrowLeft { -1 } else { 1 };
            // A line in the gap between two tiles belongs to the tile below.
            let distance = |o: &Rect| {
                if y < o.min.y - GAP {
                    o.min.y - GAP - y
                } else if y >= o.max.y {
                    y - o.max.y
                } else {
                    0.0
                }
            };
            others
                .filter(|(_, o)| col(o) == target)
                .min_by(|a, b| distance(a.1).total_cmp(&distance(b.1)))
                .map(|(j, _)| (j, Some(Line { tile: j, y })))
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
        grid(2, &[5, 1, 1, 1, 1, 1, 1, 1])
    }

    /// Two columns of staggered tiles:
    /// ```text
    /// 1 2
    /// 1 3
    /// 4 3
    /// 4 5
    /// 6 5
    /// ```
    fn staggered() -> Vec<Rect> {
        grid(2, &[2, 1, 2, 2, 2, 1])
    }

    /// A tall tile in the middle column beside three rows of short tiles:
    /// ```text
    /// 1 2 3
    /// 4 2 5
    /// 6 2 7
    /// ```
    fn tall_in_the_middle() -> Vec<Rect> {
        grid(3, &[1, 3, 1, 1, 1, 1, 1])
    }

    /// `columns` columns built by `masonry`; tile heights are given in short tiles.
    fn grid(columns: u32, short_tiles: &[u32]) -> Vec<Rect> {
        let sizes = short_tiles
            .iter()
            .map(|&n| Some([64, n * 8 + (n - 1) * GAP as u32]));
        masonry(sizes, columns as f32 * (COL + GAP) - GAP).0
    }

    /// Item number as drawn (1-based) after pressing `key` on item `from`, with no remembered line.
    fn press(layout: &[Rect], from: usize, key: Key) -> Option<usize> {
        step(layout, from - 1, key, None).map(|(i, _)| i + 1)
    }

    /// Item numbers (1-based) visited by pressing `keys` in turn from item `from`.
    fn walk(layout: &[Rect], from: usize, keys: &[Key]) -> Vec<usize> {
        let (mut at, mut line, mut visited) = (from - 1, None, vec![]);
        for &key in keys {
            if let Some((next, next_line)) = step(layout, at, key, line) {
                (at, line) = (next, next_line);
            }
            visited.push(at + 1);
        }
        visited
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
    fn moving_sideways_from_a_tall_tile_goes_to_the_tile_beside_its_middle() {
        assert_eq!(
            press(&tall_beside_short(), 1, Key::ArrowRight),
            Some(4),
            "1 beside 2-6"
        );
        let layout = tall_in_the_middle();
        assert_eq!(
            press(&layout, 2, Key::ArrowLeft),
            Some(4),
            "left of the middle 2"
        );
        assert_eq!(
            press(&layout, 2, Key::ArrowRight),
            Some(5),
            "right of the middle 2"
        );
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

    #[test]
    fn masonry_staggers_tiles_of_two_rows() {
        let column = |r: &Rect| if r.min.x == 0.0 { 1 } else { 2 };
        let columns: Vec<_> = staggered().iter().map(column).collect();
        assert_eq!(
            columns,
            [1, 2, 2, 1, 2, 1],
            "items landed in the wrong columns"
        );
    }

    #[test]
    fn going_left_and_right_repeatedly_stays_in_place() {
        use Key::{ArrowLeft as L, ArrowRight as R};
        assert_eq!(
            walk(&staggered(), 6, &[R, L, R, L, R, L]),
            [5, 6, 5, 6, 5, 6]
        );
        assert_eq!(walk(&tall_beside_short(), 5, &[L, R, L, R]), [1, 5, 1, 5]);
    }

    #[test]
    fn moving_up_or_down_sets_a_new_line_for_sideways_moves() {
        use Key::{ArrowDown as D, ArrowLeft as L, ArrowRight as R};
        // From 5 the line is 5's centre: left goes to the tall 1. Down to 6 moves the line there.
        assert_eq!(walk(&tall_beside_short(), 5, &[L, R, D, L]), [1, 5, 6, 1]);
        // A row through the middle tile: 1 -> down 4 -> right crosses 2 -> right 5; up from 5 is 3.
        use Key::ArrowUp as U;
        assert_eq!(
            walk(&tall_in_the_middle(), 1, &[D, R, R, U, L]),
            [4, 2, 5, 3, 2]
        );
    }
}
