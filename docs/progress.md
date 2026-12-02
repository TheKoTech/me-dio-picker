# Progress

Per-feature detail and evidence: [feature_list.json](feature_list.json). Why each choice: [DECISIONS.md](DECISIONS.md). This file holds only the current state and the next step.

## State (2026-12-02)

- feat-001 to feat-024, feat-027: done (harness, spec, egui stack, workspace, gallery grid, video tiles, search, index/tags/editor, adding media, settings, multiple galleries, code prep, small UI fixes).
- In testing with the user: feat-025 search syntax waits for a larger indexed library; expect quick tweaks and additions.
- Confirmed by the user 2026-12-01: feat-015 (dialog flicker), feat-019 (type scale; font demo: `cargo run --example fonts`), feat-028 (editor heading, Add/Update).
- Verification gate passes: fmt, clippy, test (e2e tests in `crates/app/tests/` with shared helpers in `tests/common/`, core tests in `crates/core/tests/`). Test media: `tests/fixtures/` (regenerate with `make.sh`).
- 2026-12-02: spec written for single instance, the background service, the local endpoint, `mdp://` links and the Tenor userscript (DESIGN.md work item 1, docs only).
- 2026-12-02: feat-029 done: generic Open Graph page reader replaces the Tenor code; `download_as`; `Library::find_by_url` (DESIGN.md work item 2). fmt, clippy, test pass.
- 2026-12-02: feat-030 done: `App` answers requests (`handle`: launch, has, save, quit with confirmation; `busy` rule) and survives a new window (`attach`); request types in `service/` (DESIGN.md work item 3). Binary behaviour unchanged. fmt, clippy, test pass.
- 2026-12-02: feat-031 done: one mdp per user (control socket + lock in `$XDG_RUNTIME_DIR/mdp`); the process stays after the window closes and reopens it in the same state; exits after 15 idle minutes; `--quit`; copies outlive the window (DESIGN.md work item 4). fmt, clippy, test pass. Confirmed by the user 2026-12-02.
- 2026-12-02: feat-032 done: local endpoint (`POST /v1/has`, `/v1/save` on `127.0.0.1:47281`, key and Host checks) while Settings → Integrations → Browser integration is on; key with Copy and New key; Quit mdp button (DESIGN.md work item 5). fmt, clippy, test pass. Confirmed by the user 2026-12-02.
- 2026-12-02: feat-033 done: the Browser integration switch installs/removes the systemd user socket and service (on-demand start) and the `mdp://` link handler; `mdp --link`; an mdp started by systemd uses the passed sockets; `config.json` is now 0600 (DESIGN.md work item 6). fmt, clippy, test pass. Confirmed by the user 2026-12-02.
- 2026-12-02: feat-034 done: Tenor userscript `integrations/tenor/tenor.user.js` (hover button: In library / Save…; click opens mdp's editor with the Tenor title as name) and `integrations/README.md` (DESIGN.md work item 7). `node --check` passes. Confirmed by the user 2026-12-02.
- 2026-12-02: feat-025 tweak: `#cat` is short for `tag:cat` in every form (user request). fmt, clippy, test pass. Confirmed by the user 2026-12-02. Flaky under full parallel runs (passed on rerun): `gallery::media_stops_redrawing_while_the_window_is_unfocused`, `one_mdp_per_user::later_launches_hand_their_request_to_the_running_mdp`.
- 2026-12-02: feat-035 done: tag suggestions in the search box for `#`/`tag:` terms (spec: gallery.md#tag-suggestions); suggestions rank starts-with first in the editor too; shared widget `crates/app/src/suggest.rs`. fmt, clippy, test pass. Waits for the user's check.
- Known limits: rotated phone videos play sideways; no URLs on items until imported or edited; the old `~/Pictures/Me Dio Gallery` must be added once by hand (user's choice).
- Workstation: Arch Linux, Hyprland (Wayland), 16 cores, Radeon RX 9070, 240 Hz; Rust 1.97.1; ffmpeg 9.1 and ImageMagick installed.

## Next step

Open work, in the order the user raised it:

1. **Single instance, background service and browser integrations** (feat-029 to feat-034): design approved 2026-12-02, spec in [spec/integrations.md](spec/integrations.md). Done and confirmed by the user 2026-12-02; item 8 (move an existing item to a supplied folder) waits for feat-026. Design: [background-service/DESIGN.md](background-service/DESIGN.md).
2. **Media card UI update** (user request 2026-12-01): see [TODO.md](TODO.md); grill the user before building.
3. **feat-026 Folders UI**: starts with grilling the user ([spec/future.md](spec/future.md), Folders UI).

Backlog that waits for the user: icons (their design), packaging.
