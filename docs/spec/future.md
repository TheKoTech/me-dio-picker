# Deferred features

Decided as "later", not open questions. Move an item into the relevant spec file when it is scheduled.

- **`--single` mode**: one action, then the app closes (like clipboard managers). Ctrl+click / Ctrl+Enter auto-pastes into the previously focused window (copy, close, simulated Ctrl+V). The clipboard must survive the app exiting on Wayland.
- **Folders UI**: sidebar tree, folder-scoped search, creating and moving folders and items from the UI (including editing the folder of an existing item).
- **Aliases**: maybe, if names prove insufficient.
- **Drag and drop**: into the app (import) and out of it (to other apps).
- **Re-encoding** on import and export: e.g. PNG → JPG at maximum compression and slowest speed, to save space locally and on upload.
- **Advanced search**: syntax for tags, names, folders and dates; match highlighting; ranking by usage.
- **Folder paths in search** (e.g. `memes/cat`): worked out together with proper multi-folder support.
- **Trash** for deletes: a managed trash subfolder or the system trash (undecided).
- **Live folder watching** while the app is open.
- More URL hosts: Giphy, Imgur and others.
- Bulk editing; richer editor.
- Wider format support.
- Backup, export and sync (out of scope for now; copying the library folder works).
- Library location configurable in settings or on first start.
- **Faster URL import:** the Add dialog waits only for the media's metadata (name, link), then opens the editor at once with "Downloading…" in the media area while the file arrives; the name fills in only if the input is still empty.
- **Save by a searched link:** searching a link that no item has yet offers to add the media from it, instead of "No matches".
- **Smarter text paste in forms:** pasted text with no input focused goes to the URL input when it is a link, else to the name.
- **Allow `http://` downloads** through the config file.
- **Hidden / NSFW items** (vague idea; grill the user rigorously before planning): a way to leave groups of items out of the default gallery and search results unless the user asks for them. Reveals always reset on start. User's examples: with search syntax, `+nsfw` adds the NSFW items hidden by default; a whole folder or library can be marked NSFW, with `-nsfw` hiding them again. Likely tied to **Advanced search** and the **Folders UI**.
- **Adaptive column width**: cards are a fixed 160 points wide today (see [gallery.md](gallery.md#layout)), so empty space is left on the right. Ideal: like a CSS grid with `repeat(auto-fill, minmax(min, 1fr))`, fit as many columns as the minimum width allows, then widen them to fill the window.
- **Minimum column width in settings/config**: the minimum used by adaptive columns.
- **Multiple libraries ("galleries")**, Obsidian vault model: one library open at a time, each fully self-contained, no interoperability between them. Builds on the current single library (see [library.md](library.md#folder)) and on configurable library location. Separate from the **Folders UI**, which manages subfolders inside one library.

## Known UI bugs (to fix later)

- **Enter should submit forms, like a web `<form>`**: Enter in an editor input saves, as Save would (blocked while an input is invalid); in the Add dialog's URL input it already starts the download.
- **Form messages sit closer to the next input than to their own**: validation errors and notes under an editor input break the spacing rule in [README.md](README.md#general-ui-rules). The gap between an input and its message must be no larger than the gap between the message and the next row.
- **Centred dialogs flicker on odd window sizes**: when the window's width or height is an odd number of pixels, the Add dialog and the editor's dialogs (`egui::Modal`) flicker along that axis. Likely cause, unverified: centring lands the dialog on a half pixel (half of an odd size, at 2x zoom), and egui's rounding flips between the two neighbouring pixels from frame to frame. Likely fix: place the dialog at a whole-point position computed from the window size, instead of egui's centred anchor.
