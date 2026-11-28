//! `mdp` binary entry point. CLI behaviour: docs/spec/cli.md (only plain `mdp` exists so far).

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_app_id("me-dio-picker")
            .with_title("me-dio-picker")
            .with_inner_size([1280.0, 800.0]),
        ..Default::default()
    };
    eframe::run_native(
        "me-dio-picker",
        options,
        Box::new(|cc| {
            Ok(Box::new(mdp::App::new(
                cc,
                mdp_core::library::default_dir(),
                mdp_core::preview::default_cache_dir(),
                Box::new(mdp_core::clipboard::System::new()),
            )))
        }),
    )
}
