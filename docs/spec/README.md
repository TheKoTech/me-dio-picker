# Product spec

Product and UX behaviour decided by the user. This index holds scope and the rules that apply everywhere; each area has its own file. Open questions live in [../TODO.md](../TODO.md) until settled.

| Area | File |
|---|---|
| Library folder, items, names, scanning | [library.md](library.md) |
| Gallery grid, search, copy actions, keyboard | [gallery.md](gallery.md) |
| Adding items, editor, deleting | [editor.md](editor.md) |
| Command line | [cli.md](cli.md) |
| Deferred features (post-MVP) | [future.md](future.md) |

## Scope

- **MVP = v0.1.0, Linux only**: Wayland, tested on Hyprland (the user's setup).
- **Future targets**: Android (next), then Windows, macOS and iOS as low priority. Prefer a stack that can reach all of them, but never trade Linux/Android UX or UI quality for the low-priority ones.
- **Licence**: GPL-3.0-or-later. The user's goal: every fork stays open source. The repo is public.
- **Interactions with other apps** (e.g. importing Discord favourites) are out of scope, probably for good.

## General UI rules

- **Never lose user input.** Anything the user typed or chose survives navigation, dialogs, toggles and hiding. Example: gallery search text survives opening an item's editor and closing it.
- **Web-like accessibility, native freedom where web standards don't apply.** Tab moves focus, arrows move within the grid, Enter activates the focused control, Esc closes the topmost dialog or overlay. Every action can be done from the keyboard and every action has a visible UI path (no keyboard-only or hidden-gesture-only features).
- The app is a normal window and stays open until the user closes it.
- **Visual style is provisional** until the user delivers a design. Until then the agent improvises styling freely (pixel theme from the spike as the base); don't spend effort polishing or unifying it.
