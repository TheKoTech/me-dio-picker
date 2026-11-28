# TODO: open questions

Product spec is settled in [spec/](spec/README.md). Technical items are the agent's to decide and record in [DECISIONS.md](DECISIONS.md), except the GUI stack, which the user confirms.

## Tech research
- [ ] Clipboard: copy file (stays animated) vs image data; read file / image / URL; Wayland ownership (data dies with the process; matters for `--single`)
- [ ] Media decoding: `image` / `gif` crates for animation; video via ffmpeg, GStreamer or libmpv, considering licensing (GPL-3.0 project), bundling and Android
- [ ] Preview cache: the spike used per-frame QOI at tile size (about 0.85 MB per GIF); decide the final format, location inside the library, invalidation, and how many frames stay resident in GPU memory
- [ ] Index storage inside the library folder: SQLite (FTS) vs a plain JSON/TOML index; how it stays in sync with the startup scan
- [ ] Fuzzy search crate (e.g. `nucleo`, `fuzzy-matcher`)
- [ ] HTTP + URL resolution: reqwest; Tenor page → media URL (API key vs scraping), Discord CDN links
- [ ] Hashing for dedupe: blake3
- [ ] Cross-OS file-name validation rules (Windows reserved names and characters, case-insensitivity)
- [ ] Config file location and format (`directories` crate); single-instance behaviour if `mdp` runs while open
- [ ] Packaging: AUR / AppImage / Flatpak first; Android later

## Harness / project setup
- [ ] Verification gate commands (expected `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo build`, `cargo test`), once the stack is chosen
- [ ] How the agent verifies the running GUI without viewing it (no screenshots, see AGENTS.md): egui_kittest queries, metrics, user checks
- [ ] Rust code-style rules (clippy/rustfmt config, or a project skill if defaults aren't enough)
- [ ] Workspace layout: single crate vs workspace (core library / storage / GUI split)
