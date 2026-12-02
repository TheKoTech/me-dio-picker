# Browser integrations

Userscripts that let a website talk to a running mdp through its local endpoint ([docs/spec/integrations.md](../docs/spec/integrations.md)). mdp itself knows no sites: when a site changes its pages, only its script here needs a fix.

| Folder | Site | Script |
|---|---|---|
| `tenor/` | tenor.com | [tenor.user.js](tenor/tenor.user.js) |

## Install

Needs a browser released in 2024 or later with [Violentmonkey](https://violentmonkey.github.io/).

1. In mdp: Settings → Integrations → switch **Browser integration** on, then **Copy** the key.
2. Open the script file in Violentmonkey (Dashboard → **+** → Install from URL, or drag the file onto the dashboard) and confirm the install.
3. On the site, open Violentmonkey's menu → the script → **Set mdp key**, and paste the key. **Set mdp address** is only needed if mdp listens elsewhere (default `http://127.0.0.1:47281`).
4. If Violentmonkey asks whether the script may connect to `127.0.0.1`, allow it.

After **New key** in mdp, set the key again.

## Tenor

- Hover a GIF (search results, related GIFs, or the GIF on its own page): a button appears at its top-left corner. **In library** means an item in mdp's open gallery has this GIF's link; **Save…** means none has.
- Click it: mdp opens its editor with the GIF and a name from Tenor's title (no tags: Tenor's are unmoderated). The button then shows **Opened in mdp**, **mdp busy** (finish the open editor first), **mdp not reachable** (mdp isn't running and the integration is off), or the error mdp sent. Nothing is saved until you press Add in mdp; hover the GIF again later to see **In library**.
- The saved link is the GIF's Tenor page (`https://tenor.com/view/…`), which Shift+click in mdp copies.
