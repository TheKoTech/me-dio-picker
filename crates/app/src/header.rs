//! The gallery header (docs/spec/gallery.md#header). Row 1: Folders, the gallery name, the
//! switcher and Settings; row 2: search and Add. Controls whose feature isn't built yet are
//! disabled with a "Not yet" tooltip; disabled buttons aren't focusable, so Tab skips them.

use crate::{pixel, theme};
use eframe::egui::{self, Id, Key, Modifiers, Ui, pos2, vec2};

const GAP: f32 = 4.0;

/// Draw both rows. `name` is the gallery name (the library folder name for now). Returns true
/// when Add is pressed (button or Ctrl+N; `add_open` ignores Ctrl+N while the dialog is open).
pub fn show(
    ui: &mut Ui,
    name: &str,
    query: &mut String,
    search_id: Id,
    focus_search: bool,
    add_open: bool,
) -> bool {
    pixel::row(ui, |ui| {
        stub(ui, "Folders");
        ui.add_space(GAP);
        let right = GAP + pixel::button_width(ui, "▼") + GAP + pixel::button_width(ui, "Settings");
        name_text(ui, name, ui.available_width() - right);
        ui.add_space(GAP);
        stub(ui, "▼");
        ui.add_space(ui.available_width() - pixel::button_width(ui, "Settings"));
        stub(ui, "Settings");
    });
    ui.add_space(GAP);
    pixel::row(ui, |ui| {
        let width = ui.available_width() - pixel::button_width(ui, "Add") - GAP;
        let edit = egui::TextEdit::singleline(query)
            .id(search_id)
            // Spec: Enter in the search box does nothing (egui would drop focus).
            .return_key(None)
            .hint_text(
                egui::RichText::new("Query")
                    .font(theme::font(theme::S))
                    .color(theme::DIM),
            );
        let search = pixel::input(ui, edit, width).accessible_name("Search");
        if focus_search {
            search.request_focus();
        }
        ui.add_space(GAP);
        let add_key = !add_open && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::N));
        pixel::button(ui, "Add", true).clicked() || add_key
    })
    .inner
}

/// A disabled button for a feature that isn't built yet.
fn stub(ui: &mut Ui, text: &str) {
    pixel::button(ui, text, false).on_hover_text("Not yet");
}

/// The gallery name as plain text on one line, cut with "…" past `max_width`.
fn name_text(ui: &mut Ui, name: &str, max_width: f32) {
    let mut job = egui::text::LayoutJob::simple_singleline(
        name.to_owned(),
        theme::font(theme::M),
        theme::ACCENT,
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_width.max(0.0));
    let galley = ui.painter().layout_job(job);
    let (rect, resp) = ui.allocate_exact_size(
        vec2(galley.size().x.ceil(), pixel::ROW),
        egui::Sense::hover(),
    );
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, name));
    let top = pixel::text_top(rect, theme::M);
    ui.painter()
        .galley(pos2(rect.min.x, top), galley, theme::ACCENT);
}
