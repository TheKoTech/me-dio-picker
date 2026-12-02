# Adding and editing items

## Add dialog

The gallery has an **Add** text button right of the search box and the `?` button (Tab: search, ?, Add, grid). Its dialog offers every import method (accessibility: no method is hidden); the URL input is focused when it opens, so a link can be typed or pasted at once; Esc closes it:

- **Choose file…**: the system file picker, one file, filtered to supported formats with an "All files" choice. An unsupported file shows "Unsupported format".
- **From clipboard**: a file is imported; image data (e.g. copied from a browser) is imported; a link is downloaded (below); anything else shows an error.
- **URL input + Download**: the media is downloaded and the URL is kept as the item's hosting URL. MVP hosts: direct media links (`.gif`, `.mp4`, …), web pages (any link without a media extension: mdp reads the page's Open Graph tags and downloads `og:image` when it is a GIF, else `og:video`, else `og:image`; GIFs are preferred because they play inline when pasted into chats; no site is special-cased), Discord CDN links (stored as given although they expire; the file is downloaded, so nothing is lost).
  - Only `https://` links are downloaded ("Only https:// links can be downloaded"); the "Allow http:// downloads" setting lifts this ([settings.md](settings.md)).
  - While downloading, the dialog shows "Downloading…" with Cancel. Failures show inline and keep the typed URL. Files over 100 MB are refused.

Importing **copies** the file; the original stays. Nothing is written to the library until Save in the editor.

**Prefilled name:** the file name; a web page's full `og:title` (unless an integration supplies a name, [integrations.md](integrations.md#save)); the link's last path segment. A page's tags are not copied.

**Clipboard image data:** when the copy came with the image's link (browsers' "Copy image"), the original is downloaded from it like a URL, which keeps GIFs animated. Otherwise the pixels are saved as PNG, named after the link when there is one, else `clip-2026-11-28-1530`.

**Already in the library** (same content): the import is skipped and that item's editor opens with the note "Already in the library".

After choosing media, the editor opens for the new item.

## Pasting (Ctrl+V)

| Where | File or image data | Text |
|---|---|---|
| Gallery (search box focused or not) | Import it, as From clipboard | Into the search box (it takes focus if needed; the text is added at the end) |
| Add dialog | Same as From clipboard | Into the focused input only |
| Editor | Nothing (it could replace what is being edited) | Into the focused input only |

## Editor

A full view that replaces the gallery: a text Back button (an icon button once the user's icon design exists, see [future.md](future.md)), the media, then a heading (**Add media** for a new item, **Edit media** for an existing one; the "Already in the library" note sits beside it), the inputs and the submit and Delete buttons. The submit button says **Add** for a new item and **Update** for an existing one; the leave question keeps "Save".

- The media is scaled to fit the space above the inputs, keeping its shape; smaller media grows by whole steps so pixels stay sharp. It animates and loops like in the grid (videos: muted, first 10 seconds, no controls).
- Inputs: Name (the extension is shown after it, never edited), Folder with the folder icon, Tags with the tag icon, URL.

| Input | New item | Existing item |
|---|---|---|
| Name | Prefilled with the original file name (a timestamp such as `clip-2026-11-28-1530` for clipboard image data) | Editable; saving renames the file |
| Folder (subpath) | Plain text input, no autocomplete. Empty = library root | **Disabled**: moving isn't supported yet |
| Tags | Comma-separated text, cleaned up on save ([library.md](library.md#items)) | Same |
| URL | Text input; `http://` or `https://`, empty = none | Same |

**Tag suggestions:** while typing in Tags, a list under the input suggests existing library tags for the tag being typed (after the last comma): typo-tolerant, tags starting with the text first (then inside a tag, then typos), most-used first among equals, at most 8, without tags already on the item. Arrows pick one; Enter or Tab accepts the picked one (with nothing picked, Tab moves on as usual); a click accepts too; Esc closes the list.

**Missing file:** the media area shows the "missing image" placeholder and Name is disabled (there is no file to rename); Tags and URL can still be edited, and Delete removes the entry.

Validation is shown inline and keeps what the user typed:

- Name clashes within the folder, or uses forbidden characters → the name is invalid; save is blocked. No automatic suffixes.
- Folder must stay inside the library (no `..`, no absolute path); each segment follows the name character rules.
- A folder that doesn't exist shows a note, not an error: "Folder doesn't exist. Will be created on save."

## Saving and leaving

- Saving happens only through Save, Ctrl+S, or Enter in any input (like a web form; blocked while an input is invalid; with a tag suggestion picked, Enter accepts it instead). After saving, the gallery returns with the edited card focused. A new item appears at the top of the grid (newest first) and is focused if the search shows it; the search text is kept.
- A new item's editor has no Delete button. Leaving it (Esc, Back) always asks "Discard this new item?" with Discard and Keep editing (focused), even without changes.
- Leaving with unsaved changes (Esc, Back) asks "Save changes before leaving?" with Save, Discard and Keep editing (focused). Esc on the question means Keep editing.
- The gallery search text and grid position are kept.

## Deleting

The editor has a Delete button. It asks "Delete *name* permanently?" with Delete and Cancel; Cancel has focus, so a stray Enter deletes nothing. After confirming, the file and its index entry are removed permanently (no trash in the MVP).
