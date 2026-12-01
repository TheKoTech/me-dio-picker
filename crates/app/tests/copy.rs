//! End-to-end: copying items from the grid with the mouse and the keyboard.
//! Spec: docs/spec/gallery.md#actions and #keyboard.

mod common;

use common::{FakeClipboard, place, settle, start, tab_back_to_search, tab_into_grid, wait_for};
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
    settle(&mut harness);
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
    settle(&mut harness);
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
    // 30 equal squares: several rows and columns at any window width the test can get.
    let names: Vec<String> = (0..30).map(|n| format!("n{n}")).collect();
    for name in &names {
        place("square.jpg", &library.join(format!("{name}.jpg")));
    }
    let clipboard = FakeClipboard::default();
    let mut harness = start(library.clone(), clipboard.clone());
    wait_for(&mut harness, "n29");
    let focused = |harness: &egui_kittest::Harness<mdp::App>| {
        names
            .iter()
            .find(|name| {
                // Off-screen tiles aren't drawn (virtualized grid), so they may be absent.
                harness
                    .query_by_role_and_label(Role::Button, name)
                    .is_some_and(|tile| tile.is_focused())
            })
            .cloned()
    };
    assert_eq!(focused(&harness), None, "a tile has focus before Tab");

    // Section: Tab moves from the search box, past ? and Add, into the grid
    tab_into_grid(&mut harness);
    let first = focused(&harness).expect("Tab did not focus a tile");

    // Section: Enter copies the focused tile's file
    harness.key_press(Key::Enter);
    settle(&mut harness);
    let path = library.join(format!("{first}.jpg"));
    assert_eq!(
        clipboard.copied(),
        [path],
        "Enter did not copy the focused tile"
    );

    // Section: each arrow press moves exactly one step, so opposite presses come back
    for (there, back) in [
        (Key::ArrowRight, Key::ArrowLeft),
        (Key::ArrowDown, Key::ArrowUp),
    ] {
        harness.key_press(there);
        settle(&mut harness);
        let moved = focused(&harness).expect("arrow key lost the focus");
        assert_ne!(moved, first, "{there:?} did not move the focus");
        harness.key_press(back);
        settle(&mut harness);
        let returned = focused(&harness).expect("arrow key lost the focus");
        assert_eq!(
            returned, first,
            "{there:?} then {back:?} moved more than one step"
        );
    }

    // Section: h j k l move exactly like the arrows, with or without modifiers
    for (letter, arrow, back, modifiers) in [
        (Key::L, Key::ArrowRight, Key::H, Modifiers::NONE),
        (Key::J, Key::ArrowDown, Key::K, Modifiers::SHIFT),
    ] {
        harness.key_press(arrow);
        settle(&mut harness);
        let by_arrow = focused(&harness);
        harness.key_press_modifiers(modifiers, back);
        settle(&mut harness);
        assert_eq!(
            focused(&harness).as_ref(),
            Some(&first),
            "{back:?} did not come back"
        );
        harness.key_press_modifiers(modifiers, letter);
        settle(&mut harness);
        assert_eq!(
            focused(&harness),
            by_arrow,
            "{letter:?} did not move like {arrow:?}"
        );
        harness.key_press_modifiers(modifiers, back);
        settle(&mut harness);
    }

    // Section: Shift+Tab goes back to the search box
    tab_back_to_search(&mut harness);
    assert!(
        harness.get_by_label("Search").is_focused(),
        "Shift+Tab did not return to search"
    );

    // Section: in the search box the letters stay letters and move nothing
    harness.key_press(Key::J);
    harness.get_by_label("Search").type_text("j");
    settle(&mut harness);
    assert!(
        harness.get_by_label("Search").is_focused(),
        "j moved the focus"
    );
    assert_eq!(harness.get_by_label("Search").value().as_deref(), Some("j"));
}
