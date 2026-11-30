# Deferred features

Decided as "later", not open questions. Move an item into the relevant spec file when it is scheduled.

- **`--single` mode**: one action, then the app closes (like clipboard managers). Ctrl+click / Ctrl+Enter auto-pastes into the previously focused window (copy, close, simulated Ctrl+V). The clipboard must survive the app exiting on Wayland.
- **Folders UI** (scheduled last, after search syntax; grill before planning): sidebar tree, folder-scoped search, creating and moving folders and items from the UI (including editing the folder of an existing item). Decided so far: a collapsible sidebar opened by the Folders header button ([gallery.md](gallery.md#header)), taking the full width on narrow windows; clicking a tree node filters the gallery by it; with the sidebar closed, the selected folder is shown.
- **Aliases**: maybe, if names prove insufficient.
- **Drag and drop**: into the app (import) and out of it (to other apps).
- **Re-encoding** on import and export: e.g. PNG → JPG at maximum compression and slowest speed, to save space locally and on upload.
- **Advanced search** (scheduled after galleries; grill the exact syntax then): v1 likely `tag:`, `name:`, `-` exclude, quoted phrases, later `folder:`/paths; dates, match highlighting and usage ranking stay deferred. A brief syntax cheat sheet/explainer opens from the search box, so the syntax is discoverable.
- **Folder paths in search** (e.g. `memes/cat`): worked out together with proper multi-folder support.
- **Trash** for deletes: a managed trash subfolder or the system trash (undecided).
- **Live folder watching** while the app is open.
- More URL hosts: Giphy, Imgur (answers 403 to plain downloads today), Klipy (timed out in the user's test) and others.
- Bulk editing; richer editor.
- Wider format support.
- Backup, export and sync (out of scope for now; copying the library folder works).
- **Faster URL import:** the Add dialog waits only for the media's metadata (name, link), then opens the editor at once with "Downloading…" in the media area while the file arrives; the name fills in only if the input is still empty.
- **Save by a searched link:** searching a link that no item has yet offers to add the media from it, instead of "No matches".
- **Smarter text paste in forms:** pasted text with no input focused goes to the URL input when it is a link, else to the name.
- **Hidden / NSFW items** (vague idea; grill the user rigorously before planning): a way to leave groups of items out of the default gallery and search results unless the user asks for them. Reveals always reset on start. User's examples: with search syntax, `+nsfw` adds the NSFW items hidden by default; a whole folder or library can be marked NSFW, with `-nsfw` hiding them again. `+`/`-` prefixes are only an idea, not a decision. Likely tied to **Advanced search** and the **Folders UI**.
- **Packaging** (backlog: bring back only when the user asks): AUR / AppImage / Flatpak first, Android later. The MVP is for personal use; the user builds the binary and shares it by hand.
- **Icons with a proper design** (from the user): pencil (Edit), video placeholder, Back. Text labels and the "?" placeholder stay until then.
- **Move a missing gallery**: point a gallery whose folder is gone ([galleries.md](galleries.md#missing-galleries)) at its new location.
- **Open in file manager** for a gallery in the switcher.
- More settings (beyond [settings.md](settings.md) v1) when needed.
