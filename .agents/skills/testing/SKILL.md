---
name: testing
description: When and how to write, name and review tests in me-dio-picker (Rust). Use before deciding whether a change needs tests, and when writing, reviewing or debugging unit, integration or e2e tests.
---

# Testing

Adapted from the shared `unit-testing-standards` skill (JS/TS). Its core principles carry over; its codestyle does not. Maintain this skill in the repo as the stack and test tooling settle.

## Core

Tests catch regressions and keep the codebase stable as it grows. The best tests give the most value: a test covering more real behaviour protects more. Fragile tests fail on refactors that don't change behaviour and waste time. Trivial tests cover almost nothing. Every test costs time to write, run and maintain.

**Don't write trivial or low-value tests.** A couple of simple branches or a plain operation need no test. Large features with many branches, or complex logic likely to regress on change, do. In this GUI app that usually means integration or e2e tests, not unit tests.

## Rules

These rules *usually* raise test value. If following one lowers it or makes no difference, ignore it. Read only the files relevant to the task (relative to this skill's directory):

- `what-to-test.md`: deciding whether and what to cover, choosing test level, reviewing coverage
- `naming.md`: naming tests and grouping modules
- `fixtures.md`: building test data (the Rust equivalent of mock factories)
- `integration.md`: writing integration and e2e tests

## Tooling

- Run tests with `cargo test --workspace` through `workstation.exec`.
- End-to-end UI tests live in `crates/app/tests/` and drive the real `mdp::App` through `egui_kittest` (`Harness::new_eframe`). Find widgets the way a screen reader would: by accessible name (`get_by_label`) or role, never by internal state. Give widgets accessible names (`Response::accessible_name`) as you build them.
- Never use screenshot or snapshot tests that need someone to look at images (see AGENTS.md).
- Unit tests sit next to the code in `#[cfg(test)] mod tests`.
- Check that a new test can fail: break the rule it protects once and watch it fail.
