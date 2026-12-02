//! End-to-end: the settings view and what its settings change. Spec: docs/spec/settings.md.

mod common;

use common::{FakeClipboard, place, settle, start_gallery, start_with_config, wait_for};
use eframe::egui::{Key, Modifiers, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use mdp_core::config::{self, Config};
use std::path::{Path, PathBuf};

/// A library of 12 copies of a 2:1 image, `t00`…`t11`, and where its settings go.
fn setup(tmp: &Path) -> (PathBuf, PathBuf) {
    let library = tmp.join("library");
    for i in 0..12 {
        place("wide.png", &library.join(format!("t{i:02}.png")));
    }
    (library, tmp.join("mdp/config.json"))
}

fn card_width(harness: &Harness<mdp::App>) -> f32 {
    harness
        .get_by_role_and_label(Role::Button, "t00")
        .rect()
        .width()
}

fn width_text(harness: &Harness<mdp::App>) -> String {
    let input = harness.get_by_label("Minimum column width");
    input.value().unwrap_or_default()
}

#[test]
fn column_width_takes_only_valid_numbers_and_is_saved() {
    let tmp = tempfile::tempdir().unwrap();
    let (library, config_path) = setup(tmp.path());
    let mut harness = start_with_config(library, config_path.clone());
    wait_for(&mut harness, "t00");
    harness.get_by_label("Search").type_text("t");
    settle(&mut harness);
    let narrow = card_width(&harness);
    assert!((140.0..200.0).contains(&narrow), "cards are {narrow} wide");

    // Section: Ctrl+, opens the settings with nothing focused
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Comma);
    settle(&mut harness);
    assert_eq!(width_text(&harness), "140");
    assert!(!harness.get_by_label("Minimum column width").is_focused());
    assert!(!harness.get_by_label("Back").is_focused());

    // Section: only digits go in; an out-of-range number keeps the width in use
    harness.get_by_label("Minimum column width").focus();
    settle(&mut harness);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness
        .get_by_label("Minimum column width")
        .type_text("2x0");
    settle(&mut harness);
    assert_eq!(width_text(&harness), "20");
    assert_eq!(config::load(&config_path).unwrap(), Config::default());

    // Section: a valid number applies at once and is saved
    harness.get_by_label("Minimum column width").type_text("0");
    settle(&mut harness);
    assert_eq!(config::load(&config_path).unwrap().min_column_width, 200);

    // Section: leaving the input with an invalid number shows the width in use again
    harness.key_press(Key::Backspace);
    harness.key_press(Key::Backspace);
    settle(&mut harness);
    assert_eq!(width_text(&harness), "2");
    harness.key_press(Key::Tab);
    settle(&mut harness);
    assert_eq!(width_text(&harness), "200");

    // Section: Esc returns to the gallery with the search kept and focused; columns are wider
    harness.key_press(Key::Escape);
    settle(&mut harness);
    let search = harness.get_by_label("Search");
    assert_eq!(search.value().as_deref(), Some("t"));
    assert!(search.is_focused(), "search box lost focus");
    let wide = card_width(&harness);
    assert!(wide >= 200.0, "cards are {wide} wide after the change");
}

#[test]
fn allow_http_is_a_checkbox_saved_at_once() {
    let tmp = tempfile::tempdir().unwrap();
    let (library, config_path) = setup(tmp.path());
    let mut harness = start_with_config(library, config_path.clone());
    wait_for(&mut harness, "t00");

    // Section: the Settings button opens the view; Back returns
    harness
        .get_by_role_and_label(Role::Button, "Settings")
        .click();
    settle(&mut harness);
    harness.get_by_label("Allow http:// downloads").click();
    settle(&mut harness);
    assert!(config::load(&config_path).unwrap().allow_http);
    harness.get_by_label("Back").click();
    settle(&mut harness);
    harness.get_by_label("Search");

    // Section: a new start reads the saved settings
    drop(harness);
    let mut harness = start_with_config(tmp.path().join("library"), config_path);
    wait_for(&mut harness, "t00");
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Comma);
    settle(&mut harness);
    let checkbox = harness.get_by_label("Allow http:// downloads");
    assert_eq!(
        checkbox.accesskit_node().toggled(),
        Some(eframe::egui::accesskit::Toggled::True)
    );
}

