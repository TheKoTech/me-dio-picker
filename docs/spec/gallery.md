# Gallery

The default view, shown when the app opens.

## Header

```
[Folders] [Gallery name ][Save] [▼] ......... [Settings]
[Search                                 ] [?] [Add]
[grid                                               ]
```

- Row 1: the Folders sidebar button, the gallery name input group ([galleries.md](galleries.md#header-name-input)), the switcher button, a spacer, the Settings button ([settings.md](settings.md)). Row 2: search, `?` (search syntax cheat sheet) and Add.
- All are text buttons until the user's icon design exists. The switcher reads "▼" (the font has no "▾").
- A gallery name too long for the row is cut with "…".
- Settings opens the settings view ([settings.md](settings.md)).
- Controls whose feature isn't built yet (Folders) are shown disabled and dimmed with a "Not yet" tooltip.
- Tab order: name input, Save, switcher, Settings, search, ?, Add, grid (Folders joins first once it works). The search box is still focused at start.

## Layout

- Masonry grid of cards. Columns fill the window: as many as fit at the minimum column width (setting, default 140 points = 280 screen pixels, [settings.md](settings.md)) or wider, widened to share the row (whole points, so up to a few points may be left at the right). A window narrower than 140 points shows one column as wide as the window. The 6-point gap, the card inset and the text size stay fixed.
- While the window is resized, cards move and resize live; media stretches its current preview and turns sharp shortly after the size stops changing. After a resize, the focused card (if it was in view) stays where it was in the view; otherwise the card at the top of the view does.
- Each card shows the media (keeping its aspect ratio, filling the card width, no cropping), the name under it on one line, then the tags on one dim line after the tag icon (no tag line when there are none). Name and tags are cut off with `…`.
- A dim border surrounds each card; it turns fully coloured on hover and keyboard focus. Like the web's `:focus-visible`, focus only looks like this after keyboard use: a card focused by a click (or on returning from the editor, however it was opened or closed) keeps focus without looking hovered.
- Order: newest first (by date added; until import exists, the file's modification time).
- When names repeat (ignoring case), the card shows the folder in dim text in front of the name (`memes/ cat`).
- A tooltip with the full name, folder and tags appears on hover or focus only when the card cuts something off.
- Every visible item animates while the window has focus. When it loses focus (even if still visible), all media in the grid and the editor stops on its current frame, with no badge; on focus it continues from that frame. Preview decoding goes on meanwhile; short feedback such as "Copied" still fades.
- Every visible item animates. Videos play muted on a loop; the grid loops at most their first 10 seconds, at up to 30 fps (copying always copies the whole file).
- Video tiles look like image tiles (no badge). Unplayable videos show the "?" placeholder; when the library has videos and ffmpeg is not installed, a line under the search box says "Install ffmpeg to play videos". A designed video icon comes later (see [future.md](future.md)).
- Virtualized scrolling is mandatory (frame drops with ~200 rendered GIFs are real, especially on mobile).
- Missing files show a "missing image" placeholder (see [library.md](library.md#scanning)).
- No folder sidebar in the MVP.

## Search

- The search box is focused when the app starts.
- Search covers names, tags, links and extensions across the whole library. Plain words work as below; the [syntax](#search-syntax) adds filters.
- Names match fuzzily (below). Tags match strictly: a search word matches a tag only when it equals the whole tag, ignoring case (`funny` finds the tag `funny`; `fun` and `funy` don't). Tags have no spaces, so `cat_dance meme` means both tags.
- The file name includes its extension, so `gif` finds every GIF.
- Typo-tolerant, like a website search rather than a code-file picker: `cta` finds `cat`. Case is ignored.
- Every typed word must match the name or a tag, in any order: `.gif cat` finds GIFs with "cat" in the name.
- Results are sorted best match first; a name match ranks above a tag match; equally good matches stay newest first.
- The grid updates as you type. A new query scrolls the grid to the top and makes the best match the grid's Tab stop. No results shows "No matches".
- Enter in the search box does nothing.
- An empty search shows every item.
- Ctrl+V anywhere in the gallery: text goes into the search box, a file or image is imported ([editor.md](editor.md#pasting-ctrlv)).
- A search word starting with `http://` or `https://` filters by hosting URL: it matches items whose URL starts with it, ignoring case. `https://tenor.com` shows Tenor items; `https://` shows every item with a link.

### Search syntax

| Form | Meaning |
|---|---|
| `cat` | Plain word, as above: fuzzy on the name (with extension), exact on a tag. |
| `"py da"` | Exact substring of the file name with its extension (`happy dance.gif`), ignoring case. Folders, tags and links are not searched. |
| `tag:cat`, `#cat` | One of the item's tags equals `cat`, ignoring case (not `cat_dance`). `#` is short for `tag:` in every form (`#*`, `-#cat`, `~#cat`). |
| `tag:*` | The item has at least one tag. |
| `name:cat` | Fuzzy match on the name only; tags are ignored. |
| `url:tenor.com` | The link contains the text, ignoring case. |
| `url:*` | The item has a link. |
| `https://…` | The link starts with the text (above). |
| `ext:gif` | The whole extension equals the text, ignoring case: `ext:c` finds `.c` files, not `.cpp`. A leading dot is fine (`ext:.gif`); `jpg` and `jpeg` are the same extension. |
| `type:image`, `type:video` | Image or video file (a GIF is an image). |
| `-term` | Hides the items the term matches. Never typo-tolerant: plain `-cat` hides items with the tag `cat` or with `cat` inside the name. Works with every form: `-tag:*` shows untagged items, `-https://` items without a link, `-"x"` names without `x`. |
| `~term` | All `~` terms of the query form one group: an item must match at least one of them. Works with every form: `~ext:gif ~ext:mp4 tag:cat` finds cat GIFs and MP4s. |

- Every term without `~` must match. No OR keyword, no parentheses, one `~` group per query.
- Quotes work inside every form and always mean exact text: `name:"py da"` equals `"py da"`, `-"happy dance"` hides names containing it.
- Keywords ignore case (`TAG:cat`). Full keywords only; the one short form is `#` for `tag:`. `*` works only as `tag:*` and `url:*`.
- Broken syntax is never an error and shows no message:
  - an unclosed quote runs to the end of the text;
  - an empty keyword is ignored, so `tag: cat` is the plain word `cat`;
  - unknown keywords (`re:zero`), `+word`, `folder:` and `~-x` are searched as plain text (`+` and `folder:` are kept free for [future.md](future.md));
  - a known keyword with an unknown value (`type:gifs`, `ext:txt` with no such files) finds nothing.
- A `?` text button sits between the search box and Add (Tab: search, ?, Add). It opens a cheat sheet dialog: one row per form above with an example, text only (examples are not clickable). Esc or Close returns to the gallery with the search box focused and its text kept.

### Tag suggestions

- When the term at the cursor is a tag term (`#m`, `tag:m`, also after `-` or `~`: `-#m`, `~tag:m`), a list under the search box suggests library tags for it: up to 8, tags starting with the text first, then other matches (inside a tag, typos); most-used first among equals. `#m` → `meme`, `mine`, then `homework`. Plain words and other keywords get no list.
- Tags already in the query's other tag terms are left out.
- Keys as in the editor ([editor.md](editor.md)): arrows pick; Enter or Tab accepts the picked one (with nothing picked, Tab moves on as usual); a click accepts; Esc closes the list until the text changes.
- Accepting replaces only the tag text of the term at the cursor, keeping its prefix (`-#m x` → `-#meme x`), adds a space after it unless one follows, and leaves the cursor after that space with the search box focused.
- The grid keeps filtering by the exact text: a half-typed `#m` filters by the tag `m` until a suggestion is accepted.

## Actions

| Input | Action |
|---|---|
| Click / Enter | Copy the **file** to the clipboard |
| Shift+click / Shift+Enter | Copy the **hosting URL**; unavailable when the item has none |
| "Edit" text button in the media's top-right corner (visible on hover/focus), right-click, `E` | Open the editor ([editor.md](editor.md)) |

- Clicking anywhere on the card except the Edit button copies.
- After a copy, the media briefly shows "Copied" (or an error, such as "No URL" or "File missing") in place. No separate toast in the MVP.
- No auto-paste in the MVP (it comes with `--single` mode, see [future.md](future.md)).

## Keyboard

Tab moves between the search box, the `?` button, the Add button and the grid. Arrows move between tiles, one tile per press:

- Up/down: the next tile in the same column.
- Left/right follow a remembered horizontal line: the vertical centre of the tile where the last up/down move, click or Tab landed. They go to the tile in the next column that crosses the line, else the nearest one. Sideways moves keep the line, so going back and forth stays in place (like an editor remembering the column when moving through short lines).
- Examples: in rows `1 2 3 / 4 2 5 / 6 2 7` (2 is tall), left of 2 is 4 and right of 2 is 5. A tall tile 1 beside short tiles 2-6: right from 1 goes to 4, left from any of 2-6 goes to 1, and 5 → left → right returns to 5.

`h` `j` `k` `l` work exactly like ← ↓ ↑ → in the grid (with or without modifiers, as the arrows do); in text inputs and dialogs they are plain letters.

Ctrl+N anywhere in the gallery opens the Add dialog, like the Add button.

Enter / Shift+Enter / `E` act on the focused tile. Esc closes the topmost dialog. Returning from the editor keeps the search text and the grid position.
