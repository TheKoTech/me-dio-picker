# Library

## Folder

- One library ("gallery") per install: a self-contained folder, default `~/Pictures/Me Dio Gallery/`. For the MVP the path comes from a config file (or is hardcoded).
- If the folder doesn't exist on startup, it is created silently and the gallery shows that it is empty.
- Everything the app knows (index, tags, URLs, stats) lives **inside** the library folder, so copying or moving the folder moves the whole library.
- The library may contain **subfolders** (Obsidian model: one vault with folders, tags work across all of them). MVP: subfolders are scanned and their items shown, but there is no folder UI yet (see [future.md](future.md)). The code already stores each item's folder and takes a search scope, which is always "All" for now.

## Items

| Field | Rule |
|---|---|
| Name | The file name without its extension. Unique within its folder, ignoring case and extension (`Cat.gif` and `cat.mp4` clash). Characters that are invalid or problematic on any major OS (Windows, macOS, Linux, Android) are rejected, so the library stays portable. The extension is never edited. Spaces around the typed name are trimmed (` cat ` saves as `cat.gif`). |
| Folder | The subpath relative to the library root. Empty means the root. Spaces around the typed folder are trimmed. |
| Tags | Free-form categories, many per item, used for search. Entered comma-separated; saved trimmed, lowercase, without repeats or empty ones, and with spaces inside a tag turned into `_` (`Cat, Happy Dance ,cat,,` → `cat, happy_dance`). |
| Hosting URL | Optional, one per item (e.g. the Tenor page it came from). Must start with `http://` or `https://`; only `https://` links are downloaded ([editor.md](editor.md#add-dialog)). |
| Date added | Set on import. |
| Usage stats | Optional in the MVP (times used, last used). |

There are no aliases in the MVP. When names repeat across folders, the tile tooltip shows the folder as well.

## Formats (MVP)

GIF, PNG, JPG, WebP (including animated), MP4, WebM. Wider support later; the wider the better.

## Scanning

- The library is scanned recursively at startup. The folder is the source of truth.
- A file added by hand (e.g. via a file manager) appears as a new item with no tags.
- A file renamed or moved outside the app keeps its tags and URL: it is recognised by its content.
- An indexed item whose file has gone **keeps its entry** (tags, URL) and shows a "missing image" placeholder. It can still be edited or deleted.
- Importing a file that is already in the library (same content) is skipped.
- Scale: design for 10–20k items (expected: hundreds now, a few thousand eventually).
