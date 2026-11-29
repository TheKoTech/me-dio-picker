//! End-to-end: the gallery grid shows what is in the library folder. Spec: docs/spec/gallery.md#layout.

mod common;

use common::{FakeClipboard, place, settle, start, wait_for};
use eframe::egui::Role;
use egui_kittest::kittest::{NodeT, Queryable};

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
    settle(&mut harness);
}

#[test]
fn video_tiles_have_the_shape_of_their_video() {
    let tmp = tempfile::tempdir().unwrap();
    let library = tmp.path().join("library");
    place("wide.mp4", &library.join("wide.mp4"));
    place("tall.webm", &library.join("tall.webm"));
    let mut harness = start(library, FakeClipboard::default());
    wait_for(&mut harness, "wide");
    wait_for(&mut harness, "tall");

    // Section: cards follow the video's aspect ratio instead of a square placeholder.
    // Cards are media plus the same text lines, so their heights differ by the media heights:
    // 1:2 minus 2:1 is 1.5 media widths (card width minus a 4-point inset on each side).
    let size = |name: &str| {
        let tile = harness.get_by_role_and_label(Role::Button, name);
        let r = tile
            .accesskit_node()
            .bounding_box()
            .expect("tile has no bounds");
        (r.width(), r.height())
    };
    let (w, wide) = size("wide");
    let (_, tall) = size("tall");
    let media_width = w - 8.0;
    assert!(
        ((tall - wide) / media_width - 1.5).abs() < 0.05,
        "cards are {w}x{wide} (wide.mp4) and {w}x{tall} (tall.webm): media not 2:1 and 1:2"
    );

    // Section: no ffmpeg warning when ffmpeg is installed
    assert!(
        harness
            .query_by_label("Install ffmpeg to play videos")
            .is_none(),
        "ffmpeg warning shown although ffmpeg is installed"
    );
    settle(&mut harness);
}
