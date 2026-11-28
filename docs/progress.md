# Progress

## State (2026-11-28)

- feat-001 harness, feat-002 product spec, feat-003 GUI stack (egui + eframe): done.
- feat-004 workspace: done. `crates/core` (`mdp-core`) and `crates/app` (`mdp`). `mdp` opens a window with the pixel theme, a focused search box and the library path (`~/Pictures/Me Dio Gallery`). One e2e test (`crates/app/tests/startup.rs`).
- Verification gate (AGENTS.md) passes: fmt, clippy, test.
- Workstation: Arch Linux, Hyprland (Wayland), 16 cores, Radeon RX 9070, 240 Hz; Rust 1.97.1; ffmpeg 9.1 installed.

## Next step

feat-005: library scan and the gallery grid. Start in `mdp-core` with a recursive scan of the library folder, then port the spike's masonry grid, preview cache and pixel widgets into `crates/app` properly. Open technical questions for it are in `docs/TODO.md` (index storage, preview cache format).
