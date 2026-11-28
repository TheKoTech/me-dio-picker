//! End-to-end: the search box filters and ranks the grid. Spec: docs/spec/gallery.md#search.
//! Matching details (typos, word order) are unit tested in `mdp_core::search`.

mod common;

use common::{FakeClipboard, place, settle, start, wait_for};
use eframe::egui::{Key, Modifiers, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

fn shown(harness: &Harness<mdp::App>, name: &str) -> bool {
    harness
        .query_by_role_and_label(Role::Button, name)
        .is_some()
}

#[test]
fn typing_filters_the_grid_and_puts_the_best_match_first() {
    let tmp = tempfile::tempdir().unwrap();
    let library = tmp.path().join("library");
    // Placed last, cats.png is the newest, so date order alone would put it first.
    place("tall.gif", &library.join("cat dance.gif"));
    place("square.jpg", &library.join("dog.jpg"));
    place("wide.png", &library.join("cats.png"));
    let clipboard = FakeClipboard::default();
    let mut harness = start(library, clipboard.clone());
    wait_for(&mut harness, "dog");

    // Section: typing hides items that don't match
    harness.get_by_label("Search").type_text("cat");
    settle(&mut harness);
    assert!(shown(&harness, "cats"), "a prefix match is hidden");
    assert!(
        shown(&harness, "cat dance"),
        "an exact word match is hidden"
    );
    assert!(!shown(&harness, "dog"), "a non-match is still shown");

    // Section: Enter in the search box does nothing; focus stays there
    harness.key_press(Key::Enter);
    settle(&mut harness);
    assert!(
        harness.get_by_label("Search").is_focused(),
        "Enter took focus from search"
    );
    assert!(
        clipboard.copied().is_empty(),
        "Enter in search copied something"
    );

    // Section: Tab lands on the best match (exact word beats prefix, whatever the date)
    harness.key_press(Key::Tab);
    settle(&mut harness);
    assert!(
        harness
            .get_by_role_and_label(Role::Button, "cat dance")
            .is_focused(),
        "Tab did not land on the best match"
    );

    // Section: a query without matches says so
    harness.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
    harness.get_by_label("Search").type_text("zzz");
    settle(&mut harness);
    assert!(
        harness.query_by_label("No matches").is_some(),
        "no 'No matches' message"
    );

    // Section: clearing the query shows everything again
    for _ in 0.."catzzz".len() {
        harness.key_press(Key::Backspace);
    }
    settle(&mut harness);
    assert_eq!(harness.get_by_label("Search").value().as_deref(), Some(""));
    for name in ["cats", "cat dance", "dog"] {
        assert!(shown(&harness, name), "{name} hidden with an empty query");
    }
}
