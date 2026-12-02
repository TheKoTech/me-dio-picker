// ==UserScript==
// @name         mdp: save Tenor GIFs
// @namespace    me-dio-picker
// @version      1.1.0
// @description  Hover a Tenor GIF to see whether it is in your mdp library, click to save it there.
// @license      GPL-3.0-or-later
// @match        https://tenor.com/*
// @require      https://raw.githubusercontent.com/TheKoTech/me-dio-picker/ea7b50c3a3592ede0977de43a4863256bfd6d165/integrations/shared/mdp.js
// @grant        GM_xmlhttpRequest
// @grant        GM_getValue
// @grant        GM_setValue
// @grant        GM_registerMenuCommand
// @connect      127.0.0.1
// @connect      localhost
// ==/UserScript==

// Tenor integration for mdp (shared part: integrations/shared/mdp.js).
// Markup (checked 2026-12-02, search and item pages): each result is
// `figure.UniversalGifListItem > a[href*="/view/"] > div > picture > img`; the
// item page's own GIF is `#single-gif-container .Gif img` and its permalink
// `.single-view-container meta[itemprop="url"]`. The img alt is a caption, not
// the title, so the name comes from the item page's h1 ("Cat Blink GIF").

/* global mdp */
(() => {
  'use strict';

  // The item under the pointer: {box, url}, or null.
  const itemAt = (el) => {
    const main = el.closest('#single-gif-container');
    if (main) {
      const meta = document.querySelector('.single-view-container meta[itemprop="url"]');
      return { box: main.querySelector('.Gif') || main, url: mdp.permalink(meta ? meta.content : location.href) };
    }
    const link = el.closest('a[href*="/view/"]');
    if (!link || !link.querySelector('img')) return null;
    return { box: link.closest('figure') || link.parentElement, url: mdp.permalink(link.href) };
  };

  // Name and original file from the item page (same origin), read at click time
  // so results added by infinite scroll work too. Falls back to the link alone:
  // mdp then reads the page itself. Never sends tags: Tenor's are unmoderated.
  const describe = async (url) => {
    const response = await fetch(url);
    if (!response.ok) return {};
    const doc = new DOMParser().parseFromString(await response.text(), 'text/html');
    const media = doc.querySelector('meta[itemprop="contentUrl"]') || doc.querySelector('meta[property="og:image"]');
    const h1 = doc.querySelector('h1');
    const name = h1 ? h1.textContent.trim().replace(/\s+(GIF|Sticker)$/i, '') : '';
    return { media: media ? media.content : undefined, name: name || undefined };
  };

  mdp.integrate({ itemAt, describe });
})();
