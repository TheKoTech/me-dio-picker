//! Gallery grid: virtualized masonry of animated media cards, filtered by the search query,
//! with copy actions, keyboard focus and the way into the editor. Spec: docs/spec/gallery.md
//! (layout, search, actions, keyboard).
//! Parts: [`layout`] places cards and moves between them; [`card`] draws one card.
//! Grid positions (layout, focus) index `shown`; previews, labels and flashes use item indices,
//! so they survive a new query.
//! Only cards near the viewport hold textures; the rest cost one rect in the layout.
//! The grid is one Tab stop: only the current card is focusable, arrows move between cards.

mod card;
mod layout;

use crate::anim::{Anim, Clock};
use crate::theme;
use card::{labels, repeated};
use eframe::egui::{self, Key, Rect};
use layout::{INSET, Line, card_height, columns, image_rect, masonry, step};
use mdp_core::clipboard::Clipboard;
use mdp_core::library::Library;
use mdp_core::media;
use mdp_core::preview::Previews;
use mdp_core::search;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// How long the width must hold still before previews are decoded at the new size.
const SETTLE: Duration = Duration::from_millis(300);
/// Decoded previews uploaded per frame, so a burst of results can't stall a frame.
const UPLOADS_PER_FRAME: usize = 6;
/// How long "Copied" (or an error) stays on a card.
const FLASH: Duration = Duration::from_millis(1000);

/// Feedback shown on a card after an action.
struct Flash {
    item: usize,
    text: &'static str,
    at: Instant,
}

/// A card's preview, requested at `size` pixels.
struct Slot {
    size: [u32; 2],
    state: State,
}

enum State {
    /// Decoding; the preview at the previous size, if any, is drawn stretched meanwhile.
    Pending(Option<Anim>),
    Failed,
    Ready(Anim),
}

pub struct Gallery {
    library: Library,
    /// Tooltip and accessible name per item.
    labels: Vec<String>,
    /// Another item has the same name, so the card shows the folder too.
    repeated: Vec<bool>,
    /// File name with extension per item: what the search matches, with the tags.
    file_names: Vec<String>,
    /// The query `shown` was filtered with.
    query: String,
    /// Items matching `query`, best match first; one grid position each.
    shown: Vec<usize>,
    /// Card rect per grid position, relative to the grid's top-left corner.
    layout: Vec<Rect>,
    layout_width: Option<f32>,
    /// Minimum column width (setting) the layout was made with.
    min_col: f32,
    /// When the width last changed, so previews wait until it holds still.
    resized_at: Option<Instant>,
    /// Last frame's visible part of the grid (content coordinates), to keep its place on resize.
    viewport: Option<Rect>,
    /// Scroll here next frame: the place the closed window showed (see [`Self::attach`]).
    scroll_to: Option<f32>,
    /// The current card had keyboard focus last frame.
    current_focused: bool,
    content_height: f32,
    slots: HashMap<usize, Slot>,
    previews: Previews,
    ctx: egui::Context,
    cache_dir: Option<PathBuf>,
    clock: Clock,
    /// The grid's Tab stop (a grid position): the last focused or clicked card.
    current: Option<usize>,
    /// Arrow keys picked a new current card; focus it once it is drawn.
    focus_pending: bool,
    /// Remembered horizontal line for left/right moves (see [`step`]).
    line: Option<Line>,
    flash: Option<Flash>,
    /// The last input was a key, not the pointer: show which card has focus (like CSS
    /// `:focus-visible`). A clicked card keeps focus without looking hovered.
    focus_visible: bool,
    /// The library has videos but ffmpeg, which decodes them, is missing.
    needs_ffmpeg: bool,
}

impl Gallery {
    pub fn new(ctx: &egui::Context, library: Library, cache_dir: Option<PathBuf>) -> Self {
        let mut gallery = Self {
            labels: Vec::new(),
            repeated: Vec::new(),
            file_names: Vec::new(),
            query: String::new(),
            shown: (0..library.items().len()).collect(),
            needs_ffmpeg: false,
            library,
            layout: Vec::new(),
            layout_width: None,
            min_col: 0.0,
            resized_at: None,
            viewport: None,
            scroll_to: None,
            current_focused: false,
            content_height: 0.0,
            slots: HashMap::new(),
            previews: previews(ctx, cache_dir.clone()),
            ctx: ctx.clone(),
            cache_dir,
            clock: Clock::new(),
            current: None,
            focus_pending: false,
            line: None,
            flash: None,
            focus_visible: false,
        };
        gallery.derive();
        gallery
    }

