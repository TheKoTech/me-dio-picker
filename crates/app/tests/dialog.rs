//! End-to-end: centred dialogs hold still on whole points, whatever the window size.
//! Bug fixed: on odd window sizes they flickered between two pixels (docs/DECISIONS.md, "Dialogs on whole points").

mod common;

use common::{FakeClipboard, place, settle, wait_for};
use eframe::egui::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

#[test]
fn the_add_dialog_holds_still_on_odd_window_sizes() {
    let tmp = tempfile::tempdir().unwrap();
    let library = tmp.path().join("library");
    place("wide.png", &library.join("wide.png"));
    // The size is in points; at the 2x zoom this is a window of 801 x 601 pixels.
    let mut harness = Harness::builder()
        .with_size([400.5, 300.5])
        .build_eframe(|cc| {
            mdp::App::new(
                &cc.egui_ctx,
                Some(library),
                None,
                None,
                Box::new(FakeClipboard::default()),
                mdp::Launch::Gallery,
            )
        });
    wait_for(&mut harness, "wide");
    harness.get_by_role_and_label(Role::Button, "Add").click();
    settle(&mut harness);

    let mut seen = Vec::new();
    for _ in 0..6 {
        harness.step();
        let rect = harness.get_by_label("Add media").rect();
        seen.push((rect.min.x, rect.min.y));
    }
    assert!(
        seen.iter().all(|&p| p == seen[0]),
        "dialog moved between frames: {seen:?}"
    );
    let (x, y) = seen[0];
    assert!(
        x.fract() == 0.0 && y.fract() == 0.0,
        "dialog off whole points: {x}, {y}"
    );
}
