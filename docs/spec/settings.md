# Settings

## Where settings live

- **Device settings**: a config file in `~/.config/mdp/`. Holds everything about this device: the gallery list and the last opened gallery ([galleries.md](galleries.md)), and the settings below.
- **Library settings**: inside the library folder (`.me-dio-picker/`, next to the index), so they travel with it. Holds the gallery name; anything a gallery ever needs to remember goes here.

## Settings view

- A full view that replaces the gallery, like the editor: a text Back button, then the settings.
- Opened by the **Settings** button in the gallery header ([gallery.md](gallery.md#header)) or **Ctrl+,**. Back or Esc returns to the gallery.
- Changes apply at once; there is no Save button.

## Settings (v1)

| Setting | Control | Default |
|---|---|---|
| Minimum column width | Number input in points, 80–400 ([gallery.md](gallery.md#layout)) | 140 |
| Allow `http://` downloads | Checkbox ([editor.md](editor.md#add-dialog)) | Off |

The gallery list and switcher are not in settings; they live in the header ([galleries.md](galleries.md)).
