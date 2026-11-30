# Progress

## State (2026-11-30)

- feat-001 harness, feat-002 product spec, feat-003 GUI stack (egui + eframe), feat-004 workspace: done.
- feat-005 library scan and gallery grid: done. `mdp` creates `~/Pictures/Me Dio Gallery` if missing, scans it on a background thread (newest first), and shows images (GIF, PNG, JPG, WebP, animated where applicable) in a virtualized masonry grid with hover halo and name tooltips. Previews decode on 2 low-priority threads into a QOI disk cache in `~/.cache/me-dio-picker/previews`. Videos: see feat-006. Details: DECISIONS.md, "library scan and gallery grid".
- feat-008 copy actions + grid keyboard: done. Click/Enter copies the file (`text/uri-list` via arboard), Shift shows "No URL" (no URLs until the index), "Copied" feedback on the tile, Tab into the grid, arrows between tiles, tooltip on focus. 
- feat-006 video tiles: done, confirmed by the user (renders; copies into Discord and Telegram). MP4/WebM previews via the `ffmpeg` program (first 10 s at 30 fps, cached like GIFs), shapes from headers (`nom-exif`), "Install ffmpeg to play videos" when missing. Known limit: rotated phone videos play sideways.
- feat-007 fuzzy search: done, confirmed by the user. Typo-tolerant match on file names with extension, every word in any order, best match first; `mdp_core::search`. Tags join once the index exists.
- feat-009 index, tags and editor: done, awaiting the user's check. Tags and URLs live in `.me-dio-picker/index.json` inside the library and follow files renamed outside the app. Search matches tags strictly. Cards are 160 points wide with name, tags, a border and an Edit button. The editor (right-click, `E` or Edit) renames, edits tags (with suggestions) and the URL, asks before discarding, and deletes after a confirmation. Shift+click copies the URL. Details: DECISIONS.md, "index, tags and the editor".
- feat-010 adding media: done, awaiting the user's check. Add button and dialog (file picker, From clipboard, URL with Tenor/Discord), Ctrl+V per view (gallery: media imports, text goes to search), new-item editor (folder input, "Discard this new item?"), duplicates open the existing item, `mdp --add [FILE]` and `--import-from-clipboard`, link-prefix search (`https://tenor.com`). Details: DECISIONS.md, "import".
- feat-011 form message spacing: done. Editor messages (validation errors, the "Folder doesn't exist" note) now sit closer to their own input than to the next row.
- feat-012 trimmed inputs: done. Spaces around the name and folder are ignored, so ` cat ` saves as `cat.gif`.
- feat-013 Add dialog focus: done. The URL input is focused when the Add dialog opens, so a link can be typed or pasted at once. Confirmed by the user.
- feat-014 Enter saves the editor: done. Enter in any editor input saves like Save (blocked while invalid; a picked tag suggestion takes Enter first). A blocked Enter or Ctrl+S changes nothing, focus included. Enter on a focused button presses the button.
- feat-015 dialog flicker: done. Dialogs sit on whole points (`pixel::modal`), so odd window sizes no longer make them flicker.
- feat-016 grid fills the window: done. Columns of at least 140 points widen to fill the row; previews are redone 300 ms after a resize stops; the focused or top card keeps its place. Confirmed by the user.
- feat-017 hjkl: done. h j k l move in the grid like the arrows. Confirmed by the user.
- feat-018 media stops while unfocused: done. Grid and editor media stop on the current frame when the window loses focus and continue from it on focus; no redraws meanwhile. Confirmed by the user.
- feat-019 type scale: done, awaiting the user's check. Text in XS 14 / S 15 / M 16 / L 19 / XL 22 screen pixels (spec README); button and input height 16 points, media labels 11. Font demo: `cargo run --example fonts`.
- feat-020 Ctrl+N: done, confirmed by the user. Ctrl+N anywhere in the gallery opens the Add dialog; does nothing while the dialog or editor is open.
- feat-022 header stubs: done, awaiting the user's check. Row 1: Folders, the gallery name (folder name, plain text, cut with "…"), switcher "▼", Settings; row 2: search and Add (`header.rs`). Unbuilt controls are disabled with a "Not yet" tooltip and skipped by Tab.
- feat-023 settings: done, awaiting the user's check. Settings button or Ctrl+, opens the view (nothing focused; Esc/Back return to the search). Minimum column width (digits only, 80–400, last valid value applies, text resets on focus loss) and an "Allow http:// downloads" checkbox; saved at once to `~/.config/mdp/config.json`. A damaged file is reported in the gallery and left alone.
- feat-027 code prep: done. `Library` (core) owns the folder and items and does every save, add and delete; gallery split into `gallery/{mod,card,layout}.rs`; shared `pixel::confirm`, `placeholder`, `cursor_to_end`; module map in docs/architecture.md.
- Verification gate passes: fmt, clippy, test (e2e tests in `crates/app/tests/` with shared helpers in `tests/common/`, core tests in `crates/core/tests/`). Test media: `tests/fixtures/` (regenerate with `make.sh`).
- Workstation: Arch Linux, Hyprland (Wayland), 16 cores, Radeon RX 9070, 240 Hz; Rust 1.97.1; ffmpeg 9.1 and ImageMagick installed.

## Next step

Planned with the user on 2026-11-30 (feat-021): header stubs (feat-022), settings (feat-023), multiple galleries (feat-024), search syntax (feat-025, grill first), folders UI (feat-026, grill first). feat-022 and feat-023 are done; next is feat-024 (multiple galleries, including the library settings file); docs/architecture.md says where each part goes. Specs: docs/spec/gallery.md#header, settings.md, galleries.md, cli.md.

Also open: The user checks the header (feat-022), the settings (feat-023) and the type scale in the app (feat-019). feat-010 confirmed by the user (Imgur 403 and Klipy timeouts are host behaviour). Also confirmed: message spacing (feat-011), video tiles (feat-006), scroll position kept after the editor. Still unchecked by the user: the dialog flicker fix (feat-015, resize with a dialog open). Icons wait for the user's design (docs/spec/future.md). Packaging is in the backlog (docs/spec/future.md) until the user asks for it.
