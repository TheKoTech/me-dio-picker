//! End-to-end: what the user sees and can do right after `mdp` starts. Spec: docs/spec/gallery.md.

mod common;

use eframe::egui;
use egui_kittest::kittest::{NodeT, Queryable};

#[test]
fn typing_right_after_start_goes_into_the_search_box() {
    let tmp = tempfile::tempdir().unwrap();
    let mut harness = common::start(tmp.path().join("library"), Default::default());
    harness.run();

    // Section: the search box has focus without any click
    let search = harness.get_by_label("Search");
    assert!(search.is_focused(), "search box is not focused on startup");

    // Section: typed text lands in it
    search.type_text("cat");
    harness.run();
    assert_eq!(
        harness.get_by_label("Search").value().as_deref(),
        Some("cat"),
        "typed text did not reach the search box"
    );
}

#[test]
fn header_shows_the_gallery_name_and_disabled_stubs() {
    let tmp = tempfile::tempdir().unwrap();
    let mut harness = common::start(tmp.path().join("My memes"), Default::default());
    harness.run();

    // Section: the gallery name is the library folder name, as plain text
    harness.get_by_label("My memes");

    // Section: unbuilt controls are disabled and say "Not yet" on hover
    for stub in ["Folders", "▼", "Settings"] {
        let button = harness.get_by_label(stub);
        assert!(button.accesskit_node().is_disabled(), "{stub} is enabled");
        button.hover();
        harness.run();
        harness.get_by_label("Not yet");
    }

    // Section: Shift+Tab from the search box skips the stubs
    harness.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::Tab);
    harness.run();
    for stub in ["Folders", "▼", "Settings"] {
        assert!(
            !harness.get_by_label(stub).is_focused(),
            "{stub} took focus"
        );
    }
}