    pub fn library(&self) -> &Library {
        &self.library
    }

    /// For the editor's saves and deletes; tell the gallery with [`Self::item_changed`] or
    /// [`Self::items_shifted`] afterwards.
    pub fn library_mut(&mut self) -> &mut Library {
        &mut self.library
    }

    pub fn needs_ffmpeg(&self) -> bool {
        self.needs_ffmpeg
    }

    /// Item `i` was edited: redraw it, keeping the query and scroll position.
    pub fn item_changed(&mut self, i: usize) {
        self.slots.remove(&i);
        self.derive();
        self.refilter();
    }

    /// Items were added or deleted, so indices changed: start previews afresh so no result
    /// lands on the wrong card. Keeps the query and scroll position.
    pub fn items_shifted(&mut self) {
        self.slots.clear();
        self.previews = previews(&self.ctx, self.cache_dir.clone());
        self.flash = None;
        self.derive();
        self.refilter();
    }

    /// The window was reopened with `ctx`: previews restart (the old textures are gone) and the
    /// grid scrolls back to where it was.
    pub fn attach(&mut self, ctx: &egui::Context) {
        self.ctx = ctx.clone();
        self.scroll_to = self.viewport.map(|v| v.min.y);
        self.items_shifted();
    }

    /// Make item `i` the grid's Tab stop and focus it, if the query shows it. The focus doesn't
    /// look hovered until the next key press (spec: returning from the editor).
    pub fn focus_item(&mut self, i: usize) {
        if let Some(p) = self.shown.iter().position(|&s| s == i) {
            self.current = Some(p);
            self.focus_pending = true;
            self.focus_visible = false;
        }
    }

    /// Recompute everything that follows from `items`.
    fn derive(&mut self) {
        let items = self.library.items();
        self.repeated = repeated(items);
        self.labels = labels(items, &self.repeated);
        self.file_names = items
            .iter()
            .map(|item| {
                item.path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into()
            })
            .collect();
        self.needs_ffmpeg = items
            .iter()
            .any(|item| media::kind(&item.path) == Some(media::Kind::Video))
            && !media::ffmpeg_available();
    }

