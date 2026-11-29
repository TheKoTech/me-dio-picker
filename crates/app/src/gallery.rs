//! Gallery grid: virtualized masonry of animated media cards, filtered by the search query,
//! with copy actions, keyboard focus and the way into the editor. Spec: docs/spec/gallery.md
//! (layout, search, actions, keyboard).
//! Grid positions (layout, focus) index `shown`; previews, labels and flashes use item indices,
//! so they survive a new query.
//! Only cards near the viewport hold textures; the rest cost one rect in the layout.
//! The grid is one Tab stop: only the current card is focusable, arrows move between cards.

use crate::anim::{Anim, Clock};
use crate::{pixel, theme};
use eframe::egui::{self, Align2, Color32, Key, Pos2, Rect, Sense, pos2, text::LayoutJob, vec2};
use mdp_core::clipboard::Clipboard;
use mdp_core::library::Item;
use mdp_core::media;
use mdp_core::preview::Previews;
use mdp_core::search;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Narrowest card (column) in points; columns widen to fill the window (see [`columns`]).
const MIN_COL: f32 = 140.0;
const GAP: f32 = 6.0;
/// Space between a card's border and its content.
const INSET: f32 = 4.0;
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
    items: Vec<Item>,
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
    /// When the width last changed, so previews wait until it holds still.
    resized_at: Option<Instant>,
    /// Last frame's visible part of the grid (content coordinates), to keep its place on resize.
    viewport: Option<Rect>,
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
    pub fn new(ctx: &egui::Context, items: Vec<Item>, cache_dir: Option<PathBuf>) -> Self {
        let mut gallery = Self {
            labels: Vec::new(),
            repeated: Vec::new(),
            file_names: Vec::new(),
            query: String::new(),
            shown: (0..items.len()).collect(),
            needs_ffmpeg: false,
            items,
            layout: Vec::new(),
            layout_width: None,
            resized_at: None,
            viewport: None,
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

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn needs_ffmpeg(&self) -> bool {
        self.needs_ffmpeg
    }

    pub fn items(&self) -> &[Item] {
        &self.items
    }

    /// Replace item `i` after an edit, keeping the query and scroll position.
    pub fn update(&mut self, i: usize, item: Item) {
        self.items[i] = item;
        self.slots.remove(&i);
        self.derive();
        self.refilter();
    }

    /// Drop item `i` after a delete, keeping the query and scroll position.
    pub fn remove(&mut self, i: usize) {
        self.items.remove(i);
        self.items_shifted();
    }

    /// Add a new item at the top (newest first), keeping the query and scroll position.
    /// Returns its index.
    pub fn insert(&mut self, item: Item) -> usize {
        self.items.insert(0, item);
        self.items_shifted();
        0
    }

    /// Item indices changed: start previews afresh so no result lands on the wrong card.
    fn items_shifted(&mut self) {
        self.slots.clear();
        self.previews = previews(&self.ctx, self.cache_dir.clone());
        self.flash = None;
        self.derive();
        self.refilter();
    }

    /// Make item `i` the grid's Tab stop and focus it, if the query shows it.
    pub fn focus_item(&mut self, i: usize) {
        if let Some(p) = self.shown.iter().position(|&s| s == i) {
            self.current = Some(p);
            self.focus_pending = true;
        }
    }

    /// Recompute everything that follows from `items`.
    fn derive(&mut self) {
        let items = &self.items;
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

    /// Draw the grid. Returns the item whose editor was asked for.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        query: &str,
        clipboard: &mut dyn Clipboard,
    ) -> Option<usize> {
        let new_query = self.query != query;
        if new_query {
            self.query = query.to_owned();
            self.refilter();
        }
        if self.shown.is_empty() {
            if !self.items.is_empty() {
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
        if self.layout_width != Some(width) {
            // Spec: a resize keeps the focused card, else the top card, where it was in the view.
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
            .zip(&self.items)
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
        let item = &self.items[i];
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
        let (cols, col) = columns(width);
        let image = col - 2.0 * INSET;
        let heights = self
            .shown
            .iter()
            .map(|&i| card_height(&self.items[i], image));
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
            if self.items[i].missing {
                continue;
            }
            let r = image_rect(&self.items[i], self.layout[p]);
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
            let path = self.items[i].path.clone();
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

    /// Draw the card at grid position `p` in rect `r`.
    /// `clock` is the play time and whether it runs (see [`Clock::tick`]).
    fn card(
        &self,
        ui: &mut egui::Ui,
        p: usize,
        r: Rect,
        (now, playing): (Duration, bool),
        tab_stop: bool,
    ) -> Card {
        let i = self.shown[p];
        let item = &self.items[i];
        let label = &self.labels[i];
        let sense = if tab_stop {
            Sense::click()
        } else {
            Sense::CLICK
        };
        let resp = ui.interact(r, ui.scope_id().with(("tile", i)), sense);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
        let focused = resp.has_focus() && self.focus_visible;
        let hot = resp.contains_pointer() || focused;
        let painter = ui.painter().clone();
        pixel::stepped_frame(
            &painter,
            r,
            3.0,
            if hot { theme::ACCENT } else { theme::DIM },
        );

        let image = image_rect(item, r);
        let placeholder = |text: &str| {
            pixel::stepped_frame(&painter, image, 2.0, theme::DIM);
            painter.text(
                image.center(),
                Align2::CENTER_CENTER,
                text,
                theme::font(theme::M),
                theme::DIM,
            );
        };
        let mut until_next = match self.slots.get(&i).map(|s| &s.state) {
            _ if item.missing => {
                placeholder("missing image");
                None
            }
            Some(State::Ready(anim) | State::Pending(Some(anim))) => {
                let (texture, until_next) = anim.frame_at(now);
                let until_next = until_next.filter(|_| playing); // stopped: no repaints
                let uv = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
                painter.image(texture.id(), image, uv, Color32::WHITE);
                until_next
            }
            Some(State::Failed) => {
                placeholder("?");
                None
            }
            Some(State::Pending(None)) | None => {
                placeholder("");
                None
            }
        };

        // Spec: name on one line, then dim tags; full text in a tooltip when either is cut off.
        let mut name = LayoutJob::default();
        let folder = item.folder.to_string_lossy();
        if self.repeated[i] && !folder.is_empty() {
            append(&mut name, &format!("{folder}/ "), theme::M, theme::DIM);
        }
        append(&mut name, &item.name, theme::M, theme::ACCENT);
        let name = one_line(ui, name, image.width());
        let mut cut = name.elided;
        let y = image.max.y + 3.0;
        painter.galley(pos2(image.min.x, y), name, theme::ACCENT);
        if !item.tags.is_empty() {
            let y = y + pixel::line_height(theme::M) + 2.0;
            let icon = Rect::from_min_size(
                pos2(image.min.x, pixel::icon_top(y, theme::S)),
                vec2(pixel::ICON, pixel::ICON),
            );
            pixel::icon(ui, pixel::tag_icon(), icon, theme::DIM);
            let mut tags = LayoutJob::default();
            append(&mut tags, &item.tags.join(", "), theme::S, theme::DIM);
            let tags = one_line(ui, tags, image.width() - 11.0);
            cut |= tags.elided;
            painter.galley(pos2(image.min.x + 11.0, y), tags, theme::DIM);
        }
        let resp = if cut {
            let mut tip = label.clone();
            if !item.tags.is_empty() {
                tip = format!("{tip}\n{}", item.tags.join(", "));
            }
            if focused {
                resp.show_tooltip_text(tip);
                resp
            } else {
                resp.on_hover_text(tip)
            }
        } else {
            resp
        };

        let edit_clicked = hot && edit_button(ui, i, image);
        if let Some(flash) = self.flash.as_ref().filter(|f| f.item == i) {
            let left = FLASH.saturating_sub(flash.at.elapsed());
            if !left.is_zero() {
                flash_label(ui, image, flash.text);
                until_next = Some(until_next.map_or(left, |u| u.min(left)));
            }
        }
        Card {
            response: resp,
            until_next,
            edit_clicked,
        }
    }
}

/// What drawing a card produced.
struct Card {
    response: egui::Response,
    /// How long until the card next changes, if it does.
    until_next: Option<Duration>,
    edit_clicked: bool,
}

fn previews(ctx: &egui::Context, cache_dir: Option<PathBuf>) -> Previews {
    let ctx = ctx.clone();
    Previews::new(cache_dir, move || ctx.request_repaint())
}

/// Media height in a card whose media is `width` points wide.
fn image_height(item: &Item, width: f32) -> f32 {
    let [w, h] = item.size.unwrap_or([1, 1]);
    (width * h as f32 / w as f32).round().max(8.0)
}

/// Spec: media on top, the name under it, then the tags when there are any.
fn card_height(item: &Item, image_width: f32) -> f32 {
    let tags = if item.tags.is_empty() {
        0.0
    } else {
        2.0 + pixel::line_height(theme::S)
    };
    INSET + image_height(item, image_width) + 3.0 + pixel::line_height(theme::M) + tags + INSET
}

fn image_rect(item: &Item, card: Rect) -> Rect {
    let width = card.width() - 2.0 * INSET;
    Rect::from_min_size(
        card.min + vec2(INSET, INSET),
        vec2(width, image_height(item, width)),
    )
}

fn append(job: &mut LayoutJob, text: &str, size: f32, color: Color32) {
    let format = egui::TextFormat {
        font_id: theme::font(size),
        color,
        ..Default::default()
    };
    job.append(text, 0.0, format);
}

/// Lay out `job` on one line of at most `width` points, cut off with `…`.
fn one_line(ui: &egui::Ui, mut job: LayoutJob, width: f32) -> Arc<egui::Galley> {
    job.wrap = egui::text::TextWrapping {
        max_width: width,
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    ui.painter().layout_job(job)
}

/// "Edit" in the media's top-right corner, shown on hover or focus. Mouse only: `E` is the
/// keyboard way, so the grid stays one Tab stop. Returns whether it was clicked.
fn edit_button(ui: &mut egui::Ui, i: usize, image: Rect) -> bool {
    let text = "Edit";
    let width = ui
        .painter()
        .layout_no_wrap(text.into(), theme::font(theme::XS), theme::BG)
        .size()
        .x
        .round()
        + 8.0;
    let rect = Rect::from_min_size(
        pos2(image.max.x - width - 2.0, image.min.y + 2.0),
        vec2(width, pixel::SMALL),
    );
    let resp = ui.interact(rect, ui.scope_id().with(("edit", i)), Sense::CLICK);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    let p = ui.painter();
    if resp.hovered() {
        pixel::stepped_fill(p, rect, 2.0, theme::ACCENT);
    } else {
        pixel::stepped_fill(p, rect, 2.0, theme::BG);
        pixel::stepped_frame(p, rect, 2.0, theme::ACCENT);
    }
    let color = if resp.hovered() {
        theme::BG
    } else {
        theme::ACCENT
    };
    p.text(
        pos2(rect.min.x + 4.0, pixel::text_top(rect, theme::XS)),
        Align2::LEFT_TOP,
        text,
        theme::font(theme::XS),
        color,
    );
    resp.clicked()
}

/// Inverted text centred on the media. A real label, so screen readers (and tests) see it.
fn flash_label(ui: &mut egui::Ui, r: Rect, text: &str) {
    let width = ui
        .painter()
        .layout_no_wrap(text.into(), theme::font(theme::XS), theme::BG)
        .size()
        .x
        .round()
        + 8.0;
    let pos = pos2(
        (r.center().x - width / 2.0).round(),
        (r.center().y - pixel::SMALL / 2.0).round(),
    );
    let rect = Rect::from_min_size(pos, vec2(width, pixel::SMALL));
    pixel::stepped_fill(ui.painter(), rect, 2.0, theme::ACCENT);
    let label = egui::Label::new(
        egui::RichText::new(text)
            .font(theme::font(theme::XS))
            .color(theme::BG),
    )
    .selectable(false)
    .sense(Sense::empty());
    let text_rect = Rect::from_min_size(
        pos2(rect.min.x + 4.0, pixel::text_top(rect, theme::XS)),
        vec2(width - 8.0, pixel::SMALL),
    );
    ui.put(text_rect, label);
}

/// Spec: as many columns of at least [`MIN_COL`] as fit in `width`, widened to fill it; one
/// narrower column when even that doesn't fit. Returns the count and the width, in whole points.
fn columns(width: f32) -> (usize, f32) {
    let cols = ((width + GAP) / (MIN_COL + GAP)).floor().max(1.0);
    let col = ((width + GAP) / cols - GAP).floor();
    (cols as usize, col.max(2.0 * INSET + 1.0))
}

/// Masonry: each card goes into the currently shortest column (the leftmost on a tie).
/// Takes card heights; returns card rects and the content height. Sizes are whole points.
fn masonry(card_heights: impl Iterator<Item = f32>, cols: usize, col: f32) -> (Vec<Rect>, f32) {
    let mut heights = vec![0.0f32; cols];
    let layout = card_heights
        .map(|height| {
            let c = (0..cols)
                .min_by(|a, b| heights[*a].total_cmp(&heights[*b]))
                .unwrap_or(0);
            let r =
                Rect::from_min_size(pos2(c as f32 * (col + GAP), heights[c]), vec2(col, height));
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
    // All columns are as wide as this card.
    let col = |o: &Rect| (o.min.x / (r.width() + GAP)).round() as i32;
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

/// The item name, plus its folder when another item has the same name (spec: tooltip).
fn labels(items: &[Item], repeated: &[bool]) -> Vec<String> {
    items
        .iter()
        .zip(repeated)
        .map(|(item, &repeated)| {
            if !repeated {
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

/// Per item: another item has the same name, ignoring case.
fn repeated(items: &[Item]) -> Vec<bool> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for item in items {
        *counts.entry(item.name.to_lowercase()).or_default() += 1;
    }
    items
        .iter()
        .map(|item| counts[&item.name.to_lowercase()] > 1)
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
        let heights = short_tiles
            .iter()
            .map(|&n| (n * 8 + (n - 1) * GAP as u32) as f32);
        masonry(heights, columns as usize, MIN_COL).0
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
    fn columns_fill_the_width_from_a_140_point_minimum() {
        // Exactly two minimum columns and a gap.
        assert_eq!(columns(286.0), (2, 140.0));
        // One point short of a third column: the two widen to fill the row.
        assert_eq!(columns(431.0), (2, 212.0));
        assert_eq!(columns(432.0), (3, 140.0));
        // Whole points: 1000 + 6 over 6 columns leaves 167.67 - 6, so 161 and 4 points spare.
        assert_eq!(columns(1000.0), (6, 161.0));
        // Narrower than the minimum: one column as wide as the window.
        assert_eq!(columns(100.0), (1, 100.0));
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
