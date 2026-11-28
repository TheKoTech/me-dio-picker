//! Library folder scanning against real files on disk. Spec: docs/spec/library.md#scanning.

use mdp_core::library;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

/// Copy a shared fixture to `dest` and set its modification time `age_secs` in the past.
fn place(src: &str, dest: &Path, age_secs: u64) {
    std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
    if src.is_empty() {
        std::fs::write(dest, b"").unwrap();
    } else {
        std::fs::copy(fixture(src), dest).unwrap();
    }
    let mtime = SystemTime::now() - Duration::from_secs(age_secs);
    std::fs::File::options()
        .write(true)
        .open(dest)
        .unwrap()
        .set_modified(mtime)
        .unwrap();
}

#[test]
fn opening_a_library_lists_its_media_newest_first() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("Me Dio Gallery");

    // Section: a missing library folder is created and starts empty
    let items = library::open(&root).expect("open failed");
    assert!(root.is_dir(), "missing library folder was not created");
    assert!(items.is_empty(), "new library is not empty");

    // Section: media in subfolders is found, other and hidden files are not
    place("square.jpg", &root.join("square.jpg"), 40);
    place("wide.png", &root.join("Cats/wide.png"), 30);
    place("tall.gif", &root.join("Cats/Old/tall.gif"), 10);
    place("wide.mp4", &root.join("clip.MP4"), 20);
    place("", &root.join("broken.webm"), 50);
    place("wide.png", &root.join("notes.txt"), 5);
    place("wide.png", &root.join(".hidden.png"), 5);
    place("strip.webp", &root.join(".mdp/strip.webp"), 5);
    let items = library::open(&root).expect("rescan failed");
    let names: Vec<&str> = items.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(
        names,
        ["tall", "clip", "wide", "square", "broken"],
        "wrong items or order"
    );

    // Section: each item knows its folder relative to the library root
    let folders: Vec<&Path> = items.iter().map(|i| i.folder.as_path()).collect();
    let want = [
        Path::new("Cats/Old"),
        Path::new(""),
        Path::new("Cats"),
        Path::new(""),
        Path::new(""),
    ];
    assert_eq!(folders, want, "wrong folders");

    // Section: image and video sizes come from the file headers; unreadable files have none
    let sizes: Vec<_> = items.iter().map(|i| i.size).collect();
    assert_eq!(
        sizes,
        [
            Some([10, 20]),
            Some([40, 20]),
            Some([40, 20]),
            Some([20, 20]),
            None
        ],
        "wrong sizes"
    );
}
