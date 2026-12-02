# Command line

Binary: `mdp` (fallback names `medio`, then `mediopicker`, if `mdp` clashes with an existing package).

| Command | Behaviour |
|---|---|
| `mdp` | Open the app in the gallery view |
| `mdp --quit` | End the running mdp ([integrations.md](integrations.md#background-service)) |
| `mdp --add <file>` | Open the app with the editor for that file as a new item |
| `mdp --add` | Same, but open a file picker first; cancelling opens the gallery |
| `mdp --import-from-clipboard` | Same as `--add`, with the clipboard content as the source (file, image data or URL, as in the Add dialog). Unsupported content shows an error and opens the gallery |

| `mdp --gallery <name or folder> …` | Use that gallery (its name or folder path in this device's list) instead of the last opened one; combines with the commands above. A name several galleries share prints "Several galleries are named <name>; use the folder path"; an unknown one prints "No gallery named <name>"; both exit with an error without opening a window |

`--add` and `--import-from-clipboard` go to the last opened gallery. With no gallery available they print "No gallery available", and with its folder missing "Folder not found: <path>"; both exit with an error without opening a window.

Errors from `--add` (e.g. an unsupported file) show in the gallery's status line. Any other argument prints the usage and exits.

## With mdp already running

mdp runs once per user and keeps running after its window closes ([integrations.md](integrations.md)). A command for a running mdp is handed to it, and the launching process exits:

- `mdp`, or `mdp --gallery <the open gallery>`: show and focus the window, keeping search, scroll and any open editor or dialog exactly as left.
- `mdp --gallery <another gallery>`: focus and switch galleries (switching resets the view, as always).
- `--add [FILE]`, `--import-from-clipboard`: focus and open the editor (or the file picker), as on a fresh start.
- If the command would interrupt an editor, dialog or running import, the window is focused, nothing changes, and the command prints "mdp is busy: finish the open editor first" and exits with an error.
- The errors above (unknown gallery, folder missing, no gallery) still print and exit with an error.

Internal arguments, not for users: `--link <uri>` (the `mdp://` link handler) and `--service` (started by systemd).

Global hotkeys are the user's own window-manager binds that run these commands.
