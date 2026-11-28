# Progress

## State (2026-11-28)

- feat-001 harness, feat-002 product spec, feat-003 GUI stack (egui + eframe), feat-004 workspace: done.
- feat-005 library scan and gallery grid: done. `mdp` creates `~/Pictures/Me Dio Gallery` if missing, scans it on a background thread (newest first), and shows images (GIF, PNG, JPG, WebP, animated where applicable) in a virtualized masonry grid with hover halo and name tooltips. Previews decode on 2 low-priority threads into a QOI disk cache in `~/.cache/me-dio-picker/previews`. Videos show square placeholders. Details: DECISIONS.md, "library scan and gallery grid".
- feat-008 copy actions + grid keyboard: done. Click/Enter copies the file (`text/uri-list` via arboard), Shift shows "No URL" (no URLs until the index), "Copied" feedback on the tile, Tab into the grid, arrows between tiles, tooltip on focus. 
- feat-007 fuzzy search: done (pending the user's feedback on a real library). Typo-tolerant match on file names with extension, every word in any order, best match first; `mdp_core::search`. Tags join once the index exists.
- Verification gate passes: fmt, clippy, test (e2e tests in `crates/app/tests/` with shared helpers in `tests/common/`, core tests in `crates/core/tests/`). Test media: `tests/fixtures/` (regenerate with `make.sh`).
- Workstation: Arch Linux, Hyprland (Wayland), 16 cores, Radeon RX 9070, 240 Hz; Rust 1.97.1; ffmpeg 9.1 and ImageMagick installed.

## Next step

Ask the user to try search on their library and tune `mdp_core::search` from the feedback. Then feat-006 (video tiles).
