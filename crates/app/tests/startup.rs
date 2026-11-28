//! End-to-end: what the user sees and can do right after `mdp` starts. Spec: docs/spec/gallery.md.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

#[test]
fn typing_right_after_start_goes_into_the_search_box() {
    let tmp = tempfile::tempdir().unwrap();
    let library = tmp.path().join("library");
    let mut harness = Harness::new_eframe(|cc| mdp::App::new(cc, Some(library), None));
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
