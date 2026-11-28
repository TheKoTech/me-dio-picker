# TODO: open questions

Product spec is settled in [spec/](spec/README.md). Technical items are the agent's to decide and record in [DECISIONS.md](DECISIONS.md), except the GUI stack, which the user confirms.

## Tech research
- [ ] GUI stack (user confirms the choice): compare gpui, egui+eframe, iced, slint, Tauri, Dioxus and others. Criteria, from [spec/](spec/README.md):
  - [ ] platforms: Linux/Wayland now, Android next; Windows/macOS/iOS reachable without hurting Linux/Android UX
  - [ ] animated GIF/WebP and muted looping video in a masonry grid
  - [ ] virtualized grid performance with many animated items (10–20k library, ~200 visible)
  - [ ] keyboard navigation, focus handling, accessibility, text input / IME quality
  - [ ] drag & drop in and out (deferred, but don't pick a stack that rules it out)
  - [ ] maturity, docs, binary size, compile times
- [ ] Clipboard: copy file (stays animated) vs image data; read file / image / URL; Wayland ownership (data dies with the process; matters for `--single`)
- [ ] Media decoding: `image` / `gif` crates for animation; video via ffmpeg, GStreamer or libmpv, considering licensing (GPL-3.0 project), bundling and Android
- [ ] Thumbnail / preview cache: format, size, where it's stored inside the library, when it's regenerated
- [ ] Index storage inside the library folder: SQLite (FTS) vs a plain JSON/TOML index; how it stays in sync with the startup scan
- [ ] Fuzzy search crate (e.g. `nucleo`, `fuzzy-matcher`)
- [ ] HTTP + URL resolution: reqwest; Tenor page → media URL (API key vs scraping), Discord CDN links
- [ ] Hashing for dedupe: blake3
- [ ] Cross-OS file-name validation rules (Windows reserved names and characters, case-insensitivity)
- [ ] Config file location and format (`directories` crate); single-instance behaviour if `mdp` runs while open
- [ ] Packaging: AUR / AppImage / Flatpak first; Android later

## Harness / project setup
- [ ] Verification gate commands (expected `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo build`, `cargo test`), once the stack is chosen
- [ ] How the agent sees the running GUI: `grim` screenshots on the workstation, `run` skill, headless UI tests (egui_kittest or similar)
- [ ] Rust code-style rules (clippy/rustfmt config, or a project skill if defaults aren't enough)
- [ ] Workspace layout: single crate vs workspace (core library / storage / GUI split)
