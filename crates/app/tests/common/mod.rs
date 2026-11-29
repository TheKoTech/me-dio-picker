//! Shared setup for the end-to-end tests: fixture media, a fake clipboard, app startup.

#![allow(dead_code)] // each test binary uses a different subset

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use mdp_core::clipboard::Clipboard;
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
}

impl FakeClipboard {
    pub fn copied(&self) -> Vec<PathBuf> {
        self.files.lock().unwrap().clone()
    }

    pub fn copied_texts(&self) -> Vec<String> {
        self.texts.lock().unwrap().clone()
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
}

pub fn start(library: PathBuf, clipboard: FakeClipboard) -> Harness<'static, mdp::App> {
    Harness::builder()
        .with_size([800.0, 600.0])
        .build_eframe(move |cc| mdp::App::new(cc, Some(library), None, Box::new(clipboard)))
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
