// Chord diagrams in the browser: a fretboard or piano keyboard drawn as SVG,
// the chord dialog (click a chord in a chart) and the strip of a song's
// chords above the chart. The shapes come from /api/chord; the drawing
// follows the desktop and iPhone apps (frets are absolute, -1 muted, 0 open,
// base_fret is the top row drawn, strings low to high from left to right).
//
// Looks: the shared classes of app.css (.gc-dialog, .gc-segmented, .gc-card,
// .gc-icon-btn, .readout) plus a small stylesheet adopted through the CSSOM
// (allowed by the Content-Security-Policy) for the parts only drawn here.
// Colours come from the app's CSS variables (--gc-chord or --chord …).

const SVG_NS = 'http://www.w3.org/2000/svg';
const INSTRUMENTS = ['guitar', 'ukulele', 'piano'];
const INSTRUMENT_NAMES = { guitar: 'Guitar', ukulele: 'Ukulele', piano: 'Piano' };
const PREF = 'chord_instrument';
const PREF_EVENT = 'gigcraft:chord-instrument';

/** Theme colours, with the dark stage palette as fallback. */
const COLOR = {
  fg: 'var(--gc-fg, var(--fg, #ececee))',
  muted: 'var(--gc-muted, var(--dim, #9c9fa7))',
  accent: 'var(--gc-accent, var(--accent, #ffb03a))',
  chord: 'var(--gc-chord, var(--chord, #6cc8ff))',
  line: 'var(--gc-line, var(--line, #2e3137))',
  raised: 'var(--gc-bg-raised, var(--raised, #25272d))',
  onChord: 'var(--gc-on-chord, var(--gc-bg-raised, var(--raised, #25272d)))',
};

const SHARP_NAMES = ['C', 'C#', 'D', 'D#', 'E', 'F', 'F#', 'G', 'G#', 'A', 'A#', 'B'];
const BLACK = [false, true, false, true, false, false, true, false, true, false, true, false];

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

function paint(e, fill, stroke) {
  e.style.fill = fill || 'none';
  if (stroke) e.style.stroke = stroke;
  return e;
}

/** Text centred on (x, y): the baseline is moved down by a third of the size. */
function svgText(parent, x, y, str, size, fill, extra) {
  const t = svgEl('text', {
    x: round(x),
    y: round(y + size * 0.35),
    'font-size': round(size),
    'text-anchor': 'middle',
    ...extra,
  }, parent);
  t.textContent = String(str);
  paint(t, fill);
  return t;
}

function round(n) {
  return Math.round(n * 100) / 100;
}

function arr(v) {
  return Array.isArray(v) ? v : [];
}

function fillVars(s, vars) {
  if (!vars) return String(s);
  return String(s).replace(/\{(\w+)\}/g, (m, k) =>
    Object.prototype.hasOwnProperty.call(vars, k) ? String(vars[k]) : m);
}

/** Translate with the app's t(), then fill any {placeholders} still left. */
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

const ICONS = {
  x: 'M6 6l12 12M18 6 6 18',
  left: 'M15 6l-6 6 6 6',
  right: 'M9 6l6 6-6 6',
};

function icon(name) {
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
  svgEl('path', { d: ICONS[name] }, s);
  return s;
}

function iconButton(name, label, cls) {
  const b = el('button', `gc-icon-btn ${cls || ''}`.trim());
  b.type = 'button';
  b.setAttribute('aria-label', label);
  b.title = label;
  b.appendChild(icon(name));
  return b;
}

const LETTER_PC = { C: 0, D: 2, E: 4, F: 5, G: 7, A: 9, B: 11, H: 11 };

