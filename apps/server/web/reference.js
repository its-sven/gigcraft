// The musician's reference in the browser: keys and the circle of fifths,
// scales, intervals, chords, notation and tunings, searchable. The texts
// come from /api/reference; everything is shown as plain text. Looks: the
// shared classes of app.css (.gc-two-pane, .gc-search, .gc-table) plus a
// few rules adopted through the CSSOM.

import { keyboardSvg, diagramSvg } from './chords.js';

const SVG_NS = 'http://www.w3.org/2000/svg';
const CHAPTER_PREF = 'reference_chapter';

const COLOR = {
  fg: 'var(--gc-fg, var(--fg, #ececee))',
  muted: 'var(--gc-muted, var(--dim, #9c9fa7))',
  chord: 'var(--gc-chord, var(--chord, #6cc8ff))',
  line: 'var(--gc-line, var(--line, #2e3137))',
  raised: 'var(--gc-bg-raised, var(--raised, #25272d))',
};

// ---------------------------------------------------------------- helpers

function el(tag, cls, text) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text != null) e.textContent = String(text);
  return e;
}

function svgEl(tag, attrs, parent) {
  const e = document.createElementNS(SVG_NS, tag);
  if (attrs) {
    for (const [k, v] of Object.entries(attrs)) {
      if (v != null) e.setAttribute(k, String(v));
    }
  }
  if (parent) parent.appendChild(e);
  return e;
}

function round(n) {
  return Math.round(n * 100) / 100;
}

function arr(v) {
  return Array.isArray(v) ? v : [];
}

function str(v) {
  return v == null ? '' : String(v);
}

function fillVars(s, vars) {
  if (!vars) return String(s);
  return String(s).replace(/\{(\w+)\}/g, (m, k) =>
    Object.prototype.hasOwnProperty.call(vars, k) ? String(vars[k]) : m);
}

function tr(t, s, vars) {
  let out = s;
  if (typeof t === 'function') {
    try {
      out = t(s, vars);
    } catch {
      out = s;
    }
  }
  if (typeof out !== 'string') out = s;
  return fillVars(out, vars);
}

let idCounter = 0;
function uid(prefix) {
  idCounter += 1;
  return `${prefix}-${idCounter}`;
}

function errorText(e) {
  return (e && e.message) ? String(e.message) : String(e);
}

function getPref(ctx, key, dflt) {
  try {
    return ctx && ctx.prefs ? ctx.prefs.get(key, dflt) : dflt;
  } catch {
    return dflt;
  }
}

function setPref(ctx, key, value) {
  try {
    if (ctx && ctx.prefs) ctx.prefs.set(key, value);
  } catch {
    // Not saved; fine for this view.
  }
}

// ---------------------------------------------------------------- styles

const CSS = `
.gc-ref { display: flex; flex-direction: column; gap: 14px; min-width: 0; }
.gc-ref-search { max-width: 560px; }
.gc-ref-body { min-width: 0; }
.gc-ref-section + .gc-ref-section { margin-top: 32px; }
.gc-ref-section > h2 { margin: 0 0 4px; font-size: 22px; line-height: 1.2; }
.gc-ref-intro { margin: 0 0 6px; color: var(--gc-muted, var(--dim, #9c9fa7)); max-width: 72ch; }
.gc-ref-item { margin-top: 22px; }
.gc-ref-item > h3 { margin: 0 0 4px; font-size: 17px; line-height: 1.25; }
.gc-ref-text p { margin: 0 0 8px; max-width: 72ch; line-height: 1.45; white-space: pre-line; }
.gc-ref-figure { margin: 8px 0 4px; }
.gc-ref-figure svg { display: block; max-width: 100%; height: auto; }
.gc-ref-item .gc-table-wrap { margin: 8px 0 4px; }
.gc-ref-item .gc-table td:first-child { font-weight: 600; white-space: nowrap; }
.gc-ref-empty, .gc-ref-status { color: var(--gc-muted, var(--dim, #9c9fa7)); margin: 8px 0; }
.gc-ref [hidden] { display: none !important; }
`;