#[test]
fn ctrl_comma_does_nothing_while_the_add_dialog_is_open() {
    let tmp = tempfile::tempdir().unwrap();
    let (library, config_path) = setup(tmp.path());
    let mut harness = start_with_config(library, config_path);
    wait_for(&mut harness, "t00");
    harness.key_press_modifiers(Modifiers::COMMAND, Key::N);
    settle(&mut harness);
    harness.get_by_label("URL").type_text("https://x");
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Comma);
    settle(&mut harness);
    assert_eq!(
        harness.get_by_label("URL").value().as_deref(),
        Some("https://x")
    );
    assert!(harness.query_by_label("Allow http:// downloads").is_none());
}

#[test]
fn a_damaged_settings_file_is_reported_and_kept() {
    let tmp = tempfile::tempdir().unwrap();
    let (library, config_path) = setup(tmp.path());
    std::fs::create_dir_all(config_path.parent().unwrap()).unwrap();
    std::fs::write(&config_path, "{ oops").unwrap();
    let mut harness = start_with_config(library, config_path.clone());
    wait_for(&mut harness, "t00");
    let status = harness
        .query_all(egui_kittest::kittest::by().label_contains("Can't read the settings"))
        .count();
    assert_eq!(status, 1, "no message about the damaged settings");
    assert_eq!(std::fs::read_to_string(&config_path).unwrap(), "{ oops");
}

#[test]
fn the_browser_integration_key_is_made_once_and_can_be_copied_or_replaced() {
    let tmp = tempfile::tempdir().unwrap();
    let (library, config_path) = setup(tmp.path());
    let clipboard = FakeClipboard::default();
    let mut harness = start_gallery(
        Some(library),
        Some(config_path.clone()),
        clipboard.clone(),
        mdp::Launch::Gallery,
    );
    wait_for(&mut harness, "t00");
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Comma);
    settle(&mut harness);
    let saved = || config::load(&config_path).unwrap();

    // Section: off by default, with no key
    assert!(
        harness.query_by_label("New key").is_none(),
        "key shown while off"
    );
    assert_eq!(harness.state().integration_key(), None);

    // Section: switching on makes a key, saved at once
    harness.get_by_label("Browser integration").click();
    settle(&mut harness);
    let key = saved().integration_key;
    assert!(saved().integration, "switch not saved");
    assert_eq!(key.len(), 64, "key {key:?}");
    assert_eq!(harness.state().integration_key(), Some(key.clone()));

    // Section: Copy puts the key on the clipboard
    harness.get_by_label("Copy").click();
    settle(&mut harness);
    assert_eq!(clipboard.copied_texts(), std::slice::from_ref(&key));

    // Section: New key replaces it
    harness.get_by_label("New key").click();
    settle(&mut harness);
    let new = saved().integration_key;
    assert_ne!(new, key, "New key kept the old key");
    assert_eq!(harness.state().integration_key(), Some(new.clone()));

    // Section: off stops the endpoint but keeps the key; on again reuses it
    harness.get_by_label("Browser integration").click();
    settle(&mut harness);
    assert_eq!(harness.state().integration_key(), None, "still on");
    harness.get_by_label("Browser integration").click();
    settle(&mut harness);
    assert_eq!(saved().integration_key, new, "switching on made a new key");

    // Section: Quit mdp ends it
    harness.get_by_label("Quit mdp").click();
    settle(&mut harness);
    assert!(harness.state().wants_quit(), "Quit mdp did not quit");
}
