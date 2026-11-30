//! Drawing one gallery card: media, name, tags, the Edit button and the "Copied" feedback.
//! Spec: docs/spec/gallery.md#layout, #actions.

use super::layout::image_rect;
use super::{FLASH, Gallery, State};
use crate::{pixel, theme};
use eframe::egui::{self, Align2, Color32, Pos2, Rect, Sense, pos2, text::LayoutJob, vec2};
use mdp_core::library::Item;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

impl Gallery {
    /// Draw the card at grid position `p` in rect `r`.
    /// `clock` is the play time and whether it runs (see [`crate::anim::Clock::tick`]).
    pub(super) fn card(
        &self,
        ui: &mut egui::Ui,
        p: usize,
        r: Rect,
        (now, playing): (Duration, bool),
        tab_stop: bool,
    ) -> Card {
        let i = self.shown[p];
        let item = &self.library.items()[i];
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
pub(super) struct Card {
    pub(super) response: egui::Response,
    /// How long until the card next changes, if it does.
    pub(super) until_next: Option<Duration>,
    pub(super) edit_clicked: bool,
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

/// The item name, plus its folder when another item has the same name (spec: tooltip).
pub(super) fn labels(items: &[Item], repeated: &[bool]) -> Vec<String> {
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
pub(super) fn repeated(items: &[Item]) -> Vec<bool> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for item in items {
        *counts.entry(item.name.to_lowercase()).or_default() += 1;
    }
    items
        .iter()
        .map(|item| counts[&item.name.to_lowercase()] > 1)
        .collect()
}
