//! End-to-end: the gallery grid shows what is in the library folder. Spec: docs/spec/gallery.md#layout.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

fn place(src: &str, dest: &Path) {
    std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
    std::fs::copy(fixture(src), dest).unwrap();
}

fn start(library: PathBuf, cache: Option<PathBuf>) -> Harness<'static, mdp::App> {
    Harness::builder()
        .with_size([800.0, 600.0])
        .build_eframe(move |cc| mdp::App::new(cc, Some(library), cache))
}

/// Step the app until `label` shows up; the scan and decoding run on background threads.
fn wait_for(harness: &mut Harness<mdp::App>, label: &str) {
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

#[test]
fn a_missing_library_folder_is_created_and_shown_empty() {
    let tmp = tempfile::tempdir().unwrap();
    let library = tmp.path().join("Me Dio Gallery");
    let mut harness = start(library.clone(), None);

    let empty = format!("Library is empty: {}", library.display());
    wait_for(&mut harness, &empty);
    assert!(library.is_dir(), "library folder was not created");
}

#[test]
fn the_grid_shows_every_library_item_by_name() {
    let tmp = tempfile::tempdir().unwrap();
    let library = tmp.path().join("library");
    place("wide.png", &library.join("wide.png"));
    place("tall.gif", &library.join("Reactions/tall.gif"));
    place("strip.webp", &library.join("cat.webp"));
    place("square.jpg", &library.join("Reactions/Cat.jpg"));
    let mut harness = start(library, Some(tmp.path().join("cache")));

    // Section: items from the root and subfolders appear as tiles named after their files
    wait_for(&mut harness, "wide");
    wait_for(&mut harness, "tall");

    // Section: names that repeat (ignoring case) also show their folder
    wait_for(&mut harness, "cat (root)");
    wait_for(&mut harness, "Cat (Reactions)");
    assert!(
        harness.query_by_label("cat").is_none(),
        "repeated name shown without folder"
    );

    // Section: the grid settles once previews are loaded (animations repaint on a timer, not every frame)
    let start = Instant::now();
    while harness.run_ok().is_none() {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "app never stopped repainting"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}
