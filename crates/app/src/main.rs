//! `mdp` binary entry point and command line. Spec: docs/spec/cli.md.

use mdp::Launch;
use mdp_core::config;
use std::path::{Path, PathBuf};

const USAGE: &str =
    "usage: mdp [--gallery <name or folder>] [--add [FILE] | --import-from-clipboard]";

/// `--gallery`, if given, and what to do on start.
fn args() -> Result<(Option<String>, Launch), String> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let gallery = match args.iter().position(|a| a == "--gallery") {
        Some(i) if i + 1 < args.len() => {
            let name = args.remove(i + 1);
            args.remove(i);
            Some(name)
        }
        Some(_) => return Err(USAGE.into()),
        None => None,
    };
    let launch = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => Launch::Gallery,
        ["--add"] => Launch::Pick,
        ["--add", file] => Launch::Add(file.into()),
        ["--import-from-clipboard"] => Launch::Clipboard,
        _ => return Err(USAGE.into()),
    };
    Ok((gallery, launch))
}

/// The gallery to open instead of the last one, checked before any window opens (spec: errors
/// for `--gallery`, `--add` and `--import-from-clipboard` print and exit).
fn gallery(
    arg: Option<&str>,
    launch: &Launch,
    config_path: Option<&Path>,
) -> Result<Option<PathBuf>, String> {
    let importing = !matches!(launch, Launch::Gallery);
    if arg.is_none() && !importing {
        return Ok(None); // the app reports a damaged config itself
    }
    let config = match config_path {
        Some(path) => config::load(path).map_err(|e| format!("Can't read the settings: {e}"))?,
        None => config::Config::default(),
    };
    let gallery = match arg {
        Some(arg) => Some(config.find(arg)?),
        None => config.last.clone(),
    };
    if importing {
        match &gallery {
            None => return Err("No gallery available".into()),
            Some(path) if !path.is_dir() => {
                return Err(format!("Folder not found: {}", path.display()));
            }
            Some(_) => {}
        }
    }
    Ok(gallery)
}

fn main() -> eframe::Result {
    let (arg, launch) = args().unwrap_or_else(|usage| {
        eprintln!("{usage}");
        std::process::exit(2);
    });
    let config_path = config::default_path();
    let gallery = gallery(arg.as_deref(), &launch, config_path.as_deref()).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1);
    });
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
                &cc.egui_ctx,
                gallery,
                mdp_core::preview::default_cache_dir(),
                config_path,
                Box::new(mdp_core::clipboard::System::new()),
                launch,
            )))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_need_an_existing_gallery_and_names_must_be_listed() {
        let tmp = tempfile::tempdir().unwrap();
        let config_path = tmp.path().join("config.json");
        let add = Launch::Add("x.gif".into());
        let check = |arg, launch: &Launch| gallery(arg, launch, Some(&config_path));

        // Section: nothing listed
        assert_eq!(check(None, &Launch::Gallery), Ok(None));
        assert_eq!(check(None, &add).unwrap_err(), "No gallery available");

        // Section: the last gallery's folder is gone
        let memes = tmp.path().join("memes");
        let mut config = config::Config::default();
        config.add(&memes, "Memes");
        config.last = Some(memes.clone());
        config::save(&config_path, &config).unwrap();
        assert_eq!(
            check(None, &add).unwrap_err(),
            format!("Folder not found: {}", memes.display())
        );

        // Section: --gallery by name, unknown names refused; plain start leaves the rest to the app
        std::fs::create_dir(&memes).unwrap();
        assert_eq!(check(Some("Memes"), &add), Ok(Some(memes)));
        assert_eq!(
            check(Some("Dogs"), &Launch::Gallery).unwrap_err(),
            "No gallery named Dogs"
        );
    }
}
