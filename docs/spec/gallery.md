# Gallery

The default view, shown when the app opens.

## Layout

- Masonry grid: each item keeps its aspect ratio and fills the column width. No cropping.
- Order: newest first (by date added; until import exists, the file's modification time).
- Tiles show the media only. The name appears in a tooltip on hover or focus (with the folder when the name repeats).
- Every visible item animates. Videos play muted on a loop.
- Virtualized scrolling is mandatory (frame drops with ~200 rendered GIFs are real, especially on mobile).
- Missing files show a "missing image" placeholder (see [library.md](library.md#scanning)).
- No folder sidebar in the MVP.

## Search

- The search box is focused when the app starts.
- MVP: plain fuzzy search over names and tags across the whole library. No query syntax.
- An empty search shows every item.
- Ctrl+V in the search box pastes text only; it never imports.

## Actions

| Input | Action |
|---|---|
| Click / Enter | Copy the **file** to the clipboard |
| Shift+click / Shift+Enter | Copy the **hosting URL**; unavailable when the item has none |
| Edit button on the tile (visible on hover/focus), right-click, `E` | Open the editor ([editor.md](editor.md)); not built yet |

- After a copy, the tile briefly shows "Copied" (or an error) in place. No separate toast in the MVP.
- No auto-paste in the MVP (it comes with `--single` mode, see [future.md](future.md)).

## Keyboard

Tab moves between the search box, the Add button and the grid. Arrows move between tiles, one tile per press: up/down to the next tile in the same column; left/right to the topmost tile in the next column that sits beside the current one (vertically overlapping), else the vertically nearest one. Example: a tall tile beside five short ones — right from the tall tile goes to the top short one, left from any short one goes back to the tall one. Enter / Shift+Enter / `E` act on the focused tile. Esc closes the topmost dialog. Returning from the editor keeps the search text and the grid position.
