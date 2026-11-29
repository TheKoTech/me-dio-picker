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
- **Minimum column width in settings/config**: the 140-point minimum of the columns (see [gallery.md](gallery.md#layout)).
- **Multiple libraries ("galleries")**, Obsidian vault model: one library open at a time, each fully self-contained, no interoperability between them. Builds on the current single library (see [library.md](library.md#folder)) and on configurable library location. Separate from the **Folders UI**, which manages subfolders inside one library.
- **Vim-like keys** (feature request, grill the user before planning): `h` `j` `k` `l` work alongside the arrow keys. Open: where (grid only? suggestion lists?), and how it fits with `E` and typing into the search box.
- **Packaging** (backlog: bring back only when the user asks): AUR / AppImage / Flatpak first, Android later. The MVP is for personal use; the user builds the binary and shares it by hand.
- **Pause media while unfocused** (performance; feature request, grill the user before planning): all media in the grid and the editor stops animating when the window loses focus and resumes when it regains it. Open: resume from the paused frame or from the current time; whether a visible but unfocused window (e.g. tiled beside another app) should pause too.
