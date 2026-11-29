# TODO: open questions

Product spec is settled in [spec/](spec/README.md). Technical items are the agent's to decide and record in [DECISIONS.md](DECISIONS.md), except the GUI stack, which the user confirms.

## Tech research
- [ ] Clipboard: reading file / image / URL for import; serving data after exit for `--single` (copying a file as `text/uri-list` works with the user's apps)
- [ ] Video decoding on Android (desktop calls the `ffmpeg` program, see DECISIONS); rotated phone videos play unrotated (rotation metadata is ignored)
- [ ] Preview cache cleanup: entries for edited, renamed or deleted files are never removed; also measure GPU memory with large animations (the 160-point cards decode about 6x the pixels of the old 64-point tiles)
- [ ] Saving hashes the file on the UI thread (BLAKE3, fast, but a large video may stall a frame); move it off the thread if it shows
- [ ] HTTP + URL resolution: reqwest; Tenor page → media URL (API key vs scraping), Discord CDN links
- [ ] Dedupe on import (spec: same content is skipped): reuse the index's BLAKE3 hashes; hashing every file at startup is too slow, so hash on import and compare by length first
- [ ] Config file location and format (`directories` crate); single-instance behaviour if `mdp` runs while open
- [ ] Packaging: AUR / AppImage / Flatpak first; Android later

## Harness / project setup
- [ ] Rust code-style rules (clippy/rustfmt config, or a project skill if defaults aren't enough)
