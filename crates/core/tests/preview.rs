//! Preview decoding and its disk cache. Decisions: docs/DECISIONS.md, "library scan and gallery grid".

use mdp_core::media;
use mdp_core::preview::{Loaded, Previews};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

#[test]
fn every_image_format_decodes_to_frames_of_the_tile_size() {
    let cases = [
        ("wide.png", 1, Duration::ZERO),
        ("square.jpg", 1, Duration::ZERO),
        ("tall.gif", 2, Duration::from_millis(200)),
        ("strip.webp", 2, Duration::from_millis(200)),
    ];
    for (file, count, delay) in cases {
        let frames = media::decode_preview(&fixture(file), 6, 4).unwrap_or_default();
        assert_eq!(frames.len(), count, "{file}: frame count");
        for f in &frames {
            assert_eq!(f.size, [6, 4], "{file}: frame size");
            assert_eq!(f.rgba.len(), 6 * 4 * 4, "{file}: pixel bytes");
            assert_eq!(f.delay, delay, "{file}: frame delay");
        }
    }
}

#[test]
fn videos_decode_their_first_seconds_at_a_fixed_rate() {
    let rate = media::VIDEO_PREVIEW_FPS as usize;
    let cases = [
        ("wide.mp4", rate),                                       // 1 s
        ("tall.webm", rate),                                      // 1 s
        ("long.webm", media::VIDEO_PREVIEW_SECS as usize * rate), // 12 s at 60 fps, capped
    ];
    let delay = Duration::from_millis(1000 / media::VIDEO_PREVIEW_FPS as u64);
    for (file, count) in cases {
        let frames = media::decode_preview(&fixture(file), 6, 4).unwrap_or_default();
        assert_eq!(frames.len(), count, "{file}: frame count");
        for f in &frames {
            assert_eq!(f.size, [6, 4], "{file}: frame size");
            assert_eq!(f.rgba.len(), 6 * 4 * 4, "{file}: pixel bytes");
            assert_eq!(f.delay, delay, "{file}: frame delay");
        }
    }
}

fn load_one(previews: &Previews, path: PathBuf) -> Loaded {
    previews.set_wanted(HashSet::from([7]));
    previews.request(7, path, 6, 4);
    let start = Instant::now();
    loop {
        if let Some(loaded) = previews.try_recv() {
            return loaded;
        }
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "preview never arrived"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_cached_preview_matches_the_freshly_decoded_one() {
    let tmp = tempfile::tempdir().unwrap();
    let cache = tmp.path().join("cache");
    let gif = tmp.path().join("tall.gif");
    std::fs::copy(fixture("tall.gif"), &gif).unwrap();

    // Section: the first load decodes the file and fills the cache
    let fresh = load_one(&Previews::new(Some(cache.clone()), || {}), gif.clone());
    assert_eq!(fresh.id, 7, "result has the wrong id");
    let fresh = fresh.frames.expect("decode failed");
    assert_eq!(
        std::fs::read_dir(&cache).unwrap().count(),
        1,
        "cache entry missing"
    );

    // Section: a later load (a new app run) reads the frames from the cache, not the file.
    // Garbage of the same length and mtime keeps the cache key, so only a cache hit can succeed.
    let meta = std::fs::metadata(&gif).unwrap();
    std::fs::write(&gif, vec![0u8; meta.len() as usize]).unwrap();
    let file = std::fs::File::options().write(true).open(&gif).unwrap();
    file.set_modified(meta.modified().unwrap()).unwrap();
    let cached = load_one(&Previews::new(Some(cache.clone()), || {}), gif.clone());
    assert_eq!(
        cached.frames.as_ref(),
        Some(&fresh),
        "cache did not return the same frames"
    );

    // Section: an edited file gets a new cache entry instead of the stale preview
    std::fs::copy(fixture("wide.png"), &gif).unwrap();
    let edited = load_one(&Previews::new(Some(cache.clone()), || {}), gif.clone());
    assert_eq!(
        edited.frames.map(|f| f.len()),
        Some(1),
        "stale preview served after an edit"
    );
}
