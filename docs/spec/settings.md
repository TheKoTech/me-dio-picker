# Settings

## Where settings live

- **Device settings**: a config file in `~/.config/mdp/` (`config.json`). If it can't be read, the gallery says "Can't read the settings: …", the defaults apply, and the file is left alone until a setting changes. Holds everything about this device: the gallery list and the last opened gallery ([galleries.md](galleries.md)), and the settings below.
- **Library settings**: inside the library folder (`.me-dio-picker/`, next to the index), so they travel with it. Holds the gallery name; anything a gallery ever needs to remember goes here.

## Settings view

- A full view that replaces the gallery, like the editor: a text Back button, then the settings.
- Opened by the **Settings** button in the gallery header ([gallery.md](gallery.md#header)) or **Ctrl+,** (ignored while the Add dialog is open; the editor has no header). Nothing is focused when it opens; Tab goes Back, then the settings. Back or Esc returns to the gallery, with the search box focused and its text kept.
- Changes apply at once; there is no Save button.
- The number input takes digits only (up to 3). While its text is not a number in range, the last valid value stays in use; when the input loses focus it shows that value again.

## Settings (v1)

| Setting | Control | Default |
|---|---|---|
| Minimum column width | Number input in points, 80–400 ([gallery.md](gallery.md#layout)) | 140 |
| Allow `http://` downloads | Checkbox ([editor.md](editor.md#add-dialog)) | Off |

## Integrations

A section below the settings above ([integrations.md](integrations.md)):

- **Browser integration** switch, off by default. On installs and enables the systemd user units (on-demand start) and the `mdp://` link handler, and starts the endpoint; off removes them and stops it. The key is created the first time it is switched on.
- The endpoint address, and the key with **Copy** and **New key** (a new key makes the old one invalid).
- **Quit mdp**: ends mdp at once (Settings holds no unsaved input).

The gallery list and switcher are not in settings; they live in the header ([galleries.md](galleries.md)).
