# Background service and integrations

How mdp runs as one resident process per user, and how browser integrations (userscripts) and `mdp://` links talk to it. Linux only for now (systemd, freedesktop `.desktop` files). Technical design: [../background-service/DESIGN.md](../background-service/DESIGN.md).

**mdp stays vendor-neutral:** it knows no sites. Site-specific code lives only in an integration (`integrations/<site>/`), so a site change needs only an integration fix.

## One mdp per user

- At most one mdp process runs per user. Every launch (`mdp …`, an `mdp://` link) hands its command to the running one and exits; if none runs, it becomes that process. Two launches at the same moment still end with one.
- What each command does to the running mdp, and when it answers "busy", is in [cli.md](cli.md).
- Focus is best effort: on Wayland the window may only be marked urgent.

## Background service

- Closing the window does not end mdp. The next `mdp`, `mdp://open` link or endpoint save shows the window again in the state it was closed in (search, scroll, open editor or dialog).
- With the browser integration on, mdp starts on demand, without a window, when the endpoint is first contacted.
- mdp exits on its own **15 minutes** after the window was closed and the last request arrived, but never while an editor or dialog holds unsaved input, nor while mdp still owns the clipboard (a copied file stays pasteable until something else is copied).
- `mdp --quit` and the **Quit mdp** button in Settings ([settings.md](settings.md#integrations)) end it at once. `--quit` while unsaved input is open shows the window and asks "Quit mdp? The open editor's changes are lost." with Quit and Cancel (focused).

## Local endpoint

For integrations that need an answer (a link gives none).

- Listens on the loopback interface only, and only while the browser integration is on.
- Every request carries the key from Settings → Integrations; without it, or with an old key, the request is refused.
- Each request gets a machine-readable result; the integration decides what to show.

### has

Arguments: `url`, optional `gallery`. Answers which items in that gallery have exactly this saved link. Never opens or changes the window.

| Result | Meaning |
|---|---|
| `found` | A list of the matching items (possibly several), each with name, folder, tags and gallery |
| `not_found` | No item has this link |
| `error` | A message: unknown gallery, folder missing, … |

Matching is by link only (exact). A file saved under another link is not found.

### save

Arguments: `url` (the item's page link, stored as its hosting URL), optional `media` (a direct link to the file), `name`, `tags`, `folder`, `gallery`. Shows the window.

- **Known link** (an item already has `url`): that item's editor opens with the proposed name and tags filled in; nothing is downloaded. A supplied folder is ignored for now ([future.md](future.md)).
- **New link**: mdp downloads `media`, or reads the `url` page ([editor.md](editor.md#add-dialog)), exactly as the Add dialog does (with its "Already in the library" check), and opens the editor with the proposed name, tags and folder. The stored link is `url`.
- Nothing is written until the user presses Add or Update in the editor.
- **Tags:** supplied tags replace the item's; an empty list clears them; omitted keeps them.

| Result (answered at once) | Meaning |
|---|---|
| `opened` | The editor is open |
| `busy` | An editor, dialog or import is open: the window is focused and nothing changes |
| `error` | A message |

Whether the user then pressed Add is learned by the next `has`.

### Gallery argument

A gallery name or folder, as `--gallery` ([cli.md](cli.md)). Default: the open gallery, else the last opened one. A save for another gallery switches to it first (the busy rule applies).

## `mdp://` links

Links only open the window; they never write without the editor, and give no answer to the caller.

| Link | Behaviour |
|---|---|
| `mdp://open?gallery=…` | As `mdp --gallery …` |
| `mdp://save?url=…&media=…&name=…&folder=…&gallery=…` | As the endpoint's save |

## Browser integration switch

Settings → Integrations ([settings.md](settings.md#integrations)). Off by default. On: mdp installs and enables its systemd user units (on-demand start) and the `mdp://` link handler, and the endpoint starts listening. Off: they are removed and the endpoint stops.

## Tenor userscript

The first integration, in `integrations/tenor/` (Violentmonkey; browsers released from 2024 on).

- Hovering a result (search results, related GIFs) or the GIF on its own page shows a button: it asks `has` with the GIF's permalink and shows **In library** or **Save…**.
- A click sends `save` with the permalink, the original's direct link, and the GIF's Tenor title as the name (without the trailing "GIF"/"Sticker"), then shows the result: Opened in mdp, mdp busy, mdp not reachable, or the error text.
- Install and use: [integrations/README.md](../../integrations/README.md).
- It never sends tags (Tenor's tags are unmoderated). The endpoint address and key are set in the script's settings.
