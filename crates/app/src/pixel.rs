//! Pixel-art drawing helpers and small widgets (ported from `spikes/egui-pixel`). All sizes are
//! in points, which the theme's 2x zoom maps to 2x2 screen pixels (unit rule in `theme.rs`).
//! Text metrics take the font size, because text comes in several sizes (`theme::XS`..`XL`).

use crate::theme;
use eframe::egui::{
    self, Color32, ImageSource, Painter, Rect, Response, Sense, TextEdit, Ui, pos2, vec2,
};

/// Height of inputs and buttons (`theme::M` text, centred with [`text_top`]).
pub const ROW: f32 = 16.0;
/// Height of small labels drawn over media (Edit, "Copied"; `theme::XS` text).
pub const SMALL: f32 = 11.0;
/// Size of the icons (assets/icons: 8x8 pixel art, so whole points keep them sharp).
pub const ICON: f32 = 8.0;
/// Departure Mono's vertical metrics as a share of the font size (550 units per em: ascent 550,
/// descent 150, capitals 400). A line is ascent plus descent; capitals start below the ascent.
const LINE: f32 = 700.0 / 550.0;
const CAP_TOP: f32 = 150.0 / 550.0;
const CAP_HEIGHT: f32 = 400.0 / 550.0;

/// Nearest screen pixel (half a point), where egui draws text crisply.
fn snap(points: f32) -> f32 {
    (points * theme::ZOOM).round() / theme::ZOOM
}

/// Room one line of `size` text takes in the layout, in whole points.
pub fn line_height(size: f32) -> f32 {
    (size * LINE).ceil()
}

/// A modal centred on whole points. egui's centred anchor can land on a half point (on an odd
/// window size), where the whole-point widgets inside change the measured size, which moves the
/// centre back: the dialog then flips between two pixels every frame.
pub fn modal(ctx: &egui::Context, id: egui::Id) -> egui::Modal {
    // Last frame's size; the first frame is egui's invisible sizing pass.
    let size = egui::AreaState::load(ctx, id)
        .and_then(|s| s.size)
        .unwrap_or_default();
    let screen = ctx.content_rect();
    let offset = ((screen.size() - size) / 2.0).floor();
    let area = egui::Modal::default_area(id).anchor(egui::Align2::LEFT_TOP, offset);
    egui::Modal::new(id).area(area)
}

/// A question with buttons in a [`modal`]. The last button is the safe choice: it gets focus
/// when `focus` is set (on the frame the dialog opens), so a stray Enter changes nothing, and Esc
/// or a click beside the dialog picks it too. Returns the picked button.
pub fn confirm(
    ctx: &egui::Context,
    id: egui::Id,
    text: &str,
    buttons: &[&'static str],
    focus: bool,
) -> Option<&'static str> {
    let safe = *buttons.last()?;
    let mut choice = None;
    let modal = modal(ctx, id).show(ctx, |ui| {
        ui.label(text);
        ui.add_space(8.0);
        row(ui, |ui| {
            for &button in buttons {
                let resp = self::button(ui, button, true);
                if focus && button == safe {
                    resp.request_focus();
                }
                if resp.clicked() {
                    choice = Some(button);
                }
                ui.add_space(4.0);
            }
        });
    });
    if modal.should_close() {
        choice = choice.or(Some(safe));
    }
    choice
}

/// Put the text cursor of input `id` at the end of `text`.
pub fn cursor_to_end(ctx: &egui::Context, id: egui::Id, text: &str) {
    cursor_to(ctx, id, text, text.len());
}

/// Put the cursor of text input `id` at byte `at` of its `text`.
pub fn cursor_to(ctx: &egui::Context, id: egui::Id, text: &str, at: usize) {
    let mut state = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
    let at = egui::text::CCursor::new(text[..at].chars().count());
    state
        .cursor
        .set_char_range(Some(egui::text_selection::CCursorRange::one(at)));
    state.store(ctx, id);
}

/// Byte offset of the cursor in text input `id` showing `text`; `None` without a cursor.
pub fn cursor(ctx: &egui::Context, id: egui::Id, text: &str) -> Option<usize> {
    let state = egui::text_edit::TextEditState::load(ctx, id)?;
    let chars = state.cursor.char_range()?.primary.index;
    Some(
        text.char_indices()
            .nth(chars.into())
            .map_or(text.len(), |(at, _)| at),
    )
}

/// A dim frame with dim text in the middle, where media can't be shown ("missing image", "?")
/// or is still decoding (no text).
pub fn placeholder(p: &Painter, rect: Rect, steps: f32, text: &str) {
    stepped_frame(p, rect, steps, theme::DIM);
    p.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        theme::font(theme::M),
        theme::DIM,
    );
}

