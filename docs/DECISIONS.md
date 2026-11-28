# Technical decisions

Agent-made technical and architectural choices; the user may override any of them. Entry format: what was chosen, why, what was rejected. Newest first. Split into `docs/decisions/<topic>.md` when this file grows.

## 2026-11-28: harness

- **Chosen:** `AGENTS.md` + `docs/feature_list.json` + `docs/progress.md`, all committed; work straight on `master`.
- **Why:** AI-first single-developer repo, no parallel work.
- **Rejected:** survey-frontend's per-task `task-workflow` folders, uncommitted harness with `backup-harness.py`, PR flow.
