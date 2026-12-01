# Galleries

Several libraries ("galleries") per device, Obsidian vault model: one open at a time, each fully self-contained ([library.md](library.md#folder)), no interoperability between them.

## Identity

- A gallery is a folder. Its **name** lives in the library settings inside the folder ([settings.md](settings.md)), so it travels with it. It defaults to the folder name; renaming the gallery never renames the folder.
- Names may repeat; the switcher tells galleries apart by their folder path. A name is trimmed and must not be empty; nothing else is checked.
- The device config lists the galleries known on this device and remembers the last one opened, which opens on start.

## First start

There is no default library folder, and the old one (`~/Pictures/Me Dio Gallery`) is not added automatically. With no galleries listed, the app shows, with no header:

- the line "Choose a folder for your gallery";
- one **Choose folder…** button, focused. It opens the system folder picker (which can create a folder too).

Cancelling the picker stays on this screen.

## Adding a gallery

From the first-start screen or "Add gallery…" in the switcher, the user picks a folder with the system folder picker:

0. If the folder is already in this device's list, that gallery opens; nothing else happens.
1. If the folder already has library settings (e.g. indexed on another device and synced here), they are read and the gallery opens.
2. Otherwise a dialog asks for the **Name** (prefilled with the folder name, focused), with Create and Cancel. Enter creates; Esc cancels. Create writes the library settings and opens the gallery; Create is disabled while the name is empty.
3. Either way the gallery is added to this device's list.

An existing index without library settings is kept; only the name is new.

## Header name input

The gallery header ([gallery.md](gallery.md#header)) shows the name as an input group: the text input and a **Save** button.

- Enter in the input or a click on Save saves the new name. Save is disabled while the name is unchanged or empty (after trimming).
- Esc anywhere in the group, or focus leaving the group (input and Save together), resets the name.

## Switcher

The switcher button right of the name (and **Ctrl+O**) opens a popup with everything gallery-related:

- The gallery list: the name (the current one marked "(current)"), then in dim text the path and the item count: `/path/to/gallery · 12 items` (`1 item`). The count is the media files in the folder, counted when the popup opens; a long path is cut so the count stays visible. Click or Enter switches; arrows move through the list.
- Each row has a borderless `×` button: **Remove from the list**. It asks "Remove *name* from the list? Files stay on disk." with Remove and Cancel (Cancel focused). Files are never deleted. Not available for the current gallery.
- **Add gallery…** at the bottom ([Adding a gallery](#adding-a-gallery)).
- Esc closes the popup.
- Ctrl+O works where the switcher is shown, and is ignored while the Add dialog is open.

Switching resets the gallery view: search text, scroll position and focus start fresh. Anything worth keeping across switches will be stored in the library settings.

## Missing galleries

- A listed gallery whose folder is gone (deleted, unmounted drive) stays in the list, dimmed, with "Folder not found". It can't be opened; it can be removed.
- If the last opened gallery is missing on start, the view shows "Folder not found: <path>" under a header with only the switcher and Settings.
- The app never recreates a missing gallery's folder.
