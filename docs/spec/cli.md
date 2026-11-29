# Command line

Binary: `mdp` (fallback names `medio`, then `mediopicker`, if `mdp` clashes with an existing package).

| Command | Behaviour |
|---|---|
| `mdp` | Open the app in the gallery view |
| `mdp --add <file>` | Open the app with the editor for that file as a new item |
| `mdp --add` | Same, but open a file picker first; cancelling opens the gallery |
| `mdp --import-from-clipboard` | Same as `--add`, with the clipboard content as the source (file, image data or URL, as in the Add dialog). Unsupported content shows an error and opens the gallery |

Errors from `--add` (e.g. an unsupported file) show in the gallery's status line. Any other argument prints the usage and exits.

There is no background process. Global hotkeys are the user's own window-manager binds that run these commands.
