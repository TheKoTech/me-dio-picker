# Progress

Per-feature detail and evidence: [feature_list.json](feature_list.json). Why each choice: [DECISIONS.md](DECISIONS.md). This file holds only the current state and the next step.

## State (2026-12-01)

- feat-001 to feat-024, feat-027: done (harness, spec, egui stack, workspace, gallery grid, video tiles, search, index/tags/editor, adding media, settings, multiple galleries, code prep, small UI fixes).
- In testing with the user:
  - feat-025 search syntax: waits for a larger indexed library; expect quick tweaks and additions.
  - feat-028 editor heading and Add/Update labels: not yet seen by the user.
- Done but not yet seen by the user: feat-015 (dialog flicker on resize with a dialog open), feat-019 (type scale; font demo: `cargo run --example fonts`).
- Verification gate passes: fmt, clippy, test (e2e tests in `crates/app/tests/` with shared helpers in `tests/common/`, core tests in `crates/core/tests/`). Test media: `tests/fixtures/` (regenerate with `make.sh`).
- Known limits: rotated phone videos play sideways; no URLs on items until imported or edited; the old `~/Pictures/Me Dio Gallery` must be added once by hand (user's choice).
- Workstation: Arch Linux, Hyprland (Wayland), 16 cores, Radeon RX 9070, 240 Hz; Rust 1.97.1; ffmpeg 9.1 and ImageMagick installed.

## Next step

Open work, in the order the user raised it:

1. **Single-instance mdp and browser import**: resume with [browser-import-handoff.md](browser-import-handoff.md) (first question: does the user accept **Save…** for an unfamiliar URL?).
2. **Media card UI update** (user request 2026-12-01): see [TODO.md](TODO.md); grill the user before building.
3. **feat-026 Folders UI**: starts with grilling the user ([spec/future.md](spec/future.md), Folders UI).

Backlog that waits for the user: icons (their design), packaging.
