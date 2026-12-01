# TODO: open questions

Product spec is settled in [spec/](spec/README.md). Technical items are the agent's to decide and record in [DECISIONS.md](DECISIONS.md), except the GUI stack, which the user confirms.

## Tech research
- [ ] Clipboard: serving data after exit for `--single` (copying a file as `text/uri-list` works with the user's apps; reading for import is done, see DECISIONS "import")
- [ ] Video decoding on Android (desktop calls the `ffmpeg` program, see DECISIONS); rotated phone videos play unrotated (rotation metadata is ignored)
- [ ] Preview cache cleanup: entries for edited, renamed or deleted files are never removed, and since columns fill the window each new window width adds entries at that size; also measure GPU memory with large animations (the 160-point cards decode about 6x the pixels of the old 64-point tiles)
- [ ] Saving hashes the file on the UI thread (BLAKE3, fast, but a large video may stall a frame), and so does the duplicate check when an import arrives (only same-length files); reading clipboard image data on Ctrl+V also runs on the UI thread. Move them off the thread if they show
- [ ] Tenor scraping depends on the page's `og:image` tag; if Tenor changes its pages, consider its API (needs a key)
- [ ] Single-instance behaviour if `mdp` runs while open (settings are saved on each change; two windows would overwrite each other's). Design in [browser-import-handoff.md](browser-import-handoff.md)

## Product / UX
- [ ] Media card UI update (user request 2026-12-01; changes [gallery.md#actions](spec/gallery.md) and the keyboard section):
  - Click or Enter on a card opens its edit form (today: copies the file).
  - Two buttons on the card: copy file and copy URL.
  - Ctrl+C copies the file.
  - Open: tab order, how the keyboard reaches the buttons nested in a card, and the hotkey for copy URL. Grill the user before building.

## Harness / project setup
- [ ] Rust code-style rules (clippy/rustfmt config, or a project skill if defaults aren't enough)
