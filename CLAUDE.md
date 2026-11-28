# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Goal

`me-dio-picker` is a desktop app in Rust, modelled on Discord's favourite-GIFs picker. It keeps a local library of GIFs, images and videos that you can search by tag or alias. Clicking, selecting, or dragging an item pastes or copies either the file or its hosting URL (Tenor or similar).

## Status

Pre-code. There is no Cargo project and no chosen GUI stack yet, so there are no build, lint or test commands. The open questions are tracked in [docs/TODO.md](docs/TODO.md). Resolve them with the user (`grilling` skill) instead of assuming answers. Update this file once the stack and commands exist.

## Harness

This is a Bay-synced repository. Builds, cargo, and git run on the workstation through the `workstation` skill/MCP, not on the server copy. `../survey-frontend` is the reference harness. Treat each of its conventions as "maybe the same here": ask the user before adopting or dropping it, never assume. Already decided: `docs/` is committed (not `.docs/`). Present a plan before implementing anything.
