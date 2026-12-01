//! End-to-end: the item editor and what it changes in the gallery.
//! Spec: docs/spec/editor.md, docs/spec/gallery.md#search and #actions.

mod common;

use common::{FakeClipboard, place, settle, start, wait_for};
use eframe::egui::{Key, Modifiers, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use mdp_core::edit;
use mdp_core::library::Library;
use std::path::Path;

fn open_with_right_click(harness: &mut Harness<mdp::App>, tile: &str) {
    harness
        .get_by_role_and_label(Role::Button, tile)
        .click_secondary();
    settle(harness);
    assert!(
        harness.query_by_label("Tags").is_some(),
        "editor did not open"
    );
}

/// Replace the text of the input labelled `label`.
fn retype(harness: &mut Harness<mdp::App>, label: &str, text: &str) {
    harness.get_by_label(label).focus();
    settle(harness);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.get_by_label(label).type_text(text);
    settle(harness);
}

/// Give a library item tags before the app starts.
fn tag(root: &Path, name: &str, tags: &[&str]) {
    let mut library = Library::open(root).unwrap();
    let i = library.items().iter().position(|i| i.name == name).unwrap();
    let edit = edit::Edit {
        name: name.into(),
        tags: tags.iter().map(|t| t.to_string()).collect(),
        url: None,
    };
    library.save(i, &edit).unwrap();
}

#[test]
fn saving_renames_the_file_and_makes_tags_and_url_usable() {
    let tmp = tempfile::tempdir().unwrap();
    let library = tmp.path().join("library");
    place("wide.png", &library.join("wide.png"));
    place("tall.gif", &library.join("tall.gif"));
    let clipboard = FakeClipboard::default();
    let mut harness = start(library.clone(), clipboard.clone());
    wait_for(&mut harness, "tall");
    harness.get_by_label("Search").type_text("wide");
    settle(&mut harness);

    // Section: right-click opens the editor; name, tags and URL are typed and saved
    open_with_right_click(&mut harness, "wide");
    retype(&mut harness, "Name", " panorama "); // spaces around the name are trimmed
    retype(&mut harness, "Tags", "Wide, Blue Sky");
    assert!(
        harness.query_by_label("Edit media").is_some(),
        "no Edit media heading"
    );
    retype(&mut harness, "URL", "https://tenor.com/view/wide");
    harness
        .get_by_role_and_label(Role::Button, "Update")
        .click();
    settle(&mut harness);
    assert!(
        library.join("panorama.png").is_file() && !library.join("wide.png").exists(),
        "file was not renamed"
    );

    // Section: back in the gallery, the search text is kept and the strict tag still matches it
    assert_eq!(
        harness.get_by_label("Search").value().as_deref(),
        Some("wide"),
        "search text lost"
    );
    let tile = harness.query_by_role_and_label(Role::Button, "panorama");
    assert!(
        tile.is_some_and(|t| t.is_focused()),
        "edited tile not shown or not focused"
    );

    // Section: Shift+click copies the saved URL
    harness
        .get_by_role_and_label(Role::Button, "panorama")
        .click_modifiers(Modifiers::SHIFT);
    settle(&mut harness);
    assert_eq!(
        clipboard.copied_texts(),
        ["https://tenor.com/view/wide"],
        "URL not copied"
    );

    // Section: a tag typed with a space is searchable with an underscore
    retype(&mut harness, "Search", "blue_sky");
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "panorama")
            .is_some(),
        "tag search missed the item"
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "tall")
            .is_none(),
        "tag search matched an untagged item"
    );
}

