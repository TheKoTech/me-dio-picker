//! Pixel-art drawing helpers and small widgets (ported from `spikes/egui-pixel`). All sizes are
//! in points, which the theme's 2x zoom maps to 2x2 screen pixels (unit rule in `theme.rs`).

use crate::theme;
use eframe::egui::{
    self, Color32, ImageSource, Painter, Rect, Response, Sense, TextEdit, Ui, pos2, vec2,
};

/// Height of inputs and buttons. With [`text_top`], this leaves the same gap above and below
/// the capitals (20 - 2 border - 8 capitals = 5 + 5).
pub const ROW: f32 = 20.0;
/// Height of small labels drawn over media (Edit, "Copied"): 2 + 2 around the capitals.
pub const SMALL: f32 = 14.0;
/// Height Departure Mono lays out one line of text with.
const LINE: f32 = 14.0;
/// Departure Mono draws capitals from 3 to 11 points below a line's top.
const CAP_TOP: f32 = 3.0;
const CAP_HEIGHT: f32 = 8.0;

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

/// Line top for text whose capitals sit in the vertical middle of `rect`.
pub fn text_top(rect: Rect) -> f32 {
    (rect.min.y + (rect.height() - CAP_HEIGHT) / 2.0 - CAP_TOP).round()
}

pub fn tag_icon() -> ImageSource<'static> {
    egui::include_image!("../assets/icons/tag.svg")
}

pub fn folder_icon() -> ImageSource<'static> {
    egui::include_image!("../assets/icons/folder.svg")
}

/// Where an 8-point icon goes on a text line starting at `y`: it fills the capitals' band,
/// centred on the text.
pub fn icon_top(y: f32) -> f32 {
    y + CAP_TOP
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
        pos2(frame.min.x + 6.0, text_top(frame)),
        vec2(frame.width() - 12.0, LINE),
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
        .layout_no_wrap(text.into(), theme::font(), theme::ACCENT);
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
        pos2(rect.min.x + 6.0, text_top(rect)),
        egui::Align2::LEFT_TOP,
        text,
        theme::font(),
        text_color,
    );
    if resp.has_focus() {
        brackets(p, rect, 4.0, theme::ACCENT);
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
        for height in [ROW, SMALL] {
            let rect = Rect::from_min_size(pos2(0.0, 10.0), vec2(40.0, height));
            let caps_top = text_top(rect) + CAP_TOP;
            let above = caps_top - rect.min.y;
            let below = rect.max.y - (caps_top + CAP_HEIGHT);
            assert_eq!(
                above, below,
                "height {height}: {above} above, {below} below"
            );
        }
    }
}
