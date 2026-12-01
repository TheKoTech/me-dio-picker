//! End-to-end: the search box filters and ranks the grid, and the `?` cheat sheet. Spec:
//! docs/spec/gallery.md#search.
//! Matching details (typos, word order, syntax) are unit tested in `mdp_core::search`.

mod common;

use common::{FakeClipboard, place, settle, start, tab_back_to_search, tab_into_grid, wait_for};
use eframe::egui::{Key, Role};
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
    tab_into_grid(&mut harness);
    assert!(
        harness
            .get_by_role_and_label(Role::Button, "cat dance")
            .is_focused(),
        "Tab did not land on the best match"
    );

    // Section: a query without matches says so
    tab_back_to_search(&mut harness);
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

#[test]
fn syntax_filters_and_the_cheat_sheet_keeps_the_query() {
    let tmp = tempfile::tempdir().unwrap();
    let library = tmp.path().join("library");
    place("tall.gif", &library.join("cat dance.gif"));
    place("wide.png", &library.join("cat.png"));
    let mut harness = start(library, FakeClipboard::default());
    wait_for(&mut harness, "cat dance");

    // Section: the syntax works in the search box
    harness.get_by_label("Search").type_text("cat -ext:gif");
    settle(&mut harness);
    assert!(shown(&harness, "cat"), "the PNG is hidden");
    assert!(!shown(&harness, "cat dance"), "-ext:gif kept the GIF");

    // Section: Tab goes from the search box to the ? button, which opens the cheat sheet
    harness.key_press(Key::Tab);
    settle(&mut harness);
    let help = harness.get_by_label("Search syntax");
    assert!(help.is_focused(), "Tab did not reach the ? button");
    help.click();
    settle(&mut harness);
    assert!(
        harness.query_by_label("tag:cat").is_some(),
        "the cheat sheet does not list tag:"
    );
    assert!(
        harness
            .get_by_role_and_label(Role::Button, "Close")
            .is_focused(),
        "Close is not focused"
    );

    // Section: Esc closes it and returns to the search box with the text kept
    harness.key_press(Key::Escape);
    settle(&mut harness);
    assert!(harness.query_by_label("tag:cat").is_none(), "still open");
    let search = harness.get_by_label("Search");
    assert!(search.is_focused(), "search box not focused");
    assert_eq!(search.value().as_deref(), Some("cat -ext:gif"));
}
