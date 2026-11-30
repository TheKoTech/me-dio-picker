# Galleries

Several libraries ("galleries") per device, Obsidian vault model: one open at a time, each fully self-contained ([library.md](library.md#folder)), no interoperability between them.

## Identity

- A gallery is a folder. Its **name** lives in the library settings inside the folder ([settings.md](settings.md)), so it travels with it. It defaults to the folder name; renaming the gallery never renames the folder.
- Names are unique in the device's gallery list (`mdp --gallery <name>` needs that).
- The device config lists the galleries known on this device and remembers the last one opened, which opens on start.

## First start

There is no default library folder. With no galleries listed, the app shows, in place of the gallery:

- the line "Choose a folder for your gallery";
- one **Choose folder…** button, focused. It opens the system folder picker (which can create a folder too).

Cancelling the picker stays on this screen.

## Adding a gallery

From the first-start screen or "Add gallery…" in the switcher, the user picks a folder with the system folder picker:

1. If the folder already has library settings (e.g. indexed on another device and synced here), they are read and the gallery opens.
2. Otherwise a form asks for the **Name** (prefilled with the folder name), with Create and Cancel. Create writes the library settings and opens the gallery.
3. Either way the gallery is added to this device's list.

An existing index without library settings is kept; only the name is new.

## Header name input

The gallery header ([gallery.md](gallery.md#header)) shows the name as an input group: the text input and a **Save** button.

- Enter in the input or a click on Save saves the new name. Save is disabled while the name is unchanged or invalid (empty, or used by another gallery on this device).
- Esc anywhere in the group, or focus leaving the group (input and Save together), resets the name.

## Switcher

The switcher button right of the name (and **Ctrl+O**) opens a popup with everything gallery-related:

- The gallery list: name, path in dim text, the current one marked. Click or Enter switches; arrows move through the list.
- Each row has a borderless `×` button: **Remove from the list**. It asks "Remove *name* from the list? Files stay on disk." with Remove and Cancel (Cancel focused). Files are never deleted. Not available for the current gallery.
- **Add gallery…** at the bottom ([Adding a gallery](#adding-a-gallery)).
- Esc closes the popup.

Switching resets the gallery view: search text, scroll position and focus start fresh. Anything worth keeping across switches will be stored in the library settings.

## Missing galleries

- A listed gallery whose folder is gone (deleted, unmounted drive) stays in the list, dimmed, with "Folder not found". It can't be opened; it can be removed.
- If the last opened gallery is missing on start, the gallery view shows "Folder not found" with the switcher at hand.
- The app never recreates a missing gallery's folder.
