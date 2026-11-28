# TODO — things to figure out

## Product / spec
- [ ] Target platforms: Linux (X11 and/or Wayland, which compositors), Windows, macOS
- [ ] Supported media: GIF, PNG/JPG, WebP (incl. animated), APNG, MP4, WebM, others?
- [ ] Library storage: copy files into a managed folder vs reference them in place; dedupe by content hash?
- [ ] Item metadata: tags, aliases, source/hosting URL(s), favourite flag, usage count / last used, date added
- [ ] Tags vs aliases: what is the difference (aliases = exact names you type, tags = categories?)
- [ ] Query: plain substring, fuzzy, or tag syntax (AND / OR / NOT)? Ranking (recency, frequency)?
- [ ] Import paths: drag in, paste a URL, paste from clipboard, file picker, watched folder, bulk import
- [ ] Import existing Discord favourite GIFs? (They're stored in Discord user settings, so check whether that's feasible or allowed)
- [ ] URL handling: turn a Tenor/Giphy/Imgur/Discord-CDN page URL into the media file; keep both URLs; API keys needed?
- [ ] Output actions, and which is the default for click, other modifiers, and drag:
  - [ ] copy the file to the clipboard (raw image data vs file URI list; animated GIFs only stay animated as a file)
  - [ ] copy the hosting URL
  - [ ] drag out to other apps (Discord, browser, file manager)
  - [ ] auto-paste into the previously focused window (simulated Ctrl+V)
- [ ] Invocation UX: global hotkey, tray icon, popup near the cursor, close after pick, always running in the background?
- [ ] Grid UX: animated previews always, on hover only, or static thumbnails; how videos preview
- [ ] Scale target: how many items (hundreds vs tens of thousands), which drives caching and virtualization
- [ ] Editing UX: add/edit tags and aliases, delete, bulk edit
- [ ] Backup / export / sync across machines (out of scope for v1?)
- [ ] App name / branding, licence

## Tech research
- [ ] GUI stack: compare gpui, egui+eframe, egui+custom wgpu, iced, slint, and Tauri/Dioxus (a webview plays GIF/video natively). Criteria:
  - [ ] animated GIF/WebP and video playback in a grid
  - [ ] virtualized grid performance with many animated items
  - [ ] drag & drop in (files, URLs from a browser)
  - [ ] drag & drop out (an OS drag source, which winit/eframe lacks; check the `drag` crate or native code)
  - [ ] text input / IME quality, keyboard navigation
  - [ ] borderless popup window, positioning at the cursor (limited on Wayland), always-on-top
  - [ ] maturity, docs, platform support, binary size, compile times
- [ ] Clipboard: arboard vs clipboard-rs vs wl-clipboard-rs; image vs `text/uri-list` / CF_HDROP / NSPasteboard file URLs
- [ ] Global hotkey: `global-hotkey` crate; Wayland requires the XDG GlobalShortcuts portal
- [ ] Tray: `tray-icon` (+ menu), Linux StatusNotifier support
- [ ] Auto-paste: `enigo` or similar; Wayland restrictions (portal RemoteDesktop / wtype / ydotool)
- [ ] Media decoding: `image` / `gif` crates for animation; video via ffmpeg (ffmpeg-next / CLI), GStreamer, or libmpv, considering licensing and bundling
- [ ] Thumbnail / preview cache: format, size, where it's stored, when it's regenerated
- [ ] Storage: SQLite (rusqlite/sqlx, FTS5 for tags/aliases) vs redb/sled vs a plain JSON/TOML index
- [ ] HTTP + URL resolution: reqwest; Tenor/Giphy APIs vs og:video / oEmbed scraping
- [ ] Hashing for dedupe: blake3; perceptual hash for near-duplicates (needed?)
- [ ] App dirs: `directories` crate; single-instance lock (hotkey pressed while already running)
- [ ] Packaging: cargo-dist, AppImage/Flatpak/deb, MSI, dmg; autostart on login

## Harness / project setup
- [ ] Verification gate commands (expected `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo build`, `cargo test`), once the stack is chosen
- [ ] How the agent sees the running GUI: `grim` screenshots on the workstation, `run` skill, headless UI tests (egui_kittest or similar)
- [ ] Rust code-style rules (clippy/rustfmt config, or a project skill if defaults aren't enough)
- [ ] Workspace layout: single crate vs workspace (core library / storage / GUI split)