#[test]
fn enter_in_an_input_saves_unless_an_input_is_invalid() {
    let tmp = tempfile::tempdir().unwrap();
    let library = tmp.path().join("library");
    place("wide.png", &library.join("wide.png"));
    place("tall.gif", &library.join("tall.gif"));
    let mut harness = start(library.clone(), FakeClipboard::default());
    wait_for(&mut harness, "tall");
    open_with_right_click(&mut harness, "wide");

    // Section: a clashing name blocks Enter and Ctrl+S; the name and its focus stay
    retype(&mut harness, "Name", "tall");
    for (modifiers, key) in [(Modifiers::NONE, Key::Enter), (Modifiers::COMMAND, Key::S)] {
        harness.key_press_modifiers(modifiers, key);
        settle(&mut harness);
        let name = harness.get_by_label("Name");
        assert_eq!(
            name.value().as_deref(),
            Some("tall"),
            "name lost on {key:?}"
        );
        assert!(name.is_focused(), "name input lost focus on {key:?}");
    }
    assert!(library.join("wide.png").is_file(), "invalid name saved");

    // Section: Enter on a focused button presses it instead of saving
    retype(&mut harness, "Name", "panorama");
    harness
        .get_by_role_and_label(Role::Button, "Delete")
        .focus();
    settle(&mut harness);
    harness.key_press(Key::Enter);
    settle(&mut harness);
    assert!(
        harness.query_by_label("Delete wide permanently?").is_some(),
        "Enter on Delete did not press it"
    );
    assert!(library.join("wide.png").is_file(), "Enter on Delete saved");
    harness
        .get_by_role_and_label(Role::Button, "Cancel")
        .click();
    settle(&mut harness);

    // Section: with a valid name, Enter in the URL input saves and returns to the gallery
    retype(&mut harness, "URL", "https://tenor.com/view/wide");
    harness.key_press(Key::Enter);
    settle(&mut harness);
    assert!(library.join("panorama.png").is_file(), "Enter did not save");
    assert!(
        harness.query_by_label("Search").is_some(),
        "Enter did not return to the gallery"
    );
}

#[test]
fn leaving_with_unsaved_changes_asks_first() {
    let tmp = tempfile::tempdir().unwrap();
    let library = tmp.path().join("library");
    place("wide.png", &library.join("wide.png"));
    let mut harness = start(library.clone(), FakeClipboard::default());
    wait_for(&mut harness, "wide");

    // Section: the Edit button shows on hover and opens the editor
    harness.get_by_role_and_label(Role::Button, "wide").hover();
    settle(&mut harness);
    harness.get_by_role_and_label(Role::Button, "Edit").click();
    settle(&mut harness);
    harness.get_by_label("Tags").focus();
    harness.get_by_label("Tags").type_text("cat");
    settle(&mut harness);

    // Section: Esc with changes asks; Esc on the question keeps editing with the text intact
    harness.key_press(Key::Escape);
    settle(&mut harness);
    assert!(
        harness
            .query_by_label("Save changes before leaving?")
            .is_some(),
        "no question before discarding changes"
    );
    harness.key_press(Key::Escape);
    settle(&mut harness);
    assert!(
        harness
            .query_by_label("Save changes before leaving?")
            .is_none(),
        "Esc did not close the question"
    );
    assert_eq!(
        harness.get_by_label("Tags").value().as_deref(),
        Some("cat"),
        "typed tags lost"
    );

    // Section: Back, then Discard, returns to the gallery without saving
    harness.get_by_role_and_label(Role::Button, "Back").click();
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::Button, "Discard")
        .click();
    settle(&mut harness);
    assert!(
        harness.query_by_label("Search").is_some(),
        "Discard did not return to the gallery"
    );
    let items = Library::open(&library).unwrap();
    assert!(
        items.items()[0].tags.is_empty(),
        "discarded tags were saved"
    );
}

#[test]
fn deleting_asks_first_with_cancel_focused() {
    let tmp = tempfile::tempdir().unwrap();
    let library = tmp.path().join("library");
    place("wide.png", &library.join("wide.png"));
    let mut harness = start(library.clone(), FakeClipboard::default());
    wait_for(&mut harness, "wide");

    // Section: E on the focused tile opens the editor
    common::tab_into_grid(&mut harness);
    harness.key_press(Key::E);
    settle(&mut harness);
    assert!(
        harness.query_by_label("Tags").is_some(),
        "E did not open the editor"
    );

    // Section: Delete asks; Cancel has focus, so Enter keeps the file
    harness
        .get_by_role_and_label(Role::Button, "Delete")
        .click();
    settle(&mut harness);
    assert!(
        harness.query_by_label("Delete wide permanently?").is_some(),
        "no confirmation"
    );
    assert!(
        harness
            .get_by_role_and_label(Role::Button, "Cancel")
            .is_focused(),
        "Cancel is not focused"
    );
    harness.key_press(Key::Enter);
    settle(&mut harness);
    assert!(
        harness.query_by_label("Delete wide permanently?").is_none(),
        "Enter did not cancel"
    );
    assert!(library.join("wide.png").exists(), "file deleted on cancel");

    // Section: confirming deletes the file and its tile
    harness
        .get_by_role_and_label(Role::Button, "Delete")
        .click();
    settle(&mut harness);
    let confirm = harness
        .get_all_by_role_and_label(Role::Button, "Delete")
        .last();
    confirm.expect("no Delete button in the dialog").click();
    settle(&mut harness);
    assert!(!library.join("wide.png").exists(), "file not deleted");
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "wide")
            .is_none(),
        "deleted tile still shown"
    );
}

