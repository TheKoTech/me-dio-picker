// mdp integration library: everything a site userscript needs except how to find
// items on its site. Load it with @require (pinned to a commit) and call
// `mdp.integrate({ itemAt, describe })`; see integrations/README.md, "Writing an
// integration". Endpoint contract: docs/spec/integrations.md.
//
// The including script must grant GM_xmlhttpRequest, GM_getValue, GM_setValue and
// GM_registerMenuCommand, and @connect 127.0.0.1 and localhost.

// eslint-disable-next-line no-unused-vars
var mdp = (() => {
  'use strict';

  const DEFAULT_ADDRESS = 'http://127.0.0.1:47281';
  const address = () => GM_getValue('address', DEFAULT_ADDRESS).replace(/\/+$/, '');
  const key = () => GM_getValue('key', '');
  const known = new Map(); // link → Promise of the last `has` reply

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

  /** `href` made absolute, without query and fragment: a stable link to store. */
  const permalink = (href) => {
    const url = new URL(href, location.href);
    url.search = '';
    url.hash = '';
    return url.href;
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

  const ask = (host) => {
    const url = host.dataset.url;
    if (!known.has(url)) known.set(url, call('has', { url }));
    known.get(url).then((reply) => {
      if (reply.result === 'error') known.delete(url); // ask again next time (mdp may be up by then)
      if (host.dataset.url === url) show(host, reply);
    });
  };

  /**
   * Start the hover button on this page.
   * - `itemAt(element)`: the item under the pointer as `{ box, url }` (the element to put
   *   the button on, and the link mdp stores and looks up), or null.
   * - `describe(url)` (optional, async, runs on click): extra fields for the save:
   *   `{ media, name, tags, folder }`, all optional. Return `{}` when unsure: mdp then
   *   reads the link's page itself.
   */
  const integrate = ({ itemAt, describe = async () => ({}) }) => {
    GM_registerMenuCommand('Set mdp key', () => {
      const value = prompt('mdp key (mdp Settings → Integrations → Copy):', key());
      if (value !== null) { GM_setValue('key', value.trim()); known.clear(); }
    });
    GM_registerMenuCommand('Set mdp address', () => {
      const value = prompt('mdp address:', address());
      if (value !== null) { GM_setValue('address', value.trim() || DEFAULT_ADDRESS); known.clear(); }
    });

    const save = async (host) => {
      const url = host.dataset.url;
      show(host, { result: 'saving', message: '…' });
      let extra = {};
      try { extra = (await describe(url)) || {}; } catch { /* save the link alone */ }
      const reply = await call('save', { url, ...extra });
      // Keep the result on screen for a moment, then ask again on the next hover.
      known.set(url, Promise.resolve(reply));
      setTimeout(() => known.delete(url), 3000);
      show(host, reply);
    };

    const hostFor = (box) => {
      let host = box.querySelector(':scope > .mdp-host');
      if (host) return host;
      host = document.createElement('div');
      host.className = 'mdp-host';
      const root = host.attachShadow({ mode: 'open' });
      root.innerHTML = `<style>${CSS}</style><button type="button">…</button>`;
      // Keep the site's own handlers (e.g. opening the item on click) away from the button.
      for (const type of ['click', 'mousedown', 'mouseup', 'pointerdown', 'pointerup']) {
        host.addEventListener(type, (event) => { event.stopPropagation(); event.preventDefault(); });
      }
      root.querySelector('button').addEventListener('click', () => save(host));
      if (getComputedStyle(box).position === 'static') box.style.position = 'relative';
      box.append(host);
      return host;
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
      // Wait for the pointer to settle, so sweeping across a grid asks nothing.
      timer = setTimeout(() => {
        if (!item.box.matches(':hover')) return;
        const host = hostFor(item.box);
        if (host.dataset.url !== item.url) { host.dataset.url = item.url; show(host, { result: 'asking', message: '…' }); }
        ask(host);
      }, 150);
    });
  };

  return { integrate, permalink };
})();
