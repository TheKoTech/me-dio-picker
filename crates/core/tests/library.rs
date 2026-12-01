//! Library folder scanning against real files on disk. Spec: docs/spec/library.md#scanning.

use mdp_core::library::{Item, Library};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

/// Copy a shared fixture to `dest` and set its modification time `age_secs` in the past.
/// Open `root` and return its items.
fn open(root: &Path) -> Vec<Item> {
    Library::open(root).expect("open failed").items().to_vec()
}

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

    // Section: a missing library folder is an error and is never recreated
    let Err(err) = Library::open(&root) else {
        panic!("missing folder opened");
    };
    assert_eq!(err.kind(), std::io::ErrorKind::NotFound);
    assert!(!root.exists(), "missing library folder was recreated");

    // Section: an empty folder is an empty library
    std::fs::create_dir(&root).unwrap();
    assert!(open(&root).is_empty(), "new library is not empty");

    // Section: media in subfolders is found, other and hidden files are not
    place("square.jpg", &root.join("square.jpg"), 40);
    place("wide.png", &root.join("Cats/wide.png"), 30);
    place("tall.gif", &root.join("Cats/Old/tall.gif"), 10);
    place("wide.mp4", &root.join("clip.MP4"), 20);
    place("", &root.join("broken.webm"), 50);
    place("wide.png", &root.join("notes.txt"), 5);
    place("wide.png", &root.join(".hidden.png"), 5);
    place("strip.webp", &root.join(".mdp/strip.webp"), 5);
    let items = open(&root);
    let names: Vec<&str> = items.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(
        names,
        ["tall", "clip", "wide", "square", "broken"],
        "wrong items or order"
    );
    // The switcher's quick count agrees with the scan.
    assert_eq!(mdp_core::library::count(&root), 5);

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

#[test]
fn tags_and_urls_stay_with_their_files() {
    use mdp_core::edit::Edit;
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("library");
    place("wide.png", &root.join("wide.png"), 20);
    place("tall.gif", &root.join("tall.gif"), 10);
    let mut library = Library::open(&root).unwrap();
    let wide = library
        .items()
        .iter()
        .position(|i| i.name == "wide")
        .unwrap();
    let edit = Edit {
        name: "panorama".into(),
        tags: vec!["sky".into(), "wide_shot".into()],
        url: Some("https://tenor.com/view/x".into()),
    };

    // Section: saving renames the file and stores tags and URL in the index
    library.save(wide, &edit).expect("save failed");
    assert_eq!(
        library.items()[wide].path,
        root.join("panorama.png"),
        "wrong new path"
    );
    assert!(
        root.join("panorama.png").is_file() && !root.join("wide.png").exists(),
        "file not renamed"
    );
    let reopened = open(&root);
    let panorama = reopened
        .iter()
        .find(|i| i.name == "panorama")
        .expect("renamed item gone");
    assert_eq!(panorama.tags, edit.tags, "tags not stored");
    assert_eq!(panorama.url, edit.url, "URL not stored");

    // Section: a file renamed and moved outside the app keeps its tags, found by its content
    std::fs::create_dir_all(root.join("moved")).unwrap();
    std::fs::rename(root.join("panorama.png"), root.join("moved/view.png")).unwrap();
    let reopened = open(&root);
    assert_eq!(reopened.len(), 2, "a moved file became two items");
    let view = reopened
        .iter()
        .find(|i| i.name == "view")
        .expect("moved item gone");
    assert_eq!(view.tags, edit.tags, "moved file lost its tags");
    assert!(!view.missing, "moved file shown as missing");

    // Section: a deleted file stays as a missing item with its tags, until it is deleted too
    std::fs::remove_file(root.join("moved/view.png")).unwrap();
    let reopened = open(&root);
    let gone = reopened
        .iter()
        .position(|i| i.name == "view")
        .expect("missing item dropped");
    assert!(reopened[gone].missing, "deleted file not marked missing");
    assert_eq!(reopened[gone].tags, edit.tags, "missing item lost its tags");
    let mut library = Library::open(&root).unwrap();
    library.delete(gone).expect("delete failed");
    let names: Vec<_> = open(&root).into_iter().map(|i| i.name).collect();
    assert_eq!(names, ["tall"], "deleted missing item still listed");

    // Section: deleting an item removes its file
    let mut library = Library::open(&root).unwrap();
    library.delete(0).expect("delete failed");
    assert!(!root.join("tall.gif").exists(), "file not deleted");
}
