//! Top-level app state and layout. Gallery spec: docs/spec/gallery.md.

use crate::theme;
use eframe::egui;
use std::path::PathBuf;

pub struct App {
    query: String,
    library_dir: Option<PathBuf>,
    focus_search: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext) -> Self {
        theme::apply(&cc.egui_ctx);
        Self {
            query: String::new(),
            library_dir: mdp_core::library::default_dir(),
            focus_search: true,
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(theme::BG).inner_margin(8))
            .show(root, |ui| {
                let search = ui.add(
                    egui::TextEdit::singleline(&mut self.query)
                        .hint_text(egui::RichText::new("Query").color(theme::DIM))
                        .desired_width(f32::INFINITY),
                );
                let search = search.accessible_name("Search");
                // Spec: the search box is focused when the app starts.
                if std::mem::take(&mut self.focus_search) {
                    search.request_focus();
                }
                ui.add_space(8.0);
                let location = self
                    .library_dir
                    .as_ref()
                    .map_or("no pictures folder found".into(), |d| {
                        d.display().to_string()
                    });
                ui.colored_label(theme::DIM, format!("Library: {location}"));
            });
    }
}
