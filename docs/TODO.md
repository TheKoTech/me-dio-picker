# TODO: open questions

Product spec is settled in [spec/](spec/README.md). Technical items are the agent's to decide and record in [DECISIONS.md](DECISIONS.md), except the GUI stack, which the user confirms.

## Tech research
- [ ] Clipboard: does Discord (and the browser) accept the `text/uri-list` file copy? Reading file / image / URL for import; serving data after exit for `--single`
- [ ] Video decoding: ffmpeg, GStreamer or libmpv, considering licensing (GPL-3.0 project), bundling and Android (images are settled, see DECISIONS)
- [ ] Preview cache cleanup: entries for edited or deleted files are never removed; also measure GPU memory with large animations
- [ ] Index storage inside the library folder (a hidden folder, which the scan already skips): SQLite (FTS) vs a plain JSON/TOML index; how it stays in sync with the startup scan
- [ ] Fuzzy search crate (e.g. `nucleo`, `fuzzy-matcher`)
- [ ] HTTP + URL resolution: reqwest; Tenor page → media URL (API key vs scraping), Discord CDN links
- [ ] Hashing for dedupe: blake3
- [ ] Cross-OS file-name validation rules (Windows reserved names and characters, case-insensitivity)
- [ ] Config file location and format (`directories` crate); single-instance behaviour if `mdp` runs while open
- [ ] Packaging: AUR / AppImage / Flatpak first; Android later

## Harness / project setup
- [ ] Rust code-style rules (clippy/rustfmt config, or a project skill if defaults aren't enough)
