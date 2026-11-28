//! Pixel-art drawing helpers (ported from `spikes/egui-pixel`). All sizes are in points,
//! which the theme's 2x zoom maps to 2x2 screen pixels (unit rule in `theme.rs`).

use eframe::egui::{Color32, Painter, Rect, pos2, vec2};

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
