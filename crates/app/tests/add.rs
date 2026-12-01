//! End-to-end: adding media from the command line, Ctrl+V and the Add dialog.
//! Spec: docs/spec/editor.md#add-dialog, docs/spec/cli.md. Downloads need the network and are
//! covered in core only (Tenor parsing, https rule).

mod common;

use common::{FakeClipboard, place, settle, start, start_with, wait_for};
use eframe::egui::{Key, Modifiers, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use mdp_core::clipboard::Content;
use mdp_core::library::Library;
use std::path::PathBuf;

fn paste(harness: &mut Harness<mdp::App>) {
    harness.key_press_modifiers(Modifiers::COMMAND, Key::V);
    settle(harness);
}

/// Replace the text of the input labelled `label`.
fn retype(harness: &mut Harness<mdp::App>, label: &str, text: &str) {
    harness.get_by_label(label).focus();
    settle(harness);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.get_by_label(label).type_text(text);
    settle(harness);
}

/// A library folder with one item, and a file outside it to import.
fn setup() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let library = tmp.path().join("library");
    place("wide.png", &library.join("wide.png"));
    let outside = tmp.path().join("Downloads/tall.gif");
    place("tall.gif", &outside);
    (tmp, library, outside)
}

#[test]
fn adding_a_file_copies_it_into_the_chosen_folder_on_save() {
    let (_tmp, library, outside) = setup();
    let launch = mdp::Launch::Add(outside.clone());
    let mut harness = start_with(library.clone(), FakeClipboard::default(), launch);

    // Section: `mdp --add FILE` opens the editor for a new item named after the file
    wait_for(&mut harness, "Tags");
    assert_eq!(
        harness.get_by_label("Name").value().as_deref(),
        Some("tall")
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Delete")
            .is_none(),
        "a new item has a Delete button"
    );

    // Section: a folder that doesn't exist yet gets a note, and is created on save
    retype(&mut harness, "Folder", "memes/cats");
    assert!(
        harness
            .query_by_label("Folder doesn't exist. Will be created on save.")
            .is_some(),
        "no note for a new folder"
    );
    assert!(
        harness.query_by_label("Add media").is_some(),
        "no Add media heading"
    );
    retype(&mut harness, "Tags", "dance");
    harness.get_by_role_and_label(Role::Button, "Add").click();
    settle(&mut harness);
    assert!(
        library.join("memes/cats/tall.gif").is_file(),
        "file not copied into the folder"
    );
    assert!(outside.is_file(), "the original file was moved");
    let items = Library::open(&library).unwrap();
    let added = items
        .items()
        .iter()
        .find(|i| i.name == "tall")
        .expect("not in the library");
    assert_eq!(added.tags, ["dance"], "tags not saved");

    // Section: back in the gallery, the new card is there and focused
    let tile = harness.query_by_role_and_label(Role::Button, "tall");
    assert!(tile.is_some_and(|t| t.is_focused()), "new card not focused");
}

#[test]
fn pasting_a_file_in_the_gallery_starts_an_import_that_can_be_discarded() {
    let (_tmp, library, outside) = setup();
    let clipboard = FakeClipboard::default();
    let mut harness = start(library.clone(), clipboard.clone());
    wait_for(&mut harness, "wide");

    // Section: Ctrl+V with a file opens the new item's editor, even from the search box
    clipboard.hold(Content::Files(vec![outside]));
    paste(&mut harness);
    wait_for(&mut harness, "Tags");
    assert!(
        harness.query_by_label("Search").is_none(),
        "gallery still shown"
    );

    // Section: leaving a new item always asks; Discard writes nothing
    harness.key_press(Key::Escape);
    settle(&mut harness);
    assert!(
        harness.query_by_label("Discard this new item?").is_some(),
        "no question when leaving a new item"
    );
    harness
        .get_by_role_and_label(Role::Button, "Discard")
        .click();
    settle(&mut harness);
    assert!(
        harness.query_by_label("Search").is_some(),
        "not back in the gallery"
    );
    assert!(
        !library.join("tall.gif").exists(),
        "discarded item was saved"
    );
}

#[test]
fn pasting_media_that_is_already_in_the_library_opens_that_item() {
    let (tmp, library, _) = setup();
    let copy = tmp.path().join("Downloads/other name.png");
    place("wide.png", &copy);
    let clipboard = FakeClipboard::default();
    let mut harness = start(library, clipboard.clone());
    wait_for(&mut harness, "wide");

    clipboard.hold(Content::Files(vec![copy]));
    paste(&mut harness);
    wait_for(&mut harness, "Already in the library");
    assert_eq!(
        harness.get_by_label("Name").value().as_deref(),
        Some("wide"),
        "not the existing item's editor"
    );
}

