//! End-to-end: galleries: first start, adding, the header name input, the switcher, missing
//! folders. Spec: docs/spec/galleries.md. The system folder picker is stood in for by
//! `App::add_gallery_folder`.

mod common;

use common::{FakeClipboard, place, settle, start, start_gallery, wait_for};
use eframe::egui::{Key, Modifiers, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use mdp_core::config::{self, Config, LibrarySettings};
use std::path::{Path, PathBuf};

fn pick(harness: &mut Harness<mdp::App>, folder: &Path) {
    let ctx = harness.ctx.clone();
    harness.state_mut().add_gallery_folder(&ctx, folder);
    settle(harness);
}

fn name_input(harness: &Harness<mdp::App>) -> String {
    harness
        .get_by_label("Gallery name")
        .value()
        .unwrap_or_default()
}

fn library_name(folder: &Path) -> Option<String> {
    config::load_library(folder).unwrap().map(|s| s.name)
}

/// Two galleries in a saved config, the first one last opened.
fn two_galleries(tmp: &Path) -> (PathBuf, PathBuf, PathBuf) {
    let (memes, cats) = (tmp.join("memes"), tmp.join("cats"));
    place("wide.png", &memes.join("wide.png"));
    place("tall.gif", &cats.join("tall.gif"));
    let (memes, cats) = (config::folder_path(&memes), config::folder_path(&cats));
    let mut config = Config::default();
    config.add(&memes, "Memes");
    config.add(&cats, "Cats");
    config.last = Some(memes.clone());
    let path = tmp.join("config.json");
    config::save(&path, &config).unwrap();
    (memes, cats, path)
}

#[test]
fn first_start_asks_for_a_folder_and_names_the_new_gallery() {
    let tmp = tempfile::tempdir().unwrap();
    let config_path = tmp.path().join("config.json");
    let mut harness = start_gallery(
        None,
        Some(config_path.clone()),
        FakeClipboard::default(),
        mdp::Launch::Gallery,
    );
    settle(&mut harness);

    // Section: no header, one focused button
    harness.get_by_label("Choose a folder for your gallery");
    assert!(harness.get_by_label("Choose folder…").is_focused());
    assert!(harness.query_by_label("Search").is_none());

    // Section: a folder without library settings asks for a name, prefilled with the folder's
    let folder = tmp.path().join("My memes");
    place("wide.png", &folder.join("wide.png"));
    pick(&mut harness, &folder);
    assert_eq!(name_input(&harness), "My memes");
    assert!(harness.get_by_label("Gallery name").is_focused());

    // Section: Create writes the name into the folder and opens the gallery
    harness.get_by_label("Gallery name").type_text(" 2"); // focused with the cursor at the end
    harness.get_by_label("Create").click();
    settle(&mut harness);
    wait_for(&mut harness, "wide");
    assert_eq!(library_name(&folder).as_deref(), Some("My memes 2"));
    assert_eq!(name_input(&harness), "My memes 2");
    let saved = config::load(&config_path).unwrap();
    assert_eq!(saved.last, Some(config::folder_path(&folder)));
    assert_eq!(saved.galleries[0].name, "My memes 2");
}

#[test]
fn folders_with_settings_or_already_listed_open_at_once() {
    let tmp = tempfile::tempdir().unwrap();
    let (memes, cats, config_path) = two_galleries(tmp.path());
    let mut harness = start_gallery(
        None,
        Some(config_path.clone()),
        FakeClipboard::default(),
        mdp::Launch::Gallery,
    );
    wait_for(&mut harness, "wide");

    // Section: a listed folder just opens
    pick(&mut harness, &cats);
    wait_for(&mut harness, "tall");
    assert_eq!(config::load(&config_path).unwrap().galleries.len(), 2);

    // Section: a folder with library settings joins the list under its name, even a repeated one
    let synced = tmp.path().join("synced");
    place("square.jpg", &synced.join("square.jpg"));
    config::save_library(
        &synced,
        &LibrarySettings {
            name: "Memes".into(),
        },
    )
    .unwrap();
    pick(&mut harness, &synced);
    wait_for(&mut harness, "square");
    assert_eq!(name_input(&harness), "Memes");
    let names: Vec<String> = config::load(&config_path)
        .unwrap()
        .galleries
        .into_iter()
        .map(|g| g.name)
        .collect();
    assert_eq!(names, ["Memes", "Cats", "Memes"]);
    let _ = memes;
}

#[test]
fn the_header_name_saves_on_enter_and_resets_on_esc_or_leaving() {
    let tmp = tempfile::tempdir().unwrap();
    let library = tmp.path().join("My memes");
    let mut harness = start(library.clone(), FakeClipboard::default());
    settle(&mut harness);

    // Section: the name input holds the gallery name; Save waits for a change
    assert_eq!(name_input(&harness), "My memes");
    assert!(harness.get_by_label("Save").accesskit_node().is_disabled());
    assert!(harness.get_by_label("Search").is_focused());

    // Section: Enter saves the trimmed name into the library folder
    harness.get_by_label("Gallery name").focus();
    settle(&mut harness);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.get_by_label("Gallery name").type_text(" Cats ");
    harness.key_press(Key::Enter);
    settle(&mut harness);
    assert_eq!(library_name(&library).as_deref(), Some("Cats"));
    assert_eq!(name_input(&harness), "Cats");

    // Section: Esc resets an unsaved change
    harness.get_by_label("Gallery name").type_text("x");
    settle(&mut harness);
    harness.key_press(Key::Escape);
    settle(&mut harness);
    assert_eq!(name_input(&harness), "Cats");

    // Section: Tab to Save keeps the change; Tab out of the group resets it
    harness.get_by_label("Gallery name").focus();
    settle(&mut harness);
    harness.get_by_label("Gallery name").type_text("!");
    settle(&mut harness);
    harness.key_press(Key::Tab);
    settle(&mut harness);
    assert!(harness.get_by_label("Save").is_focused());
    assert_eq!(name_input(&harness), "Cats!");
    harness.key_press(Key::Tab);
    settle(&mut harness);
    assert_eq!(name_input(&harness), "Cats");
    assert_eq!(library_name(&library).as_deref(), Some("Cats"));

    // Section: Folders is a stub
    let folders = harness.get_by_label("Folders");
    assert!(folders.accesskit_node().is_disabled());
}

#[test]
fn the_switcher_lists_switches_and_removes_galleries() {
    let tmp = tempfile::tempdir().unwrap();
    let (_memes, cats, config_path) = two_galleries(tmp.path());
    let gone = tmp.path().join("gone");
    let mut config = config::load(&config_path).unwrap();
    config.add(&gone, "Gone");
    config::save(&config_path, &config).unwrap();
    let mut harness = start_gallery(
        None,
        Some(config_path.clone()),
        FakeClipboard::default(),
        mdp::Launch::Gallery,
    );
    wait_for(&mut harness, "wide");
    harness.get_by_label("Search").type_text("wi");
    settle(&mut harness);

    // Section: Ctrl+O lists the galleries with the current one marked and focused
    harness.key_press_modifiers(Modifiers::COMMAND, Key::O);
    settle(&mut harness);
    assert!(harness.get_by_label("Memes (current)").is_focused());
    let missing = harness.get_by_label("Gone (Folder not found)");
    assert!(
        missing.accesskit_node().is_disabled(),
        "missing gallery can be opened"
    );
    assert!(
        harness
            .query_by_label("Remove Memes from the list")
            .is_none()
    );

    // Section: Down then Enter switches; the search starts fresh
    harness.key_press(Key::ArrowDown);
    settle(&mut harness);
    assert!(harness.get_by_label("Cats").is_focused());
    harness.key_press(Key::Enter);
    wait_for(&mut harness, "tall");
    assert_eq!(harness.get_by_label("Search").value().as_deref(), Some(""));
    assert_eq!(name_input(&harness), "Cats");
    assert_eq!(config::load(&config_path).unwrap().last, Some(cats));

    // Section: × asks first with Cancel focused; Remove takes it off the list, files stay
    harness.get_by_role_and_label(Role::Button, "▼").click();
    settle(&mut harness);
    harness.get_by_label("Remove Gone from the list").click();
    settle(&mut harness);
    harness.get_by_label("Remove Gone from the list? Files stay on disk.");
    assert!(harness.get_by_label("Cancel").is_focused());
    harness.get_by_label("Remove").click();
    settle(&mut harness);
    let names: Vec<String> = config::load(&config_path)
        .unwrap()
        .galleries
        .into_iter()
        .map(|g| g.name)
        .collect();
    assert_eq!(names, ["Memes", "Cats"]);
}

#[test]
fn a_missing_last_gallery_shows_folder_not_found_with_the_switcher() {
    let tmp = tempfile::tempdir().unwrap();
    let (memes, _cats, config_path) = two_galleries(tmp.path());
    std::fs::remove_dir_all(&memes).unwrap();
    let mut harness = start_gallery(
        None,
        Some(config_path),
        FakeClipboard::default(),
        mdp::Launch::Gallery,
    );
    settle(&mut harness);
    harness.get_by_label(&format!("Folder not found: {}", memes.display()));
    assert!(harness.query_by_label("Search").is_none());
    assert!(harness.query_by_label("Gallery name").is_none());
    harness.get_by_role_and_label(Role::Button, "Settings");

    // Section: the switcher leads to another gallery; the missing folder isn't recreated
    harness.key_press_modifiers(Modifiers::COMMAND, Key::O);
    settle(&mut harness);
    harness.get_by_label("Cats").click();
    wait_for(&mut harness, "tall");
    assert!(!memes.exists());
}
