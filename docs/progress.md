# Progress

## State (2026-11-28)

- feat-001 harness, feat-002 product spec, feat-003 GUI stack (egui + eframe), feat-004 workspace: done.
- feat-005 library scan and gallery grid: done. `mdp` creates `~/Pictures/Me Dio Gallery` if missing, scans it on a background thread (newest first), and shows images (GIF, PNG, JPG, WebP, animated where applicable) in a virtualized masonry grid with hover halo and name tooltips. Previews decode on 2 low-priority threads into a QOI disk cache in `~/.cache/me-dio-picker/previews`. Videos show square placeholders. Details: DECISIONS.md, "library scan and gallery grid".
- Search text is not applied to the grid yet (feat-007); tiles can't be clicked or focused yet (feat-008).
- Verification gate passes: fmt, clippy, test (3 e2e tests in `crates/app/tests/`, 3 core tests in `crates/core/tests/`). Test media: `tests/fixtures/` (regenerate with `make.sh`).
- Workstation: Arch Linux, Hyprland (Wayland), 16 cores, Radeon RX 9070, 240 Hz; Rust 1.97.1; ffmpeg 9.1 and ImageMagick installed.

## Next step

Ask the user to run `cargo run --release -p mdp` with some GIFs in `~/Pictures/Me Dio Gallery` and report how the grid looks and feels (we can't view it). Then pick one of feat-006 (video tiles), feat-007 (fuzzy search), feat-008 (copy actions + keyboard); feat-007 or feat-008 make the app usable soonest.
