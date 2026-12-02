// ==UserScript==
// @name         mdp: save Tenor GIFs
// @namespace    me-dio-picker
// @version      1.0.0
// @description  Hover a Tenor GIF to see whether it is in your mdp library, click to save it there.
// @license      GPL-3.0-or-later
// @match        https://tenor.com/*
// @grant        GM_xmlhttpRequest
// @grant        GM_getValue
// @grant        GM_setValue
// @grant        GM_registerMenuCommand
// @connect      127.0.0.1
// @connect      localhost
// ==/UserScript==

// Tenor integration for mdp's local endpoint: docs/spec/integrations.md.
// Markup (checked 2026-12-02, search and item pages): each result is
// `figure.UniversalGifListItem > a[href*="/view/"] > div > picture > img`; the
// item page's own GIF is `#single-gif-container .Gif img` and its permalink
// `.single-view-container meta[itemprop="url"]`. The img alt is a caption, not
// the title, so the name comes from the item page's h1 ("Cat Blink GIF").

(() => {
  'use strict';

  const DEFAULT_ADDRESS = 'http://127.0.0.1:47281';
  const address = () => GM_getValue('address', DEFAULT_ADDRESS).replace(/\/+$/, '');
  const key = () => GM_getValue('key', '');
  const known = new Map(); // permalink → Promise of the last `has` reply

  GM_registerMenuCommand('Set mdp key', () => {
    const value = prompt('mdp key (mdp Settings → Integrations → Copy):', key());
    if (value !== null) { GM_setValue('key', value.trim()); known.clear(); }
  });
  GM_registerMenuCommand('Set mdp address', () => {
    const value = prompt('mdp address:', address());
    if (value !== null) { GM_setValue('address', value.trim() || DEFAULT_ADDRESS); known.clear(); }
  });

  // One endpoint call; resolves to the reply object, or {result: 'error', message}.
  const call = (op, body) => new Promise((resolve) => {
    if (!key()) return resolve({ result: 'error', message: 'Set the mdp key in the script menu' });
    const fail = (message) => resolve({ result: 'error', message });
    GM_xmlhttpRequest({
      method: 'POST',
      url: `${address()}/v1/${op}`,
      headers: { 'Authorization': `Bearer ${key()}`, 'Content-Type': 'application/json' },
      data: JSON.stringify(body),
      timeout: 5000,
      onload: (r) => {
        let reply = {};
        try { reply = JSON.parse(r.responseText); } catch { /* not JSON */ }
        if (r.status === 200) resolve(reply);
        else if (r.status === 401) fail('mdp refused the key: set it in the script menu');
        else fail(reply.message || `mdp answered HTTP ${r.status}`);
      },
      onerror: () => fail('mdp not reachable'),
      ontimeout: () => fail('mdp not reachable'),
    });
  });

  const permalink = (href) => {
    const url = new URL(href, location.href);
    url.search = '';
    url.hash = '';
    return url.href;
  };

  // The item under the pointer: {box, url}, or null.
  const itemAt = (el) => {
    const main = el.closest('#single-gif-container');
    if (main) {
      const meta = document.querySelector('.single-view-container meta[itemprop="url"]');
      return { box: main.querySelector('.Gif') || main, url: permalink(meta ? meta.content : location.href) };
    }
    const link = el.closest('a[href*="/view/"]');
    if (!link || !link.querySelector('img')) return null;
    return { box: link.closest('figure') || link.parentElement, url: permalink(link.href) };
  };

  // Name and original file from the item page (same origin), read at click time
  // so results added by infinite scroll work too. Falls back to the link alone:
  // mdp then reads the page itself.
  const describe = async (url) => {
    try {
      const response = await fetch(url);
      if (!response.ok) return {};
      const doc = new DOMParser().parseFromString(await response.text(), 'text/html');
      const media = doc.querySelector('meta[itemprop="contentUrl"]') || doc.querySelector('meta[property="og:image"]');
      const h1 = doc.querySelector('h1');
      const name = h1 ? h1.textContent.trim().replace(/\s+(GIF|Sticker)$/i, '') : '';
      return { media: media ? media.content : undefined, name: name || undefined };
    } catch {
      return {};
    }
  };

  const LABELS = {
    found: 'In library',
    not_found: 'Save…',
    opened: 'Opened in mdp',
    busy: 'mdp busy',
  };
  const label = (reply) => LABELS[reply.result] || reply.message || 'mdp error';

  const CSS = `
    button { font: 600 12px/1 system-ui, sans-serif; padding: 6px 9px; border: 0; border-radius: 4px;
             background: rgba(0, 0, 0, .75); color: #fff; cursor: pointer; }
    button:hover { background: rgba(0, 0, 0, .9); }
    button[data-result="found"] { background: rgba(20, 110, 50, .85); }
    button[data-result="error"] { background: rgba(150, 30, 30, .85); cursor: default; }`;

  const show = (host, reply) => {
    const button = host.shadowRoot.querySelector('button');
    button.textContent = label(reply);
    button.dataset.result = reply.result;
  };

  const hostFor = (box) => {
    let host = box.querySelector(':scope > .mdp-host');
    if (host) return host;
    host = document.createElement('div');
    host.className = 'mdp-host';
    const root = host.attachShadow({ mode: 'open' });
    root.innerHTML = `<style>${CSS}</style><button type="button">…</button>`;
    // Keep Tenor's own handlers (the result opens on click) away from the button.
    for (const type of ['click', 'mousedown', 'mouseup', 'pointerdown', 'pointerup']) {
      host.addEventListener(type, (event) => { event.stopPropagation(); event.preventDefault(); });
    }
    root.querySelector('button').addEventListener('click', () => save(host));
    if (getComputedStyle(box).position === 'static') box.style.position = 'relative';
    box.append(host);
    return host;
  };

  const ask = (host) => {
    const url = host.dataset.url;
    if (!known.has(url)) known.set(url, call('has', { url }));
    known.get(url).then((reply) => {
      if (reply.result === 'error') known.delete(url); // ask again next time (mdp may be up by then)
      if (host.dataset.url === url) show(host, reply);
    });
  };

  const save = async (host) => {
    const url = host.dataset.url;
    show(host, { result: 'saving', message: '…' });
    const reply = await call('save', { url, ...(await describe(url)) });
    // Keep the result on screen for a moment, then ask again on the next hover.
    known.set(url, Promise.resolve(reply));
    setTimeout(() => known.delete(url), 3000);
    show(host, reply);
  };

  const style = document.createElement('style');
  style.textContent = `
    .mdp-host { display: none; position: absolute; top: 6px; left: 6px; z-index: 20; }
    :hover > .mdp-host { display: block; }`;
  document.head.append(style);

  let timer;
  document.addEventListener('mouseover', (event) => {
    if (event.target.closest('.mdp-host')) return;
    const item = itemAt(event.target);
    clearTimeout(timer);
    if (!item) return;
    // Wait for the pointer to settle, so sweeping across the grid asks nothing.
    timer = setTimeout(() => {
      if (!item.box.matches(':hover')) return;
      const host = hostFor(item.box);
      if (host.dataset.url !== item.url) { host.dataset.url = item.url; show(host, { result: 'asking', message: '…' }); }
      ask(host);
    }, 150);
  });
})();