/** Pitch class of a note name ("F#", "Bb", "Ebb"), or null. */
function pcOf(name) {
  const m = /^([A-H])([#b♯♭]*)/.exec(String(name || ''));
  if (!m) return null;
  let pc = LETTER_PC[m[1]];
  for (const ch of m[2]) pc += ch === '#' || ch === '♯' ? 1 : -1;
  return ((pc % 12) + 12) % 12;
}

function isNotFound(e) {
  return !!e && (e.status === 404 || e.code === 'not_found');
}

function errorText(e) {
  return (e && e.message) ? String(e.message) : String(e);
}

// ---------------------------------------------------------------- styles

const CSS = `
.gc-diagram { display: block; overflow: visible; }
.gc-instr { max-width: 100%; overflow-x: auto; }

.gc-strip { display: flex; flex-direction: column; align-items: flex-start; gap: 8px; }
.gc-strip-row { display: flex; flex-wrap: wrap; gap: 8px; }
.gc-strip-card { display: inline-flex; flex-direction: column; align-items: center; gap: 2px; min-width: 64px; min-height: 0;
  margin: 0; padding: 6px 8px 5px; border-radius: 10px; text-align: center; }
.gc-strip-name { color: var(--gc-chord, var(--chord, #6cc8ff)); font-weight: 700; font-size: 15px; line-height: 1.25; white-space: nowrap; }
.gc-strip-pic { display: flex; align-items: center; justify-content: center; min-height: 40px; }
.gc-strip-wait { display: block; width: 52px; height: 72px; border-radius: 6px;
  background: color-mix(in srgb, var(--gc-line, var(--line, #2e3137)) 45%, transparent); }
.gc-strip-unknown { color: var(--gc-muted, var(--dim, #9c9fa7)); font-size: 22px; line-height: 1; padding: 10px 0; }

html.gc-modal-open, html.gc-modal-open body { overflow: hidden; }
@media (min-width: 561px) { .gc-cd { max-width: 400px; } }
.gc-cd-capo { flex: none; min-width: 0; }
.gc-cd-body { align-items: stretch; }
.gc-cd-body > .gc-instr { align-self: center; }
.gc-cd-figure { display: flex; align-items: center; justify-content: center; min-height: 140px;
  touch-action: pan-y; user-select: none; -webkit-user-select: none; }
.gc-cd-figure svg { max-width: 100%; height: auto; }
.gc-cd-nav { display: flex; align-items: center; justify-content: center; gap: 10px; }
.gc-cd-nav .gc-icon-btn { border-color: var(--gc-line, var(--line, #2e3137)); color: var(--gc-fg, var(--fg, #ececee)); }
.gc-cd-variant { min-width: 9em; text-align: center; font-variant-numeric: tabular-nums; }
.gc-cd-facts { display: grid; grid-template-columns: auto 1fr; gap: 6px 16px; margin: 0; }
.gc-cd-facts dt { color: var(--gc-muted, var(--dim, #9c9fa7)); }
.gc-cd-facts dd { display: flex; flex-wrap: wrap; gap: 2px 12px; margin: 0; }
.gc-cd-msg { margin: 8px 0; text-align: center; color: var(--gc-muted, var(--dim, #9c9fa7)); }
.gc-cd [hidden], .gc-strip[hidden], .gc-strip [hidden] { display: none !important; }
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

// ---------------------------------------------------------------- fretboard

/** Geometry in viewBox units: one string gap is 10. */
const G = 10;
const FRET_H = 12.5;
const LEFT = 20;
const RIGHT = 8;
const TOP = 13;
const BOTTOM = 13;
const DOT_R = 3.8;
/** CSS pixels per viewBox unit. */
const SCALE = { small: 0.9, large: 2.8 };

function fretboardSvg(diagram, f, size, t) {
  const large = size === 'large';
  const frets = arr(f.frets).map((x) => Number(x));
  const fingers = arr(f.fingers).map((x) => Number(x) || 0);
  const strings = arr(diagram.strings).map(String);
  const n = Math.max(2, frets.length);
  const fretted = frets.filter((x) => x > 0);
  let base = Math.max(1, Number(f.base_fret) || 1);
  if (fretted.length && Math.min(...fretted) < base) base = Math.min(...fretted);
  const highest = fretted.length ? Math.max(...fretted) : 0;
  const rows = Math.max(5, highest - base + 1);

  const W = LEFT + (n - 1) * G + RIGHT;
  const H = TOP + rows * FRET_H + BOTTOM;
  const x = (s) => LEFT + s * G;
  const y = (r) => TOP + r * FRET_H;
  const rowOf = (fret) => fret - base + 0.5;
  const scale = SCALE[large ? 'large' : 'small'];

  const name = String(diagram.name || '');
  const spoken = frets.map((v) => (v < 0 ? 'x' : String(v))).join(' ');
  const root = svgEl('svg', {
    viewBox: `0 0 ${round(W)} ${round(H)}`,
    width: Math.round(W * scale),
    height: Math.round(H * scale),
    role: 'img',
    'aria-label': tr(t, '{chord}: frets {frets}', { chord: name, frets: spoken })
      + (base > 1 ? ` (${base}fr)` : ''),
    class: `gc-diagram gc-fretboard gc-diagram-${large ? 'large' : 'small'}`,
    focusable: 'false',
  });

  // Strings and frets.
  const grid = svgEl('g', {
    'stroke-width': large ? 1.4 : 1,
    'vector-effect': 'non-scaling-stroke',
    'shape-rendering': 'crispEdges',
    'stroke-linecap': 'square',
  }, root);
  paint(grid, 'none', COLOR.muted);
  for (let s = 0; s < n; s += 1) {
    svgEl('line', { x1: x(s), y1: y(0), x2: x(s), y2: y(rows), 'vector-effect': 'non-scaling-stroke' }, grid);
  }
  for (let r = 0; r <= rows; r += 1) {
    svgEl('line', { x1: x(0), y1: y(r), x2: x(n - 1), y2: y(r), 'vector-effect': 'non-scaling-stroke' }, grid);
  }

  // The nut, or the fret the drawing starts at.
  if (base <= 1) {
    paint(svgEl('rect', {
      x: x(0) - 0.6, y: y(0) - 2.4, width: (n - 1) * G + 1.2, height: 2.8, rx: 0.5,
    }, root), COLOR.fg);
  } else {
    svgText(root, x(0) - 5, y(0.5), `${base}fr`, 6.5, COLOR.muted, { 'text-anchor': 'end' });
  }

  // The barre: one rounded bar with its finger.
  const barre = f.barre && typeof f.barre === 'object' ? f.barre : null;
  let barreFret = null;
  let bFrom = 0;
  let bTo = 0;
  if (barre) {
    barreFret = Number(barre.fret);
    bFrom = Math.max(0, Math.min(n - 1, Number(barre.from) || 0));
    bTo = Math.max(0, Math.min(n - 1, Number(barre.to) || 0));
    if (bTo < bFrom) [bFrom, bTo] = [bTo, bFrom];
    if (!(barreFret >= base && barreFret < base + rows)) barreFret = null;
  }
  if (barreFret != null) {
    const by = y(rowOf(barreFret));
    const half = 3.3;
    paint(svgEl('rect', {
      x: x(bFrom) - DOT_R,
      y: by - half,
      width: x(bTo) - x(bFrom) + DOT_R * 2,
      height: half * 2,
      rx: half,
    }, root), COLOR.chord);
    const finger = fingers[bFrom] || 1;
    if (large) {
      svgText(root, (x(bFrom) + x(bTo)) / 2, by, finger, 5.2, COLOR.onChord, { 'font-weight': 700 });
    }
  }

  // Per string: x / o above, the dot with its finger, the string's name below.
  frets.forEach((fret, s) => {
    const ax = x(s);
    const ay = TOP - 6.5;
    if (fret < 0) {
      const d = 2.1;
      const cross = svgEl('path', {
        d: `M${round(ax - d)} ${round(ay - d)}L${round(ax + d)} ${round(ay + d)}M${round(ax + d)} ${round(ay - d)}L${round(ax - d)} ${round(ay + d)}`,
        'stroke-width': 1,
        'stroke-linecap': 'round',
      }, root);
      paint(cross, 'none', COLOR.muted);
    } else if (fret === 0) {
      paint(svgEl('circle', { cx: ax, cy: ay, r: 2.3, 'stroke-width': 1 }, root), 'none', COLOR.fg);
    } else if (fret >= base && fret < base + rows) {
      const onBarre = barreFret != null && fret === barreFret && s >= bFrom && s <= bTo;
      if (!onBarre) {
        const cy = y(rowOf(fret));
        paint(svgEl('circle', { cx: ax, cy, r: DOT_R }, root), COLOR.chord);
        const finger = fingers[s] || 0;
        if (large && finger > 0) {
          svgText(root, ax, cy, finger, 5.2, COLOR.onChord, { 'font-weight': 700 });
        }
      }
    }
  });
  strings.forEach((sname, s) => {
    if (s >= n) return;
    svgText(root, x(s), y(rows) + 7.2, sname, large ? 6.2 : 7.5, COLOR.muted);
  });
  return root;
}

function emptySvg(size, label) {
  const large = size === 'large';
  const scale = SCALE[large ? 'large' : 'small'];
  const W = LEFT + 5 * G + RIGHT;
  const H = TOP + 5 * FRET_H + BOTTOM;
  const root = svgEl('svg', {
    viewBox: `0 0 ${W} ${H}`,
    width: Math.round(W * scale),
    height: Math.round(H * scale),
    role: 'img',
    'aria-label': label,
    class: `gc-diagram gc-diagram-empty gc-diagram-${large ? 'large' : 'small'}`,
    focusable: 'false',
  });
  svgText(root, W / 2, H / 2, '?', 24, COLOR.muted);
  return root;
}

// ---------------------------------------------------------------- keyboard

/** Px per white key for the keyboard sizes, and the widest it gets. */
const KEY_PX = { small: 9, medium: 20, large: 22 };
const KEY_MAX = { small: 160, medium: 360, large: 320 };

/**
 * A piano keyboard with `midiKeys` pressed (chord colour); with
 * `highlightFirst` (the default) the first key, the bass, is amber.
 * opts: {from, to, highlightFirst, size: 'small'|'medium'|'large', width, names, label}
 */
export function keyboardSvg(midiKeys, opts = {}) {
  ensureStyles();
  const keys = arr(midiKeys).map(Number).filter((k) => Number.isFinite(k) && k >= 0 && k <= 127);
  const highlightFirst = opts.highlightFirst !== false;
  const lo = keys.length ? Math.min(...keys) : 60;
  const hi = keys.length ? Math.max(...keys) : 71;

  let start;
  if (Number.isFinite(Number(opts.from)) && opts.from != null) {
    start = Number(opts.from);
    while (start > 0 && BLACK[start % 12]) start -= 1;
  } else {
    // Start on the nearest C or F at or below the lowest key.
    start = lo;
    while (start > 0 && start % 12 !== 0 && start % 12 !== 5) start -= 1;
  }
  let end;
  if (Number.isFinite(Number(opts.to)) && opts.to != null) {
    end = Math.max(Number(opts.to), start + 4);
    while (end < 127 && BLACK[end % 12]) end += 1;
  } else {
    // End on an E or B, with at least about ten white keys.
    end = Math.max(hi, start + 16);
    while (end < 127 && end % 12 !== 4 && end % 12 !== 11) end += 1;
  }

  const whites = [];
  for (let k = start; k <= end; k += 1) if (!BLACK[k % 12]) whites.push(k);
  const WW = 10;
  const H = 42;
  const W = whites.length * WW;
  const size = KEY_PX[opts.size] ? opts.size : 'medium';
  const width = Number(opts.width) > 0
    ? Number(opts.width)
    : Math.min(whites.length * KEY_PX[size], KEY_MAX[size]);

  const pressed = new Set(keys);
  const bass = highlightFirst && keys.length ? keys[0] : null;
  const fillFor = (k, base) => {
    if (k === bass) return COLOR.accent;
    if (pressed.has(k)) return COLOR.chord;
    return base;
  };

  // Names: the chord's own spelling when given, else sharps.
  const spelled = new Map();
  for (const nm of arr(opts.names)) {
    const pc = pcOf(nm);
    if (pc != null && !spelled.has(pc)) spelled.set(pc, String(nm));
  }
  const names = keys.map((k) => spelled.get(k % 12) || SHARP_NAMES[k % 12]).join(' ');

  const root = svgEl('svg', {
    viewBox: `0 0 ${W} ${H}`,
    width: Math.round(width),
    height: Math.round((width / W) * H),
    role: 'img',
    'aria-label': opts.label ? `${opts.label}: ${names}` : names,
    class: `gc-diagram gc-keyboard gc-keyboard-${size}`,
    focusable: 'false',
  });
  whites.forEach((k, i) => {
    const r = svgEl('rect', {
      x: i * WW + 0.25,
      y: 0,
      width: WW - 0.5,
      height: H,
      rx: 1.2,
      'stroke-width': 1,
      'vector-effect': 'non-scaling-stroke',
    }, root);
    paint(r, fillFor(k, '#f4f4f4'), '#5a5a5a');
  });
  for (let k = start; k <= end; k += 1) {
    if (!BLACK[k % 12]) continue;
    const left = whites.filter((w) => w < k).length;
    const r = svgEl('rect', {
      x: left * WW - WW * 0.3,
      y: 0,
      width: WW * 0.6,
      height: H * 0.62,
      rx: 1,
    }, root);
    paint(r, fillFor(k, '#1a1a1a'));
  }
  return root;
}

// ---------------------------------------------------------------- diagram

/**
 * The drawing of one fingering (guitar, ukulele) or voicing (piano) of a
 * /api/chord result. opts: {size: 'small'|'large', t}
 */
export function diagramSvg(diagram, fingeringIndex, opts = {}) {
  ensureStyles();
  const size = opts.size === 'large' ? 'large' : 'small';
  const d = diagram && typeof diagram === 'object' ? diagram : {};
  const t = opts.t;
  const name = String(d.name || '');
  const i = Math.max(0, Number(fingeringIndex) || 0);
  if (d.instrument === 'piano') {
    const voicings = arr(d.voicings);
    const v = voicings[Math.min(i, voicings.length - 1)];
    if (!v) return emptySvg(size, tr(t, 'No diagram'));
    return keyboardSvg(v, {
      highlightFirst: true,
      size,
      width: opts.width,
      names: d.notes,
      label: name,
    });
  }
  const fingerings = arr(d.fingerings);
  const f = fingerings[Math.min(i, fingerings.length - 1)];
  if (!f || typeof f !== 'object') return emptySvg(size, tr(t, 'No diagram'));
  return fretboardSvg(d, f, size, t);
}

// ---------------------------------------------------------------- data

/** /api/chord results (also "unknown" as null), kept for two minutes. */
const cache = new Map();
const CACHE_MS = 120000;

function loadChord(ctx, name, inst, songId) {
  const key = [name, inst, songId || ''].join('\u0000');
  const now = Date.now();
  const hit = cache.get(key);
  if (hit && now - hit.at < CACHE_MS) return hit.promise;
  if (cache.size > 400) cache.clear();
  const path = `/api/chord?name=${encodeURIComponent(name)}&instrument=${encodeURIComponent(inst)}`
    + (songId != null && songId !== '' ? `&song=${encodeURIComponent(String(songId))}` : '');
  const entry = { at: now, promise: null };
  entry.promise = Promise.resolve()
    .then(() => ctx.api.get(path))
    .then(
      (d) => (d && typeof d === 'object' ? { instrument: inst, ...d } : null),
      (e) => {
        if (isNotFound(e)) return null;
        if (cache.get(key) === entry) cache.delete(key);
        throw e;
      },
    );
  cache.set(key, entry);
  return entry.promise;
}

function instrumentPref(ctx) {
  let v = 'guitar';
  try {
    v = ctx && ctx.prefs ? ctx.prefs.get(PREF, 'guitar') : 'guitar';
  } catch {
    v = 'guitar';
  }
  return INSTRUMENTS.includes(v) ? v : 'guitar';
}

function saveInstrument(ctx, inst) {
  try {
    if (ctx && ctx.prefs) ctx.prefs.set(PREF, inst);
  } catch {
    // Not saved; the choice still holds for this view.
  }
  document.dispatchEvent(new CustomEvent(PREF_EVENT, { detail: inst }));
}

/** Guitar / Ukulele / Piano as a segmented control. */
function instrumentPicker(ctx, current, onPick) {
  const t = ctx && ctx.t;
  const group = el('div', 'gc-segmented gc-instr');
  group.setAttribute('role', 'group');
  group.setAttribute('aria-label', tr(t, 'Instrument'));
  const buttons = INSTRUMENTS.map((inst) => {
    const b = el('button', 'gc-instr-btn', tr(t, INSTRUMENT_NAMES[inst]));
    b.type = 'button';
    b.dataset.instrument = inst;
    b.classList.toggle('on', inst === current);
    b.setAttribute('aria-pressed', String(inst === current));
    b.addEventListener('click', () => {
      if (b.getAttribute('aria-pressed') === 'true') return;
      select(inst);
      onPick(inst);
      saveInstrument(ctx, inst);
    });
    group.appendChild(b);
    return b;
  });
  function select(inst) {
    for (const b of buttons) {
      const on = b.dataset.instrument === inst;
      b.classList.toggle('on', on);
      b.setAttribute('aria-pressed', String(on));
    }
  }
  return { el: group, select };
}

// ---------------------------------------------------------------- dialog

let current = null;

const FOCUSABLE = 'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), '
  + 'textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

/**
 * The chord dialog: the chord on guitar, ukulele or piano, its other shapes
 * or inversions, its tones and intervals. Resolves once the dialog shows
 * its first diagram; the result has close() and `closed` (a promise).
 */
export async function openChordDialog(ctx, chord, songId) {
  if (current) current.close();
  ensureStyles();
  const t = ctx && ctx.t;
  const name = String(chord ?? '').trim();
  const returnFocus = document.activeElement;
  let inst = instrumentPref(ctx);
  let variant = 0;
  let state = { kind: 'loading' };
  let seq = 0;
  let closed = false;
  let resolveClosed;
  const closedPromise = new Promise((r) => { resolveClosed = r; });

  // The app's dialog look: .gc-dialog-backdrop also tells the app's own
  // keyboard shortcuts that a dialog is open.
  const scrim = el('div', 'gc-dialog-backdrop gc-cd-scrim');
  const dlg = el('div', 'gc-dialog gc-cd');
  const titleId = uid('gc-cd-title');
  dlg.setAttribute('role', 'dialog');
  dlg.setAttribute('aria-modal', 'true');
  dlg.setAttribute('aria-labelledby', titleId);
  dlg.tabIndex = -1;

  const head = el('div', 'gc-dialog-head gc-cd-head');
  const title = el('h2', 'gc-cd-title', tr(t, 'Chord {chord}', { chord: name }));
  title.id = titleId;
  const capo = el('span', 'readout gc-cd-capo');
  const capoText = el('b');
  capo.appendChild(capoText);
  capo.hidden = true;
  const closeBtn = iconButton('x', tr(t, 'Close'), 'gc-cd-close');
  head.append(title, capo, closeBtn);

  const body = el('div', 'gc-dialog-body gc-cd-body');
  const picker = instrumentPicker(ctx, inst, (v) => {
    inst = v;
    variant = 0;
    load();
  });
  const figure = el('div', 'gc-cd-figure');
  const nav = el('div', 'gc-cd-nav');
  const prev = iconButton('left', tr(t, 'Previous shape'), 'gc-cd-step');
  const label = el('span', 'gc-cd-variant');
  label.setAttribute('aria-live', 'polite');
  const next = iconButton('right', tr(t, 'Next shape'), 'gc-cd-step');
  nav.append(prev, label, next);
  nav.hidden = true;
  const facts = el('dl', 'gc-cd-facts');
  facts.hidden = true;
  const msg = el('p', 'gc-cd-msg');
  msg.setAttribute('role', 'status');
  msg.hidden = true;

  body.append(picker.el, figure, nav, facts, msg);
  dlg.append(head, body);
  scrim.appendChild(dlg);

  function count() {
    const d = state.d;
    if (!d) return 0;
    return inst === 'piano' ? arr(d.voicings).length : arr(d.fingerings).length;
  }

  function factRow(term, values) {
    const dt = el('dt', null, term);
    const dd = el('dd');
    for (const v of arr(values)) dd.appendChild(el('span', null, v));
    facts.append(dt, dd);
  }

  function render() {
    if (state.kind === 'loading') return;
    msg.textContent = '';
    msg.hidden = true;
    if (state.kind !== 'ok') {
      figure.replaceChildren();
      figure.hidden = true;
      nav.hidden = true;
      facts.hidden = true;
      capo.hidden = true;
      msg.textContent = state.kind === 'unknown'
        ? tr(t, 'GigCraft does not know this chord.')
        : errorText(state.error);
      msg.hidden = false;
      return;
    }
    const d = state.d;
    const piano = inst === 'piano';
    const n = count();
    variant = Math.max(0, Math.min(variant, n - 1));
    const capoFret = Number(d.capo);
    if (!piano && d.capo != null && Number.isFinite(capoFret) && capoFret > 0) {
      capoText.textContent = tr(t, 'Capo {n}', { n: capoFret });
      capo.hidden = false;
    } else {
      capo.hidden = true;
    }
    figure.hidden = n === 0;
    if (n > 0) {
      figure.replaceChildren(diagramSvg({ ...d, instrument: inst }, variant, { size: 'large', t }));
    } else {
      figure.replaceChildren();
      msg.textContent = tr(t, 'No diagram for this chord on this instrument.');
      msg.hidden = false;
    }
    nav.hidden = n <= 1;
    if (piano) {
      label.textContent = variant === 0 ? tr(t, 'Root position') : tr(t, 'Inversion {n}', { n: variant });
    } else {
      label.textContent = tr(t, 'Shape {n} of {count}', { n: variant + 1, count: n });
    }
    facts.replaceChildren();
    factRow(tr(t, 'Chord tones'), d.notes);
    factRow(tr(t, 'Intervals'), d.intervals);
    facts.hidden = !arr(d.notes).length && !arr(d.intervals).length;
  }

  async function load() {
    seq += 1;
    const my = seq;
    state = { kind: 'loading' };
    body.setAttribute('aria-busy', 'true');
    let result;
    try {
      const d = await loadChord(ctx, name, inst, songId);
      result = d ? { kind: 'ok', d } : { kind: 'unknown' };
    } catch (e) {
      result = { kind: 'error', error: e };
    }
    if (my !== seq || closed) return;
    state = result;
    body.removeAttribute('aria-busy');
    render();
  }

  function step(delta) {
    const n = count();
    if (state.kind !== 'ok' || n <= 1) return;
    variant = (variant + delta + n) % n;
    render();
  }

  prev.addEventListener('click', () => step(-1));
  next.addEventListener('click', () => step(1));
  closeBtn.addEventListener('click', () => close());

  // Swipe the diagram for the next or previous shape.
  let sx = null;
  let sy = 0;
  figure.addEventListener('pointerdown', (e) => {
    sx = e.clientX;
    sy = e.clientY;
  });
  figure.addEventListener('pointerup', (e) => {
    if (sx == null) return;
    const dx = e.clientX - sx;
    const dy = e.clientY - sy;
    sx = null;
    if (Math.abs(dx) > 40 && Math.abs(dx) > Math.abs(dy) * 1.5) step(dx < 0 ? 1 : -1);
  });
  figure.addEventListener('pointercancel', () => { sx = null; });

  // Backdrop click closes (only when the press started on the backdrop too).
  let downOnScrim = false;
  scrim.addEventListener('pointerdown', (e) => { downOnScrim = e.target === scrim; });
  scrim.addEventListener('click', (e) => {
    if (e.target === scrim && downOnScrim) close();
    downOnScrim = false;
  });

  function focusables() {
    return [...dlg.querySelectorAll(FOCUSABLE)].filter((x) => !x.closest('[hidden]') && x.getClientRects().length > 0);
  }

  function onKey(e) {
    // Someone else removed the dialog (the app closes all dialogs when
    // the page changes): stop listening.
    if (!scrim.isConnected) {
      close();
      return;
    }
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      close();
      return;
    }
    if (e.key === 'Tab') {
      const list = focusables();
      const active = document.activeElement;
      if (!list.length) {
        e.preventDefault();
        dlg.focus();
      } else if (e.shiftKey && (active === list[0] || active === dlg || !dlg.contains(active))) {
        e.preventDefault();
        list[list.length - 1].focus();
      } else if (!e.shiftKey && (active === list[list.length - 1] || !dlg.contains(active))) {
        e.preventDefault();
        list[0].focus();
      }
      return;
    }
    if ((e.key === 'ArrowLeft' || e.key === 'ArrowRight') && !e.altKey && !e.ctrlKey && !e.metaKey) {
      const tag = (e.target && e.target.tagName) || '';
      if (/^(INPUT|TEXTAREA|SELECT)$/.test(tag)) return;
      e.preventDefault();
      e.stopPropagation();
      step(e.key === 'ArrowLeft' ? -1 : 1);
    }
  }

  function onFocusIn(e) {
    if (!scrim.isConnected) {
      close();
      return;
    }
    if (!dlg.contains(e.target)) dlg.focus();
  }

  function onInstrument(e) {
    const v = e.detail;
    if (closed || v === inst || !INSTRUMENTS.includes(v)) return;
    inst = v;
    variant = 0;
    picker.select(v);
    load();
  }

  // Removed from outside (the app closes every dialog when the page
  // changes): clean up at once.
  const watch = new MutationObserver(() => {
    if (!scrim.isConnected) close();
  });

  function close() {
    if (closed) return;
    closed = true;
    seq += 1;
    watch.disconnect();
    document.removeEventListener('keydown', onKey, true);
    document.removeEventListener('focusin', onFocusIn, true);
    document.removeEventListener(PREF_EVENT, onInstrument);
    const wasShown = scrim.isConnected;
    scrim.remove();
    if (current && current.dlg === dlg) current = null;
    if (!current) document.documentElement.classList.remove('gc-modal-open');
    if (wasShown && returnFocus && returnFocus.isConnected && typeof returnFocus.focus === 'function') {
      try {
        returnFocus.focus({ preventScroll: true });
      } catch {
        // Nothing to give focus back to.
      }
    }
    resolveClosed();
  }

  document.addEventListener('keydown', onKey, true);
  document.addEventListener('focusin', onFocusIn, true);
  document.addEventListener(PREF_EVENT, onInstrument);
  document.documentElement.classList.add('gc-modal-open');
  document.body.appendChild(scrim);
  watch.observe(document.body, { childList: true });
  current = { dlg, close };
  dlg.focus();
  await load();
  return { close, closed: closedPromise };
}

// ---------------------------------------------------------------- strip

/**
 * The song's chords as small cards (chord name and its first shape) with an
 * instrument picker; a card opens the chord dialog. Hidden when the chart
 * has no chords.
 */
export async function chordStrip(ctx, songId, transpose, simplify) {
  ensureStyles();
  const t = ctx && ctx.t;
  const root = el('div', 'gc-strip');
  let inst = instrumentPref(ctx);
  const row = el('div', 'gc-strip-row');
  row.setAttribute('role', 'list');
  row.setAttribute('aria-label', tr(t, 'Chords'));
  const picker = instrumentPicker(ctx, inst, (v) => {
    inst = v;
    fill();
  });
  root.append(picker.el, row);

  // Errors go to the caller (the app shows them).
  let path = `/api/chart_chords?song=${encodeURIComponent(String(songId))}`;
  const semis = Math.trunc(Number(transpose) || 0);
  if (semis) path += `&transpose=${semis}`;
  if (simplify) path += '&simplify=true';
  const res = await ctx.api.get(path);
  const chords = arr(res && res.chords).map(String).filter((c) => c.trim() !== '');
  if (!chords.length) {
    root.hidden = true;
    return root;
  }

  let gen = 0;
  function card(name, my) {
    const item = el('div', 'gc-strip-item');
    item.setAttribute('role', 'listitem');
    const b = el('button', 'gc-card gc-strip-card');
    b.type = 'button';
    const hint = tr(t, 'Show {chord} larger, with other ways to play it', { chord: name });
    b.setAttribute('aria-label', `${name}. ${hint}`);
    b.title = hint;
    const label = el('span', 'gc-strip-name', name);
    label.setAttribute('aria-hidden', 'true');
    const pic = el('span', 'gc-strip-pic');
    pic.setAttribute('aria-hidden', 'true');
    pic.appendChild(el('span', 'gc-strip-wait'));
    b.append(label, pic);
    b.addEventListener('click', () => {
      openChordDialog(ctx, name, songId).catch(() => {});
    });
    const asked = inst;
    loadChord(ctx, name, asked, songId).then(
      (d) => {
        if (my !== gen) return;
        pic.replaceChildren(d
          ? diagramSvg({ ...d, instrument: asked }, 0, { size: 'small', t })
          : el('span', 'gc-strip-unknown', '?'));
      },
      () => {
        if (my !== gen) return;
        pic.replaceChildren(el('span', 'gc-strip-unknown', '?'));
      },
    );
    item.appendChild(b);
    return item;
  }
  function fill() {
    gen += 1;
    const my = gen;
    row.replaceChildren(...chords.map((c) => card(c, my)));
  }

  // Follow the instrument chosen elsewhere (the dialog, another strip);
  // a strip no longer on the page stops listening.
  function onInstrument(e) {
    if (!root.isConnected) {
      document.removeEventListener(PREF_EVENT, onInstrument);
      return;
    }
    const v = e.detail;
    if (v === inst || !INSTRUMENTS.includes(v)) return;
    inst = v;
    picker.select(v);
    fill();
  }
  document.addEventListener(PREF_EVENT, onInstrument);

  fill();
  return root;
}
