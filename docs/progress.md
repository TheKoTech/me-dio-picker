# Progress

## State (2026-11-29)

- feat-001 harness, feat-002 product spec, feat-003 GUI stack (egui + eframe), feat-004 workspace: done.
- feat-005 library scan and gallery grid: done. `mdp` creates `~/Pictures/Me Dio Gallery` if missing, scans it on a background thread (newest first), and shows images (GIF, PNG, JPG, WebP, animated where applicable) in a virtualized masonry grid with hover halo and name tooltips. Previews decode on 2 low-priority threads into a QOI disk cache in `~/.cache/me-dio-picker/previews`. Videos: see feat-006. Details: DECISIONS.md, "library scan and gallery grid".
- feat-008 copy actions + grid keyboard: done. Click/Enter copies the file (`text/uri-list` via arboard), Shift shows "No URL" (no URLs until the index), "Copied" feedback on the tile, Tab into the grid, arrows between tiles, tooltip on focus. 
- feat-006 video tiles: done, awaiting the user's check with real videos. MP4/WebM previews via the `ffmpeg` program (first 10 s at 30 fps, cached like GIFs), shapes from headers (`nom-exif`), "Install ffmpeg to play videos" when missing. Known limit: rotated phone videos play sideways. The user will supply a video placeholder icon.
- feat-007 fuzzy search: done, confirmed by the user. Typo-tolerant match on file names with extension, every word in any order, best match first; `mdp_core::search`. Tags join once the index exists.
- feat-009 index, tags and editor: done, awaiting the user's check. Tags and URLs live in `.me-dio-picker/index.json` inside the library and follow files renamed outside the app. Search matches tags strictly. Cards are 160 points wide with name, tags, a border and an Edit button. The editor (right-click, `E` or Edit) renames, edits tags (with suggestions) and the URL, asks before discarding, and deletes after a confirmation. Shift+click copies the URL. Details: DECISIONS.md, "index, tags and the editor".
- Verification gate passes: fmt, clippy, test (e2e tests in `crates/app/tests/` with shared helpers in `tests/common/`, core tests in `crates/core/tests/`). Test media: `tests/fixtures/` (regenerate with `make.sh`).
- Workstation: Arch Linux, Hyprland (Wayland), 16 cores, Radeon RX 9070, 240 Hz; Rust 1.97.1; ffmpeg 9.1 and ImageMagick installed.

## Next step

Ask the user to try feat-009 with their library: card look, tag search, editor flow, and whether the grid keeps its scroll position after the editor (not covered by tests). Also still open: their check of video tiles with real videos (feat-006), and a pencil/video placeholder icon from the user. Then the next feature: the Add dialog and `mdp --add` / `--import-from-clipboard` (docs/spec/editor.md#add-dialog, cli.md), reusing the editor for new items.
