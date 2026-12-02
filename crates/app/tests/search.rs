//! End-to-end: the search box filters and ranks the grid, and the `?` cheat sheet. Spec:
//! docs/spec/gallery.md#search.
//! Matching details (typos, word order, syntax) are unit tested in `mdp_core::search`.

mod common;

use common::{
    FakeClipboard, place, settle, start, tab_back_to_search, tab_into_grid, tag, wait_for,
};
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

fn suggested(harness: &Harness<mdp::App>, tag: &str) -> bool {
    harness
        .query_by_role_and_label(Role::ListItem, tag)
        .is_some()
}

#[test]
fn tag_terms_suggest_library_tags() {
    let tmp = tempfile::tempdir().unwrap();
    let library = tmp.path().join("library");
    place("tall.gif", &library.join("tall.gif"));
    place("wide.png", &library.join("wide.png"));
    place("square.jpg", &library.join("square.jpg"));
    tag(&library, "tall", &["meme"]);
    tag(&library, "wide", &["mine"]);
    tag(&library, "square", &["cat"]);
    let mut harness = start(library, FakeClipboard::default());
    wait_for(&mut harness, "tall");

    // Section: `#m` suggests the tags starting with m; arrow down and Enter accept the first
    harness.get_by_label("Search").type_text("#m");
    settle(&mut harness);
    assert!(suggested(&harness, "meme"), "meme not suggested");
    assert!(suggested(&harness, "mine"), "mine not suggested");
    assert!(!suggested(&harness, "cat"), "cat suggested for #m");
    harness.key_press(Key::ArrowDown);
    harness.key_press(Key::Enter);
    settle(&mut harness);
    assert_eq!(
        harness.get_by_label("Search").value().as_deref(),
        Some("#meme "),
        "suggestion not accepted"
    );
    assert!(!suggested(&harness, "mine"), "list still open");
    assert!(shown(&harness, "tall"), "the meme item is hidden");
    assert!(
        !shown(&harness, "wide"),
        "the grid ignores the accepted tag"
    );

    // Section: a click replaces the tag term at the cursor, mid-query, keeping its `-`
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.get_by_label("Search").type_text("-tag:m x");
    settle(&mut harness);
    assert!(!suggested(&harness, "meme"), "suggested for a plain word");
    harness.key_press(Key::ArrowLeft);
    harness.key_press(Key::ArrowLeft);
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::ListItem, "mine")
        .click();
    settle(&mut harness);
    assert_eq!(
        harness.get_by_label("Search").value().as_deref(),
        Some("-tag:mine x"),
        "the term at the cursor was not replaced"
    );
    assert!(
        harness.get_by_label("Search").is_focused(),
        "the click took focus from search"
    );

    // Section: Esc closes the list and keeps the text
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.get_by_label("Search").type_text("#m");
    settle(&mut harness);
    harness.key_press(Key::Escape);
    settle(&mut harness);
    assert!(!suggested(&harness, "meme"), "Esc left the list open");
    assert_eq!(
        harness.get_by_label("Search").value().as_deref(),
        Some("#m"),
        "Esc changed the text"
    );
}
