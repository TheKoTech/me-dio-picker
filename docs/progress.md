# Progress

## State (2026-11-28)

- feat-001 harness: done.
- feat-002 product spec: done, in `docs/spec/`.
- feat-003 GUI stack: done. egui + eframe confirmed by the user after the `spikes/egui-pixel/` spike; evidence in `docs/DECISIONS.md`. Rerun the benchmark with `spikes/egui-pixel/bench.sh DIR...`.
- Workstation: Arch Linux, Hyprland (Wayland), 16 cores, Radeon RX 9070, 240 Hz; Rust 1.97.1 with clippy and rustfmt; ffmpeg 9.1 installed.
- No real Cargo project yet (only the spike), so there are no verification commands.

## Next step

feat-004: create the Cargo workspace (core crate + egui app crate), define the verification commands in `AGENTS.md`, and port the useful spike parts (pixel widgets, preview cache) properly.
