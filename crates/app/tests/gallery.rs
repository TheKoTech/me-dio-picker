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

/// A library of `n` copies of a 2:1 image, named `t00`, `t01`, …
fn many(n: usize) -> (tempfile::TempDir, std::path::PathBuf, Vec<String>) {
    let tmp = tempfile::tempdir().unwrap();
    let library = tmp.path().join("library");
    let names: Vec<String> = (0..n).map(|i| format!("t{i:02}")).collect();
    for name in &names {
        place("wide.png", &library.join(format!("{name}.png")));
    }
    (tmp, library, names)
}

/// Rects of the cards drawn now, by name.
fn cards(
    harness: &egui_kittest::Harness<mdp::App>,
    names: &[String],
) -> Vec<(String, eframe::egui::Rect)> {
    names
        .iter()
        .filter_map(|n| {
            let node = harness.query_by_role_and_label(Role::Button, n)?;
            Some((n.clone(), node.rect()))
        })
        .collect()
}

#[test]
fn columns_widen_to_fill_the_window() {
    let (_tmp, library, names) = many(12);
    let mut harness = start(library, FakeClipboard::default());
    wait_for(&mut harness, "t00");

    // Section: at any width the cards span the row, at least 140 points wide; whole points
    // leave less than one point per column at the right
    for width in [800.0, 613.0, 431.0] {
        harness.set_size(eframe::egui::vec2(width, 600.0));
        settle(&mut harness);
        // The Add button ends where the grid ends.
        let edge = harness
            .get_by_role_and_label(Role::Button, "Add")
            .rect()
            .max
            .x;
        let cards = cards(&harness, &names);
        let left = cards.iter().map(|c| c.1.min.x).fold(f32::MAX, f32::min);
        let right = cards.iter().map(|c| c.1.max.x).fold(0.0, f32::max);
        let card = cards[0].1.width();
        let columns = cards
            .iter()
            .filter(|c| c.1.min.y == cards[0].1.min.y)
            .count();
        assert_eq!(left, 8.0, "grid moved at {width}");
        assert!(card >= 140.0, "cards narrower than 140 at {width}: {card}");
        assert!(
            right <= edge && edge - right < columns as f32,
            "cards don't fill the row at {width}: end at {right}, row ends at {edge}"
        );
    }
}

#[test]
fn a_resize_keeps_the_focused_card_else_the_top_card_in_place() {
    let (_tmp, library, names) = many(60);
    let mut harness = start(library, FakeClipboard::default());
    // Newest first, so any name may be at the top; wait for the grid, then take its top.
    while cards(&harness, &names).is_empty() {
        std::thread::sleep(std::time::Duration::from_millis(10));
        harness.step();
    }
    settle(&mut harness);
    let top = cards(&harness, &names)
        .iter()
        .map(|c| c.1.min.y)
        .fold(f32::MAX, f32::min);

    // Section: a focused card further down stays where it was in the view
    common::tab_into_grid(&mut harness);
    for _ in 0..6 {
        harness.key_press(eframe::egui::Key::ArrowDown);
        settle(&mut harness);
    }
    let focused = |h: &egui_kittest::Harness<mdp::App>| {
        cards(h, &names)
            .into_iter()
            .find(|(n, _)| h.get_by_role_and_label(Role::Button, n).is_focused())
            .expect("no focused card")
    };
    let (name, before) = focused(&harness);
    assert!(before.min.y > top + 300.0, "grid did not scroll");
    harness.set_size(eframe::egui::vec2(613.0, 600.0));
    settle(&mut harness);
    let after = harness.get_by_role_and_label(Role::Button, &name).rect();
    assert_eq!(after.min.y, before.min.y, "focused card {name} moved");
    assert!(after.width() != before.width(), "columns did not change");

    // Section: with focus in the search box, the card at the top of the view stays there
    harness.get_by_label("Search").focus();
    settle(&mut harness);
    let (name, before) = cards(&harness, &names)
        .into_iter()
        .filter(|c| c.1.max.y > top)
        .min_by(|a, b| {
            a.1.min
                .y
                .total_cmp(&b.1.min.y)
                .then(a.1.min.x.total_cmp(&b.1.min.x))
        })
        .unwrap();
    harness.set_size(eframe::egui::vec2(431.0, 600.0));
    settle(&mut harness);
    let after = harness.get_by_role_and_label(Role::Button, &name).rect();
    assert_eq!(after.min.y, before.min.y, "top card {name} moved");
}

/// Focus or unfocus the window, as eframe reports it: the window state and the event.
fn focus(harness: &mut egui_kittest::Harness<mdp::App>, focused: bool) {
    harness.input_mut().focused = focused;
    harness.event(eframe::egui::Event::WindowFocused(focused));
}

#[test]
fn media_stops_redrawing_while_the_window_is_unfocused() {
    let tmp = tempfile::tempdir().unwrap();
    let library = tmp.path().join("library");
    place("tall.gif", &library.join("tall.gif")); // 2 frames, 0.2 s each
    let mut harness = start(library, FakeClipboard::default());
    wait_for(&mut harness, "tall");
    settle(&mut harness);

    // Section: focused, the GIF schedules its next frame
    harness.step();
    assert!(harness.ctx.has_requested_repaint(), "GIF not animating");

    // Section: unfocused, nothing is scheduled
    // Once one-off redraws are over (the startup resize settling, egui's input follow-ups).
    focus(&mut harness, false);
    std::thread::sleep(std::time::Duration::from_millis(400));
    for _ in 0..3 {
        harness.step();
    }
    assert!(
        !harness.ctx.has_requested_repaint(),
        "redraws scheduled while unfocused"
    );

    // Section: focus back, it animates again
    focus(&mut harness, true);
    harness.step();
    assert!(harness.ctx.has_requested_repaint(), "GIF did not resume");
}
