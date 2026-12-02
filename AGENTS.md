# me-dio-picker

Rust app (`mdp`), modelled on Discord's favourite-GIFs picker. It keeps a self-contained library folder of GIFs, images and videos, searchable by name and tag. Clicking an item copies the file; Shift+click copies its hosting URL (Tenor or similar). Licence GPL-3.0-or-later.

**Status:** early development. Product spec in [docs/spec/](docs/spec/README.md); stack is egui + eframe ([DECISIONS](docs/DECISIONS.md)); Cargo workspace in `crates/` (see Layout).

This is a Bay-synced repository: load the `workstation` skill. Cargo, builds, tests and Git run on the workstation (Arch Linux, Hyprland/Wayland) through `workstation.exec` / `workstation.git`, never on the server copy.

## Start here

1. `workstation.info`, then `git log --oneline -5`.
2. Read [docs/progress.md](docs/progress.md) (current state, next step) and [docs/feature_list.json](docs/feature_list.json) (feature status and evidence). Work on one feature at a time.
3. Read what the feature touches: [docs/architecture.md](docs/architecture.md) for where code lives, [docs/spec/](docs/spec/README.md) for product behaviour, [docs/DECISIONS.md](docs/DECISIONS.md) for technical choices, [docs/TODO.md](docs/TODO.md) for open questions.

## Who decides

This repository is AI-first. The user is a JS/TS web developer, not a Rust developer.

- **User decides:** product and UX behaviour, and the GUI stack (research it, recommend, wait for confirmation). Resolve gaps with the `grilling` skill; never fill product gaps by assumption.
- **Agent decides:** everything else technical and architectural. Record each choice in `docs/DECISIONS.md` (choice, why, rejected options) so the user can override it later. No plan approval needed for technical work.

## Working rules

- Investigate first. Reuse existing source, then installed dependencies, then what the OS/environment provides.
- Fix what you stumble on, even outside the current feature: bugs, unused code, refactors and simplifications. Mention them in the summary.
- **Never view the user's local images or screen.** No screenshots, and no reading or viewing of image or video files on the workstation (personal folders, test runs, app output), unless the user explicitly allows it in this file. Using the user's media as test input for code (decoding, benchmarks) is fine. Judge visual results by metrics, or ask the user to look.
- **Never lose user input.** State the user typed or chose survives navigation, dialogs, toggles and hiding. Example: text in the gallery search stays after opening an item's editor and closing it.
- **mdp stays vendor-neutral.** No site-specific behaviour in `crates/` (no special cases for Tenor, Klipy, Discord…); rely on web standards (Open Graph tags, direct media links). Site-specific code lives only in `integrations/<site>/`, so a site change needs only an integration fix.
- First make it work, then make it right. Quick tools are fine (save a useful benchmark or experiment as a reproducible script, like `spikes/egui-pixel/bench.sh`); refactor them once they prove useful.
- Tests: decide when they are worth it, following the project `testing` skill. Prefer integration/e2e tests over trivial unit tests.

## Verification

Run through `workstation.exec` from the repository root, in this order, and fix failures before claiming done:

1. `cargo fmt --all --check`
2. `cargo clippy --workspace --all-targets -- -D warnings`
3. `cargo test --workspace` (includes the egui_kittest end-to-end tests in `crates/app/tests/`)

`cargo clippy` already compiles everything, so there is no separate build step. Record the checks that ran, and their results, in `docs/feature_list.json` `evidence`. `spikes/` is outside the workspace and not part of the gate.

## Layout

Module map, ownership and where planned features go: [docs/architecture.md](docs/architecture.md).

- Background service, local endpoint, `mdp://` links: spec [docs/spec/integrations.md](docs/spec/integrations.md), design and work items [docs/background-service/DESIGN.md](docs/background-service/DESIGN.md). Site userscripts go in `integrations/<site>/`.
- `crates/core` (`mdp-core`): UI-free logic: library folder, index, search, media pipeline.
- `crates/app` (`mdp`): the egui app and the `mdp` binary; `src/theme.rs` holds the pixel theme and its unit rule; `assets/` holds the font and the user's icons (white SVGs, tinted when drawn).
- `tests/fixtures/`: shared test media and the script that generates it.
- `spikes/`: throwaway experiments, kept for reference and benchmarks.

## Git

Work directly on `master`. When a feature passes verification, commit without asking, using English Conventional Commits (`feat: …`, `fix: …`, `chore: …`). Never push; the user pushes.

## Harness and docs upkeep

The goal: at any point an agent can find what each part of the app is for, quickly, without reading one giant file.

- `docs/TODO.md` holds only open questions. When one is settled, move it to `DECISIONS.md` (technical) or `spec/` (product).
- Split a doc into a folder when it grows past a few screens or mixes topics, as `docs/spec/` already is (an index `README.md` + one file per area). Update links here.
- Each Rust module starts with a `//!` comment saying what it is for and linking to its spec or decision. Code says what; docs say why.
- Keep this file short: routing and invariants only.

## End of session

Update `docs/progress.md` (state, verification results, exact next step) and `docs/feature_list.json`, and commit if checks pass. `~/.agents/projects/me-dio-picker/HANDOFF.md` only points here. If a Bay hook blocks edits or sync fails, follow the `workstation` skill's recovery procedure.
