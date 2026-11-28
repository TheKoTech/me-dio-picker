//! End-to-end: the gallery grid shows what is in the library folder. Spec: docs/spec/gallery.md#layout.

mod common;

use common::{FakeClipboard, place, start, wait_for};
use egui_kittest::kittest::Queryable;
use std::time::{Duration, Instant};

#[test]
fn a_missing_library_folder_is_created_and_shown_empty() {
    let tmp = tempfile::tempdir().unwrap();
    let library = tmp.path().join("Me Dio Gallery");
    let mut harness = start(library.clone(), FakeClipboard::default());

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
    let mut harness = start(library, FakeClipboard::default());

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