let styled = false;
function ensureStyles() {
  if (styled) return;
  styled = true;
  try {
    if (typeof CSSStyleSheet !== 'function' || !('adoptedStyleSheets' in document)) return;
    const sheet = new CSSStyleSheet();
    sheet.replaceSync(CSS);
    document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
  } catch {
    // Old browser: the app's own stylesheet still applies.
  }
}

// ---------------------------------------------------------------- data

/** Sections as the server sends them, with every field made safe to use. */
function normalise(res) {
  const list = Array.isArray(res) ? res : arr(res && res.sections);
  return list
    .filter((s) => s && typeof s === 'object')
    .map((s) => ({
      id: str(s.id),
      title: str(s.title),
      intro: str(s.intro),
      items: arr(s.items)
        .filter((it) => it && typeof it === 'object')
        .map((it) => ({
          id: str(it.id),
          title: str(it.title),
          text: str(it.text),
          table: arr(it.table).filter(Array.isArray).map((row) => row.map(str)),
          keys: arr(it.keys).map(Number).filter((k) => Number.isFinite(k) && k >= 0 && k <= 127),
          visual: typeof it.visual === 'string' ? it.visual : null,
        })),
    }));
}

function isCircle(item) {
  return item.visual === 'circle_of_fifths' || item.visual === 'circle';
}

// ---------------------------------------------------------------- drawings

/**
 * The circle of fifths from the entry's table (header row, then major,
 * relative minor, signature per key, clockwise from C at the top).
 */
function circleSvg(rows, title) {
  const S = 340;
  const c = S / 2;
  const rOut = S * 0.47;
  const rMid = S * 0.33;
  const rIn = S * 0.2;
  const keys = rows.slice(1, 13);
  const spoken = keys.map((r) => (r[1] ? `${r[0]} (${r[1]})` : r[0])).join(', ');
  const root = svgEl('svg', {
    viewBox: `0 0 ${S} ${S}`,
    width: S,
    height: S,
    role: 'img',
    'aria-label': title ? `${title}: ${spoken}` : spoken,
    class: 'gc-diagram gc-circle',
    focusable: 'false',
  });
  const ring = (r, fill) => {
    const e = svgEl('circle', { cx: c, cy: c, r: round(r), 'stroke-width': 1, 'vector-effect': 'non-scaling-stroke' }, root);
    e.style.fill = fill || 'none';
    e.style.stroke = COLOR.line;
    return e;
  };
  ring(rOut, COLOR.raised);
  ring(rMid);
  ring(rIn);
  const text = (x, y, s, size, fill, weight) => {
    const e = svgEl('text', {
      x: round(x),
      y: round(y + size * 0.35),
      'font-size': round(size),
      'text-anchor': 'middle',
      'font-weight': weight,
    }, root);
    e.textContent = s;
    e.style.fill = fill;
    return e;
  };
  const n = Math.max(keys.length, 1);
  keys.forEach((row, i) => {
    const a = (i / n) * Math.PI * 2 - Math.PI / 2;
    // Spokes between the keys.
    const b = a + Math.PI / n;
    const spoke = svgEl('line', {
      x1: round(c + Math.cos(b) * rIn),
      y1: round(c + Math.sin(b) * rIn),
      x2: round(c + Math.cos(b) * rOut),
      y2: round(c + Math.sin(b) * rOut),
      'stroke-width': 1,
      'vector-effect': 'non-scaling-stroke',
    }, root);
    spoke.style.stroke = COLOR.line;
    const dx = Math.cos(a);
    const dy = Math.sin(a);
    const major = str(row[0]);
    const minor = str(row[1]);
    const sig = str(row[2]);
    const rMajor = (rOut + rMid) / 2;
    const rMinor = (rMid + rIn) / 2;
    const rSig = rIn * 0.66;
    text(c + dx * rMajor, c + dy * rMajor, major, major.length > 3 ? S * 0.042 : S * 0.05, COLOR.fg, 650);
    text(c + dx * rMinor, c + dy * rMinor, minor, S * 0.036, COLOR.chord, 600);
    text(c + dx * rSig, c + dy * rSig, sig, sig.length > 3 ? S * 0.026 : S * 0.03, COLOR.muted);
  });
  return root;
}

