//! The settings view (docs/spec/settings.md): replaces the gallery like the editor; changes apply
//! at once, and the app saves the config after each change. Also the Integrations section
//! (docs/spec/integrations.md).

use crate::pixel;
use crate::service::http;
use crate::theme;
use eframe::egui::{self, Key, Modifiers, TextEdit};
use mdp_core::clipboard::Clipboard;
use mdp_core::config::{self, COLUMN_WIDTHS, Config};

pub enum Outcome {
    Stay,
    /// A setting changed; the app saves the config.
    Changed,
    Back,
    /// "Quit mdp" was pressed.
    Quit,
}

pub struct Settings {
    /// The column width as typed. Only digits; the config keeps the last valid width meanwhile.
    width: String,
    /// Why creating or copying the endpoint key failed.
    error: Option<String>,
}

impl Settings {
    pub fn new(config: &Config) -> Self {
        Self {
            width: config.min_column_width.to_string(),
            error: None,
        }
    }

    /// `integration_error`: why the endpoint can't listen or the integration isn't installed.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        config: &mut Config,
        clipboard: &mut dyn Clipboard,
        integration_error: Option<&str>,
    ) -> Outcome {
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
        if self.integrations(ui, config, clipboard, integration_error) {
            outcome = Outcome::Changed;
        }
        ui.add_space(16.0);
        if pixel::button(ui, "Quit mdp", true).clicked() {
            return Outcome::Quit;
        }
        outcome
    }

    /// The browser integration switch, the address and the key. True when a setting changed.
    fn integrations(
        &mut self,
        ui: &mut egui::Ui,
        config: &mut Config,
        clipboard: &mut dyn Clipboard,
        integration_error: Option<&str>,
    ) -> bool {
        ui.add_space(16.0);
        pixel::text(ui, "Integrations", theme::DIM);
        ui.add_space(8.0);
        let mut changed = false;
        if pixel::checkbox(ui, &mut config.integration, "Browser integration").changed() {
            // Spec: the key is created the first time the switch is turned on.
            if config.integration && config.integration_key.is_empty() {
                config.integration = self.new_key(config);
            }
            changed = true;
        }
        if config.integration {
            ui.add_space(8.0);
            pixel::row(ui, |ui| {
                pixel::text(ui, "Address", theme::DIM);
                ui.add_space(6.0);
                pixel::text(ui, &format!("http://{}", http::ADDRESS), theme::ACCENT);
            });
            ui.add_space(8.0);
            pixel::row(ui, |ui| {
                pixel::text(ui, "Key", theme::DIM);
                ui.add_space(6.0);
                pixel::text(ui, &config.integration_key, theme::ACCENT);
                ui.add_space(6.0);
                if pixel::button(ui, "Copy", true).clicked() {
                    self.error = clipboard
                        .copy_text(&config.integration_key)
                        .err()
                        .map(|e| format!("Can't copy: {e}"));
                }
                ui.add_space(6.0);
                if pixel::button(ui, "New key", true).clicked() {
                    changed |= self.new_key(config);
                }
            });
        }
        for error in [integration_error, self.error.as_deref()]
            .into_iter()
            .flatten()
        {
            ui.add_space(8.0);
            ui.colored_label(theme::ERROR, error);
        }
        changed
    }

    /// Replace the endpoint key; the old one stops working. False when no key could be made.
    fn new_key(&mut self, config: &mut Config) -> bool {
        match config::new_key() {
            Ok(key) => {
                config.integration_key = key;
                self.error = None;
                true
            }
            Err(e) => {
                self.error = Some(format!("Can't create a key: {e}"));
                false
            }
        }
    }
}
