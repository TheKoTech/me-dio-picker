//! The settings view (docs/spec/settings.md): replaces the gallery like the editor; changes apply
//! at once, and the app saves the config after each change.

use crate::pixel;
use crate::theme;
use eframe::egui::{self, Key, Modifiers, TextEdit};
use mdp_core::config::{COLUMN_WIDTHS, Config};

pub enum Outcome {
    Stay,
    /// A setting changed; the app saves the config.
    Changed,
    Back,
}

pub struct Settings {
    /// The column width as typed. Only digits; the config keeps the last valid width meanwhile.
    width: String,
}

impl Settings {
    pub fn new(config: &Config) -> Self {
        Self {
            width: config.min_column_width.to_string(),
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, config: &mut Config) -> Outcome {
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
            || pixel::button(ui, "Back", true).clicked()
        {
            return Outcome::Back;
        }
        ui.add_space(8.0);
        let mut outcome = Outcome::Stay;

        pixel::row(ui, |ui| {
            pixel::text(ui, "Minimum column width", theme::DIM);
            ui.add_space(6.0);
            let edit = TextEdit::singleline(&mut self.width)
                .char_limit(3)
                .return_key(None);
            let width = pixel::button_width(ui, "0000");
            let input = pixel::input(ui, edit, width).accessible_name("Minimum column width");
            self.width.retain(|c| c.is_ascii_digit());
            if let Ok(w) = self.width.parse()
                && COLUMN_WIDTHS.contains(&w)
                && w != config.min_column_width
            {
                config.min_column_width = w;
                outcome = Outcome::Changed;
            }
            // Spec: leaving the input shows the width in use again.
            if input.lost_focus() {
                self.width = config.min_column_width.to_string();
            }
            ui.add_space(6.0);
            let range = format!("points, {}–{}", COLUMN_WIDTHS.start(), COLUMN_WIDTHS.end());
            pixel::text(ui, &range, theme::DIM);
        });
        ui.add_space(8.0);
        if pixel::checkbox(ui, &mut config.allow_http, "Allow http:// downloads").changed() {
            outcome = Outcome::Changed;
        }
        outcome
    }
}
