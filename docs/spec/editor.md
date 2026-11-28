# Adding and editing items

## Add dialog

The gallery has an **Add** button. Its dialog offers every import method (accessibility: no method is hidden):

- **File picker**
- **From clipboard**: a file is imported; image data (e.g. copied from a browser) is imported; a URL is downloaded (below); anything else shows an error.
- **URL text input**: the media is downloaded and the URL is kept as the item's hosting URL. MVP hosts: direct media links (`.gif`, `.mp4`, …), Tenor, Discord CDN.

After choosing media, the editor opens for the new item.

## Editor

A clean view with the media and text inputs only:

| Input | New item | Existing item |
|---|---|---|
| Name | Prefilled with the original file name (a timestamp such as `clip-2026-11-28-1530` for clipboard image data) | Editable; saving renames the file |
| Folder (subpath) | Plain text input, no autocomplete. Empty = library root | **Disabled**: moving isn't supported yet |
| Tags | Comma-separated text | Same |
| URL | Text input | Same |

Validation is shown inline and keeps what the user typed:

- Name clashes within the folder, or uses forbidden characters → the name is invalid; save is blocked. No automatic suffixes.
- Folder must stay inside the library (no `..`, no absolute path); each segment follows the name character rules.
- A folder that doesn't exist shows a note, not an error: "Folder doesn't exist. Will be created on save."

## Saving and leaving

- Saving happens only through Save or Ctrl+S.
- Leaving with unsaved changes (Esc, Back) asks before discarding.
- The gallery search text and grid position are kept.

## Deleting

The editor has a Delete button. After a confirmation, the file and its index entry are removed permanently (no trash in the MVP).
