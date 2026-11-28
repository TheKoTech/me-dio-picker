# Technical decisions

Agent-made technical and architectural choices; the user may override any of them. Entry format: what was chosen, why, what was rejected. Newest first. Split into `docs/decisions/<topic>.md` when this file grows.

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
