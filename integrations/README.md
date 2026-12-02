# Browser integrations

Userscripts that let a website talk to a running mdp through its local endpoint ([docs/spec/integrations.md](../docs/spec/integrations.md)). mdp itself knows no sites: when a site changes its pages, only its script here needs a fix.

| Folder | Site | Script |
|---|---|---|
| `tenor/` | tenor.com | [tenor.user.js](tenor/tenor.user.js) |

[shared/mdp.js](shared/mdp.js) holds what every site script shares: key and address settings, the endpoint calls, the hover button and its labels. Site scripts load it with `@require`.

## Install

Needs a browser released in 2024 or later with [Violentmonkey](https://violentmonkey.github.io/).

1. In mdp: Settings → Integrations → switch **Browser integration** on, then **Copy** the key.
2. Open the script file in Violentmonkey (Dashboard → **+** → Install from URL, or drag the file onto the dashboard) and confirm the install. Violentmonkey downloads the shared library from GitHub with it.
3. On the site, open Violentmonkey's menu → the script → **Set mdp key**, and paste the key. **Set mdp address** is only needed if mdp listens elsewhere (default `http://127.0.0.1:47281`).
4. If Violentmonkey asks whether the script may connect to `127.0.0.1`, allow it.

After **New key** in mdp, set the key again.

## Tenor

- Hover a GIF (search results, related GIFs, or the GIF on its own page): a button appears at its top-left corner. **In library** means an item in mdp's open gallery has this GIF's link; **Save…** means none has.
- Click it: mdp opens its editor with the GIF and a name from Tenor's title (no tags: Tenor's are unmoderated). The button then shows **Opened in mdp**, **mdp busy** (finish the open editor first), **mdp not reachable** (mdp isn't running and the integration is off), or the error mdp sent. Nothing is saved until you press Add in mdp; hover the GIF again later to see **In library**.
- The saved link is the GIF's Tenor page (`https://tenor.com/view/…`), which Shift+click in mdp copies.

## Writing an integration

A site script is a header plus two functions. Start from [tenor/tenor.user.js](tenor/tenor.user.js):

```js
// ==UserScript==
// @name         mdp: save <Site> media
// @namespace    me-dio-picker
// @version      1.0.0
// @match        https://<site>/*
// @require      https://raw.githubusercontent.com/TheKoTech/me-dio-picker/<commit>/integrations/shared/mdp.js
// @grant        GM_xmlhttpRequest
// @grant        GM_getValue
// @grant        GM_setValue
// @grant        GM_registerMenuCommand
// @connect      127.0.0.1
// @connect      localhost
// ==/UserScript==

/* global mdp */
mdp.integrate({
  // The item under the pointer, or null: the element to put the button on, and the
  // link mdp stores and looks up (use mdp.permalink to drop query and fragment).
  itemAt: (el) => {
    const link = el.closest('a.result');
    return link && { box: link, url: mdp.permalink(link.href) };
  },
  // Optional, runs on click: { media, name, tags, folder }, all optional.
  // media: a direct file link (else mdp reads the page at url and uses its og:video/og:image).
  // tags: only for sites with curated tags; an empty list clears the item's tags.
  describe: async (url) => ({ name: document.title }),
});
```

- `url` is the item's identity: **In library** means an item in mdp's open gallery has exactly this link. Pick the same canonical link every time (the item's own page, without tracking parameters).
- The button, its labels (In library, Save…, Opened in mdp, mdp busy, mdp not reachable, errors) and the key menu come from the library. If `describe` throws, the link alone is saved.
- Site knowledge stays in the site script: mdp has no site-specific code, so a site change needs only a fix here.

### Which shared version a script uses

`@require` names a fixed commit, so a later change to `mdp.js` can't break an installed script. Violentmonkey downloads required files only when it installs or updates a script, and it can't load them from disk ("Local files are not allowed to be required"). To move a script to newer shared code: push the commit with the new `mdp.js`, put its hash in the `@require` line, bump `@version`, reinstall.

### Live editing

- **Your site script:** open the file from disk in Violentmonkey and click **Track external edits**; saving the file reinstalls it. Chrome: drag the file onto a Violentmonkey page (dashboard). Firefox: open the `file://` URL and keep that tab open.
- **The shared library:** serve this folder with `python3 -m http.server 8000 -d integrations` from the repository root, point `@require` at `http://localhost:8000/shared/mdp.js` while you work, and reinstall the script after each change to `mdp.js` (required files aren't tracked). When done: commit, push, and pin the commit as above.
