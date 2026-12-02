# Technical decisions

Agent-made technical and architectural choices; the user may override any of them. Entry format: what was chosen, why, what was rejected. Newest first. Split into `docs/decisions/<topic>.md` when this file grows.

## 2026-12-02: background service (feat-029 to feat-034)

Full design, rejected options and per-item logs: [background-service/DESIGN.md](background-service/DESIGN.md). In short:

- **One owner process per user** holds the `App` for its whole life and calls `eframe::run_native` again for each window (eframe keeps its event loop for that). Launches find it through a Unix socket in `$XDG_RUNTIME_DIR/mdp` guarded by a lock file (std `File::try_lock`); one JSON line per request and reply. Without `XDG_RUNTIME_DIR` mdp runs alone as before (and doesn't listen for integrations). Rejected: a separate daemon plus GUI client (the window's state would die with it), hiding the window (unsupported on Wayland), D-Bus activation.
- **Idle exit** after 15 minutes with the window closed, unless something is open or mdp owns the clipboard (arboard `SetExtLinux::wait()` per copy).
- **Local endpoint** (feat-032): `tiny_http` on `127.0.0.1:47281`, only while Settings → Integrations → Browser integration is on; `POST /v1/has`, `POST /v1/save`, JSON in and out; the path sets the request's `op`, so a body can't turn a lookup into a launch or a quit. Every request needs `Authorization: Bearer <key>` (compared in constant time) and a `Host` of `127.0.0.1:<port>` or `localhost:<port>` (blocks DNS rebinding); no CORS headers, so web pages can't read replies. Statuses: 200 with a `Reply`, 400 bad JSON, 401 key, 403 Host, 404 anything else; bodies over 64 KiB are cut off. A thread per request waits for the app's reply on the same channel as launches, so the idle timer counts endpoint requests too. The owner keeps the listener in step with the setting every frame (and after each request while the window is closed); a failed bind is shown in Settings and retried only after switching off and on. Rejected: a hand-written HTTP parser (security-sensitive), always listening, an async server such as hyper or axum (a runtime for two routes; the app's threads are blocking).
- **Key:** 32 bytes from `/dev/urandom` as hex, in the device config (`integration_key`), created the first time the switch goes on and kept when it goes off; New key replaces it and the running endpoint refuses the old one at once. `config.json` is written with mode 0600 (set when the temporary file is created, before the rename), since it holds the key.
- **On-demand start** (feat-033): the switch writes `~/.config/systemd/user/mdp.socket` (`ListenStream=%t/mdp/control.sock` and `127.0.0.1:47281`, `SocketMode=0600`, `WantedBy=sockets.target`), `mdp.service` (`ExecStart="<exe>" --service`) and `~/.local/share/applications/mdp-link.desktop` (`NoDisplay`, `MimeType=x-scheme-handler/mdp;`, `Exec="<exe>" --link %u`), then `systemctl --user daemon-reload`, `enable mdp.socket` (not `--now`: the running mdp holds the paths) and `xdg-mime default`. Off: `disable --now`, remove the files, `daemon-reload`; the `mimeapps.list` entry stays (xdg-mime can't unset; it points at a removed file and does nothing). The owner (`service::Integration::sync`) runs these when it sees the switch change, so the tests that drive `App` never touch systemd; `systemd::Install` takes the folders and a command runner, so its test uses temp folders and records the commands. An mdp started by systemd takes fds 3 and up (`LISTEN_PID`/`LISTEN_FDS`), told apart by address family (a Unix socket is the control socket, TCP the endpoint) and duplicated close-on-exec; the control socket's file stays systemd's. An mdp that exits with the integration installed and on runs `systemctl --user start mdp.socket` after releasing the paths (a no-op when systemd started it). Rejected: `FileDescriptorName=` (one name per socket unit, not per `ListenStream`), two socket units (more files for the same result), `libc` for `fcntl` (std's `try_clone` already sets close-on-exec).
- **Tenor userscript** (feat-034, `integrations/tenor/`): Violentmonkey, `GM_xmlhttpRequest` to the endpoint (not bound by CORS). The name and original file come from a same-origin fetch of the item page at click time (`h1`, `itemprop=contentUrl`), because the grid's `img alt` is a generated caption, not the title. Rejected: the alt caption, the slug, the page's embedded results JSON (misses infinite-scroll results), rewriting Tenor's media variant letters.
- **Shared userscript library** (2026-12-02, `integrations/shared/mdp.js`): settings, endpoint calls, hover button and reply labels; a site script supplies only `itemAt` and an optional `describe` to `mdp.integrate`. Loaded with `@require` from raw.githubusercontent.com pinned to a commit, so a shared change can't break installed scripts. Rejected: `file://` requires (Violentmonkey refuses local files); `@require` of `master` (unpinned); a build step concatenating the library into each script (extra tooling for one shared file); serving it from mdp's endpoint (ties mdp to its clients).
- **`mdp://` links** (`service::link`): `mdp --link <uri>` parses `open`/`save` (form-encoded query, `+` is a space, empty values count as missing, unknown keys ignored, a trailing `/` after the host accepted) into the same `Request` a launch or the endpoint sends; a link that starts mdp is handled as if it had reached a running one.

## 2026-12-01: search syntax (feat-025)

- **Parser** (`mdp_core::search::parse`): a hand-written scan, no parser crate. Each term is an optional `-`/`~`, an optional keyword (`tag:`, `name:`, `url:`, `ext:`, `type:`), then a value up to whitespace, or up to the closing quote when a quote starts the value. The keyword and the quoted value are kept apart, so `"tag:x"` stays text. Terms become a `Field` (plain, phrase, name, tag, any tag, url, any url, url start, ext, type) and a `Mode` (must, not, any).
- **Matching:** positive terms reuse the fuzzy name match; `-` terms and filters use `matches_exactly` (tag equality, name substring, URL substring or start, extension, kind), so an exclude never uses typos. The `~` group adds its best score. Scores: name matches doubled as before, a quoted phrase as much as an exact name word, tags and URL starts 1, other filters 0, so filters keep newest-first order.
- **Item data:** lowercase name, words, extension (`jpeg` read as `jpg`) and kind (`media::kind`, by extension) are computed once per item per query in `Item::new`; `Target` is unchanged.
- **Cheat sheet:** `header::cheat_sheet`, a `pixel::modal` with an egui `Grid` of examples; `App::help` holds it open (Close is focused on the first frame). Header shortcuts and Ctrl+V are ignored while it is open.
- **Rejected:** a parser crate (`nom`, `pest`) for a grammar this small; keeping `-` fuzzy (`-cat` would hide `car`).

## 2026-12-01: galleries (feat-024)

- **Gallery list in the device config** (`Config::galleries`: path and name, `Config::last`). The name is copied from the library settings so the list can show galleries whose folder is missing; opening a gallery refreshes the copy (the name may change on another device).
- **Library settings** in `.me-dio-picker/settings.json`, next to the index, saved with the shared atomic write.
- **Paths** are stored canonical (`config::folder_path`), so the same folder picked twice, or given to `--gallery` by another spelling, matches.
- **No default folder** any more (`library::default_dir` removed), and `Library::open` no longer creates the folder: a missing one is `NotFound`, shown as "Folder not found".
- **`--gallery` and import errors are checked in `main`** before the window opens (spec: they exit without one); a plain `mdp` leaves a damaged config to the app's message.
- **Switcher** is an egui `Popup` hung from the ▼ button (closes on Esc and outside clicks). egui already moves focus with the arrow keys; the `×` buttons are as tall as their row so Up/Down move between rows rather than onto them.
- **Folder picker** (`rfd::pick_folder`) runs on a thread like the file picker. The tests stand in for it with `App::add_gallery_folder` (doc-hidden), the same function the picker result goes through.
- **`App::new` takes the gallery to open** (`--gallery`, or the tests' library); a folder not in the list joins it in memory without being saved, so tests need no config file.

## 2026-11-30: settings (feat-023)

- **Format: JSON**, `~/.config/mdp/config.json` (`directories::ProjectDirs`), with `serde(default)` so missing fields take defaults and older files load. JSON because `serde_json` is already used for the index. Rejected: TOML (one more dependency for two values; reconsider if users hand-edit the file a lot).
- **Damaged file:** defaults for this run plus a message in the gallery; the file is only overwritten when the user changes a setting. Out-of-range widths are clamped on load.
- **Saving:** after every change, atomically (`index::write_atomic`, shared with the index).
- **Library settings** (`.me-dio-picker/`) wait for feat-024: the gallery name is their only content.
- **`App::view`** is an enum (gallery, editor, settings) instead of `Option<Editor>`; imports wait for the gallery view. `allow_http` is passed into `import::download`/`from_clipboard` rather than read from a global.
- **`pixel::checkbox`**: the box is a 16-point stepped square, inverted on hover and focus like buttons, with a filled square inside when ticked.

## 2026-11-30: code structure before settings and galleries (feat-027)

- **`Library` owns the folder and its items** (`mdp_core::library`). Saving, adding, deleting and the duplicate check are its methods and update the items in memory as well as on disk. Before, each call took `(root, items, i)` separately, the root lived in `App` and the items in `Gallery`, and `App` copied saved items back into the gallery by hand. Switching galleries (feat-024) now means replacing one value. Rejected: stable item ids instead of indices; indices work, and adding or deleting already restarts previews. Revisit when folders can move items.
- **Gallery split** into `gallery/mod.rs` (state, input), `card.rs` (drawing) and `layout.rs` (geometry, unit-tested), so each fits on a few screens.
- **Shared helpers in `pixel`:** `confirm` (question dialog with the safe choice last and focused; Esc picks it), `placeholder`, `cursor_to_end`. The galleries switcher's "Remove from the list?" will reuse `confirm`.
- **Module map:** [architecture.md](architecture.md), including where the planned features go.

## 2026-11-29: import (feat-010)

- **Staging** (`mdp_core::import`): every source becomes a `Staged` file the editor previews: the user's own file (copied only on Save, by `Library::add`), or a temporary file in the system temp folder (`me-dio-picker/import-<pid>-<n>.<ext>`) for downloads and clipboard images, removed when the `Staged` value is dropped. Imports run on a background thread (`add::Running`), one at a time; the result waits for the library scan and for an open editor to close.
- **Duplicates:** compare file length with library items first and BLAKE3-hash only same-length files, so a normal import hashes at most a few files.
- **HTTP:** `ureq` 3 (blocking, rustls, small) on the import thread, 60 s timeout, neutral `me-dio-picker` user agent, read in 64 KB chunks so Cancel stops it, 100 MB cap (header and stream). The extension comes from `Content-Type`, else the URL. Rejected: `reqwest` (pulls in tokio for one request at a time).
- **Web pages** (replaced the Tenor-only reader on 2026-12-02, feat-029; mdp stays vendor-neutral, see [background-service/DESIGN.md](background-service/DESIGN.md)): any http(s) link without a media extension is fetched as a page; `og:image` is downloaded when it is a GIF, else `og:video`, else `og:image`. The name is the full `og:title`. A link that answers with a media `Content-Type` is saved directly, so extensionless direct media links keep working. `download_as(media, url)` downloads a direct link and stores another as the hosting URL (for integrations). `Library::find_by_url` matches hosting URLs exactly (trimmed). Rejected: site-specific readers (Tenor API needs a key; site changes would break mdp itself).
- **Clipboard:** eframe's `clipboard_shortcuts` is off, because otherwise Ctrl+V only reaches the app as text or pixels, and a copied file without text never arrives. `App::clipboard_keys` turns Ctrl+C/X back into egui's Copy/Cut events, and handles Ctrl+V by reading `Clipboard::read` (arboard: file list, then image plus HTML, then text). It routes the result per view and gives text to inputs as `Event::Paste`. A browser's copied image comes with HTML whose `<img src>` is the original's link; it is downloaded, with the pixels (saved as PNG via `image`) as the fallback. The `clip-…` name uses local time via `chrono` (already in the tree through `nom-exif`).
- **File picker:** `rfd` (the XDG desktop portal on Linux) on the import thread, so the UI keeps drawing. Rejected: `egui_file` or a hand-made picker (worse than the system one).
- **Folder rules** (`edit::folder_error`): `/`-separated segments, each following the name rules; empty, `.` and `..` segments and a leading `/` are rejected; trailing slashes are ignored.

## 2026-11-29: index, tags and the editor (feat-009)

- **Index:** one JSON file, `.me-dio-picker/index.json` inside the library (hidden, so the scan skips it), written atomically (temp file + rename), via `serde_json`. Entries exist only for items with tags or a URL: path relative to the root (`/`-separated), file length, BLAKE3 hash, modification time, tags, URL. Plain files need no entry, so a fresh library writes nothing. A damaged index stops the library from opening instead of being replaced, so tags are never silently lost. Each save reloads, edits and rewrites the file (small even at 20k items).
- **Renames outside the app:** at startup an entry whose path has no file looks for an untagged file with the same length and hash, and follows it. Only files whose length matches such an orphan are hashed, so a normal startup hashes nothing. Unmatched entries become missing items, ordered by their saved modification time.
- **Names** (`mdp_core::edit::name_error`): rejects empty names, control characters and `< > : " / \ | ? *`, a leading dot (hidden files are skipped by the scan), a trailing dot or space, Windows reserved names (`con`, `nul`, `com1`, ... also before a dot), more than 240 bytes, and a clash with another item in the same folder ignoring case. Renaming refuses to overwrite any existing file; if the index write fails, the rename is undone.
- **Search:** query terms are split at whitespace. A term matches by name (its words fuzzily, as before; scores doubled) or by tag (exact, lowercase, score 1), so any name match outranks a tag match. Suggestions reuse the fuzzy word match over tags, ordered by use count.
- **Cards:** 160 points wide, 4-point inset, media then one line each for name and tags (egui `LayoutJob` with `max_rows = 1` and `…`; the tooltip appears when the galley reports `elided`). The card is the accessible button (labelled with the name, plus the folder when repeated). The Edit button is mouse-only (`Sense::CLICK`), and `E` and right-click are the keyboard and context routes, so the grid stays one Tab stop.
- **Icons:** the user's SVGs, copied to `crates/app/assets/icons/` with the fill set to white so they can be tinted. Drawn through `egui_extras`' SVG loader (resvg). Rejected: a hand-written rasterizer for the axis-aligned paths (more code for each new icon shape).
- **Editor:** a view inside `App` (`editor::Editor`), while the `Gallery` stays alive with its query, scroll offset and previews. It has its own `Previews`, decoding at the shown size: native size drawn at a whole-number scale when it fits, otherwise downscaled to fit. Esc, Ctrl+S and the suggestion keys are consumed before the text inputs see them. The dialogs use `egui::Modal`, and the safe button takes focus when one opens. After a delete, the gallery restarts its preview workers, because item indices shift.
- **Rejected:** SQLite (a native dependency and binary file for a few kilobytes of data); one entry per file (startup would hash or write the whole library); tag chips in the search box (query syntax, which the spec keeps out of the MVP).

## 2026-11-28: video tiles (feat-006)

- **Decoding:** spawn the system `ffmpeg` program per preview: first 10 s (`-t`), `fps=30`, `scale=W:H:flags=area`, raw RGBA on stdout, one decoder thread, inheriting the worker's nice 19. Frames enter the existing preview cache like GIF frames, with a 33 ms delay (whole ms, so cached and fresh frames match). A fixed rate keeps one code path; slow clips repeat frames, within the user-approved 10 s x 30 fps cap (about 20 MB per tile at 128 px).
- **Size for the layout:** `nom-exif` reads width and height from MP4/WebM headers during the scan (about 10 µs per file), so tiles have their shape before decoding. Rotation metadata is not read: rotated phone videos show sideways (`-noautorotate`, so at least not stretched). If `nom-exif`'s dependencies (chrono, regex, nom) become a burden, a ~60-line box/EBML reader replaces it.
- **Missing ffmpeg:** `media::ffmpeg_available` checks `PATH`; the gallery shows "Install ffmpeg to play videos" when the library has videos, and tiles fail to "?".
- **Rejected:** linking ffmpeg (`ffmpeg-next`: build ties to the installed ffmpeg version, little gain for whole-clip previews); GStreamer (heavy, plugin packaging); libmpv (player API, renders to GL rather than handing out frames); ffprobe for sizes during the scan (one process per video makes the scan seconds long); Android: will need the platform decoder (MediaCodec) regardless, so no portable decoder is chosen now.

## 2026-11-28: fuzzy search (feat-007)

- **Algorithm** (`mdp_core::search::rank`): query and file name (with extension) split into lowercase words at non-alphanumerics; every query word must match some name word, in any order. Per-word score: exact 8, prefix 6, inside the word 4, prefix with typos 3 minus the edits. Typos are optimal-string-alignment edits (insert, delete, substitute, swap neighbours) against the word's prefixes around the query length; allowed: 0 for 1-2 letters, 1 for 3-5, 2 for 6+ (Meilisearch/Typesense-style thresholds). Item score is the sum; stable sort keeps newest first on ties. Best effort: the user will tune it once the library and tags grow.
- **Crate:** `strsim` for the edit distance (tiny, no dependencies).
- **Gallery:** keeps all items and a `shown` list of item indices; layout and keyboard focus index grid positions, previews, labels and flashes index items, so decoded previews survive a new query. The query is compared each frame and re-filtered on change; the grid scrolls to the top and the Tab stop resets to the best match.
- **Cost:** synthetic worst case (20k names, every one typo-matching) about 24 ms per keystroke in release; non-matching queries about 5 ms. Measured with `cargo run --release -p mdp-core --example scan -- DIR [QUERY]`. If it shows up: pre-split names once, or search off the UI thread.
- **Rejected:** `nucleo` / `fuzzy-matcher` (subsequence matchers for code pickers: no typo tolerance, which the user chose); a search index (overkill at this scale).

## 2026-11-28: copy actions (feat-008)

- **Copy file:** `arboard` (already pulled in by eframe), `Set::file_list`, which on Wayland offers the file as `text/uri-list` through the data-control protocol, like a file manager's copy. Pasting keeps the original file, so GIFs stay animated; image data (`image/png`) would arrive as a still frame. Clipboard data is served by a thread of the app, so it disappears when `mdp` exits. Since feat-031 each copy has its own thread using arboard's `SetExtLinux::wait()`, so mdp knows when it still owns the clipboard and the resident process doesn't exit meanwhile (docs/background-service/DESIGN.md, Concept 9).
- **Seam:** a `mdp_core::clipboard::Clipboard` trait passed into `mdp::App::new`; e2e tests pass a recording fake and never touch the user's real clipboard.
- **Keyboard:** the grid is one Tab stop (roving focus: only the current tile is focusable, others sense clicks only); arrows follow the rule in spec/gallery.md#keyboard (pure `masonry` and `step` functions in `gallery/layout.rs`, unit tested on a tall-beside-short grid); the focused tile locks arrow keys so egui's own focus movement stays out. Enter arrives as egui's keyboard click. The current tile is always laid out, even off-screen, so it keeps focus while scrolling.
- **Shift (URL):** shows "No URL" until hosting URLs exist (they come with the index).
- **Feedback:** "Copied" / "No URL" / "Copy failed" as a real label on the tile for 1 s, so screen readers and tests see it; failures also go to stderr.
- **Rejected:** `wl-clipboard-rs` directly (one more direct dependency for the same thing); offering image bytes as well (receivers may prefer them and lose the animation); spawning `wl-copy` (runtime dependency).

## 2026-11-28: library scan and gallery grid (feat-005)

- **Scan:** `Library::open` creates the folder if missing, then walks it recursively on a background thread (the window shows at once). Supported files by extension; hidden entries (`.name`) are skipped so the app can keep its own data in a hidden folder inside the library later. Image sizes come from file headers (`image::ImageReader::into_dimensions`). 20k files scan in about 38 ms with a warm disk cache (`cargo run --release -p mdp-core --example scan -- DIR`). No index yet: nothing to store until tags and import exist; "date added" is the file modification time for now.
- **Decoding:** the `image` crate (gif, png, jpeg, webp features; pure Rust, no system libraries, works on Android). Animated GIF and WebP decode to composited frames; APNG shows its first frame. Video: see "video tiles".
- **Preview cache:** downscaled frames per tile size, QOI per frame in one file, under the OS cache folder (`~/.cache/me-dio-picker/previews`), keyed by path, mtime, file length and pixel size, with a format version in the file name. Not inside the library, against the "everything inside the library" rule, because previews are derived data that can be rebuilt (about 0.85 MB per GIF would bloat a copied library by GBs). Stale entries are not cleaned up yet (TODO).
- **Pipeline:** 2 decode threads at nice 19; jobs for tiles that scrolled away are skipped; only tiles within half a screen of the viewport hold textures; at most 6 previews are uploaded per frame; the app repaints only when the next animation frame is due. Same numbers as the spike (DECISIONS, GUI stack entry).
- **Layout:** fixed 64-point columns with 6-point gaps (spike values), as many columns as fit. Tiles are labelled for accessibility with the tooltip text, so e2e tests find them by name.
- **Rejected:** decoding with ffmpeg for images too (system dependency for the common case); per-item thumbnails at one fixed size (blurry or wasteful on other zoom levels); storing previews in the library.

## 2026-11-28: workspace layout and verification

- **Chosen:** a Cargo workspace with `crates/core` (`mdp-core`, no UI dependencies) and `crates/app` (`mdp`: library plus binary, so `egui_kittest` tests drive the real `App`). `spikes/` is excluded from the workspace. Gate: `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test`. End-to-end tests use headless `egui_kittest` queries by accessible name.
- **Why:** the core stays reusable for an Android frontend and testable without a window; tests find widgets the way assistive tech does, which also enforces accessibility; no screenshots (user rule).
- **Rejected:** a single crate (couples logic to egui); snapshot/screenshot tests (need image viewing).

## 2026-11-28: GUI stack is egui + eframe (user confirmed)

- **Chosen:** egui with eframe (wgpu renderer), pure Rust. Planned split: a UI-free core crate (library, index, search, media pipeline, preview cache, clipboard) and a thin egui app crate.
- **Why:** the user wants native resource use and Zed-like responsiveness, not a webview. The spike in `spikes/egui-pixel/` (rerun with `spikes/egui-pixel/bench.sh DIR...`) showed, on the user's workstation (16 cores, RX 9070, Hyprland, 240 Hz):
  - the bleps-design-lab pixel look renders exactly on the 2x2 grid with plain painter helpers (Departure Mono, stepped frames, inversion, halo, kbd keys, dotted rules), using `zoom_factor = 2` so 1 point = 1 font-pixel;
  - an animated masonry grid of 200 or 2000 tiles (about 120-160 animating on screen) builds frames in about 0.1 ms and scrolls at a steady 240 fps;
  - with a QOI preview cache and 2 decode threads at nice 19: idle 3-6% of one core, scrolling 10-30%, first-screen load about 200% for about 2 s, RSS 180-250 MB. Without them it peaked at 1400% CPU and 930 MB.
- **Rejected:** Tauri v2 (webview RAM and latency close to Electron), Slint (no animated GIF or video, weak custom drawing), iced (no official Android), gpui (no Android, sparse docs), Makepad (least mature).
- **Risks to watch:** Android text input and soft keyboard (eframe supports Android natively, untested here); GPU memory for decoded frames (300-400 MB in the spike; stream frames from the cache instead of keeping all resident); video still to be proven via ffmpeg.

## 2026-11-28: harness

- **Chosen:** `AGENTS.md` + `docs/feature_list.json` + `docs/progress.md`, all committed; work straight on `master`.
- **Why:** AI-first single-developer repo, no parallel work.
- **Rejected:** survey-frontend's per-task `task-workflow` folders, uncommitted harness with `backup-harness.py`, PR flow.

## Dialogs on whole points

- **Choice:** every dialog is an `egui::Modal` built by `pixel::modal`, which anchors its left-top corner at a whole-point offset computed from the window size and last frame's dialog size.
- **Why:** egui's centred anchor puts the corner at half the free space, which on an odd window size (in pixels, at the 2x zoom) is a half point. The whole-point widgets inside then measure a different size, the centre moves, and the dialog flips between two pixels every frame. `tests/dialog.rs` reproduces it (x alternated 40.5 / 40.0) and guards the fix.
- **Rejected:** a fixed dialog size (the content varies); changing egui's rounding (anchors don't allow it).

## Grid columns fill the window

- **Choice:** `gallery::columns` turns the grid width into a column count (140-point minimum) and a whole-point width; card heights, media rects and arrow-key columns follow that width. A card keeps its preview through resizes: new sizes are requested only after the width has held still for 300 ms (`SETTLE`), the old texture is drawn stretched until the new one arrives, and results carry their requested size (`preview::Loaded::size`) so a late result from an older request is ignored. On a resize, the focused card (if in view) or else the topmost card in view is put back at the same offset from the view's top.
- **Why:** previews are decoded at the shown size; decoding on every frame of a window drag would flood the workers and the disk cache.
- **Rejected:** a fixed set of preview sizes (blurry at most widths); scaling the fixed 160-point layout (text would scale too, against the spec).

## Media stops while the window is unfocused

- **Choice:** the grid and the editor each play media from one `anim::Clock`, which stands still while egui reports the window unfocused (`InputState::focused`) and continues from the same time on focus. While it stands still, no animation redraws are scheduled, so an unfocused window is idle.
- **Why:** every item derives its frame from the shared clock, so stopping the clock pauses everything in place with no per-item state; showing the first frame instead would cost the same and save nothing (all frames stay on the GPU either way; freeing them would mean reloading on every refocus).
- **Rejected:** first frame while unfocused (user preferred pausing in place, same cost); freeing frame textures while unfocused (reload hitch on refocus).

## Type scale

- **Choice:** `theme::XS`..`XL` are font sizes in points (14-22 screen pixels at the 2x zoom), passed to `theme::font(size)`. Text metrics in `pixel.rs` (`line_height`, `text_top`, `icon_top`) are Departure Mono's proportions (550 units per em: ascent 550, descent 150, capitals 400) times the size. Text lines start on whole screen pixels; frames, icons and layout stay on whole points, so line heights round up to whole points. Icons stay 8 points (8x8 pixel art at 2x) and centre on the capitals.
- **Why:** the user found the native 22 px too big for an app and accepted that text leaves the pixel grid (it renders acceptably at any size in egui). `cargo run --example fonts [-- DIR]` (crates/app/examples/fonts.rs) draws every font in a folder at several sizes for comparing fonts.
- **Rejected:** Poxiao Pixel (user preferred Departure Mono); its bitmap-only TTF draws nothing in egui 0.37 (EBDT 1-bit strikes are not rendered; colour bitmaps only); icons scaled with the text (8x8 pixel art at 1.5x would smear).
