//! Font comparison demo: every `.ttf`/`.otf` in a folder, drawn at several pixel sizes in the
//! app's colours, so the user can judge which fonts and sizes stay pixel-sharp.
//! Run: `cargo run --example fonts [-- FOLDER]` (default: `crates/app/assets`).

use eframe::egui::{self, FontData, FontDefinitions, FontFamily, FontId, RichText};
use std::path::PathBuf;
use std::sync::Arc;

/// Sizes in screen pixels.
const SIZES: [f32; 16] = [
    11.0, 12.0, 13.0, 13.2, 14.0, 14.3, 15.0, 15.4, 16.0, 16.5, 17.0, 18.0, 19.0, 20.0, 22.0, 24.0,
];
const SAMPLE: &str = "The quick brown fox jumps over the lazy dog 0123456789 čšž ÉÜ …";
const UI_SAMPLE: &str = "Search  Edit  Copied  No URL  cats, funny, reaction";

fn main() -> eframe::Result {
    let dir = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets"));
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| matches!(p.extension().and_then(|e| e.to_str()), Some("ttf" | "otf")))
        .collect();
    paths.sort();

    eframe::run_native(
        "mdp fonts",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default().with_inner_size([1280.0, 800.0]),
            ..Default::default()
        },
        Box::new(move |cc| {
            let mut fonts = FontDefinitions::default();
            let mut names = Vec::new();
            for path in &paths {
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                let bytes = std::fs::read(path).unwrap();
                fonts
                    .font_data
                    .insert(name.clone(), Arc::new(FontData::from_owned(bytes)));
                fonts
                    .families
                    .insert(FontFamily::Name(name.clone().into()), vec![name.clone()]);
                names.push(name);
            }
            cc.egui_ctx.set_fonts(fonts);
            cc.egui_ctx.all_styles_mut(|s| {
                s.visuals = egui::Visuals::dark();
                s.visuals.panel_fill = mdp::theme::BG;
                s.visuals.override_text_color = Some(mdp::theme::ACCENT);
            });
            Ok(Box::new(Demo { names }))
        }),
    )
}

struct Demo {
    names: Vec<String>,
}

impl eframe::App for Demo {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Sizes are screen pixels, whatever the monitor scale.
        let ppp = ui.ctx().pixels_per_point();
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::both().show(ui, |ui| {
                for name in &self.names {
                    let family = FontFamily::Name(name.as_str().into());
                    ui.label(RichText::new(name).color(mdp::theme::DIM).size(14.0));
                    for px in SIZES {
                        let font = FontId::new(px / ppp, family.clone());
                        ui.label(RichText::new(format!("{px}px  {SAMPLE}")).font(font.clone()));
                        ui.label(RichText::new(UI_SAMPLE).font(font));
                    }
                    ui.add_space(24.0);
                }
            });
        });
    }
}
