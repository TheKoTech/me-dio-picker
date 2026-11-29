//! Pixel-art theme from bleps-design-lab (ported from `spikes/egui-pixel`).
//! Unit rule: the app is zoomed 2x, so 1 egui point = 2x2 screen pixels. Keep every position and
//! size of drawing (frames, icons, layout) a whole number of points so it stays on the pixel grid.
//! Text is the exception: the type scale trades Departure Mono's pixel grid for better sizes
//! (user's choice, docs/DECISIONS.md#type-scale).

use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, FontId};
use std::sync::Arc;

pub const BG: Color32 = Color32::from_rgb(0x03, 0x03, 0x05);
pub const ACCENT: Color32 = Color32::from_rgb(0x8c, 0x66, 0xff);
/// Dimmed accent, hsl(255 55% 32%): hints, halos, secondary text.
pub const DIM: Color32 = Color32::from_rgb(59, 37, 126);
/// Validation and failure messages.
pub const ERROR: Color32 = Color32::from_rgb(0xff, 0x5c, 0x7a);

pub const ZOOM: f32 = 2.0;
/// Type scale in points (screen pixels / 2). `M` is the main size; see docs/spec/README.md.
pub const XS: f32 = 7.0; // 14 px
pub const S: f32 = 7.5; // 15 px
pub const M: f32 = 8.0; // 16 px
pub const L: f32 = 9.5; // 19 px
pub const XL: f32 = 11.0; // 22 px

pub fn font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

/// Install font, zoom and colours. Call once at startup.
pub fn apply(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "departure".into(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/DepartureMono-Regular.otf"
        ))),
    );
    for family in [FontFamily::Monospace, FontFamily::Proportional] {
        fonts
            .families
            .entry(family)
            .or_default()
            .insert(0, "departure".into());
    }
    ctx.set_fonts(fonts);
    egui_extras::install_image_loaders(ctx); // SVG icons
    ctx.set_zoom_factor(ZOOM);
    ctx.all_styles_mut(|s| {
        s.visuals = egui::Visuals::dark();
        s.visuals.panel_fill = BG;
        s.visuals.extreme_bg_color = BG;
        s.visuals.override_text_color = Some(ACCENT);
        s.visuals.selection.bg_fill = DIM;
        s.visuals.text_cursor.stroke = egui::Stroke::new(1.0, ACCENT);
        s.visuals.text_cursor.blink = false;
        s.text_styles.values_mut().for_each(|f| *f = font(M));
    });
}
