# Progress

## State (2026-11-29)

- feat-001 harness, feat-002 product spec, feat-003 GUI stack (egui + eframe), feat-004 workspace: done.
- feat-005 library scan and gallery grid: done. `mdp` creates `~/Pictures/Me Dio Gallery` if missing, scans it on a background thread (newest first), and shows images (GIF, PNG, JPG, WebP, animated where applicable) in a virtualized masonry grid with hover halo and name tooltips. Previews decode on 2 low-priority threads into a QOI disk cache in `~/.cache/me-dio-picker/previews`. Videos: see feat-006. Details: DECISIONS.md, "library scan and gallery grid".
- feat-008 copy actions + grid keyboard: done. Click/Enter copies the file (`text/uri-list` via arboard), Shift shows "No URL" (no URLs until the index), "Copied" feedback on the tile, Tab into the grid, arrows between tiles, tooltip on focus. 
- feat-006 video tiles: done, awaiting the user's check with real videos. MP4/WebM previews via the `ffmpeg` program (first 10 s at 30 fps, cached like GIFs), shapes from headers (`nom-exif`), "Install ffmpeg to play videos" when missing. Known limit: rotated phone videos play sideways. The user will supply a video placeholder icon.
- feat-007 fuzzy search: done, confirmed by the user. Typo-tolerant match on file names with extension, every word in any order, best match first; `mdp_core::search`. Tags join once the index exists.
- feat-009 index, tags and editor: done, awaiting the user's check. Tags and URLs live in `.me-dio-picker/index.json` inside the library and follow files renamed outside the app. Search matches tags strictly. Cards are 160 points wide with name, tags, a border and an Edit button. The editor (right-click, `E` or Edit) renames, edits tags (with suggestions) and the URL, asks before discarding, and deletes after a confirmation. Shift+click copies the URL. Details: DECISIONS.md, "index, tags and the editor".
- feat-010 adding media: done, awaiting the user's check. Add button and dialog (file picker, From clipboard, URL with Tenor/Discord), Ctrl+V per view (gallery: media imports, text goes to search), new-item editor (folder input, "Discard this new item?"), duplicates open the existing item, `mdp --add [FILE]` and `--import-from-clipboard`, link-prefix search (`https://tenor.com`). Details: DECISIONS.md, "import".
- feat-011 form message spacing: done. Editor messages (validation errors, the "Folder doesn't exist" note) now sit closer to their own input than to the next row.
- feat-012 trimmed inputs: done. Spaces around the name and folder are ignored, so ` cat ` saves as `cat.gif`.
- feat-013 Add dialog focus: done. The URL input is focused when the Add dialog opens, so a link can be typed or pasted at once. Confirmed by the user.
- feat-014 Enter saves the editor: done. Enter in any editor input saves like Save (blocked while invalid; a picked tag suggestion takes Enter first). A blocked Enter or Ctrl+S changes nothing, focus included.
- feat-015 dialog flicker: done. Dialogs sit on whole points (`pixel::modal`), so odd window sizes no longer make them flicker.
- feat-016 grid fills the window: done. Columns of at least 140 points widen to fill the row; previews are redone 300 ms after a resize stops; the focused or top card keeps its place. Confirmed by the user.
- feat-017 hjkl: done. h j k l move in the grid like the arrows.
- feat-018 media stops while unfocused: done. Grid and editor media stop on the current frame when the window loses focus and continue from it on focus; no redraws meanwhile.
- Verification gate passes: fmt, clippy, test (e2e tests in `crates/app/tests/` with shared helpers in `tests/common/`, core tests in `crates/core/tests/`). Test media: `tests/fixtures/` (regenerate with `make.sh`).
- Workstation: Arch Linux, Hyprland (Wayland), 16 cores, Radeon RX 9070, 240 Hz; Rust 1.97.1; ffmpeg 9.1 and ImageMagick installed.

## Next step

Ask the user to try feat-010 for real, since tests can't cover the network, the system file picker or the real clipboard: a Tenor link, a Discord link, a direct GIF link, "Copy image" from a browser, a file copied in the file manager, `mdp --add` with its window-manager bind, and Ctrl+C/Ctrl+V in text inputs (eframe's own shortcuts are off). Also ask for a look at the editor's message spacing (feat-011: type `.cat` as a name). And try Enter in the editor's inputs (feat-014) and resize the window with a dialog open (feat-015). Still open from earlier: the video check (feat-006), pencil and video placeholder icons, and the scroll position after the editor. Packaging is in the backlog (docs/spec/future.md) until the user asks for it. Ask the user to try hjkl in the grid (feat-017) and switching windows with GIFs playing (feat-018).