#[test]
fn pasting_image_data_adds_a_png() {
    let (_tmp, library, _) = setup();
    let clipboard = FakeClipboard::default();
    let mut harness = start(library.clone(), clipboard.clone());
    wait_for(&mut harness, "wide");

    clipboard.hold(Content::Image {
        rgba: vec![255; 4 * 4 * 4],
        size: [4, 4],
        source: None,
    });
    paste(&mut harness);
    wait_for(&mut harness, "Tags");
    let name = harness.get_by_label("Name").value().unwrap_or_default();
    assert!(name.starts_with("clip-"), "image data named {name:?}");
    harness.get_by_role_and_label(Role::Button, "Add").click();
    settle(&mut harness);
    assert!(
        library.join(format!("{name}.png")).is_file(),
        "image not saved as PNG"
    );
}

#[test]
fn pasting_text_in_the_gallery_goes_to_the_search_box() {
    let (_tmp, library, _) = setup();
    let clipboard = FakeClipboard::default();
    let mut harness = start(library, clipboard.clone());
    wait_for(&mut harness, "wide");
    clipboard.hold(Content::Text("wi".into()));

    // Section: with the search box focused, text is pasted into it
    paste(&mut harness);
    assert_eq!(
        harness.get_by_label("Search").value().as_deref(),
        Some("wi")
    );

    // Section: with focus elsewhere, the search box takes focus and the text is added to it
    harness.key_press(Key::Tab); // the ? button
    settle(&mut harness);
    assert!(!harness.get_by_label("Search").is_focused());
    paste(&mut harness);
    let search = harness.get_by_label("Search");
    assert_eq!(search.value().as_deref(), Some("wiwi"), "text not added");
    assert!(search.is_focused(), "search box not focused");
}

#[test]
fn pasting_media_in_the_editor_does_nothing() {
    let (_tmp, library, outside) = setup();
    let clipboard = FakeClipboard::default();
    let mut harness = start(library, clipboard.clone());
    wait_for(&mut harness, "wide");
    harness
        .get_by_role_and_label(Role::Button, "wide")
        .click_secondary();
    settle(&mut harness);

    clipboard.hold(Content::Files(vec![outside]));
    paste(&mut harness);
    assert_eq!(
        harness.get_by_label("Name").value().as_deref(),
        Some("wide"),
        "the editor was replaced"
    );
}

#[test]
fn the_add_dialog_refuses_plain_http_and_keeps_the_link() {
    let (_tmp, library, _) = setup();
    let mut harness = start(library, FakeClipboard::default());
    wait_for(&mut harness, "wide");

    harness.get_by_role_and_label(Role::Button, "Add").click();
    settle(&mut harness);
    assert!(
        harness.query_by_label("Add media").is_some(),
        "no Add dialog"
    );
    assert!(
        harness.get_by_label("URL").is_focused(),
        "URL input not focused on open"
    );
    harness
        .get_by_label("URL")
        .type_text("http://example.com/cat.gif");
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::Button, "Download")
        .click();
    wait_for(&mut harness, "Only https:// links can be downloaded");
    assert_eq!(
        harness.get_by_label("URL").value().as_deref(),
        Some("http://example.com/cat.gif"),
        "typed link lost"
    );

    // Section: Ctrl+N while the dialog is open keeps the typed link
    harness.key_press_modifiers(Modifiers::COMMAND, Key::N);
    settle(&mut harness);
    assert_eq!(
        harness.get_by_label("URL").value().as_deref(),
        Some("http://example.com/cat.gif"),
        "Ctrl+N reset the dialog"
    );

    // Section: Esc closes the dialog
    harness.key_press(Key::Escape);
    settle(&mut harness);
    assert!(
        harness.query_by_label("Add media").is_none(),
        "Esc kept the dialog"
    );
}

#[test]
fn an_unsupported_file_from_the_command_line_shows_an_error_in_the_gallery() {
    let (tmp, library, _) = setup();
    let notes = tmp.path().join("notes.txt");
    std::fs::write(&notes, "hi").unwrap();
    let mut harness = start_with(library, FakeClipboard::default(), mdp::Launch::Add(notes));
    wait_for(&mut harness, "Unsupported format");
    assert!(
        harness.query_by_label("Search").is_some(),
        "gallery not shown"
    );
}

#[test]
fn ctrl_n_in_the_gallery_opens_the_add_dialog() {
    let (_tmp, library, _) = setup();
    let mut harness = start(library, FakeClipboard::default());
    wait_for(&mut harness, "wide");

    // Section: with the search box focused, and the query kept
    harness.get_by_label("Search").type_text("wi");
    settle(&mut harness);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::N);
    settle(&mut harness);
    assert!(
        harness.query_by_label("Add media").is_some(),
        "no Add dialog"
    );
    harness.key_press(Key::Escape);
    settle(&mut harness);
    assert_eq!(
        harness.get_by_label("Search").value().as_deref(),
        Some("wi"),
        "query lost"
    );

    // Section: with focus elsewhere
    harness.key_press(Key::Tab); // the ? button
    settle(&mut harness);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::N);
    settle(&mut harness);
    assert!(
        harness.query_by_label("Add media").is_some(),
        "no Add dialog"
    );
}