#[test]
fn tag_suggestions_complete_tags_from_the_library() {
    let tmp = tempfile::tempdir().unwrap();
    let library = tmp.path().join("library");
    place("wide.png", &library.join("wide.png"));
    place("tall.gif", &library.join("tall.gif"));
    tag(&library, "tall", &["cat_dance", "meme"]);
    let mut harness = start(library, FakeClipboard::default());
    wait_for(&mut harness, "wide");
    open_with_right_click(&mut harness, "wide");

    // Section: a typo still suggests the tag; arrow down and Enter accept it
    harness.get_by_label("Tags").focus();
    harness.get_by_label("Tags").type_text("cta");
    settle(&mut harness);
    assert!(
        harness
            .query_by_role_and_label(Role::ListItem, "cat_dance")
            .is_some(),
        "no suggestion for a typo"
    );
    harness.key_press(Key::ArrowDown);
    harness.key_press(Key::Enter);
    settle(&mut harness);
    assert_eq!(
        harness.get_by_label("Tags").value().as_deref(),
        Some("cat_dance, "),
        "suggestion not accepted"
    );
    assert!(
        harness
            .query_by_role_and_label(Role::ListItem, "cat_dance")
            .is_none(),
        "accepted tag still suggested"
    );
}

#[test]
fn an_item_whose_file_is_gone_keeps_its_card() {
    let tmp = tempfile::tempdir().unwrap();
    let library = tmp.path().join("library");
    place("wide.png", &library.join("wide.png"));
    tag(&library, "wide", &["sky"]);
    std::fs::remove_file(library.join("wide.png")).unwrap();
    let clipboard = FakeClipboard::default();
    let mut harness = start(library, clipboard.clone());

    // Section: the card stays, and copying says the file is missing
    wait_for(&mut harness, "wide");
    harness.get_by_role_and_label(Role::Button, "wide").click();
    settle(&mut harness);
    assert!(
        harness.query_by_label("File missing").is_some(),
        "no feedback for a missing file"
    );
    assert!(clipboard.copied().is_empty(), "copied a missing file");
}

#[test]
fn a_card_returned_to_by_mouse_does_not_look_hovered() {
    let tmp = tempfile::tempdir().unwrap();
    let library = tmp.path().join("library");
    place("wide.png", &library.join("wide.png"));
    let mut harness = start(library, FakeClipboard::default());
    wait_for(&mut harness, "wide");
    // The Edit button shows only on a hovered or visibly focused card.
    let edit_shown = |harness: &Harness<mdp::App>| {
        harness
            .query_by_role_and_label(Role::Button, "Edit")
            .is_some()
    };

    // Section: Edit, then Back, by mouse: the card keeps focus but not the hover look
    harness.get_by_role_and_label(Role::Button, "wide").hover();
    settle(&mut harness);
    harness.get_by_role_and_label(Role::Button, "Edit").click();
    settle(&mut harness);
    harness.get_by_role_and_label(Role::Button, "Back").click();
    settle(&mut harness);
    let tile = harness.get_by_role_and_label(Role::Button, "wide");
    assert!(tile.is_focused(), "edited card lost focus");
    assert!(!edit_shown(&harness), "card looks hovered after Back");

    // Section: a key press shows the focus again
    harness.key_press(Key::ArrowRight); // no card to the right: focus stays
    settle(&mut harness);
    assert!(edit_shown(&harness), "keyboard focus not shown");
}

#[test]
fn input_messages_sit_closer_to_their_own_input_than_to_the_next() {
    let tmp = tempfile::tempdir().unwrap();
    let library = tmp.path().join("library");
    place("wide.png", &library.join("wide.png"));
    let mut harness = start(library, FakeClipboard::default());
    wait_for(&mut harness, "wide");
    open_with_right_click(&mut harness, "wide");

    // Section: an invalid name shows its error between the Name and Folder inputs
    retype(&mut harness, "Name", ".wide");
    let name = harness.get_by_label("Name").rect();
    let message = harness.get_by_label("Name can't start with a dot").rect();
    let folder = harness.get_by_label("Folder").rect();
    let above = message.min.y - name.max.y;
    let below = folder.min.y - message.max.y;
    assert!(
        above < below,
        "message is {above} below its input but {below} above the next one"
    );
}