    /// Draw the grid with columns of at least `min_col` points (setting). Returns the item whose
    /// editor was asked for.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        query: &str,
        min_col: f32,
        clipboard: &mut dyn Clipboard,
    ) -> Option<usize> {
        let new_query = self.query != query;
        if new_query {
            self.query = query.to_owned();
            self.refilter();
        }
        if self.shown.is_empty() {
            if !self.library.items().is_empty() {
                ui.colored_label(theme::DIM, "No matches");
            }
            return None;
        }
        ui.input(|inp| {
            if inp.pointer.any_pressed() {
                self.focus_visible = false;
            } else if inp
                .events
                .iter()
                .any(|e| matches!(e, egui::Event::Key { pressed: true, .. }))
            {
                self.focus_visible = true;
            }
        });
        self.upload(ui.ctx());
        let width = ui.available_width().floor();
        let mut area = egui::ScrollArea::vertical().auto_shrink(false);
        if let Some(y) = self.scroll_to.take() {
            area = area.vertical_scroll_offset(y);
        }
        if self.layout_width != Some(width) || self.min_col != min_col {
            // Spec: a resize (or a new column width) keeps the focused card, else the top card,
            // where it was in the view.
            self.min_col = min_col;
            let resized = self.layout_width.is_some();
            let anchor = self
                .viewport
                .filter(|_| resized)
                .and_then(|v| self.anchor(v));
            self.relayout(width);
            if resized {
                self.resized_at = Some(Instant::now());
            }
            if let Some((p, dy)) = anchor {
                area = area.vertical_scroll_offset((self.layout[p].min.y - dy).max(0.0));
            }
        }
        if new_query {
            area = area.vertical_scroll_offset(0.0);
        }
        let settling = self
            .resized_at
            .map(|t| SETTLE.saturating_sub(t.elapsed()))
            .filter(|left| !left.is_zero());
        if let Some(left) = settling {
            ui.ctx().request_repaint_after(left);
        }
        let mut edit = None;
        area.show_viewport(ui, |ui, viewport| {
            ui.set_height(self.content_height);
            self.viewport = Some(viewport);
            let origin = ui.min_rect().min.round();
            // Preload half a screen above and below.
            let margin = viewport.height() * 0.5;
            let mut visible: Vec<usize> = (0..self.layout.len())
                .filter(|&i| {
                    let r = self.layout[i];
                    r.max.y >= viewport.min.y - margin && r.min.y <= viewport.max.y + margin
                })
                .collect();
            // The current card is always drawn, so it keeps focus while scrolled away.
            if let Some(c) = self.current.filter(|c| !visible.contains(c)) {
                visible.push(c);
            }
            self.request(&visible, ui.ctx().pixels_per_point(), settling.is_none());

            let (now, playing) = self.clock.tick(ui.input(|i| i.focused));
            let mut next_change = Duration::MAX;
            let tab_stop = self.current.or(visible.first().copied());
            for &p in &visible {
                let r = self.layout[p].translate(origin.to_vec2());
                let card = self.card(ui, p, r, (now, playing), tab_stop == Some(p));
                if self.current == Some(p) {
                    self.current_focused = card.response.has_focus();
                }
                if let Some(after) = card.until_next {
                    next_change = next_change.min(after);
                }
                if self.interact(ui, p, &card.response, clipboard) || card.edit_clicked {
                    edit = Some(self.shown[p]);
                }
            }
            if next_change != Duration::MAX {
                ui.ctx().request_repaint_after(next_change);
            }
        });
        edit
    }

    /// Filter by the current query, from the top, with the best match as the Tab stop.
    fn refilter(&mut self) {
        let items = self
            .file_names
            .iter()
            .zip(self.library.items())
            .map(|(name, item)| search::Target {
                name,
                tags: &item.tags,
                url: item.url.as_deref(),
            });
        self.shown = search::rank(&self.query, items);
        self.layout_width = None;
        self.current = None;
        self.focus_pending = false;
        self.line = None;
    }

    /// Handle clicks and keys on the card at grid position `p`. Returns whether the editor was asked for.
    fn interact(
        &mut self,
        ui: &egui::Ui,
        p: usize,
        resp: &egui::Response,
        clipboard: &mut dyn Clipboard,
    ) -> bool {
        if resp.gained_focus() {
            self.current = Some(p);
        }
        if self.focus_pending && self.current == Some(p) {
            self.focus_pending = false;
            resp.request_focus();
            resp.scroll_to_me(None);
            // egui applies the arrow lock below only from the next frame on; make sure it runs.
            ui.ctx().request_repaint();
            // This frame's arrow key already moved focus here; acting on it again would cascade.
            return false;
        }
        // Click or Enter (egui turns Enter on a focused widget into a click); Shift picks the URL.
        if resp.clicked() {
            self.current = Some(p);
            self.activate(
                self.shown[p],
                ui.input(|inp| inp.modifiers.shift),
                clipboard,
            );
        }
        let mut edit = resp.secondary_clicked();
        if resp.has_focus() {
            edit |= ui.input(|inp| inp.modifiers.is_none() && inp.key_pressed(Key::E));
            // Arrows belong to the grid, not to egui's own focus movement.
            let filter = egui::EventFilter {
                horizontal_arrows: true,
                vertical_arrows: true,
                ..Default::default()
            };
            ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, filter));
            // Spec: h j k l work exactly like the arrows.
            let keys = [
                (Key::ArrowUp, Key::ArrowUp),
                (Key::ArrowDown, Key::ArrowDown),
                (Key::ArrowLeft, Key::ArrowLeft),
                (Key::ArrowRight, Key::ArrowRight),
                (Key::K, Key::ArrowUp),
                (Key::J, Key::ArrowDown),
                (Key::H, Key::ArrowLeft),
                (Key::L, Key::ArrowRight),
            ];
            let pressed = ui.input(|inp| {
                keys.into_iter()
                    .find(|(k, _)| inp.key_pressed(*k))
                    .map(|(_, arrow)| arrow)
            });
            if let Some((next, line)) =
                pressed.and_then(|key| step(&self.layout, p, key, self.line))
            {
                self.current = Some(next);
                self.line = line;
                self.focus_pending = true;
                ui.ctx().request_repaint();
            }
        }
        if edit {
            self.current = Some(p);
        }
        edit
    }

    fn activate(&mut self, i: usize, url: bool, clipboard: &mut dyn Clipboard) {
        let item = &self.library.items()[i];
        let result = match (url, &item.url) {
            (true, None) => Err("No URL"),
            (true, Some(url)) => clipboard.copy_text(url).map_err(|e| {
                eprintln!("copy failed: {e}");
                "Copy failed"
            }),
            (false, _) if item.missing => Err("File missing"),
            (false, _) => clipboard.copy_file(&item.path).map_err(|e| {
                eprintln!("copy failed: {e}");
                "Copy failed"
            }),
        };
        self.flash = Some(Flash {
            item: i,
            text: result.map_or_else(|e| e, |()| "Copied"),
            at: Instant::now(),
        });
    }

    fn relayout(&mut self, width: f32) {
        let (cols, col) = columns(width, self.min_col);
        let image = col - 2.0 * INSET;
        let heights = self
            .shown
            .iter()
            .map(|&i| card_height(&self.library.items()[i], image));
        let (layout, height) = masonry(heights, cols, col);
        self.layout = layout;
        self.content_height = height;
        self.layout_width = Some(width);
    }

    /// The grid position to keep in place on a resize, and its offset from the view's top:
    /// the focused card if it is in `viewport`, else the topmost card there.
    fn anchor(&self, viewport: Rect) -> Option<(usize, f32)> {
        let seen = |p: &usize| {
            let r = self.layout[*p];
            r.max.y > viewport.min.y && r.min.y < viewport.max.y
        };
        let focused = self.current.filter(|p| self.current_focused && seen(p));
        let p = focused.or_else(|| {
            (0..self.layout.len()).filter(seen).min_by(|&a, &b| {
                let (a, b) = (self.layout[a].min, self.layout[b].min);
                a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x))
            })
        })?;
        Some((p, self.layout[p].min.y - viewport.min.y))
    }

    /// Keep previews for `visible` grid positions only (dropping a texture frees its GPU memory)
    /// and queue missing ones. Previews at another size are redone once the width has `settled`;
    /// until then the old one is drawn stretched.
    fn request(&mut self, visible: &[usize], pixels_per_point: f32, settled: bool) {
        let keep: HashSet<usize> = visible.iter().map(|&p| self.shown[p]).collect();
        self.slots.retain(|i, _| keep.contains(i));
        self.previews.set_wanted(keep);
        for &p in visible {
            let i = self.shown[p];
            if self.library.items()[i].missing {
                continue;
            }
            let r = image_rect(&self.library.items()[i], self.layout[p]);
            let size = [
                (r.width() * pixels_per_point).round() as u32,
                (r.height() * pixels_per_point).round() as u32,
            ];
            let old = match self.slots.remove(&i) {
                None => None,
                Some(slot) if slot.size == size || !settled => {
                    self.slots.insert(i, slot);
                    continue;
                }
                Some(Slot {
                    state: State::Ready(anim) | State::Pending(Some(anim)),
                    ..
                }) => Some(anim),
                Some(_) => None,
            };
            let state = State::Pending(old);
            self.slots.insert(i, Slot { size, state });
            let path = self.library.items()[i].path.clone();
            self.previews.request(i, path, size[0], size[1]);
        }
    }

    fn upload(&mut self, ctx: &egui::Context) {
        for _ in 0..UPLOADS_PER_FRAME {
            let Some(loaded) = self.previews.try_recv() else {
                return;
            };
            let Some(slot) = self.slots.get_mut(&loaded.id) else {
                continue; // scrolled away meanwhile
            };
            if !matches!(slot.state, State::Pending(_)) || slot.size != loaded.size {
                continue; // an older request
            }
            slot.state = match loaded.frames.filter(|f| !f.is_empty()) {
                None => State::Failed,
                Some(frames) => {
                    State::Ready(Anim::upload(ctx, &format!("tile-{}", loaded.id), frames))
                }
            };
        }
        ctx.request_repaint(); // more results may be waiting
    }
}

fn previews(ctx: &egui::Context, cache_dir: Option<PathBuf>) -> Previews {
    let ctx = ctx.clone();
    Previews::new(cache_dir, move || ctx.request_repaint())
}