/// Line top for `size` text whose capitals sit in the vertical middle of `rect`.
pub fn text_top(rect: Rect, size: f32) -> f32 {
    snap(rect.min.y + (rect.height() - size * CAP_HEIGHT) / 2.0 - size * CAP_TOP)
}

pub fn tag_icon() -> ImageSource<'static> {
    egui::include_image!("../assets/icons/tag.svg")
}

pub fn folder_icon() -> ImageSource<'static> {
    egui::include_image!("../assets/icons/folder.svg")
}

/// Where an [`ICON`] goes on a line of `size` text starting at `y`: centred on the capitals, on
/// whole points.
pub fn icon_top(y: f32, size: f32) -> f32 {
    (y + size * CAP_TOP + (size * CAP_HEIGHT - ICON) / 2.0).round()
}

/// Draw an icon (white SVG, see assets/icons) in `color`.
pub fn icon(ui: &Ui, source: ImageSource<'static>, rect: Rect, color: Color32) {
    egui::Image::new(source).tint(color).paint_at(ui, rect);
}

/// A row of pixel widgets, top-aligned, with no automatic gaps: callers add their own
/// (`ui.add_space`), so widths computed from `available_width` end exactly at the row's end.
pub fn row<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        add(ui)
    })
}

/// Single-line text input inside a stepped frame, `width` points wide, at the cursor.
pub fn input(ui: &mut Ui, edit: TextEdit, width: f32) -> Response {
    let frame = Rect::from_min_size(ui.cursor().min.round(), vec2(width.floor(), ROW));
    let color = if ui.is_enabled() {
        theme::ACCENT
    } else {
        theme::DIM
    };
    stepped_frame(ui.painter(), frame, 3.0, color);
    let inner = Rect::from_min_size(
        pos2(frame.min.x + 6.0, text_top(frame, theme::M)),
        vec2(frame.width() - 12.0, line_height(theme::M)),
    );
    let resp = ui.put(
        inner,
        edit.frame(egui::Frame::NONE).desired_width(inner.width()),
    );
    ui.advance_cursor_after_rect(frame);
    resp
}

/// Width of a [`button`] labelled `text`.
pub fn button_width(ui: &Ui, text: &str) -> f32 {
    let text = ui
        .painter()
        .layout_no_wrap(text.into(), theme::font(theme::M), theme::ACCENT);
    text.size().x.round() + 12.0
}

/// Text button in a stepped frame; inverted on hover and focus, dim when disabled.
pub fn button(ui: &mut Ui, text: &str, enabled: bool) -> Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(vec2(button_width(ui, text), ROW), sense);
    let rect = rect.round();
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, text));
    let p = ui.painter();
    let hot = enabled && (resp.hovered() || resp.has_focus());
    let color = if enabled { theme::ACCENT } else { theme::DIM };
    if hot {
        stepped_fill(p, rect, 3.0, theme::ACCENT);
    } else {
        stepped_fill(p, rect, 3.0, theme::BG);
        stepped_frame(p, rect, 3.0, color);
    }
    let text_color = if hot { theme::BG } else { color };
    p.text(
        pos2(rect.min.x + 6.0, text_top(rect, theme::M)),
        egui::Align2::LEFT_TOP,
        text,
        theme::font(theme::M),
        text_color,
    );
    if resp.has_focus() {
        brackets(p, rect, 4.0, theme::ACCENT);
    }
    resp
}

/// `text` laid out on one line in `size`, cut with "…" past `max_width`.
pub fn truncated(
    ui: &Ui,
    text: &str,
    size: f32,
    color: Color32,
    max_width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job =
        egui::text::LayoutJob::simple_singleline(text.to_owned(), theme::font(size), color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_width.max(0.0));
    ui.painter().layout_job(job)
}

/// One line of `theme::M` text, [`ROW`] high so it lines up with inputs and buttons in a row.
/// Painted only, like the editor's labels: the input next to it carries the accessible name.
pub fn text(ui: &mut Ui, text: &str, color: Color32) {
    let galley = ui
        .painter()
        .layout_no_wrap(text.into(), theme::font(theme::M), color);
    let (rect, _) = ui.allocate_exact_size(vec2(galley.size().x.ceil(), ROW), Sense::hover());
    let top = text_top(rect, theme::M);
    ui.painter().galley(pos2(rect.min.x, top), galley, color);
}