function searchIcon() {
  const s = svgEl('svg', {
    class: 'gc-icon',
    viewBox: '0 0 24 24',
    width: 20,
    height: 20,
    fill: 'none',
    stroke: 'currentColor',
    'stroke-width': 2,
    'stroke-linecap': 'round',
    'stroke-linejoin': 'round',
    'aria-hidden': 'true',
    focusable: 'false',
  });
  svgEl('path', { d: 'M11 18a7 7 0 1 0 0-14 7 7 0 0 0 0 14zM20 20l-4-4' }, s);
  return s;
}

function tableEl(rows) {
  const wrap = el('div', 'gc-table-wrap');
  const table = el('table', 'gc-table');
  const head = rows[0] || [];
  if (head.length) {
    const thead = el('thead');
    const tr0 = el('tr');
    for (const h of head) {
      const th = el('th', null, h);
      th.scope = 'col';
      tr0.appendChild(th);
    }
    thead.appendChild(tr0);
    table.appendChild(thead);
  }
  const tbody = el('tbody');
  for (const row of rows.slice(1)) {
    const trow = el('tr');
    for (const cell of row) trow.appendChild(el('td', null, cell));
    tbody.appendChild(trow);
  }
  table.appendChild(tbody);
  wrap.appendChild(table);
  return wrap;
}

// ---------------------------------------------------------------- view

/**
 * Fill `container` with the reference: a search field, the chapters (a
 * side list on wide screens, a scrolling row on phones) and the chapter's
 * entries, or every entry that matches the search.
 */
