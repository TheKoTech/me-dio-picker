//! Shared setup for the end-to-end tests: fixture media, a fake clipboard, app startup.

#![allow(dead_code)] // each test binary uses a different subset

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use mdp_core::clipboard::{Clipboard, Content};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

/// Copy a shared fixture into a test library.
pub fn place(src: &str, dest: &Path) {
    std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
    std::fs::copy(fixture(src), dest).unwrap();
}

/// Records copied files and text instead of touching the real clipboard. Clones share the record.
#[derive(Clone, Default)]
pub struct FakeClipboard {
    files: Arc<Mutex<Vec<PathBuf>>>,
    texts: Arc<Mutex<Vec<String>>>,
    /// What a paste reads.
    content: Arc<Mutex<Option<Content>>>,
}

impl FakeClipboard {
    pub fn copied(&self) -> Vec<PathBuf> {
        self.files.lock().unwrap().clone()
    }

    pub fn copied_texts(&self) -> Vec<String> {
        self.texts.lock().unwrap().clone()
    }

    /// Set what the next paste reads.
    pub fn hold(&self, content: Content) {
        *self.content.lock().unwrap() = Some(content);
    }
}

impl Clipboard for FakeClipboard {
    fn copy_file(&mut self, path: &Path) -> Result<(), String> {
        self.files.lock().unwrap().push(path.to_path_buf());
        Ok(())
    }

    fn copy_text(&mut self, text: &str) -> Result<(), String> {
        self.texts.lock().unwrap().push(text.to_owned());
        Ok(())
    }

    fn read(&mut self) -> Content {
        self.content
            .lock()
            .unwrap()
            .clone()
            .unwrap_or(Content::Empty)
    }
}

pub fn start(library: PathBuf, clipboard: FakeClipboard) -> Harness<'static, mdp::App> {
    start_with(library, clipboard, mdp::Launch::Gallery)
}

/// Start the app as a command-line flag would.
pub fn start_with(
    library: PathBuf,
    clipboard: FakeClipboard,
    launch: mdp::Launch,
) -> Harness<'static, mdp::App> {
    build(library, clipboard, launch, None)
}

/// Start the app with its settings saved in `config`.
pub fn start_with_config(library: PathBuf, config: PathBuf) -> Harness<'static, mdp::App> {
    build(
        library,
        FakeClipboard::default(),
        mdp::Launch::Gallery,
        Some(config),
    )
}

/// Start with `library` as the open gallery; its folder is created when missing.
fn build(
    library: PathBuf,
    clipboard: FakeClipboard,
    launch: mdp::Launch,
    config: Option<PathBuf>,
) -> Harness<'static, mdp::App> {
    std::fs::create_dir_all(&library).unwrap();
    start_gallery(Some(library), config, clipboard, launch)
}

/// Start the app with `gallery` (or the last one in `config`) as is: nothing is created.
pub fn start_gallery(
    gallery: Option<PathBuf>,
    config: Option<PathBuf>,
    clipboard: FakeClipboard,
    launch: mdp::Launch,
) -> Harness<'static, mdp::App> {
    Harness::builder()
        .with_size([800.0, 600.0])
        .build_eframe(move |cc| {
            mdp::App::new(
                &cc.egui_ctx,
                gallery,
                None,
                config,
                Box::new(clipboard),
                launch,
            )
        })
}

/// Step the app until `label` shows up; the scan and decoding run on background threads.
pub fn wait_for(harness: &mut Harness<mdp::App>, label: &str) {
    let start = Instant::now();
    while harness.query_by_label(label).is_none() {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "{label:?} never appeared"
        );
        std::thread::sleep(Duration::from_millis(10));
        harness.step();
    }
}

/// Run frames until the app stops repainting. Background preview decoding keeps requesting
/// repaints for a while, which a single `Harness::run` treats as a failure.
pub fn settle(harness: &mut Harness<mdp::App>) {
    let start = Instant::now();
    while harness.run_ok().is_none() {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "app never stopped repainting"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// From the search box into the grid: Tab passes `?` and Add first (spec: search, ?, Add, grid).
pub fn tab_into_grid(harness: &mut Harness<mdp::App>) {
    harness.key_press(egui::Key::Tab);
    harness.key_press(egui::Key::Tab);
    harness.key_press(egui::Key::Tab);
    settle(harness);
}

/// From the grid back to the search box, past Add and `?`.
pub fn tab_back_to_search(harness: &mut Harness<mdp::App>) {
    harness.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::Tab);
    harness.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::Tab);
    harness.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::Tab);
    settle(harness);
}

/// Give a library item tags before the app starts.
pub fn tag(root: &Path, name: &str, tags: &[&str]) {
    let mut library = mdp_core::library::Library::open(root).unwrap();
    let i = library.items().iter().position(|i| i.name == name).unwrap();
    let edit = mdp_core::edit::Edit {
        name: name.into(),
        tags: tags.iter().map(|t| t.to_string()).collect(),
        url: None,
    };
    library.save(i, &edit).unwrap();
}