/// A box that is ticked or not, then `text`; clicking either (or Space/Enter on it) toggles.
/// Inverted box on hover and focus, like [`button`].
pub fn checkbox(ui: &mut Ui, checked: &mut bool, text: &str) -> Response {
    let label = ui
        .painter()
        .layout_no_wrap(text.into(), theme::font(theme::M), theme::ACCENT);
    let size = vec2(ROW + 6.0 + label.size().x.ceil(), ROW);
    let (rect, mut resp) = ui.allocate_exact_size(size, Sense::click());
    let rect = rect.round();
    if resp.clicked() {
        *checked = !*checked;
        resp.mark_changed();
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, *checked, text));
    let p = ui.painter();
    let square = Rect::from_min_size(rect.min, vec2(ROW, ROW));
    let hot = resp.hovered() || resp.has_focus();
    let (fill, ink) = if hot {
        (theme::ACCENT, theme::BG)
    } else {
        (theme::BG, theme::ACCENT)
    };
    stepped_fill(p, square, 3.0, fill);
    stepped_frame(p, square, 3.0, theme::ACCENT);
    if *checked {
        stepped_fill(p, square.shrink(4.0), 2.0, ink);
    }
    p.galley(
        pos2(square.max.x + 6.0, text_top(rect, theme::M)),
        label,
        theme::ACCENT,
    );
    if resp.has_focus() {
        brackets(p, square, 4.0, theme::ACCENT);
    }
    resp
}

fn px(p: &Painter, x: f32, y: f32, w: f32, h: f32, c: Color32) {
    p.rect_filled(Rect::from_min_size(pos2(x, y), vec2(w, h)), 0.0, c);
}

/// 1-px outline with stair-stepped corners of `n` steps (CSS stepClip(n) outline).
pub fn stepped_frame(p: &Painter, r: Rect, n: f32, c: Color32) {
    let (x0, y0, x1, y1) = (r.min.x, r.min.y, r.max.x, r.max.y);
    px(p, x0 + n, y0, x1 - x0 - 2.0 * n, 1.0, c);
    px(p, x0 + n, y1 - 1.0, x1 - x0 - 2.0 * n, 1.0, c);
    px(p, x0, y0 + n, 1.0, y1 - y0 - 2.0 * n, c);
    px(p, x1 - 1.0, y0 + n, 1.0, y1 - y0 - 2.0 * n, c);
    for k in 1..n as i32 {
        let k = k as f32;
        for (x, y) in [
            (x0 + k, y0 + n - k),
            (x1 - 1.0 - k, y0 + n - k),
            (x0 + k, y1 - 1.0 - (n - k)),
            (x1 - 1.0 - k, y1 - 1.0 - (n - k)),
        ] {
            px(p, x, y, 1.0, 1.0, c);
        }
    }
}

/// Solid fill matching `stepped_frame` (used for inversion).
pub fn stepped_fill(p: &Painter, r: Rect, n: f32, c: Color32) {
    let (x0, y0, x1, y1) = (r.min.x, r.min.y, r.max.x, r.max.y);
    for row in 0..n as i32 {
        let inset = n - row as f32;
        px(
            p,
            x0 + inset,
            y0 + row as f32,
            x1 - x0 - 2.0 * inset,
            1.0,
            c,
        );
        px(
            p,
            x0 + inset,
            y1 - 1.0 - row as f32,
            x1 - x0 - 2.0 * inset,
            1.0,
            c,
        );
    }
    px(p, x0, y0 + n, x1 - x0, y1 - y0 - 2.0 * n, c);
}

/// Corner brackets just outside `r` (focus indicator).
pub fn brackets(p: &Painter, r: Rect, arm: f32, c: Color32) {
    let r = r.expand(2.0);
    let (x0, y0, x1, y1) = (r.min.x, r.min.y, r.max.x, r.max.y);
    px(p, x0, y0, arm, 1.0, c);
    px(p, x0, y0, 1.0, arm, c);
    px(p, x1 - arm, y0, arm, 1.0, c);
    px(p, x1 - 1.0, y0, 1.0, arm, c);
    px(p, x0, y1 - 1.0, arm, 1.0, c);
    px(p, x0, y1 - arm, 1.0, arm, c);
    px(p, x1 - arm, y1 - 1.0, arm, 1.0, c);
    px(p, x1 - 1.0, y1 - arm, 1.0, arm, c);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capitals_sit_in_the_middle_of_buttons_and_labels() {
        for (height, size) in [(ROW, theme::M), (ROW, theme::S), (SMALL, theme::XS)] {
            let rect = Rect::from_min_size(pos2(0.0, 10.0), vec2(40.0, height));
            let caps_top = text_top(rect, size) + size * CAP_TOP;
            let above = caps_top - rect.min.y;
            let below = rect.max.y - (caps_top + size * CAP_HEIGHT);
            // Capitals aren't a whole number of pixels tall, so up to one pixel of difference.
            assert!(
                (above - below).abs() <= 1.0 / theme::ZOOM,
                "height {height}, size {size}: {above} above, {below} below"
            );
        }
    }
}
