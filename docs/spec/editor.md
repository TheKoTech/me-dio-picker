# Adding and editing items

## Add dialog

The gallery has an **Add** button. Its dialog offers every import method (accessibility: no method is hidden):

- **File picker**
- **From clipboard**: a file is imported; image data (e.g. copied from a browser) is imported; a URL is downloaded (below); anything else shows an error.
- **URL text input**: the media is downloaded and the URL is kept as the item's hosting URL. MVP hosts: direct media links (`.gif`, `.mp4`, …), Tenor, Discord CDN.

After choosing media, the editor opens for the new item.

## Editor

A full view that replaces the gallery: a text Back button (an icon button later), the media, then the inputs and the Save and Delete buttons.

- The media is scaled to fit the space above the inputs, keeping its shape; smaller media grows by whole steps so pixels stay sharp. It animates and loops like in the grid (videos: muted, first 10 seconds, no controls).
- Inputs: Name (the extension is shown after it, never edited), Folder with the folder icon, Tags with the tag icon, URL.

| Input | New item | Existing item |
|---|---|---|
| Name | Prefilled with the original file name (a timestamp such as `clip-2026-11-28-1530` for clipboard image data) | Editable; saving renames the file |
| Folder (subpath) | Plain text input, no autocomplete. Empty = library root | **Disabled**: moving isn't supported yet |
| Tags | Comma-separated text, cleaned up on save ([library.md](library.md#items)) | Same |
| URL | Text input; `http://` or `https://`, empty = none | Same |

**Tag suggestions:** while typing in Tags, a list under the input suggests existing library tags for the tag being typed (after the last comma): typo-tolerant, most-used first, at most 8, without tags already on the item. Arrows pick one; Enter or Tab accepts the picked one (with nothing picked, Tab moves on as usual); a click accepts too; Esc closes the list.

**Missing file:** the media area shows the "missing image" placeholder and Name is disabled (there is no file to rename); Tags and URL can still be edited, and Delete removes the entry.

Validation is shown inline and keeps what the user typed:

- Name clashes within the folder, or uses forbidden characters → the name is invalid; save is blocked. No automatic suffixes.
- Folder must stay inside the library (no `..`, no absolute path); each segment follows the name character rules.
- A folder that doesn't exist shows a note, not an error: "Folder doesn't exist. Will be created on save."

## Saving and leaving

- Saving happens only through Save or Ctrl+S. After saving, the gallery returns with the edited card focused.
- Leaving with unsaved changes (Esc, Back) asks "Save changes before leaving?" with Save, Discard and Keep editing (focused). Esc on the question means Keep editing.
- The gallery search text and grid position are kept.

## Deleting

The editor has a Delete button. It asks "Delete *name* permanently?" with Delete and Cancel; Cancel has focus, so a stray Enter deletes nothing. After confirming, the file and its index entry are removed permanently (no trash in the MVP).