export async function renderReference(ctx, container) {
  ensureStyles();
  const t = ctx && ctx.t;
  const lang = ctx && ctx.lang === 'de' ? 'de' : 'en';
  container.replaceChildren();
  container.classList.add('gc-ref');

  const search = el('div', 'search-box gc-ref-search');
  search.setAttribute('role', 'search');
  search.appendChild(searchIcon());
  const input = el('input', 'gc-search gc-ref-q');
  input.type = 'search';
  input.placeholder = tr(t, 'Search: dorian, drop d, maj7, fermata…');
  input.setAttribute('aria-label', tr(t, 'Search the reference'));
  input.autocomplete = 'off';
  input.spellcheck = false;
  input.setAttribute('autocapitalize', 'off');
  input.setAttribute('enterkeyhint', 'search');
  search.appendChild(input);

  const layout = el('div', 'gc-two-pane gc-ref-layout');
  const nav = el('nav', 'gc-ref-nav');
  nav.setAttribute('aria-label', tr(t, 'Chapters'));
  const body = el('div', 'gc-ref-body');
  const status = el('p', 'gc-ref-status');
  status.setAttribute('role', 'status');
  layout.append(nav, body);
  container.append(search, status, layout);
  container.setAttribute('aria-busy', 'true');

  let all = [];
  try {
    all = normalise(await ctx.api.get(`/api/reference?lang=${lang}`));
  } catch (e) {
    container.removeAttribute('aria-busy');
    status.textContent = errorText(e);
    return;
  }
  container.removeAttribute('aria-busy');
  status.hidden = true;

  let selected = str(getPref(ctx, CHAPTER_PREF, ''));
  if (!all.some((s) => s.id === selected)) selected = all.length ? all[0].id : '';
  let query = '';
  let results = [];
  let seq = 0;
  let timer = 0;

  function itemEl(item) {
    const art = el('article', 'gc-ref-item');
    const hid = uid('gc-ref-item');
    const h3 = el('h3', null, item.title);
    h3.id = hid;
    art.setAttribute('aria-labelledby', hid);
    art.dataset.id = item.id;
    art.appendChild(h3);
    const paras = item.text.split(/\n[ \t]*\n/).map((p) => p.trim()).filter(Boolean);
    if (paras.length) {
      const text = el('div', 'gc-ref-text');
      for (const p of paras) text.appendChild(el('p', null, p));
      art.appendChild(text);
    }
    if (isCircle(item) && item.table.length > 1) {
      const fig = el('div', 'gc-ref-figure');
      fig.appendChild(circleSvg(item.table, item.title));
      art.appendChild(fig);
    }
    if (item.keys.length) {
      const fig = el('div', 'gc-ref-figure');
      fig.appendChild(keyboardSvg(item.keys, { highlightFirst: true, size: 'medium', label: item.title }));
      art.appendChild(fig);
    }
    if (item.visual === 'chord_diagram' && item.title && ctx && ctx.api) {
      const fig = el('div', 'gc-ref-figure');
      art.appendChild(fig);
      const inst = str(getPref(ctx, 'chord_instrument', 'guitar')) || 'guitar';
      Promise.resolve()
        .then(() => ctx.api.get(`/api/chord?name=${encodeURIComponent(item.title)}&instrument=${encodeURIComponent(inst)}`))
        .then((d) => {
          if (d && typeof d === 'object') fig.appendChild(diagramSvg({ instrument: inst, ...d }, 0, { size: 'large', t }));
        })
        .catch(() => fig.remove());
    }
    if (item.table.length && !isCircle(item)) art.appendChild(tableEl(item.table));
    return art;
  }

  function sectionEl(s) {
    const sec = el('section', 'gc-ref-section');
    const hid = uid('gc-ref-sec');
    const h2 = el('h2', null, s.title);
    h2.id = hid;
    sec.setAttribute('aria-labelledby', hid);
    sec.dataset.id = s.id;
    sec.appendChild(h2);
    if (s.intro) sec.appendChild(el('p', 'gc-ref-intro', s.intro));
    for (const item of s.items) sec.appendChild(itemEl(item));
    return sec;
  }

  function renderNav() {
    const buttons = all.map((s) => {
      const b = el('button', 'gc-ref-chap', s.title);
      b.type = 'button';
      if (!query && s.id === selected) b.setAttribute('aria-current', 'true');
      b.addEventListener('click', () => {
        selected = s.id;
        setPref(ctx, CHAPTER_PREF, s.id);
        if (query || input.value) {
          clearTimeout(timer);
          seq += 1;
          input.value = '';
          query = '';
          results = [];
        }
        renderNav();
        renderBody();
        const cur = nav.querySelector('[aria-current="true"]');
        if (cur) cur.focus({ preventScroll: true });
        if (body.getBoundingClientRect().top < 0) body.scrollIntoView({ block: 'start' });
      });
      return b;
    });
    nav.replaceChildren(...buttons);
    const cur = nav.querySelector('[aria-current="true"]');
    if (cur && nav.scrollWidth > nav.clientWidth) {
      // Phones: keep the chosen chapter in view in the scrolling row.
      const left = cur.offsetLeft - nav.offsetLeft;
      if (left < nav.scrollLeft || left + cur.offsetWidth > nav.scrollLeft + nav.clientWidth) {
        nav.scrollLeft = Math.max(0, left - 16);
      }
    }
  }

  function renderBody() {
    if (query) {
      if (!results.length) {
        body.replaceChildren(el('p', 'gc-ref-empty', tr(t, 'No results')));
        return;
      }
      body.replaceChildren(...results.map(sectionEl));
      return;
    }
    const s = all.find((x) => x.id === selected) || all[0];
    body.replaceChildren(...(s ? [sectionEl(s)] : [el('p', 'gc-ref-empty', tr(t, 'No results'))]));
  }

  async function runSearch() {
    clearTimeout(timer);
    const q = input.value.trim();
    seq += 1;
    const my = seq;
    if (!q) {
      if (query) {
        query = '';
        results = [];
        renderNav();
        renderBody();
      }
      return;
    }
    let found;
    try {
      found = normalise(await ctx.api.get(`/api/reference?lang=${lang}&q=${encodeURIComponent(q)}`));
    } catch (e) {
      if (my !== seq) return;
      body.replaceChildren(el('p', 'gc-ref-empty', errorText(e)));
      return;
    }
    if (my !== seq) return;
    const fresh = !query;
    query = q;
    results = found;
    if (fresh) renderNav();
    renderBody();
  }

  input.addEventListener('input', () => {
    clearTimeout(timer);
    timer = setTimeout(runSearch, 200);
  });
  input.addEventListener('keydown', (e) => {
    if (e.key === 'Enter') {
      e.preventDefault();
      runSearch();
    } else if (e.key === 'Escape' && input.value) {
      e.preventDefault();
      e.stopPropagation();
      input.value = '';
      runSearch();
    }
  });
  renderNav();
  renderBody();
}
