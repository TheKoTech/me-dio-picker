//! End-to-end: a library with videos on a system without ffmpeg says how to fix it.
//! Spec: docs/spec/gallery.md#layout. Its own test binary, because it empties `PATH` for the process.

mod common;

use common::{FakeClipboard, place, start, wait_for};

#[test]
fn videos_without_ffmpeg_show_an_install_hint() {
    // SAFETY: the only test in this binary, so no other thread reads the environment.
    unsafe { std::env::set_var("PATH", "") };
    let tmp = tempfile::tempdir().unwrap();
    let library = tmp.path().join("library");
    place("wide.mp4", &library.join("clip.mp4"));
    let mut harness = start(library, FakeClipboard::default());

    // Section: the video still gets a tile, and a status line names the missing program
    wait_for(&mut harness, "clip");
    wait_for(&mut harness, "Install ffmpeg to play videos");
}
