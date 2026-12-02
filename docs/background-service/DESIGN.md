# Background service, single instance and links: Design

## Status

Level: done (items 1-7; item 8 deferred)
Checkpoints: facts (user waived concept and file plan on 2026-12-02: "carry on unless blockers or a change of plans")
Approved: facts 2026-12-02
Next action: none. User confirmed items 4-7 by hand on 2026-12-02. Item 8 waits for folder moves (feat-026).

## Decisions

- 2026-12-02: one design covers single instance, the background service and `mdp://` links, because all three need the same owner process. Supersedes the earlier browser-import handoff notes, folded into Facts and deleted in work item 1.
- 2026-12-02 (round 1, user): scope and order: single instance → resident service → `mdp://` links + local endpoint → minimal Tenor userscript; other sites later.
- 2026-12-02: mdp keeps running after the window closes; `mdp` reopens the window in the same state. Started on demand (systemd socket activation on Arch). Shuts down after a period of inactivity (user: "15 minutes or 1h"; details in round 2).
- 2026-12-02: no tray icon; stop with `mdp --quit` and a Settings button.
- 2026-12-02: `mdp://` links only open the GUI (gallery, pre-filled editor); nothing writes without the user confirming in the editor. **Headless save is dropped for now** (user wants to design it safely later; extension point).
- 2026-12-02: endpoint key shown in a new Settings **Integrations** section with Copy.
- 2026-12-02: supplied tags replace the item's tags; an empty list clears them; omitted keeps them. The Tenor script never sends tags (Tenor tags are unmoderated); the argument exists for sites with curated tags.
- 2026-12-02: a folder supplied for an existing item is ignored today; moving it is a later work item.
- 2026-12-02: a second launch focuses the window; plain/same-gallery keeps the view; a request that would interrupt an editor, dialog or import prints "mdp is busy: finish the open editor first" and exits with an error.
- 2026-12-02 (rounds 2-4, user): mdp stays vendor-neutral (now a rule in AGENTS.md); only integrations know sites. If a site changes, only its integration needs a fix.
- 2026-12-02: "has" matches by link only (exact `url`), returns all matching items (name, folder, tags, gallery); the integration decides what to show. No content/hash lookup now (would go in the same place later). Rejected: hashing the page's copy (variants differ across sites, renders, DPI); cache-only fetch (`only-if-cached` is same-origin only, media hosts are cross-origin); JS-side hashing (extra site download per hover); Tenor media ids (vendor-specific). "Similar images" (perceptual matching) goes to spec/future.md.
- 2026-12-02: "save" carries `url`, optional `media` (direct file link), `name`, `tags`, `folder`, `gallery`. Known link: open that item's editor with the proposed changes, no download. Otherwise download through the existing Add path (with its duplicate check) and open the editor. The integration never uploads bytes.
- 2026-12-02: the Tenor-specific page reader in `import.rs` becomes a generic one: any page link uses `og:video`/`og:image` and `og:title`.
- 2026-12-02: idle shutdown fixed at 15 minutes after the window closes and the last request; not while unsaved input is open or mdp owns the clipboard.
- 2026-12-02: two links: `mdp://open?gallery=…`, `mdp://save?url=…&media=…&name=…&folder=…&gallery=…` (same as the endpoint's save, no reply).
- 2026-12-02: endpoint requests return a machine-readable result; the integration decides what to render.
- 2026-12-02: "save" answers at once (`opened`, `busy`, `error`); the integration learns the outcome through the next "has". Rejected: holding the request until the editor closes (more moving parts, not needed).
- 2026-12-02: Settings → Integrations: "Browser integration" switch (off by default) installs/removes the systemd user units and the `mdp://` `.desktop` handler; shows the address and key (Copy, New key).
- 2026-12-02: userscripts in `integrations/<site>/`, shared code (button styles, web components) in `integrations/shared/`. Browser target: releases from 2024 on.
- 2026-12-02 (item 7): Tenor's img `alt` is a generated caption ("a close up of a white cat 's face…"), not the title, so the userscript's name comes from the item page's `h1` ("Cat Blink GIF" → "Cat Blink"), read with one same-origin fetch of the permalink at click time; the same fetch gives the original file (`itemprop=contentUrl`, the `…AAAC/….gif` that `og:image` names). The button also covers the GIF on its own item page. Rejected: the alt caption (not a name), the slug (title and tags run together), the page's `#store-cache` JSON (`h1_title`; misses results added by infinite scroll), rewriting the grid image's variant letter (unverified, Tenor-internal).

## Facts

Sources: `crates/app/src/main.rs`, `crates/app/src/app.rs` (`Launch`, `App::new`, `open`, `save_config`), `crates/core/src/import.rs` (`Staged`, `download`, Tenor, `find_duplicate`), `crates/core/src/index.rs`, `crates/core/src/config.rs`, `crates/core/src/edit.rs`, [spec/cli.md](../spec/cli.md), [spec/future.md](../spec/future.md) (`--single`), [TODO.md](../TODO.md), [DECISIONS.md](../DECISIONS.md) (clipboard, import), the earlier browser-import handoff notes; Tenor pages fetched 2026-12-02.

### Current behaviour

- Every `mdp` launch is a separate process with its own window (`main.rs` → `eframe::run_native`). CLI: `--gallery`, `--add [FILE]`, `--import-from-clipboard`; errors print and exit before a window.
- Two windows overwrite each other: `App::save_config` writes the whole `Config` on each change (`app.rs`), and `Library` saves its whole index (`index::save`) from its in-memory copy.
- Clipboard data (copy file) is served by a thread of the process and disappears when `mdp` exits (DECISIONS, "copy file"). Spec [future.md](../spec/future.md) `--single` mode needs it to survive.
- spec/cli.md says "There is no background process"; this design changes that line.
- Duplicate check: byte length, then BLAKE3 of same-length files (`Library::find_duplicate`). The index stores hash only for items with tags or a URL, so untagged files have no stored hash.
- Import resolves a Tenor permalink (`/view/…`) by fetching the page, then the GIF; keeps the permalink as the item URL; no Tenor tags.

### Tenor, as fetched 2026-12-02 (markdown conversion; meta tags not visible)

- Search results: each result is an `<img>` inside a link to its `/view/…-<numeric id>` permalink. The image is a small variant: `media.tenor.com/<base>M/<slug>.gif` (or `.webp`).
- Item page: main GIF `media1.tenor.com/m/<base>d/<slug>.gif` (498×476, 2124 KB in the sample); share link uses `<base>C`. The base id is the same across variants, only the last letter differs.
- So the grid's bytes are not the original's bytes: hashing what the page already shows does not match a saved original. Getting the original's bytes means one download per item (whether the variant letter can be rewritten without fetching the page is unverified).
- The permalink is on every result, so a lookup by URL works for items saved with their permalink.

### Behaviour spec

**Single instance**
- At most one mdp process per user. Any `mdp` launch first hands its command to the running one and exits; if none runs, it becomes the owner. Two simultaneous cold starts end with one owner.
- `mdp` / `mdp --gallery <same gallery>`: show and focus the window, keeping search, scroll and any open editor or dialog exactly as left.
- `mdp --gallery <other>`: focus and switch galleries (switching resets the view, as today).
- `mdp --add [FILE]` / `--import-from-clipboard`: focus and open the editor (or the picker) as today.
- If the command would interrupt an editor, dialog or running import, the window is focused, nothing changes, and the command prints "mdp is busy: finish the open editor first" and exits with an error. Errors that exist today (unknown gallery, folder missing, no gallery) still print and exit.
- Focus is best effort (Wayland may only mark the window urgent).

**Background service**
- Closing the window does not end mdp; the next `mdp` (or `mdp://open`, or an endpoint save) shows the window again in the state it was closed in.
- With the browser integration on, mdp starts on demand when the endpoint is first contacted, with no window.
- mdp exits on its own 15 minutes after the window is closed and the last request arrived, but never while an editor or dialog holds unsaved input or while mdp still owns the clipboard (a copied file stays pasteable until something else is copied).
- `mdp --quit` and a "Quit mdp" button in Settings end it now. Quitting while unsaved input is open asks first in the window (exact wording at the concept level).
- spec/cli.md "There is no background process" is replaced.

**Local endpoint (for integrations)**
- Listens on the loopback interface only. Every request carries the key from Settings → Integrations; without it: refused. Each request gets a machine-readable result; the integration decides what to render.
- `has {url, gallery?}`: the items in that gallery whose saved link equals `url` (each: name, folder, tags, gallery). Never opens or changes the window. Results: `found` (list, possibly several), `not_found`, `error` (message: unknown gallery, folder missing, …).
- `save {url, media?, name?, tags?, folder?, gallery?}`: shows the window. A known link opens that item's editor with the proposed name/tags filled in (folder ignored, see later). Otherwise mdp downloads `media`, or reads the `url` page, through the existing Add path (with its duplicate check) and opens the editor; the stored link is `url`. Results, immediately: `opened`, `busy` (window focused, work kept), `error`. Whether the user then pressed Add is learned by the next `has`.
- Tags: supplied tags replace the item's; an empty list clears; omitted keeps.
- Gallery: name or folder, as `--gallery`; default the open gallery, else the last opened. A save for another gallery switches to it first (busy rules apply).

**`mdp://` links** (no reply to the caller)
- `mdp://open?gallery=…`: as `mdp --gallery …`.
- `mdp://save?url=…&media=…&name=…&folder=…&gallery=…`: as the endpoint's save. Links never write without the editor.

**Settings → Integrations** (new section)
- "Browser integration" switch, off by default: on installs the systemd user socket/service and the `mdp://` desktop handler and enables them; off removes them.
- The endpoint address, and the key with Copy and New key (a new key makes the old one invalid).

**Generic page reader** (replaces the Tenor-specific code)
- A pasted web page link (no media extension) is read for `og:video`/`og:image` (the GIF preferred, as today for Tenor) and `og:title`; no site names in mdp. The name becomes the full `og:title` unless an integration supplies one.

**Tenor userscript** (`integrations/tenor/`, shared code in `integrations/shared/`, browsers from 2024 on)
- Hover button on each result: asks `has` with the item's permalink; shows "In library" or "Save…". Click sends `save` with the permalink, the original's direct link when known, and a clean name; renders the result (opened / busy / error / mdp not reachable). Never sends tags. Address and key in the script's settings.

### Now and later

Now: everything in the behaviour spec, on Linux (systemd, freedesktop `.desktop`).
Extension points:
- Headless save (write without the editor): user wants a safe design first. Plugs into the endpoint as another operation.
- Lookup by content hash in `has`: same place as the link match.
- Moving an existing item to the supplied folder (needs folder moves, feat-026 territory): work item for later.
- "Similar images" (perceptual matching): spec/future.md.
- Other sites' integrations; Windows/macOS activation and link handlers; Android.
- `--single` mode with auto-paste (spec/future.md) reuses the resident process for the clipboard.

### Open questions

None for this level. Technical choices (single-instance mechanism, transport, port, key storage, how eframe reopens a window) are the agent's, at the concept level.

## Concept

Verified technical facts (2026-12-02, workstation):
- eframe 0.37 keeps a thread-local winit event loop "so we can support closing and opening an eframe window multiple times" (`native/run.rs`, `with_event_loop`); `run_and_return` is on by default. So one process can call `eframe::run_native` again after the window closed.
- Each `run_native` creates a new `egui::Context`; textures from the previous window are invalid in the next one.
- The systemd user manager has `WAYLAND_DISPLAY`, `DISPLAY` and `XDG_CURRENT_DESKTOP=Hyprland`, so a systemd-started mdp can open a window. systemd 262; `xdg-mime` and `update-desktop-database` are installed; `XDG_RUNTIME_DIR=/run/user/1000`.
- arboard 3.7 on Linux has `SetExtLinux::wait()`: the copy call blocks, serving the data, until another app takes the clipboard. That gives "mdp still owns the clipboard" without polling.

Parts:

1. **Owner process** (`service`): exactly one per user. Holds the `App` for its whole life, plus the listeners. Main loop: while the window is open, eframe runs and the App handles requests each frame; when the window closes, `run_native` returns and the loop waits for requests on a channel, with the idle timeout. A request that needs the window calls `run_native` again with the same `App`. Exits on quit or idle.
2. **Single-instance control** (`service::control`): a Unix socket `$XDG_RUNTIME_DIR/mdp/control.sock` plus a lock file `…/mdp/lock` (flock, held by the owner for its life). Launch: try to connect; if that fails, take the lock (then remove a stale socket and bind: you are the owner); if the lock is held, another start is binding, so retry connecting for up to 2 s. One JSON line per request and per reply. The client resolves relative paths and forwards its `XDG_ACTIVATION_TOKEN` for focus. No `XDG_RUNTIME_DIR`: run standalone as today.
3. **Requests** (`service::Request`/`Reply`): one enum for every source: `Launch {gallery, launch, token}` (CLI and `mdp://open`), `Has {url, gallery}`, `Save {url, media, name, tags, folder, gallery}` (endpoint and `mdp://save`), `Quit`. Replies: `Opened`, `Busy`, `Found(items)`, `NotFound`, `Error(msg)`, `Ok`. Listener threads send `(Request, reply sender)` to the main channel and wake the window (`ctx.request_repaint`, through a shared `Mutex<Option<egui::Context>>`).
4. **App as a request handler** (`app`): `App::handle(ctx, Request) -> Reply` with the busy rule (`App::busy()`: editor, Add dialog, running import, folder picker, name form, remove confirmation). `Has` never touches the view: the open gallery answers from memory (waiting for a running scan); another gallery is opened with `Library::open` for the query only. `Save` reuses the Add path: known link (`Library::find_by_url`) → `Editor::new` for that item with a `Proposal` (name, tags) applied; else `Job::Download {media or url, url}` → the existing duplicate check → editor, with the proposal (name, tags, folder) applied. `App::attach(ctx)` is called for each new window: re-applies the theme, drops textures from the old window (gallery previews restart as on `items_shifted`; the editor reloads its preview) and focuses.
5. **HTTP endpoint** (`service::http`): `tiny_http` on `127.0.0.1:47281`, only while the browser integration is on. `POST /v1/has`, `POST /v1/save`, JSON in and out. Every request needs `Authorization: Bearer <key>` and a `Host` of `127.0.0.1:47281` or `localhost:47281` (blocks DNS rebinding). No CORS headers, so page scripts can't read replies and can't send the key without a preflight that fails. The userscript uses `GM_xmlhttpRequest`, which isn't bound by CORS.
6. **Links** (`service::link`): `mdp --link <uri>` parses `mdp://open` / `mdp://save` into a `Request` and sends it like any launch. Registered by a `.desktop` file (`NoDisplay=true`, `MimeType=x-scheme-handler/mdp;`, `Exec=<exe> --link %u`) and `xdg-mime default`.
7. **Activation** (`service::systemd`): with the integration on, `mdp.socket` (`ListenStream=%t/mdp/control.sock` and `ListenStream=127.0.0.1:47281`) and `mdp.service` (`ExecStart=<exe> --service`) in `~/.config/systemd/user`. Owners take the listeners from systemd (`LISTEN_PID`/`LISTEN_FDS`, fds 3 and 4, named by `FileDescriptorName=`) when present, else bind them. Switching on: write the units and the desktop file, `daemon-reload`, `enable mdp.socket` (not `--now`: the running owner already holds the paths); the running owner also starts its own HTTP listener at once. When a self-started owner exits while the integration is on, it runs `systemctl --user start mdp.socket`, so on-demand start works from then on. Switching off: `disable --now mdp.socket`, remove the files, `daemon-reload`, and the owner drops its HTTP listener.
8. **Idle and quit** (`service`): a pure function decides exit: window closed, 15 minutes since max(window closed, last request), not `App::busy()`, not owning the clipboard. `Quit` (from `--quit`): if busy, show the window with "Quit mdp? The open editor's changes are lost." (Quit / Cancel, Cancel focused) and reply `Opened`; else exit. The Settings "Quit mdp" button exits at once (Settings has no unsaved input).
9. **Clipboard ownership** (`mdp_core::clipboard`): `System::copy_file` serves on a thread with `wait()`; an `Arc<AtomicU64>` generation and an "owned" flag let the trait answer `owns_clipboard()`. The fake returns false.
10. **Generic page reader** (`mdp_core::import`): a page link (http(s), no media extension) → `og:image` if it ends in `.gif`, else `og:video`, else `og:image`; the name is the full `og:title`. `download_as(media, url)` downloads `media` and stores `url`.
11. **Settings → Integrations** (`settings`): switch, address, key (Copy, New key), Quit mdp. The config gains `integration: bool` and `integration_key: String` (32 random bytes from `/dev/urandom`, hex; created when first switched on).
12. **Tenor userscript** (`integrations/tenor/tenor.user.js`): delegated `mouseover` on `a[href*="/view/"]` results and the item page's own GIF; button in a shadow root; `has` on hover (debounced, cached per permalink, cache cleared after a click); click → `save` with the permalink and the name and original file read from the item page (`h1` trimmed at " GIF"/" Sticker", `itemprop=contentUrl`; see Decisions, item 7). Address and key via `GM_getValue`, set through `GM_registerMenuCommand` prompts. No `integrations/shared/` yet: with one integration nothing is shared (move code there when the second one arrives).

Requirement map: single instance → 2, 3, 4; window state survives → 1, 4 (`attach`); busy → 4; background service and on-demand start → 1, 7; idle exit → 8, 9; quit → 8, 11; endpoint has/save and replies → 3, 4, 5; tags/folder semantics → 4; links → 6, 7; Integrations section → 11, 7; vendor-neutral import → 10; Tenor button → 12.

Rejected alternatives:
- Separate daemon plus GUI client processes: the GUI's state (search, editor draft) would die with the window, and writes would need a second protocol.
- Hiding the window instead of closing it: winit can't hide windows on Wayland (`set_visible` is unsupported).
- D-Bus activation (zbus): more code, desktop-specific, still needs HTTP for the browser.
- A browser extension with native messaging: needs extension packaging; the user wants userscripts.
- A hand-written HTTP parser: security-sensitive parsing; `tiny_http` is small and blocking, which fits the thread model.
- Always listening on TCP: nothing listens until the user switches the integration on.
- Holding `save` open until the editor closes: the user chose an immediate reply.
- Shared userscript code now: there's only one integration (YAGNI).

## File plan

### File map

| File | Change |
|---|---|
| `AGENTS.md` | Vendor-neutral rule (done). Link to `docs/spec/integrations.md` under Layout. |
| `docs/spec/cli.md` | Single instance, busy, `--quit`, `--link` (internal), `--service` (internal); drop "no background process". |
| `docs/spec/integrations.md` (new) | Endpoint (has/save, JSON, results), links, key, activation, idle exit. Linked from `spec/README.md`. |
| `docs/spec/settings.md` | Integrations section. |
| `docs/spec/editor.md` | Generic page reader replaces Tenor wording. |
| `docs/spec/future.md` | Headless save, hash lookup in has, similar images, moving an existing item to a supplied folder. |
| `docs/DECISIONS.md` | "background service" entry (concept summary, rejected options); import entry: generic reader. |
| `docs/architecture.md`, `docs/TODO.md`, `docs/progress.md`, `docs/feature_list.json` | Upkeep; remove the single-instance and clipboard TODOs; delete `docs/browser-import-handoff.md`. |
| `crates/core/src/import.rs` | Generic page reader; `download_as`; `Library::find_by_url`. |
| `crates/core/src/clipboard.rs` | `owns_clipboard()`; serving thread with `wait()`. |
| `crates/core/src/config.rs` | `integration`, `integration_key`, `new_key()`. |
| `crates/app/src/app.rs` | `App::handle`, `busy`, `attach`, quit confirmation; `App::new` takes `&egui::Context`. |
| `crates/app/src/add.rs` | `Job::Download { media, url }`. |
| `crates/app/src/editor.rs` | `Proposal` applied to a new or existing item's editor; preview reload on attach. |
| `crates/app/src/gallery/mod.rs` | Texture reset on attach (reuse the `items_shifted` path). |
| `crates/app/src/settings.rs` | Integrations section, Quit button. |
| `crates/app/src/service/mod.rs` (new) | `Request`, `Reply`, `Item`, owner main loop, idle rule. |
| `crates/app/src/service/control.rs` (new) | Lock, Unix socket, client/owner handoff, JSON lines. |
| `crates/app/src/service/http.rs` (new) | `tiny_http` endpoint, auth, Host check. |
| `crates/app/src/service/link.rs` (new) | `mdp://` parsing. |
| `crates/app/src/service/systemd.rs` (new) | `LISTEN_FDS`, unit and desktop files, install/uninstall. |
| `crates/app/src/main.rs` | Args (`--quit`, `--link`, `--service`) → `service::run`. |
| `Cargo.toml`, `crates/app/Cargo.toml` | `tiny_http`, `libc` (flock), `serde`/`serde_json` for the app crate. |
| `crates/app/tests/service.rs` (new) | e2e: handoff, has/save over HTTP, busy, idle. |
| `integrations/tenor/tenor.user.js`, `integrations/README.md` (new) | Userscript and install notes. |

### Interfaces

```rust
// service/mod.rs
#[derive(Serialize, Deserialize)] #[serde(tag = "op", rename_all = "snake_case")]
pub enum Request {
    Launch { gallery: Option<String>, launch: LaunchArg, token: Option<String> },
    Has { url: String, gallery: Option<String> },
    Save { url: String, media: Option<String>, name: Option<String>,
           tags: Option<Vec<String>>, folder: Option<String>, gallery: Option<String> },
    Quit,
}
#[derive(Serialize, Deserialize)] #[serde(tag = "result", rename_all = "snake_case")]
pub enum Reply { Ok, Opened, Busy, Found { items: Vec<Found> }, NotFound, Error { message: String } }
#[derive(Serialize, Deserialize)]
pub struct Found { pub name: String, pub folder: String, pub tags: Vec<String>, pub gallery: String }
pub fn run(args: Args) -> ExitCode;   // client or owner
pub fn should_exit(state: IdleState) -> bool; // pure, unit-tested

// app.rs
impl App {
    pub fn new(ctx: &egui::Context, gallery, cache_dir, config_path, clipboard, launch) -> Self;
    pub fn attach(&mut self, ctx: &egui::Context);       // new window
    pub fn busy(&self) -> bool;
    pub fn handle(&mut self, ctx: &egui::Context, request: Request) -> Reply;
    pub fn wants_quit(&self) -> bool;
}
// core
impl Library { pub fn find_by_url(&self, url: &str) -> Vec<usize>; }      // exact match
pub fn download_as(media: &str, url: &str, allow_http: bool, cancel: &AtomicBool) -> Result<Staged, String>;
pub trait Clipboard { /* … */ fn owns_clipboard(&self) -> bool { false } }
```

HTTP: `POST /v1/has` body `{"url": "...", "gallery": null}`; `POST /v1/save` body as `Request::Save` without `op`. Reply body: the `Reply` JSON. Status 200 for every `Reply`; 401 without a valid key; 400 bad JSON; 403 bad Host; 404 other paths.

Control socket: one JSON `Request` line → one JSON `Reply` line. The client prints `Busy` as "mdp is busy: finish the open editor first", `Error` as its message; exit code 1 for both, 0 otherwise.

### Code style

Follow the existing crates: `//!` module header linking spec/decision; user-facing errors as plain `String`; background threads report through channels plus `request_repaint`; e2e tests with `egui_kittest` and `tests/common`; follow the `testing` skill. Keep functions small; no new abstraction layers beyond the files above.

### Executor rules

- Read this whole document and AGENTS.md; implement only your work item.
- Load the `workstation` skill: cargo and git run through `workstation.exec` / `workstation.git`, never on the server copy.
- Run the item's checks and the repository's standard checks (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`). Log results in the item, including checks not run and why.
- If the plan is wrong or incomplete, fix the plan, add a Decision and continue; stop and report only if it changes user-visible behaviour from the Facts.
- Never view the user's images or screen.
- Mark the item done and update Status → Next action, `docs/progress.md` and `docs/feature_list.json` (feat-029 to feat-034, one per item 2-7).
- Commit on master after the checks pass (Conventional Commits, English); one commit per item. Never push.

### Work items

#### 1. Docs and spec (done)

Goal: the spec describes the new behaviour before code changes it.
Files: `docs/spec/cli.md`, `docs/spec/integrations.md` (new), `docs/spec/README.md`, `docs/spec/settings.md`, `docs/spec/editor.md`, `docs/spec/future.md`, `docs/TODO.md`, `docs/progress.md`, `docs/feature_list.json` (add feat-029…034, status todo), `AGENTS.md` (link), delete `docs/browser-import-handoff.md` (its content now lives in Facts).
Steps: write the Facts' behaviour spec into the spec files in the existing style; `future.md` gets the extension points.
Checks: links resolve (`grep` each relative link target exists).
Done when: no doc says "There is no background process" or mentions the handoff file.
Log:
- 2026-12-02: new `spec/integrations.md` (one instance, background service, endpoint has/save, links, switch, Tenor userscript), linked from `spec/README.md` (index row; scope exception for browser userscripts; closing the window keeps mdp running) and AGENTS.md Layout. `cli.md`: `--quit`, "With mdp already running" (busy rule), internal `--link`/`--service`; "no background process" removed. `settings.md`: Integrations section. `editor.md`: generic page reader replaces the Tenor wording. `future.md`: headless save, content lookup, similar images, moving to a supplied folder, more integrations; `--single` reuses the resident process. `TODO.md`: single-instance, clipboard-after-exit and Tenor-scraping questions removed (settled here). `progress.md`, `feature_list.json` (feat-029 to feat-034, todo). Deleted `docs/browser-import-handoff.md`; this document's two links to it became plain text so the link check passes.
- Not in item 1's file list, left for item 2: `DECISIONS.md` Tenor import entry and `architecture.md` `import` row still say Tenor.
- Checks: relative link check over `AGENTS.md` and `docs/**/*.md`: 81 links, 0 broken (anchors checked by hand); `grep` for "There is no background process" and "handoff" outside DESIGN.md: no matches. Cargo checks not run: docs only.

#### 2. Vendor-neutral import and link lookup (done) — feat-029

Goal: generic page reader, `download_as`, `Library::find_by_url`.
Files: `crates/core/src/import.rs`, its tests, `docs/DECISIONS.md` (import entry).
Steps: replace `is_tenor_page`/`tenor_gif` with `is_page` (http(s), no media extension) and `page_media` (rule in Concept 10); keep `meta`. Convert the Tenor unit test to a generic page fixture (any `og:` page). `find_by_url`: exact, trimmed compare with `Item::url`.
Checks: unit tests for page_media (gif image preferred; video; plain image; none), find_by_url (0, 1, 2 matches); standard checks.
Done when: `grep -ri tenor crates/` returns nothing but test data, if any.
Log:
- 2026-12-02: `import.rs`: `is_page` + `page_media` replace `is_tenor_page`/`tenor_gif`; `meta` kept. `download` split into `get`, `mime`, `check_scheme` and `save` (the streaming part), shared with the new `download_as(media, url, …)`. `Library::find_by_url` next to `find_duplicate`. Unit tests: `pages_give_their_media_and_title` (GIF image preferred over video, video, plain image, none, missing title, `is_page`), `links_find_every_item_saved_with_them` (0, 1, 2 matches, trimming, exact case), `download_as` https rule added to `plain_http_is_not_downloaded`. Both new tests fail when the GIF preference or the URL compare is broken (checked). `tests/add.rs` header comment updated; DECISIONS "import" entry and architecture `import` row updated.
- Deviation (no user-visible change from Facts): an extensionless link that answers with a media `Content-Type` is saved directly instead of being parsed as a page, so direct media links without an extension keep working as before. Page media links are checked against the https rule too.
- `grep -ri tenor crates/`: only unit-test data, plus the search cheat sheet examples in `crates/app/src/header.rs` (`url:tenor`, `https://tenor.com`), which mirror spec/gallery.md and change no behaviour; left as product text.
- Checks: `cargo fmt --all --check` ok; `cargo clippy --workspace --all-targets -- -D warnings` ok; `cargo test --workspace` ok (17 test binaries, 0 failures).

#### 3. App survives windows and handles requests (done) — feat-030

Goal: `App::new(&Context…)`, `attach`, `busy`, `handle` for `Launch`, `Has`, `Save`, plus the quit confirmation, all testable in-process.
Files: `crates/app/src/app.rs`, `add.rs` (`Job::Download`), `editor.rs` (`Proposal`, preview reload), `gallery/mod.rs`, `crates/app/src/service/mod.rs` (types only, for now), `crates/app/tests/service.rs`.
Steps: move the `Request`/`Reply` types in; implement `handle` per Concept 4; `Launch` reuses the existing `Launch` enum and `switch`; `Has` for another gallery uses `Library::open` + `find_by_url`; `Save` applies the Proposal. Gallery lookup by name/folder reuses `Config::find`.
Checks (e2e with egui_kittest): second `Launch` keeps the typed search; `Launch` with another gallery switches; `Launch{Add}` while the editor is open → `Busy` and the editor's typed text stays; `Has` hit/miss/unknown gallery leaves the query untouched; `Save` with a known link opens that item's editor with the proposed name; `attach` with a new context keeps the query and editor text. Standard checks.
Done when: all pass; the binary still behaves as before (main.rs unchanged except `App::new` signature).
Log:
- 2026-12-02: `service/mod.rs`: `Request`, `Reply`, `Found` (serde, as in Interfaces); `Launch` derives serde. `app.rs`: `App::new(&Context, …)`; `attach` (theme, gallery and editor previews restart, focus); `busy` (editor, Add dialog, import, folder picker, Name dialog, remove confirmation, quit question); `handle` for `Launch` (same gallery: `Opened`, nothing changes; other gallery or an import: `Busy` when busy, else `switch` / `start_import`; today's errors as `Error`), `Has` (open gallery from memory after waiting for its scan, another one via `Library::open`), `Save` (known link → `Editor::new` + `propose`; else `Job::Download` with the proposal carried on `Running` and applied when the editor opens), `Quit` (busy → "Quit mdp? The open editor's changes are lost." Quit/Cancel, else `wants_quit`). `add.rs`: `Job::Download { media, url }` replaces `Job::Url` (the Add dialog sends `media: None`). `editor.rs`: `Proposal`, `propose`, `attach`; `Media::new`. `gallery/mod.rs`: `attach` (new context, `items_shifted`, scrolls back to the last viewport). `main.rs` and the tests: only the `App::new` argument. `serde` added to the app crate now (needed by the types).
- Deviations (no user-visible change from Facts): the quit question is drawn instead of the view (a blank background), because the editor reads Esc/Enter/Ctrl+S before any modal; its state is kept and returns on Cancel. A launch that starts an import while Settings is open returns to the gallery first (Settings holds no unsaved input; the import's editor only opens from the gallery). `handle` focuses the window with `ViewportCommand::Focus` for every non-error reply except `Has`; item 4 adds the token and urgency.
- For item 4: background threads started before a window closed (scan, import, folder picker) still hold the old context, so their result is drawn on the new window's next repaint, not at once. Route their wake-ups through the shared context slot when the owner loop exists.
- Tests: `crates/app/tests/service.rs`: `requests_to_a_running_app_keep_what_the_user_typed` (plain and same-gallery launch keep the search; unknown gallery error; has hit in the open and another gallery, miss, unknown gallery, view untouched; save with a known link opens that item's editor with the proposed name and tags, folder ignored; add/switch/save while the editor is open → busy, typed name kept; moving the app into a new harness window keeps the editor text and the search; nothing saved without Update; launch for another gallery switches) and `quitting_with_an_open_editor_asks_first` (Cancel keeps the editor's text, Quit sets `wants_quit`). Both fail when the editor is dropped from `busy` (checked). Save for an unknown link (download) is not covered: it needs the network; it reuses the Add dialog's download path.
- Checks: `cargo fmt --all --check` ok; `cargo clippy --workspace --all-targets -- -D warnings` ok; `cargo test --workspace` ok (18 test binaries, 0 failures).

#### 4. Single instance, resident owner, idle exit, quit (done) — feat-031

Goal: Concept 1, 2, 8, 9.
Files: `service/mod.rs` (`run`, main loop, `should_exit`), `service/control.rs`, `main.rs` (`--quit`, `--service`), `crates/core/src/clipboard.rs`, `crates/app/Cargo.toml` (libc, serde_json), `tests/service.rs`.
Steps: implement the launch algorithm; owner loop with `run_native` per window and the shared context slot; `Launch` replies are sent after the window shows; Wayland focus: `ViewportCommand::Focus` plus `RequestUserAttention`, using the forwarded activation token where winit allows (best effort; note what works in the Log).
Checks: unit test `should_exit` table; integration test with a temp `XDG_RUNTIME_DIR`: owner side served by a test handler, two clients get replies, stale socket file recovered, concurrent cold starts produce one owner. Standard checks. Manual check for the user (record as not run by the agent): run `mdp` twice, close the window, run `mdp` again (search text kept), `mdp --quit`.
Done when: checks pass; `spec/cli.md` matches.
Log:
- 2026-12-02: `service/control.rs`: `dir` (`$XDG_RUNTIME_DIR/mdp`, 0700), `claim` (connect, else `File::try_lock` on `lock`, remove a stale socket, bind; lock held but no answer: retry for 2 s), `Owner::serve` (a thread per connection, request to the main channel, then wake), `send`; dropping the owner removes the socket before the lock goes. `service/mod.rs`: `Command`, `run` (client or owner), the `Resident` loop (`run_native` per window with a `Window` wrapper that answers requests each frame; window closed: `recv_timeout` every 30 s, then `should_exit`), `start_gallery` (moved from `main.rs` with its test). `main.rs`: `--quit`, `--service` (alone only), exit codes via `ExitCode`. `App::owns_clipboard`; `handle` adds `RequestUserAttention` next to `Focus`. `clipboard.rs`: each copy served on a thread with `wait()` (Linux); `owns_clipboard` from a started/released copy counter pair. No `libc`: std's `File::try_lock` (Rust 1.89+) is the flock.
- Wake-ups (item 3's note): the App is created on a headless `egui::Context` and every window calls `attach`. Each context whose window is gone gets a no-op repaint callback and a repaint *observer* that wakes the context in the shared slot. Not the callback: egui calls it only when the next repaint gets sooner, which on a dead context happens once.
- Requests with the window closed are answered with the last context: `Has`, errors and a quit with nothing open reply at once; everything else opens the window and the reply is sent from its first frame. A failed window (no display) prints "Can't open the window: …" and the owner exits; the waiting launch prints "mdp is exiting".
- Focus: winit 0.30 on Wayland has no `focus_window` (no-op), so an open window only gets `RequestUserAttention` (xdg-activation with its own token; the compositor may mark it urgent). A new window gets the launcher's `XDG_ACTIVATION_TOKEN`: egui-winit 0.37 reads it from the environment at window creation, so the owner sets the variable just before `run_native` (one `unsafe` `set_var`, the same kind of change as egui-winit's own reset). Not checked on the user's desktop (the agent runs no GUI).
- Deviations (no user-visible change from Facts): copy errors that happen after the clipboard opened (inside the serving thread) are printed to stderr instead of the status line, because the copy call returns while the thread serves; failing to open the clipboard still shows in the status line. Copied text (hosting URLs) is served the same way as files, so it also outlives the window. Without `XDG_RUNTIME_DIR` (or off Unix) mdp runs alone and exits with its window, as before. `mdp --quit` with nothing running exits 0 silently. A `--gallery` sent to a running mdp is turned into the listed folder by the launcher when it names one (relative paths keep meaning the launcher's folder), else sent as typed. A launch that connects in the instant the owner exits prints a connection error (no retry).
- Tests: `service::tests::mdp_exits_alone_only_after_a_quiet_while_with_nothing_held` (table); `tests/service.rs` `one_mdp_per_user`: `later_launches_hand_their_request_to_the_running_mdp` (stale socket recovered, two clients get the stand-in owner's replies, the next launch owns after the owner drops) and `simultaneous_first_launches_end_with_one_owner` (8 threads). Both use temp folders, never the user's runtime dir, and both fail without the lock or the stale-socket removal (checked). Smoke run of the binary on the workstation with temp `XDG_*` folders and no display: `--service` owns; a second `--service` exits 0; `--gallery Nope` prints the error, exit 1; `--bogus` prints usage, exit 2; `--quit` exits 0 and the service exits 0, socket removed; `--quit` with none running exits 0; `mdp` without a display: "Can't open the window…", owner exits. The owner loop with a real window is not automated (eframe needs a display).
- Checks: `cargo fmt --all --check` ok; `cargo clippy --workspace --all-targets -- -D warnings` ok; `cargo test --workspace` ok (18 test binaries, 0 failures).
- Manual check for the user (not run by the agent): run `mdp`, type a search, run `mdp` again (window focused or marked urgent, search kept); close the window, run `mdp` (search kept); `mdp --quit` (`pgrep -x mdp` prints nothing). Open an item's editor, type a name, run `mdp --add some.gif` (prints "mdp is busy…", exit 1), then `mdp --quit` (asks "Quit mdp?"). Copy a file in mdp, close the window, paste it elsewhere (still pastes).

#### 5. HTTP endpoint and Integrations settings (done) — feat-032

Goal: Concept 5, 11 (switch without systemd yet: on = the owner listens).
Files: `service/http.rs`, `crates/core/src/config.rs`, `crates/app/src/settings.rs`, `Cargo.toml` (`tiny_http`), `tests/service.rs`, `docs/DECISIONS.md` (background service entry).
Checks: HTTP tests against a real listener on port 0: 401 without/with wrong key, 403 wrong Host, has → found/not_found, save → opened/busy, 404. Settings e2e: switch on creates a key, New key changes it, Copy puts it on the fake clipboard. Standard checks.
Log:
- 2026-12-02: `service/http.rs`: `Endpoint::start(address, key, requests, wake)` (`tiny_http`; a thread per request, the reply comes through the same channel as launches), `set_key`, `port`; dropping it unblocks the server. Checks in order: Host (`127.0.0.1:<port>` or `localhost:<port>`) → 403, `POST /v1/has|save` else 404, Bearer key (constant-time compare; an empty key never matches) → 401, JSON object → 400. The path sets `op`, overriding any `op` in the body, so only `has`/`save` can arrive this way. Error bodies are `{"message": …}`; bodies are read up to 64 KiB. `service/mod.rs`: `Integration` (sender, slot, endpoint, failed flag) synced with `App::integration_key()` at the top of the owner loop and after every window frame: on → listen on `ADDRESS` (or `set_key`), off → drop; a failed bind sets `App::endpoint_failed` ("Can't listen on 127.0.0.1:47281: …", shown in Settings) and isn't retried until the switch goes off and on. `config.rs`: `integration`, `integration_key`, `new_key()`. `settings.rs`: Integrations section (Browser integration checkbox; while on, Address `http://127.0.0.1:47281` and the key with Copy and New key; errors) and a Quit mdp button (`Outcome::Quit` → `App` quits and closes the window). `Settings::show` now takes the clipboard and the endpoint error. DECISIONS "background service" entry; architecture rows.
- Deviations (no user-visible change from Facts): the key is shown in full next to Copy (the spec says the section shows the key). Without `XDG_RUNTIME_DIR` (mdp runs alone, nothing can reach it) the endpoint doesn't listen even with the switch on. The Integrations section doesn't install anything yet (item 6).
- Tests: `tests/service.rs` `endpoint::integrations_reach_the_app_only_with_the_key_and_a_local_host` (real listener on `127.0.0.1:0`, raw HTTP over `TcpStream`, the app answers on the test thread as the window does: 401 without and with a wrong key, 403 for another Host, 404 for another path, 400 for bad JSON, has found / not_found with `localhost` as Host and an `op: quit` in the body ignored, save opened then busy with the editor's name kept, a new key refuses the old one). `tests/settings.rs` `the_browser_integration_key_is_made_once_and_can_be_copied_or_replaced` (off by default with no key; on creates and saves a 64-hex key; Copy puts it on the fake clipboard; New key replaces it; off and on again keeps it; Quit mdp quits). Checked failing with the Host check disabled, with the body's `op` kept, and without key creation. Not automated: the owner's `Integration::sync` with a real window (binding would use the real port 47281, which tests must not touch).
- Checks: `cargo fmt --all --check` ok; `cargo clippy --workspace --all-targets -- -D warnings` ok; `cargo test --workspace` ok (18 test binaries, 0 failures).
- Manual check for the user (not run by the agent): Settings → Integrations → switch Browser integration on; Copy the key; `curl -s -X POST http://127.0.0.1:47281/v1/has -H "Authorization: Bearer <key>" -d '{"url":"<a saved item's link>"}'` prints `{"result":"found",…}`; with a wrong key: HTTP 401; `curl … /v1/save -d '{"url":"<that link>","name":"test"}'` opens that item's editor with the name "test" (`{"result":"opened"}`); New key, then the old key gets 401; switch off, then `curl` can't connect. Quit mdp ends the process (`pgrep -x mdp` prints nothing).

#### 6. systemd activation and mdp:// links (done) — feat-033

Goal: Concept 6, 7.
Files: `service/systemd.rs`, `service/link.rs`, `service/mod.rs`, `main.rs` (`--link`), `settings.rs` (switch installs/uninstalls).
Steps: unit text generated from the current exe path; all `systemctl --user`/`xdg-mime` calls through `std::process::Command`, errors shown in Settings.
Checks: unit tests for link parsing (percent-decoding, unknown host → error) and unit file text; integration test of `LISTEN_FDS` adoption with fds passed by the test (spawn the binary with prepared fds) if feasible, else log why not. Manual check for the user: switch on, quit mdp, run `curl` against `/v1/has` with the key: mdp starts; open `mdp://open` with `xdg-open`.
Log:
- 2026-12-02: `service/link.rs`: `parse` (`mdp://open?gallery=`, `mdp://save?url=&media=&name=&folder=&gallery=`; form-encoded, empty values missing, unknown keys ignored, trailing `/` accepted; no `url` or another action → error). `service/systemd.rs`: `Install` (folders, exe and a command runner injected; `system()` uses `directories::BaseDirs` and `current_exe`): `on` writes `mdp.socket`, `mdp.service`, `mdp-link.desktop` and runs `daemon-reload`, `enable mdp.socket`, `xdg-mime default`; `off` runs `disable --now` (when installed), removes the files, `daemon-reload`; `listen` runs `start mdp.socket`; exe paths quoted for systemd (`%%`, `$$`) and the Desktop Entry spec. `listeners()` takes systemd's fds. `control.rs`: `adopt` (owner with a passed socket, lock taken, socket file left on exit), `SOCKET`. `http.rs`: `Endpoint::start` takes a `TcpListener` (bound by mdp or passed by systemd). `service/mod.rs`: `Command::Link`; `run` adopts passed listeners; `Integration::sync` installs/removes when the switch changes (not at start) and reports failures in Settings; after an owner exits with the integration on and installed, `hand_back` starts the socket unit. `main.rs`: `--link <uri>` (a bad link prints why, exit 2). App: `endpoint_failed`/`endpoint_error` renamed `integration_failed`/`integration_error` (they now carry install errors too). Also fixed: `config.json` written 0600 (`index::write_atomic_mode`).
- Deviations (no user-visible change from Facts): the switch's install runs in the owner's `Integration::sync`, not in `settings.rs` (it already watches the switch, and tests that drive `App` then never touch systemd). Fds are told apart by address family, not `FileDescriptorName=` (one name per socket unit). The link handler file is `mdp-link.desktop`, leaving `me-dio-picker.desktop` free for packaging. Switching off leaves the `x-scheme-handler/mdp` line in `mimeapps.list` (xdg-mime can't remove it; it points at a removed file). A link's `tags` aren't read (the spec's link lists none). Without `XDG_RUNTIME_DIR` nothing is installed either (as the endpoint in item 5).
- Tests: `link::tests` (`links_become_the_requests_they_name`: percent/`+` decoding, empty and unknown keys, trailing slash; `other_links_are_refused`: unknown action, other scheme, save without url, invalid UTF-8); `systemd::tests` (`the_switch_installs_and_removes_the_units_and_the_link_handler`: temp folders, recorded commands, never the real session; `exe_paths_are_quoted_for_systemd_and_desktop_files`); `config` test checks mode 0600. `tests/service.rs` `started_by_systemd::mdp_started_on_demand_answers_on_the_sockets_systemd_passed`: `systemd-socket-activate` (a standalone systemd tool; no user manager involved) listens on a temp control socket and a free port and starts the real binary with `--service` on the first connection, with an emptied environment (temp `HOME`/`XDG_*`, no display or session bus): `has` over HTTP gets `found`, `mdp --quit` reaches it on the passed control socket, it exits 0 and leaves systemd's socket file (checked failing with the socket removed on exit). Skipped with a message where `systemd-socket-activate` is missing. Not automated: `Integration::sync` running `Install` (would need the owner loop with a window), and the real install.
- Smoke run on the workstation with temp `XDG_*` folders and no display: `--link mdp://bogus` → "Not an mdp link…", exit 2; `--link 'mdp://save?name=x'` → "The link has no url…", exit 2; `--link 'mdp://open?gallery=Nope'` cold and with a `--service` running → "No gallery named Nope", exit 1; `--quit` → both exit 0.
- Checks: `cargo fmt --all --check` ok; `cargo clippy --workspace --all-targets -- -D warnings` ok; `cargo test --workspace` ok (18 test binaries, 0 failures).
- Manual check for the user (not run by the agent): Settings → Integrations → switch Browser integration on (no error shown; `systemctl --user is-enabled mdp.socket` prints `enabled`; `xdg-mime query default x-scheme-handler/mdp` prints `mdp-link.desktop`). Quit mdp (`pgrep -x mdp` prints nothing; `systemctl --user is-active mdp.socket` prints `active`). `curl -s -X POST http://127.0.0.1:47281/v1/has -H "Authorization: Bearer <key>" -d '{"url":"x"}'` prints `{"result":"not_found"}` and `pgrep -x mdp` now finds mdp, with no window. Run `mdp`: the window opens in that process. Close it, `xdg-open 'mdp://open'`: the window opens again; `xdg-open 'mdp://save?url=<a saved item's link>&name=test'` opens its editor named "test". Switch off: `systemctl --user is-enabled mdp.socket` fails, `~/.config/systemd/user/mdp.*` and `~/.local/share/applications/mdp-link.desktop` are gone, `curl` can't connect after Quit. `ls -l ~/.config/mdp/config.json` shows `-rw-------`.

#### 7. Tenor userscript (done) — feat-034

Goal: Concept 12.
Files: `integrations/tenor/tenor.user.js`, `integrations/README.md`.
Steps: before writing selectors, fetch a Tenor search page and check the result markup (permalink anchors, image alt text); Violentmonkey grants `GM_xmlhttpRequest`, `GM_getValue`, `GM_setValue`, `GM_registerMenuCommand`; `@connect 127.0.0.1`. Render: In library / Save… / Opened in mdp / mdp busy / mdp not reachable / error text.
Checks: `node --check` on the file. The browser walkthrough is the user's (install, hover, click); record it as not run by the agent.
Log:
- 2026-12-02: `integrations/tenor/tenor.user.js` (Violentmonkey; `@match https://tenor.com/*`; grants `GM_xmlhttpRequest`, `GM_getValue`, `GM_setValue`, `GM_registerMenuCommand`; `@connect 127.0.0.1` and `localhost`). One delegated `mouseover`; after 150 ms of hover the item gets a button (shadow root, top-left, shown by a `:hover > .mdp-host` rule) and `has` is asked once per permalink (errors aren't cached, so starting mdp is noticed on the next hover). Click: same-origin fetch of the permalink → `h1` name and `itemprop=contentUrl` (else `og:image`); on failure the save carries the link alone and mdp reads the page. The save's result stays 3 s, then the next hover asks `has` again. Labels: In library / Save… / Opened in mdp / mdp busy / mdp not reachable / "mdp refused the key: set it in the script menu" / mdp's error message. Menu: Set mdp key, Set mdp address (default `http://127.0.0.1:47281`). Mouse and pointer events on the button stop there, so Tenor's own click (open the result) doesn't fire. `integrations/README.md`: install and use.
- Markup verified 2026-12-02 against the user's saved item page (`docs/sample-tenor-page-for-integration-script.html`, gitignored, not copied) and fresh fetches of `https://tenor.com/search/cat-gifs`, the same item page and a sticker page (`curl` on the agent's server, kept outside the repository). Search: 50 `figure.UniversalGifListItem` results, 49 with an `a[href="/view/…"]` (relative) around an `img` (`div.Gif`/`div.Meme` > `picture` > `img`, or `div.Sticker` > `img`); the 50th is a GIF-maker card (`/gif-maker`, skipped). Item page: related GIFs use absolute `https://tenor.com/view/…` links in the same figures; the main GIF is `#single-gif-container .Gif img`, permalink in `.single-view-container meta[itemprop="url"]`, `h1` "Cat Blink GIF", `itemprop=contentUrl` = `og:image` = `media1.tenor.com/m/…AAAC/cat-blink.gif`. Sticker page: `h1` "Cat Cry Sticker", contentUrl a `.gif`. In both page kinds `img alt` is a caption (see Decisions). Not verified: markup after client-side navigation (the script re-reads the permalink on every hover) and non-English locale paths (`/xx/view/…` links are matched; their permalink differs from the English one, so `has` only finds items saved from the same form).
- Checks: `node --check integrations/tenor/tenor.user.js` ok (node 24.19.0, workstation). Cargo checks not run: no Rust changed. The browser walkthrough was not run by the agent (it never uses the user's browser).
- Manual check for the user (not run by the agent): with Browser integration on, install the script and set the key (integrations/README.md). On `https://tenor.com/search/cat-gifs`, hover a GIF: after a moment "Save…" appears top-left; hover a sticker: same. Click it: the button says "Opened in mdp" and mdp's editor shows that GIF named after its Tenor title (e.g. "Cat Cat Dance"), no tags, Tenor link as URL; the Tenor page doesn't navigate. Press Add, hover the GIF again after 3 s: "In library". Open a GIF's own page: hovering the big GIF shows the button too. With the editor still open, click another GIF's button: "mdp busy". Set a wrong key (script menu): "mdp refused the key…". Quit mdp and switch the integration off: "mdp not reachable".

#### 8. Move an existing item to a supplied folder (later, not now)

Waits for folder moves (feat-026). Then: `Save` for a known link with a `folder` proposes the move in the editor.
