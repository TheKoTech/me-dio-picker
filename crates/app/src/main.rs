//! `mdp` binary entry point and command line. Spec: docs/spec/cli.md.

use mdp::Launch;

const USAGE: &str = "usage: mdp [--add [FILE] | --import-from-clipboard]";

fn launch() -> Result<Launch, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => Ok(Launch::Gallery),
        ["--add"] => Ok(Launch::Pick),
        ["--add", file] => Ok(Launch::Add(file.into())),
        ["--import-from-clipboard"] => Ok(Launch::Clipboard),
        _ => Err(USAGE.into()),
    }
}

fn main() -> eframe::Result {
    let launch = match launch() {
        Ok(launch) => launch,
        Err(usage) => {
            eprintln!("{usage}");
            std::process::exit(2);
        }
    };
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_app_id("me-dio-picker")
            .with_title("me-dio-picker")
            .with_inner_size([1280.0, 800.0]),
        // The app reads the clipboard itself, so Ctrl+V can bring files and images (app.rs).
        clipboard_shortcuts: false,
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
                mdp_core::config::default_path(),
                Box::new(mdp_core::clipboard::System::new()),
                launch,
            )))
        }),
    )
}
