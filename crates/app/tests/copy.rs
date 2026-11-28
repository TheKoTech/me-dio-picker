//! End-to-end: copying items from the grid with the mouse and the keyboard.
//! Spec: docs/spec/gallery.md#actions and #keyboard.

mod common;

use common::{FakeClipboard, place, start, wait_for};
use eframe::egui::{Key, Modifiers, Role};
use egui_kittest::kittest::Queryable;

#[test]
fn clicking_a_tile_copies_its_file() {
    let tmp = tempfile::tempdir().unwrap();
    let library = tmp.path().join("library");
    place("wide.png", &library.join("wide.png"));
    place("tall.gif", &library.join("tall.gif"));
    let clipboard = FakeClipboard::default();
    let mut harness = start(library.clone(), clipboard.clone());
    wait_for(&mut harness, "tall");

    // Section: a click copies the file and the tile says "Copied"
    harness.get_by_role_and_label(Role::Button, "wide").click();
    harness.run();
    assert_eq!(
        clipboard.copied(),
        [library.join("wide.png")],
        "click did not copy the file"
    );
    assert!(
        harness.query_by_label("Copied").is_some(),
        "no Copied feedback after a click"
    );

    // Section: Shift+click asks for the hosting URL; with none, nothing is copied and the tile says so
    harness
        .get_by_role_and_label(Role::Button, "tall")
        .click_modifiers(Modifiers::SHIFT);
    harness.run();
    assert_eq!(
        clipboard.copied().len(),
        1,
        "Shift+click copied something without a URL"
    );
    assert!(
        harness.query_by_label("No URL").is_some(),
        "no feedback for a missing URL"
    );
}

#[test]
fn the_grid_is_reachable_and_usable_from_the_keyboard() {
    let tmp = tempfile::tempdir().unwrap();
    let library = tmp.path().join("library");
    // Two items: they land side by side in the first two columns.
    place("wide.png", &library.join("a.png"));
    place("tall.gif", &library.join("b.gif"));
    let clipboard = FakeClipboard::default();
    let mut harness = start(library.clone(), clipboard.clone());
    wait_for(&mut harness, "b");
    let focused = |harness: &egui_kittest::Harness<mdp::App>| {
        ["a", "b"].into_iter().find(|name| {
            harness
                .get_by_role_and_label(Role::Button, name)
                .is_focused()
        })
    };
    let first = focused(&harness);
    assert_eq!(first, None, "a tile has focus before Tab");

    // Section: Tab moves from the search box into the grid
    harness.key_press(Key::Tab);
    harness.run();
    let first = focused(&harness).expect("Tab did not focus a tile");

    // Section: Enter copies the focused tile's file
    harness.key_press(Key::Enter);
    harness.run();
    let path = |name: &str| library.join(if name == "a" { "a.png" } else { "b.gif" });
    assert_eq!(
        clipboard.copied(),
        [path(first)],
        "Enter did not copy the focused tile"
    );

    // Section: an arrow key moves focus to the neighbouring tile (the first Tab stop is top-left)
    harness.key_press(Key::ArrowRight);
    harness.run();
    let second = focused(&harness).expect("arrow key lost the focus");
    assert_ne!(second, first, "arrow key did not move the focus");

    // Section: Shift+Tab goes back to the search box
    harness.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
    harness.run();
    assert!(
        harness.get_by_label("Search").is_focused(),
        "Shift+Tab did not return to search"
    );
}
