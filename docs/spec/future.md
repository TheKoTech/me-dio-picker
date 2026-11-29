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

## Known UI bugs (to fix later)

- **Enter should submit forms, like a web `<form>`**: Enter in an editor input saves, as Save would (blocked while an input is invalid); in the Add dialog's URL input it already starts the download.
- **Form messages sit closer to the next input than to their own**: validation errors and notes under an editor input break the spacing rule in [README.md](README.md#general-ui-rules). The gap between an input and its message must be no larger than the gap between the message and the next row.
- **Centred dialogs flicker on odd window sizes**: when the window's width or height is an odd number of pixels, the Add dialog and the editor's dialogs (`egui::Modal`) flicker along that axis. Likely cause, unverified: centring lands the dialog on a half pixel (half of an odd size, at 2x zoom), and egui's rounding flips between the two neighbouring pixels from frame to frame. Likely fix: place the dialog at a whole-point position computed from the window size, instead of egui's centred anchor.
