# Architecture

How the code is laid out and who owns what. Product behaviour: [spec/](spec/README.md); why each choice: [DECISIONS.md](DECISIONS.md).

## Crates

- **`mdp-core`** (`crates/core`): everything that doesn't draw: the library on disk, the index, search, import, media decoding. No egui, so Android can reuse it later.
- **`mdp`** (`crates/app`): the egui app and the `mdp` binary. A library too, so the e2e tests (`crates/app/tests/`) drive the real `App`.

## Core modules

| Module | For |
|---|---|
| `library` | `Library` (an open library: root folder plus items, newest first) and `Item`. Opening scans the folder and attaches what the index knows. Every change to items goes through `Library` methods, so disk and memory stay in step. |
| `index` | The on-disk index (`.me-dio-picker/index.json`): format, load, atomic save, content hashes. |
| `edit` | Input rules (names, folders, tags, URLs) and the `Library` methods `save`, `add`, `delete`, `name_error`. |
| `import` | Getting media ready for the editor (`Staged`): file, clipboard, download (direct links, web pages via Open Graph tags), `download_as`. Also `Library::find_duplicate` and `Library::find_by_url`. |
| `search` | The query syntax (parse into terms), ranking items for the query; tag suggestions. |
| `media` | Supported formats, pixel sizes, frame decoding (ffmpeg for video). |
| `preview` | `Previews`: background decoding at a requested size, with the QOI disk cache. |
| `config` | Device settings (`~/.config/mdp/config.json`) with the gallery list and the last gallery; library settings (`.me-dio-picker/settings.json`: the gallery name); `--gallery` lookup. |
| `clipboard` | The `Clipboard` trait (the tests fake it) and the system clipboard, which serves each copy on a thread until something else is copied (`owns_clipboard`). |

## App modules

| Module | For |
|---|---|
| `main` | Command line → `--gallery` and `Launch`; errors that exit before a window (no gallery, folder missing, unknown name); window options. |
| `app` | `App`: which view shows (`View`: gallery, editor, settings), the settings and their file, the gallery name, the search query, the cheat sheet, Ctrl+V routing, the running import, the status line. Answers requests (`handle`: launch, has, save, quit, with the `busy` rule) and survives a new window (`attach`). |
| `gallery/` | `mod`: grid state, filtering, input. `card`: drawing one card. `layout`: columns, masonry, arrow-key moves (pure geometry, unit-tested). |
| `header` | The two header rows above the grid: Folders, the gallery name input and Save, switcher, Settings; search (with tag suggestions for `#`/`tag:` terms), `?` with the search syntax cheat sheet, and Add. Only the switcher and Settings when the gallery's folder is missing. |
| `galleries` | First-start screen, folder picker thread, the Name dialog for a new gallery, the switcher popup. |
| `settings` | The settings view; edits the `Config` and tells `App` to save it. The Integrations section: browser integration switch, endpoint address, key (Copy, New key), Quit mdp. |
| `editor` | The editor view; returns an `Outcome` each frame. A request's `Proposal` (name, tags, folder) fills its inputs. |
| `suggest` | The tag suggestion list under a text input (keys, drawing), shared by the editor's Tags input and the search box. What to suggest comes from `mdp_core::search`. |
| `add` | The Add dialog and the background import job (`Running`). |
| `service/` | The resident process (docs/spec/integrations.md): `run` (hand the command to the running mdp or become it), the owner loop that opens a window per request and exits when idle, `Request`/`Reply` for `App::handle`. `control.rs`: the per-user lock and control socket. `http.rs`: the local endpoint for integrations (`tiny_http`, key and Host checks), kept listening by the owner while the browser integration is on. `link.rs`: `mdp://` links to requests. `systemd.rs`: the units and link handler the integration switch installs, and the listeners systemd passes on demand. |
| `anim` | Decoded frames as textures, and the clock that stops while the window is unfocused. |
| `pixel` | Pixel widgets and helpers: button, input, row, modal, `confirm`, placeholder, text metrics. |
| `theme` | Colours, font, type scale, zoom (the unit rule). |

## Integrations

`integrations/<site>/`: browser userscripts, the only place that knows sites ([integrations/README.md](../integrations/README.md)). `shared/mdp.js`: the library every site script loads with `@require` (pinned to a commit): settings, endpoint calls, hover button. `tenor/tenor.user.js`: Tenor's item lookup and name. They talk to `service/http.rs` only.

## Ownership and data flow

- `App` owns the library state (`Opening`: no gallery yet, folder missing, scanning, ready with a `Gallery`, or failed), the query, the `Config`, the view (gallery, editor or settings) and the Add dialog. The gallery gets the minimum column width each frame and relayouts when it changes.
- `Gallery` owns the `Library` plus view state: matching items (`shown`), card layout, preview slots, focus.
- The editor borrows the library from the gallery each frame (`gallery.library_mut()`) and saves through it. `App` then tells the gallery what changed: `item_changed(i)` or `items_shifted()`.
- Switching galleries (`App::switch`) drops the `Gallery` and opens the next `Library` like at startup; `config.last` is the open gallery. A missing folder is never recreated (`Library::open` returns `NotFound`).
- Items are identified by their index in `Library::items()`. Adding or deleting shifts the indices, so the gallery restarts its preview decoding.
- Background work (the scan, imports, preview decoding) runs on threads that report through channels and `request_repaint`; the UI polls them each frame. Nothing blocks a frame except the short hashing noted in [TODO.md](TODO.md).
- Each eframe window has its own `egui::Context`: `App::attach` re-applies the theme and restarts gallery and editor previews (old textures are gone) when a window reopens; everything typed lives in `App`, not in egui memory. A `Has` for the open gallery waits for its scan (`poll_scan(ctx, true)`).
- Errors shown to the user are plain `String`s written for the user.

## Where planned features go

- **Folders** (feat-026): `Library` methods for moving items and creating folders; a sidebar module in the app; `search::Target` gains the folder for `folder:`.
