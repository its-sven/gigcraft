// GigCraft in the browser: login, songs, setlists, stage, music reference, users.
// Plain ES module, no build step. Every UI text goes through t() (English → German).
// The DOM is built with createElement and textContent only: no innerHTML with
// library text, no inline code or styles (the server's Content-Security-Policy).

import { openChordDialog, chordStrip } from "/chords.js";
import { renderReference } from "/reference.js";

// ---------------------------------------------------------------- i18n

// Marks a text for translation without translating it yet (labels in tables).
const N = (s) => s;

const DE = {
  // Shell and navigation
  "Songs": "Songs",
  "Setlists": "Setlisten",
  "Stage": "Bühne",
  "Reference": "Referenz",
  "Main": "Hauptmenü",
  "Library": "Bibliothek",
  "Undo": "Widerrufen",
  "Redo": "Wiederholen",
  "Undo: {what}": "Widerrufen: {what}",
  "Redo: {what}": "Wiederholen: {what}",
  "Nothing to undo": "Nichts zu widerrufen",
  "Nothing to redo": "Nichts zu wiederholen",
  "Language": "Sprache",
  "Account": "Konto",
  "Change password": "Passwort ändern",
  "Users": "Benutzer",
  "Log out": "Abmelden",
  "Role: {role}": "Rolle: {role}",
  "viewer": "Zuschauer",
  "member": "Bandmitglied",
  "leader": "Bandleader",
  "admin": "Admin",
  "Close": "Schließen",
  "Cancel": "Abbrechen",
  "Save": "Speichern",
  "Edit": "Bearbeiten",
  "Done": "Fertig",
  "Remove": "Entfernen",
  "Delete": "Löschen",
  "Back": "Zurück",
  "Retry": "Erneut versuchen",
  "More": "Mehr",
  "Copied.": "Kopiert.",
  "Copy": "Kopieren",
  "Select all and copy.": "Alles auswählen und kopieren.",
  "Not found.": "Nicht gefunden.",
  "The server cannot be reached.": "Der Server ist nicht erreichbar.",
  "Something went wrong.": "Etwas ist schiefgegangen.",
  "Your session has ended. Please log in again.": "Deine Sitzung ist abgelaufen. Bitte melde dich erneut an.",
  "Preparing download…": "Download wird vorbereitet…",
  "The file is larger than 50 MB.": "Die Datei ist größer als 50 MB.",
  "Uploading…": "Wird hochgeladen…",

  // Login
  "Log in": "Anmelden",
  "User": "Benutzer",
  "Password": "Passwort",
  "Songs, charts and setlists for the band.": "Songs, Charts und Setlisten für die Band.",
  "Wrong user name or password.": "Benutzername oder Passwort ist falsch.",
  "Too many attempts. Wait a minute and try again.": "Zu viele Versuche. Warte eine Minute und versuche es erneut.",
  "Enter your user name and password.": "Gib Benutzername und Passwort ein.",

  // Password and users
  "Current password": "Aktuelles Passwort",
  "New password": "Neues Passwort",
  "Repeat new password": "Neues Passwort wiederholen",
  "At least 10 characters.": "Mindestens 10 Zeichen.",
  "The new password needs at least 10 characters.": "Das neue Passwort braucht mindestens 10 Zeichen.",
  "The two new passwords differ.": "Die beiden neuen Passwörter sind verschieden.",
  "Password changed.": "Passwort geändert.",
  "Add user": "Benutzer hinzufügen",
  "Name": "Name",
  "Role": "Rolle",
  "Reset password": "Passwort zurücksetzen",
  "Reset password for {name}": "Passwort für {name} zurücksetzen",
  "Remove {name}?": "{name} entfernen?",
  "{name} can no longer log in.": "{name} kann sich dann nicht mehr anmelden.",
  "(you)": "(du)",
  "User saved.": "Benutzer gespeichert.",
  "User removed.": "Benutzer entfernt.",
  "Viewers read songs and setlists and follow the stage. Members also write notes. Leaders change everything. Admins also manage users.":
    "Zuschauer lesen Songs und Setlisten und folgen der Bühne. Bandmitglieder schreiben auch Notizen. Bandleader ändern alles. Admins verwalten auch die Benutzer.",
  "A user needs a name.": "Ein Benutzer braucht einen Namen.",

  // Songs list and import
  "New song": "Neuer Song",
  "Import": "Importieren",
  "Search the library": "Bibliothek durchsuchen",
  "No songs yet.": "Noch keine Songs.",
  "No song matches.": "Kein Song passt.",
  "Import file…": "Datei importieren…",
  "GigCraft packages (.gigcraft), ChordPro, OnSong, OpenSong, text, BandHelper TSV, CSV, Cuebook libraries, web links and saved Ultimate Guitar pages.":
    "GigCraft-Pakete (.gigcraft), ChordPro, OnSong, OpenSong, Text, BandHelper-TSV, CSV, Cuebook-Bibliotheken, Web-Links und gespeicherte Ultimate-Guitar-Seiten.",
  "Paste a song (ChordPro or chords over lyrics) or Ultimate Guitar links.": "Einen Song einfügen (ChordPro oder Akkorde über dem Text) oder Ultimate-Guitar-Links.",
  "Paste…": "Einfügen…",
  "Add the pasted song to the library": "Den eingefügten Song in die Bibliothek aufnehmen",
  "Paste something first.": "Füge zuerst etwas ein.",
  "Songs: {created} new, {updated} updated.": "Songs: {created} neu, {updated} aktualisiert.",
  "Setlists: {n}.": "Setlisten: {n}.",
  "Warnings: {n} – see the songs' notes.": "Warnungen: {n} – siehe Notizen der Songs.",
  "This is a playlist link. Save the playlist page in your browser and import the file.":
    "Das ist ein Playlist-Link. Speichere die Playlist-Seite im Browser und importiere die Datei.",
  "Setlist “{name}”: {songs} songs, {new} new in the library.": "Setliste „{name}“: {songs} Songs, {new} neu in der Bibliothek.",

  // Song
  "Key": "Tonart",
  "BPM": "BPM",
  "Time": "Takt",
  "Capo": "Kapo",
  "Length": "Länge",
  "Transpose": "Transponiert",
  "Transpose down": "Einen Halbton tiefer",
  "Transpose up": "Einen Halbton höher",
  "Keep this key": "Diese Tonart übernehmen",
  "Simple chords": "Einfache Akkorde",
  "Chord diagrams": "Griffbilder",
  "Chord {name}": "Akkord {name}",
  "Export": "Exportieren",
  "Copy as text": "Als Text kopieren",
  "ChordPro file": "ChordPro-Datei",
  "PDF": "PDF",
  "GigCraft package": "GigCraft-Paket",
  "Move to trash": "In den Papierkorb",
  "Move “{title}” to the library's trash? Undo brings it back.": "„{title}“ in den Papierkorb der Bibliothek legen? Widerrufen holt den Song zurück.",
  "“{title}” moved to the library's trash (Undo brings it back).": "„{title}“ liegt im Papierkorb der Bibliothek (Widerrufen holt den Song zurück).",
  "No chart.": "Kein Chart.",
  "No chart. Edit the song to add one, or attach a PDF.": "Kein Chart. Bearbeite den Song, um eines einzufügen, oder hänge ein PDF an.",
  "Notes": "Notizen",
  "Attachments": "Anhänge",
  "Attach file…": "Datei anhängen…",
  "File attached.": "Datei angehängt.",
  "Remove attachment": "Anhang entfernen",
  "Remove the attachment “{name}”? The file goes to the library's trash.": "Den Anhang „{name}“ entfernen? Die Datei kommt in den Papierkorb der Bibliothek.",
  "Check": "Prüfen",
  "Song key is now {key}.": "Die Tonart des Songs ist jetzt {key}.",
  "The chart's chords move for good; the key moves along.": "Die Akkorde im Chart werden dauerhaft verschoben; die Tonart wandert mit.",
  "Chorus": "Refrain",
  "Note…": "Notiz…",
  "Add note": "Notiz hinzufügen",
  "Edit note": "Notiz bearbeiten",
  "Delete note": "Notiz löschen",
  "Note": "Notiz",
  "Who sees it": "Wer sie sieht",
  "Mine": "Meine",
  "Band": "Band",
  "Band notes also show on stage and in live sessions.": "Band-Notizen erscheinen auch auf der Bühne und in Live-Sitzungen.",
  "The note is empty.": "Die Notiz ist leer.",
  "pdf": "PDF",
  "image": "Bild",
  "audio": "Audio",
  "midi": "MIDI",
  "text": "Text",
  "other": "Datei",

  // Song editor
  "Edit song": "Song bearbeiten",
  "Title": "Titel",
  "Artist": "Interpret",
  "Tempo (BPM)": "Tempo (BPM)",
  "Duration (m:ss)": "Dauer (m:ss)",
  "Tags (comma)": "Tags (Komma)",
  "Chart (ChordPro)": "Chart (ChordPro)",
  "Chords in [brackets] before the syllable, e.g. [G]Hello [C]world. Sections: {start_of_chorus} … {end_of_chorus}.":
    "Akkorde in [Klammern] vor der Silbe, z. B. [G]Hallo [C]Welt. Abschnitte: {start_of_chorus} … {end_of_chorus}.",
  "A song needs a title.": "Ein Song braucht einen Titel.",
  "Tempo “{value}” is not a number": "Tempo „{value}“ ist keine Zahl",
  "Capo must be a fret from 0 to 24.": "Der Kapo muss ein Bund von 0 bis 24 sein.",
  "Duration must be m:ss or seconds.": "Die Dauer muss m:ss oder Sekunden sein.",
  "Discard your changes?": "Deine Änderungen verwerfen?",
  "Discard": "Verwerfen",
  "Saved.": "Gespeichert.",

  // Setlists
  "New setlist": "Neue Setliste",
  "No setlists yet.": "Noch keine Setlisten.",
  "{n} songs": "{n} Songs",
  "Date": "Datum",
  "Total": "Gesamt",
  "Optional": "Optional",
  "optional": "optional",
  "Break": "Pause",
  "{n} min": "{n} min",
  "Perform": "Auftritt",
  "Add song": "Song hinzufügen",
  "Add break": "Pause hinzufügen",
  "Add set": "Set hinzufügen",
  "Rename set": "Set umbenennen",
  "Remove set": "Set entfernen",
  "Set {n}": "Set {n}",
  "Set name": "Name des Sets",
  "Remove the set “{name}” and its songs?": "Das Set „{name}“ mit seinen Songs entfernen?",
  "Move up": "Nach oben",
  "Move down": "Nach unten",
  "Change for this gig": "Für diesen Gig ändern",
  "Key for this gig": "Tonart für diesen Gig",
  "Note for this gig": "Notiz für diesen Gig",
  "Play only if there is time": "Nur spielen, wenn Zeit ist",
  "Label": "Bezeichnung",
  "Minutes": "Minuten",
  "(missing song)": "(fehlender Song)",
  "(no songs)": "(keine Songs)",
  "This set is empty.": "Dieses Set ist leer.",
  "Name, date and notes": "Name, Datum und Notizen",
  "A setlist needs a name.": "Eine Setliste braucht einen Namen.",
  "Setlist moved to the library's trash (Undo brings it back).": "Setliste liegt im Papierkorb der Bibliothek (Widerrufen holt sie zurück).",
  "Move “{name}” to the library's trash? Undo brings it back.": "„{name}“ in den Papierkorb der Bibliothek legen? Widerrufen holt sie zurück.",
  "PDF with all charts": "PDF mit allen Charts",
  "Added “{title}”.": "„{title}“ hinzugefügt.",
  "Search songs": "Songs suchen",
  "{n} songs without a length": "{n} Songs ohne Länge",
  "Remove “{title}” from this set?": "„{title}“ aus diesem Set entfernen?",

  // Stage
  "No show is running.": "Es läuft kein Auftritt.",
  "Start a setlist:": "Eine Setliste starten:",
  "When the band leader starts a setlist, it shows here.": "Sobald der Bandleader eine Setliste startet, erscheint sie hier.",
  "Rehearsal": "Probe",
  "Previous": "Zurück",
  "Next": "Weiter",
  "Stop": "Stopp",
  "Leave perform mode for everyone?": "Den Auftritt für alle beenden?",
  "Up next: {title}": "Als Nächstes: {title}",
  "Up next: break {minutes} min": "Als Nächstes: Pause {minutes} min",
  "Up next: (missing song)": "Als Nächstes: (fehlender Song)",
  "Last song": "Letzter Song",
  "This song is no longer in the library.": "Dieser Song ist nicht mehr in der Bibliothek.",
  "Smaller text": "Kleinere Schrift",
  "Larger text": "Größere Schrift",
  "Start": "Starten",
  "Offline – trying again…": "Offline – neuer Versuch…",
  "Here: {names}": "Dabei: {names}",
  "Arrows: previous / next · Space, Page keys: scroll": "Pfeiltasten: zurück / weiter · Leertaste, Bildtasten: blättern",

  // Reference
  "Music reference": "Musik-Referenz",

  // Undo labels
  "Change song": "Song ändern",
  "Transpose song": "Song transponieren",
  "Change note": "Notiz ändern",
  "Change setlist": "Setliste ändern",
  "Move setlist to trash": "Setliste in den Papierkorb",
  "Move song to trash": "Song in den Papierkorb",
  "Attach file": "Datei anhängen",

  // Used by chords.js and reference.js
  "Guitar": "Gitarre",
  "Ukulele": "Ukulele",
  "Piano": "Klavier",
  "Shape {n} of {count}": "Griff {n} von {count}",
  "Root position": "Grundstellung",
  "Inversion {n}": "Umkehrung {n}",
  "Chord tones": "Töne",
  "Intervals": "Intervalle",
  "Capo {n}": "Kapo {n}",
  "GigCraft does not know this chord.": "GigCraft kennt diesen Akkord nicht.",
  "Previous shape": "Vorheriger Griff",
  "Next shape": "Nächster Griff",
  "Search: dorian, drop d, maj7, fermata…": "Suche: dorisch, drop d, maj7, Fermate…",
  "No results": "Keine Treffer",
  "Chapters": "Kapitel",
  "Instrument": "Instrument",
  "Parts": "Teile",
  "Capo {fret}": "Kapo {fret}",
  "Chord {chord}": "Akkord {chord}",
  "Chords": "Akkorde",
  "Clear": "Leeren",
  "Loading…": "Wird geladen…",
  "Nothing found.": "Nichts gefunden.",
  "No diagram": "Kein Griffbild",
  "No diagram for this chord on this instrument.": "Kein Griffbild für diesen Akkord auf diesem Instrument.",
  "Could not load the chord: {error}": "Der Akkord konnte nicht geladen werden: {error}",
  "Could not load the chords: {error}": "Die Akkorde konnten nicht geladen werden: {error}",
  "Could not load the reference: {error}": "Die Referenz konnte nicht geladen werden: {error}",
  "Search the reference": "Referenz durchsuchen",
  "Show {chord} larger, with other ways to play it": "{chord} größer zeigen, mit anderen Griffen",
  "{chord}: frets {frets}": "{chord}: Bünde {frets}",
  "Tuning": "Stimmung",
};

const prefs = {
  get(key, dflt) {
    try {
      const v = localStorage.getItem("gc." + key);
      return v == null ? dflt : JSON.parse(v);
    } catch {
      return dflt;
    }
  },
  set(key, value) {
    try { localStorage.setItem("gc." + key, JSON.stringify(value)); } catch { /* private mode */ }
  },
};

let lang = prefs.get("lang", (navigator.language || "").toLowerCase().startsWith("de") ? "de" : "en");
if (lang !== "de" && lang !== "en") lang = "en";

function t(en, vars) {
  let s = lang === "de" && DE[en] != null ? DE[en] : en;
  if (vars) s = s.replace(/\{(\w+)\}/g, (m, k) => (k in vars ? String(vars[k]) : m));
  return s;
}

// What undo/redo would take back, by command id.
const UNDO_LABELS = {
  "song.create": N("New song"),
  "song.update": N("Change song"),
  "song.trash": N("Move song to trash"),
  "song.transpose": N("Transpose song"),
  "song.note_add": N("Add note"),
  "song.note_update": N("Change note"),
  "song.note_remove": N("Delete note"),
  "song.attach": N("Attach file"),
  "song.detach": N("Remove attachment"),
  "setlist.create": N("New setlist"),
  "setlist.trash": N("Move setlist to trash"),
  "import.text": N("Import"),
  "import.file": N("Import"),
  "import.package": N("Import"),
};
function undoLabel(id) {
  if (!id) return "";
  if (UNDO_LABELS[id]) return t(UNDO_LABELS[id]);
  if (id.startsWith("setlist.")) return t("Change setlist");
  if (id.startsWith("import.")) return t("Import");
  return id;
}

// ---------------------------------------------------------------- API

function apiError(status, code, message) {
  const err = new Error(message || t("Something went wrong."));
  err.status = status;
  err.code = code;
  return err;
}

async function handle(res) {
  if (res.ok) {
    if (res.status === 204) return null;
    const type = res.headers.get("Content-Type") || "";
    if (type.includes("json")) return res.json();
    return res.text();
  }
  let code = "error";
  let message = "";
  try {
    const j = await res.json();
    if (j && j.error) {
      code = j.error.code || code;
      message = j.error.message || "";
    }
  } catch { /* not JSON */ }
  if (!message) message = res.status === 404 ? t("Not found.") : `HTTP ${res.status}`;
  if (res.status === 401 && code !== "login_failed") onUnauthorized();
  throw apiError(res.status, code, message);
}

async function request(method, path, body) {
  const headers = {};
  if (method !== "GET") headers["X-GigCraft"] = "1";
  let payload;
  if (body !== undefined) {
    headers["Content-Type"] = "application/json";
    payload = JSON.stringify(body);
  }
  let res;
  try {
    res = await fetch(path, { method, headers, body: payload, credentials: "same-origin", cache: "no-store" });
  } catch {
    throw apiError(0, "offline", t("The server cannot be reached."));
  }
  return handle(res);
}

const api = {
  get: (path) => request("GET", path),
  post: (path, body) => request("POST", path, body === undefined ? {} : body),
  del: (path) => request("DELETE", path),
  async run(id, params) {
    const out = await request("POST", "/api/run", { id, params: params || {} });
    noteRevision(out);
    return out;
  },
};

async function upload(kind, file, extra) {
  if (file.size > 50 * 1024 * 1024) throw apiError(413, "too_large", t("The file is larger than 50 MB."));
  const q = new URLSearchParams({ kind, ...(extra || {}) });
  let res;
  try {
    res = await fetch("/api/upload?" + q.toString(), {
      method: "POST",
      headers: {
        "X-GigCraft": "1",
        "Content-Type": "application/octet-stream",
        "X-File-Name": encodeURIComponent(file.name || "file"),
      },
      body: file,
      credentials: "same-origin",
    });
  } catch {
    throw apiError(0, "offline", t("The server cannot be reached."));
  }
  const out = await handle(res);
  noteRevision(out);
  return out;
}

function fileNameFrom(disposition) {
  if (!disposition) return null;
  const star = /filename\*\s*=\s*UTF-8''([^;]+)/i.exec(disposition);
  if (star) {
    try { return decodeURIComponent(star[1].trim()); } catch { /* fall through */ }
  }
  const plain = /filename\s*=\s*"([^"]+)"/i.exec(disposition) || /filename\s*=\s*([^;]+)/i.exec(disposition);
  return plain ? plain[1].trim() : null;
}

function safeName(s) {
  const clean = String(s || "").replace(/[\\/:*?"<>|\u0000-\u001f]+/g, " ").replace(/\s+/g, " ").trim().slice(0, 80);
  return clean || "GigCraft";
}

function saveBlob(blob, name) {
  const url = URL.createObjectURL(blob);
  const a = h("a", { href: url, download: name });
  a.hidden = true;
  document.body.append(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 60000);
}

async function download(id, params, fallbackName) {
  toast(t("Preparing download…"), "info", 2500);
  let res;
  try {
    res = await fetch("/api/download", {
      method: "POST",
      headers: { "X-GigCraft": "1", "Content-Type": "application/json" },
      body: JSON.stringify({ id, params: params || {} }),
      credentials: "same-origin",
    });
  } catch {
    throw apiError(0, "offline", t("The server cannot be reached."));
  }
  if (!res.ok) await handle(res);
  const blob = await res.blob();
  saveBlob(blob, fileNameFrom(res.headers.get("Content-Disposition")) || fallbackName);
  hideToast();
}

// The shared context for chords.js and reference.js.
const ctx = {
  api: { get: api.get, post: api.post, run: api.run },
  t,
  prefs,
  get lang() { return lang; },
};

// ---------------------------------------------------------------- DOM helpers

function h(tag, props, ...kids) {
  const el = document.createElement(tag);
  if (props) {
    for (const [k, v] of Object.entries(props)) {
      if (v == null || v === false) continue;
      if (k === "class") el.className = v;
      else if (k === "text") el.textContent = v;
      else if (k === "dataset") Object.assign(el.dataset, v);
      else if (k.startsWith("on") && typeof v === "function") el.addEventListener(k.slice(2), v);
      else if (k === "value" || k === "checked" || k === "disabled" || k === "selected") el[k] = v;
      else el.setAttribute(k, v === true ? "" : String(v));
    }
  }
  for (const kid of kids.flat(Infinity)) {
    if (kid == null || kid === false) continue;
    el.append(kid instanceof Node ? kid : String(kid));
  }
  return el;
}

const SVG = "http://www.w3.org/2000/svg";
const ICONS = {
  songs: "M9 18V5l11-2v13M9 18a3 3 0 1 1-6 0 3 3 0 0 1 6 0zM20 16a3 3 0 1 1-6 0 3 3 0 0 1 6 0z",
  setlists: "M9 6h11M9 12h11M9 18h11M4.5 6h.01M4.5 12h.01M4.5 18h.01",
  stage: "M3 5h18v11H3zM8 20h8M12 16v4",
  reference: "M4 5.5A2.5 2.5 0 0 1 6.5 3H20v15H6.5A2.5 2.5 0 0 0 4 20.5zM4 20.5A2.5 2.5 0 0 0 6.5 23H20v-5M8 7h8",
  undo: "M9 14 4 9l5-5M4 9h10.5a5.5 5.5 0 0 1 0 11H11",
  redo: "M15 14l5-5-5-5M20 9H9.5a5.5 5.5 0 0 0 0 11H13",
  user: "M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM4 21a8 8 0 0 1 16 0",
  users: "M9 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM2 21a7 7 0 0 1 14 0M16 3.5a4 4 0 0 1 0 7.5M18 14a6 6 0 0 1 4 7",
  key: "M7 11V8a5 5 0 0 1 10 0v3M5 11h14v10H5zM12 15v2",
  logout: "M15 4h4v16h-4M10 8l-4 4 4 4M6 12h11",
  search: "M11 18a7 7 0 1 0 0-14 7 7 0 0 0 0 14zM20 20l-4-4",
  plus: "M12 5v14M5 12h14",
  minus: "M5 12h14",
  x: "M6 6l12 12M18 6 6 18",
  edit: "M4 20h4L19 9a2.8 2.8 0 0 0-4-4L4 16v4zM13.5 6.5l4 4",
  trash: "M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v5M14 11v5",
  export: "M12 3v12M7 8l5-5 5 5M5 14v6h14v-6",
  import: "M12 15V3M7 10l5 5 5-5M5 14v6h14v-6",
  note: "M4 5h16v11H10l-4.5 4V16H4z",
  up: "M12 19V5M6 11l6-6 6 6",
  down: "M12 5v14M6 13l6 6 6-6",
  left: "M15 6l-6 6 6 6",
  right: "M9 6l6 6-6 6",
  stop: "M6 6h12v12H6z",
  check: "M5 12.5l4.5 4.5L19 7.5",
  more: "M5 12h.01M12 12h.01M19 12h.01",
  clip: "M20.5 11.5l-8.3 8.3a5 5 0 0 1-7-7l8.3-8.3a3.4 3.4 0 0 1 4.8 4.8l-8.3 8.3a1.7 1.7 0 0 1-2.4-2.4l7.6-7.6",
  copy: "M9 9h11v11H9zM5 15H4V4h11v1",
  file: "M14 3H6v18h12V7zM14 3v4h4",
  play: "M7 4v16l13-8z",
  grid: "M6 4h12M6 4v16M18 4v16M10 4v16M14 4v16M6 9h12M6 14h12",
  simple: "M4 7h16M4 12h10M4 17h6",
  coffee: "M4 9h12v5a5 5 0 0 1-5 5H9a5 5 0 0 1-5-5zM16 11h2a2 2 0 0 1 0 4h-2M8 3v3M12 3v3",
  textSmall: "M5 18 9 7l4 11M6.5 14h5M16 12h5",
  textLarge: "M3 19 8.5 5 14 19M5 14.5h7M18 9v6M15 12h6",
  pencil: "M4 20h4L19 9a2.8 2.8 0 0 0-4-4L4 16v4z",
  layers: "M12 3 2 8l10 5 10-5zM2 13l10 5 10-5",
};

function icon(name) {
  const s = document.createElementNS(SVG, "svg");
  s.setAttribute("class", "gc-icon");
  s.setAttribute("viewBox", "0 0 24 24");
  s.setAttribute("aria-hidden", "true");
  s.setAttribute("focusable", "false");
  const p = document.createElementNS(SVG, "path");
  p.setAttribute("d", ICONS[name] || ICONS.more);
  if (name === "more") p.setAttribute("stroke-width", "3");
  s.append(p);
  return s;
}

function iconBtn(name, label, onclick, extra) {
  const b = h("button", { type: "button", class: "gc-icon-btn" + (extra && extra.small ? " small" : ""), "aria-label": label, title: label, onclick });
  if (extra && extra.fk) b.dataset.fk = extra.fk;
  b.append(icon(name));
  return b;
}

function btn(label, onclick, opts) {
  const o = opts || {};
  const b = h("button", { type: o.submit ? "submit" : "button", class: "gc-btn" + (o.primary ? " primary" : "") + (o.danger ? " danger" : "") + (o.small ? " small" : ""), onclick });
  if (o.icon) b.append(icon(o.icon));
  b.append(h("span", {}, label));
  if (o.pressed != null) b.setAttribute("aria-pressed", o.pressed ? "true" : "false");
  if (o.fk) b.dataset.fk = o.fk;
  if (o.title) b.title = o.title;
  return b;
}

// Runs an async click handler; errors go to the toast; the button waits meanwhile.
function busy(fn) {
  return async (ev) => {
    const b = ev && ev.currentTarget instanceof HTMLButtonElement ? ev.currentTarget : null;
    if (b) b.disabled = true;
    try {
      await fn(ev);
    } catch (e) {
      showError(e);
    } finally {
      if (b && b.isConnected) b.disabled = false;
    }
  };
}

function readout(label, value, big) {
  return h("span", { class: "readout" + (big ? " big" : "") }, h("small", {}, label), h("span", { class: "sr" }, ": "), h("b", {}, value));
}

function chip(text, cls) {
  return h("span", { class: "gc-chip" + (cls ? " " + cls : "") }, text);
}

function segmented(options, value, onChange, label) {
  const g = h("div", { class: "gc-segmented", role: "group", "aria-label": label || null });
  for (const [val, text] of options) {
    const b = h("button", { type: "button", class: val === value ? "on" : "", "aria-pressed": val === value ? "true" : "false" }, text);
    b.addEventListener("click", () => {
      for (const x of g.children) { x.classList.remove("on"); x.setAttribute("aria-pressed", "false"); }
      b.classList.add("on");
      b.setAttribute("aria-pressed", "true");
      onChange(val);
    });
    g.append(b);
  }
  return g;
}

function field(label, input, cls) {
  return h("label", { class: "field" + (cls ? " " + cls : "") }, h("span", {}, label), input);
}

function fmtDuration(secs) {
  if (secs == null || !isFinite(secs)) return "";
  const s = Math.max(0, Math.round(secs));
  const hrs = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const r = String(s % 60).padStart(2, "0");
  return hrs ? `${hrs}:${String(m).padStart(2, "0")}:${r}` : `${m}:${r}`;
}

function fmtDate(d) {
  if (!d) return "";
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(d);
  if (!m) return d;
  const date = new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3]));
  try {
    return date.toLocaleDateString(lang === "de" ? "de-DE" : "en-GB", { weekday: "short", year: "numeric", month: "short", day: "numeric" });
  } catch {
    return d;
  }
}

function fmtBpm(v) {
  if (v == null) return "";
  return Number.isInteger(v) ? String(v) : String(Math.round(v * 10) / 10);
}

function signed(n) {
  return n > 0 ? "+" + n : n < 0 ? "−" + Math.abs(n) : "0";
}

// A key name moved by semitones, in the usual spelling (Bb, Eb, F#; minor keys G#m, C#m).
function transposeKey(key, semis) {
  if (!key || !semis) return key || "";
  const m = /^\s*([A-Ga-g])([#b♯♭]?)(.*)$/.exec(key);
  if (!m) return key;
  const base = { C: 0, D: 2, E: 4, F: 5, G: 7, A: 9, B: 11 }[m[1].toUpperCase()];
  const acc = m[2] === "#" || m[2] === "♯" ? 1 : m[2] === "b" || m[2] === "♭" ? -1 : 0;
  const n = (((base + acc + semis) % 12) + 12) % 12;
  const minor = /^\s*(m(?!aj)|min|-)/i.test(m[3]);
  const major = ["C", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];
  const minr = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "G#", "A", "Bb", "B"];
  return (minor ? minr : major)[n] + m[3];
}

function normalize(s) {
  return String(s || "").normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();
}

// ---------------------------------------------------------------- toast

let toastTimer = null;
function toast(message, kind, ms) {
  const el = document.getElementById("toast");
  if (!el) return;
  el.textContent = message;
  el.className = kind || "";
  el.setAttribute("role", kind === "ok" || kind === "info" ? "status" : "alert");
  el.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(hideToast, ms || 6000);
}
function hideToast() {
  const el = document.getElementById("toast");
  if (el) el.hidden = true;
  clearTimeout(toastTimer);
}
function showError(e) {
  if (e && e.status === 401 && e.code !== "login_failed") return;
  toast((e && e.message) || t("Something went wrong."), "error");
}

// ---------------------------------------------------------------- dialogs

const dialogStack = [];

function dialog(title, build, opts) {
  const o = opts || {};
  const opener = document.activeElement;
  const backdrop = h("div", { class: "gc-dialog-backdrop" });
  const box = h("div", { class: "gc-dialog" + (o.wide ? " wide" : ""), role: "dialog", "aria-modal": "true", "aria-label": title, tabindex: "-1" });
  const entry = { close: null, backdrop };
  const close = () => {
    if (!backdrop.isConnected) return;
    backdrop.remove();
    const i = dialogStack.indexOf(entry);
    if (i >= 0) dialogStack.splice(i, 1);
    document.removeEventListener("keydown", onKey, true);
    if (opener && opener.isConnected && typeof opener.focus === "function") opener.focus({ preventScroll: true });
    if (o.onClose) o.onClose();
  };
  entry.close = close;
  const onKey = (e) => {
    if (dialogStack[dialogStack.length - 1] !== entry) return;
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      close();
    } else if (e.key === "Tab") {
      const items = [...box.querySelectorAll("button, [href], input, select, textarea, [tabindex]:not([tabindex='-1'])")].filter((x) => !x.disabled && x.offsetParent !== null);
      if (!items.length) return;
      const first = items[0];
      const last = items[items.length - 1];
      if (e.shiftKey && (document.activeElement === first || !box.contains(document.activeElement))) { e.preventDefault(); last.focus(); }
      else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first.focus(); }
    }
  };
  const head = h("div", { class: "gc-dialog-head" }, h("h2", {}, title), iconBtn("x", t("Close"), close));
  const body = h("div", { class: "gc-dialog-body" });
  box.append(head, body);
  backdrop.append(box);
  let downOnBackdrop = false;
  backdrop.addEventListener("pointerdown", (e) => { downOnBackdrop = e.target === backdrop; });
  backdrop.addEventListener("click", (e) => { if (e.target === backdrop && downOnBackdrop) close(); });
  document.addEventListener("keydown", onKey, true);
  dialogStack.push(entry);
  document.body.append(backdrop);
  build(body, close);
  const first = box.querySelector("[autofocus]") || box.querySelector("input:not([type='checkbox']):not([hidden]):not([readonly]), textarea, select") || head.querySelector("button");
  if (first) first.focus();
  return { close, body };
}

function closeAllDialogs() {
  while (dialogStack.length) dialogStack[dialogStack.length - 1].close();
  document.querySelectorAll(".gc-dialog-backdrop").forEach((d) => d.remove());
}

function actions(...kids) {
  return h("div", { class: "gc-dialog-actions" }, ...kids);
}

function confirmDialog(message, okLabel, danger) {
  return new Promise((resolve) => {
    let answer = false;
    dialog(okLabel, (body, close) => {
      const ok = btn(okLabel, () => { answer = true; close(); }, { primary: !danger, danger });
      body.append(h("p", {}, message), actions(btn(t("Cancel"), close), ok));
      setTimeout(() => ok.focus(), 0);
    }, { onClose: () => resolve(answer) });
  });
}

function promptDialog(title, label, value, okLabel) {
  return new Promise((resolve) => {
    let answer = null;
    dialog(title, (body, close) => {
      const input = h("input", { value: value || "", maxlength: "200" });
      const form = h("form", { class: "gc-dialog-body-form" }, field(label, input), actions(btn(t("Cancel"), close), btn(okLabel || t("Save"), null, { primary: true, submit: true })));
      form.addEventListener("submit", (e) => {
        e.preventDefault();
        answer = input.value.trim();
        close();
      });
      body.append(form);
      setTimeout(() => input.select(), 0);
    }, { onClose: () => resolve(answer) });
  });
}

async function copyText(text, title) {
  try {
    if (!navigator.clipboard || !window.isSecureContext) throw new Error("no clipboard");
    await navigator.clipboard.writeText(text);
    toast(t("Copied."), "ok", 2500);
  } catch {
    dialog(title || t("Copy"), (body, close) => {
      const area = h("textarea", { class: "code", readonly: true });
      area.value = text;
      body.append(h("p", { class: "hint" }, t("Select all and copy.")), area, actions(btn(t("Close"), close, { primary: true })));
      setTimeout(() => { area.focus(); area.select(); }, 0);
    }, { wide: true });
  }
}

// A small menu under a button; closes on a choice, Escape, a click outside or scrolling.
let openMenu = null;
function closeMenu() {
  if (!openMenu) return null;
  const m = openMenu;
  openMenu = null;
  m.el.remove();
  m.btn.setAttribute("aria-expanded", "false");
  document.removeEventListener("pointerdown", m.outside, true);
  document.removeEventListener("keydown", m.key, true);
  window.removeEventListener("scroll", m.scroll, true);
  window.removeEventListener("resize", m.scroll);
  return m.btn;
}
function popupMenu(anchor, items, head) {
  if (openMenu && openMenu.btn === anchor) { closeMenu(); return; }
  closeMenu();
  const el = h("div", { class: "gc-menu", role: "menu" });
  if (head) el.append(head);
  for (const it of items) {
    if (!it) continue;
    const b = h("button", { type: "button", role: "menuitem", class: it.danger ? "danger" : "" });
    if (it.icon) b.append(icon(it.icon));
    b.append(h("span", {}, it.label));
    b.addEventListener("click", () => {
      closeMenu();
      Promise.resolve().then(it.run).catch(showError);
    });
    el.append(b);
  }
  document.body.append(el);
  const r = anchor.getBoundingClientRect();
  const w = el.offsetWidth;
  const hgt = el.offsetHeight;
  const vw = document.documentElement.clientWidth;
  const left = Math.max(8, Math.min(r.right - w, vw - w - 8));
  const below = r.bottom + 6;
  const top = below + hgt > window.innerHeight - 8 && r.top - hgt - 6 > 8 ? r.top - hgt - 6 : below;
  el.style.left = left + "px";
  el.style.top = top + "px";
  anchor.setAttribute("aria-expanded", "true");
  const outside = (e) => { if (!el.contains(e.target) && !anchor.contains(e.target)) closeMenu(); };
  const key = (e) => {
    const list = [...el.querySelectorAll("button")];
    const i = list.indexOf(document.activeElement);
    if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); const b = closeMenu(); if (b) b.focus(); }
    else if (e.key === "ArrowDown") { e.preventDefault(); list[(i + 1) % list.length].focus(); }
    else if (e.key === "ArrowUp") { e.preventDefault(); list[(i - 1 + list.length) % list.length].focus(); }
    else if (e.key === "Tab") closeMenu();
  };
  const scroll = (e) => { if (!e || !el.contains(e.target)) closeMenu(); };
  openMenu = { el, btn: anchor, outside, key, scroll };
  document.addEventListener("pointerdown", outside, true);
  document.addEventListener("keydown", key, true);
  window.addEventListener("scroll", scroll, true);
  window.addEventListener("resize", scroll);
  const first = el.querySelector("button");
  if (first) first.focus({ preventScroll: true });
}

function menuButton(label, iconName, items, opts) {
  const b = opts && opts.iconOnly ? iconBtn(iconName, label) : btn(label, null, { icon: iconName });
  b.setAttribute("aria-haspopup", "menu");
  b.setAttribute("aria-expanded", "false");
  b.addEventListener("click", () => popupMenu(b, typeof items === "function" ? items() : items));
  return b;
}

// Picks a file with the system dialog.
function pickFile(accept) {
  return new Promise((resolve) => {
    const input = h("input", { type: "file", accept: accept || null });
    input.hidden = true;
    input.addEventListener("change", () => {
      resolve(input.files && input.files[0] ? input.files[0] : null);
      input.remove();
    });
    input.addEventListener("cancel", () => { resolve(null); input.remove(); });
    document.body.append(input);
    input.click();
  });
}

// ---------------------------------------------------------------- state

const RANK = { viewer: 0, member: 1, leader: 2, admin: 3 };
const state = {
  me: null,
  revision: null,
  undo: null,
  redo: null,
  view: null,
  pollTimer: null,
};
const can = (role) => !!state.me && (RANK[state.me.role] ?? -1) >= RANK[role];

function noteRevision(r) {
  if (!r || typeof r.revision !== "number") return;
  const changed = state.revision != null && r.revision !== state.revision;
  state.revision = r.revision;
  state.undo = r.undo ?? null;
  state.redo = r.redo ?? null;
  updateUndoButtons();
  if (changed) requestRefresh();
}

function onUnauthorized() {
  if (state.me) showLogin(t("Your session has ended. Please log in again."));
}

// ---------------------------------------------------------------- login

const root = () => document.getElementById("app");

function showLogin(message) {
  stopPolling();
  closeAllDialogs();
  closeMenu();
  runLeave();
  state.me = null;
  state.view = null;
  document.title = "GigCraft";
  const user = h("input", { id: "login-user", name: "username", autocomplete: "username", autocapitalize: "none", spellcheck: "false", maxlength: "64" });
  const pass = h("input", { id: "login-pass", name: "password", type: "password", autocomplete: "current-password", maxlength: "1024" });
  const err = h("p", { class: "form-error", role: "alert" }, message || "");
  const submit = btn(t("Log in"), null, { primary: true, submit: true });
  const form = h("form", { class: "login-card", "aria-labelledby": "login-title" },
    h("img", { class: "logo", src: "/icon.png", alt: "" }),
    h("h1", { id: "login-title" }, "GigCraft"),
    h("p", { class: "gc-muted" }, t("Songs, charts and setlists for the band.")),
    field(t("User"), user),
    field(t("Password"), pass),
    err,
    submit,
    h("div", { class: "lang" }, langSwitch(() => showLogin(err.textContent))));
  form.addEventListener("submit", async (e) => {
    e.preventDefault();
    if (!user.value.trim() || !pass.value) {
      err.textContent = t("Enter your user name and password.");
      return;
    }
    submit.disabled = true;
    err.textContent = "";
    try {
      await api.post("/api/login", { user: user.value.trim(), password: pass.value });
      state.me = await api.get("/api/me");
      await startApp();
    } catch (ex) {
      pass.value = "";
      err.textContent = ex.code === "login_failed" ? t("Wrong user name or password.")
        : ex.code === "rate_limited" ? t("Too many attempts. Wait a minute and try again.")
          : ex.message;
      submit.disabled = false;
      pass.focus();
    }
  });
  root().replaceChildren(h("div", { class: "login" }, form));
  (user.value ? pass : user).focus();
}

function langSwitch(after) {
  return segmented([["en", "EN"], ["de", "DE"]], lang, (v) => {
    lang = v;
    prefs.set("lang", v);
    document.documentElement.lang = v;
    after();
  }, t("Language"));
}

// ---------------------------------------------------------------- shell

const NAV = [
  ["songs", "#/songs", N("Songs"), "songs"],
  ["setlists", "#/setlists", N("Setlists"), "setlists"],
  ["stage", "#/stage", N("Stage"), "stage"],
  ["reference", "#/reference", N("Reference"), "reference"],
];

let undoBtn = null;
let redoBtn = null;
let mainEl = null;

function renderShell() {
  const me = state.me;
  const tabs = h("nav", { class: "tabs", "aria-label": t("Main") });
  for (const [key, href, label, ic] of NAV) {
    tabs.append(h("a", { href, dataset: { nav: key } }, icon(ic), h("span", {}, t(label))));
  }
  const actionsBox = h("div", { class: "top-actions" });
  undoBtn = redoBtn = null;
  if (can("leader")) {
    undoBtn = iconBtn("undo", t("Undo"), busy(() => api.run("edit.undo", {})));
    redoBtn = iconBtn("redo", t("Redo"), busy(() => api.run("edit.redo", {})));
    actionsBox.append(undoBtn, redoBtn);
  }
  actionsBox.append(langSwitch(() => { renderShell(); render({ keepScroll: true }); }));
  const userBtn = h("button", { type: "button", class: "gc-icon-btn user-btn", "aria-label": t("Account") + ": " + me.user, "aria-haspopup": "menu", "aria-expanded": "false" }, icon("user"), h("span", {}, me.user));
  userBtn.addEventListener("click", () => {
    const head = h("div", { class: "menu-head" }, h("b", {}, me.user), t("Role: {role}", { role: t(me.role) }), me.version ? h("div", {}, "GigCraft " + me.version) : null);
    popupMenu(userBtn, [
      { label: t("Change password"), icon: "key", run: passwordDialog },
      can("admin") && { label: t("Users"), icon: "users", run: () => go("#/users") },
      { label: t("Log out"), icon: "logout", run: logout },
    ], head);
  });
  actionsBox.append(userBtn);
  const brand = h("a", { class: "brand", href: "#/songs", "aria-label": "GigCraft – " + (me.library || "") },
    h("img", { src: "/icon.png", alt: "" }),
    h("span", { class: "lib" }, h("small", {}, "GigCraft"), h("b", {}, me.library || t("Library"))));
  const header = h("header", { class: "topbar" }, brand, tabs, actionsBox);
  mainEl = h("main", { id: "main", tabindex: "-1" });
  root().replaceChildren(header, mainEl);
  document.title = me.library ? `${me.library} – GigCraft` : "GigCraft";
  updateUndoButtons();
  updateNav();
}

function updateUndoButtons() {
  if (undoBtn) {
    undoBtn.disabled = !state.undo;
    const l = state.undo ? t("Undo: {what}", { what: undoLabel(state.undo) }) : t("Nothing to undo");
    undoBtn.title = l;
    undoBtn.setAttribute("aria-label", l);
  }
  if (redoBtn) {
    redoBtn.disabled = !state.redo;
    const l = state.redo ? t("Redo: {what}", { what: undoLabel(state.redo) }) : t("Nothing to redo");
    redoBtn.title = l;
    redoBtn.setAttribute("aria-label", l);
  }
}

function updateNav() {
  const current = state.view ? state.view.nav : null;
  document.querySelectorAll(".tabs a").forEach((a) => {
    if (a.dataset.nav === current) a.setAttribute("aria-current", "page");
    else a.removeAttribute("aria-current");
  });
}

async function logout() {
  try { await api.post("/api/logout", {}); } catch { /* the session is gone either way */ }
  showLogin();
}

function passwordDialog() {
  dialog(t("Change password"), (body, close) => {
    const old = h("input", { type: "password", autocomplete: "current-password" });
    const nw = h("input", { type: "password", autocomplete: "new-password", minlength: "10" });
    const again = h("input", { type: "password", autocomplete: "new-password", minlength: "10" });
    const err = h("p", { class: "form-error", role: "alert" });
    const form = h("form", {}, h("input", { type: "text", autocomplete: "username", value: state.me.user, hidden: true, readonly: true }),
      field(t("Current password"), old), field(t("New password"), nw), h("p", { class: "hint" }, t("At least 10 characters.")),
      field(t("Repeat new password"), again), err,
      actions(btn(t("Cancel"), close), btn(t("Change password"), null, { primary: true, submit: true })));
    form.addEventListener("submit", async (e) => {
      e.preventDefault();
      if (nw.value.length < 10) { err.textContent = t("The new password needs at least 10 characters."); return; }
      if (nw.value !== again.value) { err.textContent = t("The two new passwords differ."); return; }
      try {
        await api.post("/api/password", { old: old.value, new: nw.value });
        close();
        toast(t("Password changed."), "ok");
      } catch (ex) {
        err.textContent = ex.message;
      }
    });
    body.append(form);
  });
}

// ---------------------------------------------------------------- router

const ROUTES = [
  [/^#\/songs\/?$/, "songs", () => viewSongs],
  [/^#\/song\/new$/, "songs", () => (c, s) => viewSongEdit(c, s, null)],
  [/^#\/song\/([^/]+)\/edit$/, "songs", (m) => (c, s) => viewSongEdit(c, s, decodeURIComponent(m[1]))],
  [/^#\/song\/([^/]+)$/, "songs", (m) => (c, s) => viewSong(c, s, decodeURIComponent(m[1]))],
  [/^#\/setlists\/?$/, "setlists", () => viewSetlists],
  [/^#\/setlist\/([^/]+)$/, "setlists", (m) => (c, s) => viewSetlist(c, s, decodeURIComponent(m[1]))],
  [/^#\/stage$/, "stage", () => viewStage],
  [/^#\/reference$/, "reference", () => viewReference],
  [/^#\/users$/, "users", () => viewUsers],
];

function go(hash) {
  if (location.hash === hash) render();
  else location.hash = hash;
}

let renderSeq = 0;
let leaveFns = [];
let refreshPending = false;

function runLeave() {
  const fns = leaveFns;
  leaveFns = [];
  for (const fn of fns) {
    try { fn(); } catch { /* ignore */ }
  }
}

async function render(opts) {
  if (!state.me || !mainEl) return;
  const o = opts || {};
  const seq = ++renderSeq;
  runLeave();
  closeMenu();
  let hash = location.hash || "#/songs";
  let route = null;
  let match = null;
  for (const r of ROUTES) {
    match = r[0].exec(hash);
    if (match) { route = r; break; }
  }
  if (!route) {
    hash = "#/songs";
    history.replaceState(null, "", hash);
    route = ROUTES[0];
    match = route[0].exec(hash);
  }
  const scope = {
    seq,
    noRefresh: false,
    get alive() { return seq === renderSeq; },
    onLeave(fn) { if (seq !== renderSeq) fn(); else leaveFns.push(fn); },
  };
  state.view = { nav: route[1], scope };
  updateNav();
  const y = window.scrollY;
  const focusKey = document.activeElement && mainEl.contains(document.activeElement) ? document.activeElement.dataset.fk : null;
  const container = h("div", { class: "view" });
  try {
    await route[2](match)(container, scope);
  } catch (e) {
    if (seq !== renderSeq) return;
    if (e && e.status === 401) return;
    container.replaceChildren(errorBox(e));
  }
  if (seq !== renderSeq) return;
  mainEl.replaceChildren(container);
  if (o.keepScroll) window.scrollTo(0, y);
  else {
    window.scrollTo(0, 0);
    if (!o.initial) mainEl.focus({ preventScroll: true });
  }
  if (focusKey) {
    const again = mainEl.querySelector(`[data-fk="${CSS.escape(focusKey)}"]`);
    if (again && !again.disabled) again.focus({ preventScroll: true });
  }
}

function errorBox(e) {
  const msg = e && e.status === 404 ? t("Not found.") : (e && e.message) || t("Something went wrong.");
  return h("div", { class: "error-box", role: "alert" }, h("p", {}, msg),
    h("div", { class: "toolbar" }, btn(t("Retry"), () => render()), h("a", { class: "gc-btn", href: "#/songs" }, t("Songs"))));
}

// Re-render the current view after a change elsewhere; not while someone types in it.
function requestRefresh() {
  refreshPending = true;
  tryRefresh();
}
function tryRefresh() {
  if (!refreshPending || !state.view || !mainEl) return;
  if (state.view.scope.noRefresh) { refreshPending = false; return; }
  const a = document.activeElement;
  if (a && mainEl.contains(a) && /^(INPUT|TEXTAREA|SELECT)$/.test(a.tagName)) return;
  refreshPending = false;
  render({ keepScroll: true });
}

function startPolling() {
  stopPolling();
  state.pollTimer = setInterval(pollRevision, 3000);
}
function stopPolling() {
  if (state.pollTimer) clearInterval(state.pollTimer);
  state.pollTimer = null;
}
async function pollRevision() {
  if (document.hidden || !state.me) return;
  try {
    noteRevision(await api.get("/api/revision"));
  } catch { /* offline for a moment: try again later */ }
  tryRefresh();
}

async function startApp() {
  document.documentElement.lang = lang;
  renderShell();
  try { noteRevision(await api.get("/api/revision")); } catch { /* polling catches up */ }
  startPolling();
  await render({ initial: true });
}

// ---------------------------------------------------------------- chart rendering

function lineText(line) {
  if (line.type === "comment") return (line.text || "").trim();
  if (line.type === "lyrics") return (line.segments || []).map((s) => s.text).join("").trim();
  return "";
}

// Where a note belongs: its block and line, or the line with its words.
function findLine(ch, block, line, text) {
  const at = (b, l) => ch.blocks[b] && ch.blocks[b].lines[l];
  const words = (text || "").trim();
  if (at(block, line) && (!words || lineText(at(block, line)) === words)) return [block, line];
  if (words) {
    for (let b = 0; b < ch.blocks.length; b++) {
      const l = ch.blocks[b].lines.findIndex((x) => lineText(x) === words);
      if (l >= 0) return [b, l];
    }
  }
  if (at(block, line)) return [block, line];
  if (!ch.blocks.length) return null;
  const b = Math.min(block, ch.blocks.length - 1);
  return [b, Math.max(0, ch.blocks[b].lines.length - 1)];
}

// A lyrics line as words, each with its chord above, so lines break between words.
function lineWords(segs, simpleMap) {
  const out = [];
  for (const s of segs) {
    if (!s.chord && !s.text) continue;
    const parts = (s.text || "").match(/\S*\s*/g).filter(Boolean);
    const chord = s.chord ? (simpleMap[s.chord] || s.chord) : null;
    if (!parts.length) parts.push("");
    parts.forEach((text, i) => {
      const last = out[out.length - 1];
      const lastText = last ? (last.glue.length ? last.glue[last.glue.length - 1].text : last.text) : " ";
      // A chord inside a word ("Lan[C]terns") keeps the word in one piece.
      if (i === 0 && last && !/\s$/.test(lastText)) last.glue.push({ chord, text });
      else out.push({ chord: i === 0 ? chord : null, text, glue: [] });
    });
  }
  return out;
}

// User names compare as the server compares them: ASCII letters without case.
const asciiLower = (s) => String(s || "").replace(/[A-Z]/g, (c) => c.toLowerCase());
const sameUser = (a, b) => !!a && !!b && asciiLower(a) === asciiLower(b);

// opts: { notes, simple (map), songId, canNote, editAll (others' notes too), onNote(at, note), empty }
function renderChart(chart, opts) {
  const o = opts || {};
  const box = h("div", { class: "chart" });
  if (!chart || !chart.blocks || !chart.blocks.length) {
    box.append(h("p", { class: "gc-muted" }, o.empty || t("No chart.")));
    return box;
  }
  const simpleMap = o.simple || {};
  const placed = {};
  // A "mine" note shows only to its author; band notes and notes without an author to everyone.
  const me = state.me ? state.me.user : "";
  const visible = (o.notes || []).filter((n) => n.scope === "band" || !n.author || sameUser(n.author, me));
  for (const n of visible) {
    const at = findLine(chart, n.block, n.line || 0, n.line_text);
    if (at) (placed[at[0] + "/" + at[1]] = placed[at[0] + "/" + at[1]] || []).push(n);
  }
  chart.blocks.forEach((b, bi) => {
    const kind = b.kind || "plain";
    const blk = h("section", { class: "block " + kind.replace(/_/g, "-") });
    const label = b.label || (kind === "chorus_recall" ? t("Chorus") : null);
    if (label) blk.append(h("div", { class: "label" + (kind === "chorus_recall" ? " recall" : ""), role: "heading", "aria-level": "3" }, label));
    const pre = kind === "tab" || kind === "grid";
    b.lines.forEach((line, li) => {
      let row;
      if (line.type === "empty") row = h("div", { class: "empty" });
      else if (line.type === "comment") row = h("div", { class: "comment" + (line.emphasis ? " em" : "") }, line.text);
      else if (pre) row = h("div", { class: "pre" }, (line.segments || []).map((s) => (s.chord ? "[" + (simpleMap[s.chord] || s.chord) + "]" : "") + s.text).join("") || " ");
      else row = lyricRow(line.segments || [], simpleMap);
      if (o.canNote && line.type !== "empty") {
        const at = { block: bi, line: li, text: lineText(line) };
        const nb = h("button", { type: "button", class: "line-note", "aria-label": t("Note…"), title: t("Add note") }, icon("note"));
        nb.addEventListener("click", () => o.onNote(at, null));
        blk.append(h("div", { class: "lrow" }, row, nb));
      } else {
        blk.append(row);
      }
      for (const n of placed[bi + "/" + li] || []) {
        const note = h("div", { class: "bnote" + (n.scope === "band" ? "" : " mine") },
          h("span", { class: "txt" }, n.text),
          n.author ? h("span", { class: "by" }, "– " + n.author) : null,
          n.scope === "band" ? chip(t("Band")) : null);
        // Members change only their own notes (the server checks it too).
        if (o.canNote && (o.editAll || sameUser(n.author, me))) {
          note.append(iconBtn("pencil", t("Edit note"), () => o.onNote({ block: bi, line: li, text: lineText(line) }, n), { small: true }));
        }
        blk.append(note);
      }
    });
    box.append(blk);
  });
  if (o.songId) {
    box.addEventListener("click", (e) => {
      const c = e.target.closest("button[data-chord]");
      if (!c || !box.contains(c)) return;
      openChordDialog(ctx, c.dataset.chord, o.songId).catch(showError);
    });
  }
  return box;
}

function lyricRow(segs, simpleMap) {
  const hasChord = segs.some((s) => s.chord);
  const row = h("div", { class: "line" });
  for (const w of lineWords(segs, simpleMap)) {
    const word = h("span", { class: "wg" });
    for (const part of [w, ...w.glue]) {
      const seg = h("span", { class: "w" });
      if (hasChord) {
        if (part.chord) {
          seg.append(h("button", { type: "button", class: "c gc-chord", dataset: { chord: part.chord }, "aria-label": t("Chord {name}", { name: part.chord }) }, part.chord));
        } else {
          seg.append(h("span", { class: "c", "aria-hidden": "true" }, " "));
        }
      }
      seg.append(h("span", { class: "l" }, part.text || " "));
      word.append(seg);
    }
    row.append(word);
  }
  return row;
}

// ---------------------------------------------------------------- songs

let songQuery = "";

async function viewSongs(c) {
  const songs = (await api.run("song.list", {})).result || [];
  const head = h("div", { class: "page-head" }, h("h1", {}, t("Songs"), h("span", { class: "count" }, String(songs.length))));
  if (can("leader")) {
    head.append(btn(t("Import"), importDialog, { icon: "import" }), h("a", { class: "gc-btn primary", href: "#/song/new" }, icon("plus"), h("span", {}, t("New song"))));
  }
  const search = h("input", { type: "search", class: "gc-search", placeholder: t("Search the library"), "aria-label": t("Search the library"), value: songQuery, autocomplete: "off" });
  const list = h("ul", { class: "list" });
  const draw = () => {
    const words = normalize(songQuery).split(/\s+/).filter(Boolean);
    const hits = songs.filter((s) => {
      if (!words.length) return true;
      const hay = normalize([s.title, s.artist, ...(s.tags || [])].join(" "));
      return words.every((w) => hay.includes(w));
    });
    list.replaceChildren();
    if (!hits.length) {
      list.append(h("li", { class: "row gc-muted" }, songs.length ? t("No song matches.") : t("No songs yet.")));
      return;
    }
    for (const s of hits) {
      const tags = (s.tags || []).slice(0, 3).map((x) => chip(x));
      list.append(h("li", {}, h("a", { class: "row", href: "#/song/" + encodeURIComponent(s.id) },
        h("div", { class: "main" }, h("div", { class: "title" }, s.title), h("div", { class: "sub" }, s.artist || " ", tags.length ? h("span", { class: "tags" }, tags) : null)),
        h("div", { class: "side" }, s.duration_secs ? h("span", { class: "len" }, fmtDuration(s.duration_secs)) : null, s.key ? readout(t("Key"), s.key) : null))));
    }
  };
  search.addEventListener("input", () => { songQuery = search.value; draw(); });
  search.addEventListener("keydown", (e) => {
    if (e.key === "Enter") {
      const first = list.querySelector("a.row");
      if (first) first.click();
    }
  });
  draw();
  c.append(head, h("div", { class: "search-box" }, icon("search"), search), list);
}

function importReport(r) {
  const res = r && r.result ? r.result : {};
  if (res.kind === "fetch_playlist") {
    toast(t("This is a playlist link. Save the playlist page in your browser and import the file."), "info", 9000);
    return;
  }
  if (res.kind === "playlist") {
    // An Ultimate Guitar playlist became one setlist; songs already in the library were reused.
    toast(t("Setlist “{name}”: {songs} songs, {new} new in the library.", {
      name: res.name || "",
      songs: Number(res.songs) || 0,
      new: Number(res.created) || 0,
    }), "ok", 8000);
    if (res.setlist) go("#/setlist/" + encodeURIComponent(res.setlist));
    return;
  }
  let created = 0;
  let updated = 0;
  if (res.kind === "links") {
    created = (res.created || []).length;
    updated = (res.existing || []).length;
  } else {
    created = res.songs_created || 0;
    updated = res.songs_updated || 0;
  }
  const parts = [t("Songs: {created} new, {updated} updated.", { created, updated })];
  const lists = typeof res.setlists === "number" ? res.setlists : Array.isArray(res.setlists) ? res.setlists.length : 0;
  if (lists) parts.push(t("Setlists: {n}.", { n: lists }));
  if (res.warnings && res.warnings.length) parts.push(t("Warnings: {n} – see the songs' notes.", { n: res.warnings.length }));
  toast(parts.join(" "), "ok", 8000);
  if (created + updated === 1 && res.first_song) go("#/song/" + encodeURIComponent(res.first_song));
  else if (lists && res.first_setlist && created + updated === 0) go("#/setlist/" + encodeURIComponent(res.first_setlist));
}

function importDialog() {
  dialog(t("Import"), (body, close) => {
    // The picker may never report a cancel (older Safari): the button waits only for the upload.
    const fileBtn = btn(t("Import file…"), async () => {
      const file = await pickFile();
      if (!file) return;
      fileBtn.disabled = true;
      try {
        toast(t("Uploading…"), "info", 30000);
        const kind = /\.gigcraft$/i.test(file.name) ? "package" : "import";
        const out = await upload(kind, file);
        close();
        importReport(out);
      } catch (e) {
        showError(e);
      } finally {
        if (fileBtn.isConnected) fileBtn.disabled = false;
      }
    }, { icon: "file", primary: true });
    const area = h("textarea", { class: "code", "aria-label": t("Paste…"), spellcheck: "false" });
    area.classList.add("paste");
    const pasteBtn = btn(t("Add the pasted song to the library"), busy(async () => {
      if (!area.value.trim()) { toast(t("Paste something first."), "error"); return; }
      const out = await api.run("import.text", { text: area.value });
      close();
      importReport(out);
    }), { icon: "plus" });
    body.append(
      h("div", {}, fileBtn, h("p", { class: "hint" }, t("GigCraft packages (.gigcraft), ChordPro, OnSong, OpenSong, text, BandHelper TSV, CSV, Cuebook libraries, web links and saved Ultimate Guitar pages."))),
      h("div", { class: "section-title" }, t("Paste…")),
      h("p", { class: "hint" }, t("Paste a song (ChordPro or chords over lyrics) or Ultimate Guitar links.")),
      area,
      actions(btn(t("Cancel"), close), pasteBtn));
  }, { wide: true });
}

// Per song, while the page is open: semitones shown.
const songTranspose = new Map();

async function viewSong(c, scope, id) {
  const got = (await api.run("song.get", { id })).result;
  const song = got.song;
  const semis = songTranspose.get(id) || 0;
  const simple = !!prefs.get("simple", false);
  const diagrams = !!prefs.get("diagrams", false);
  const leader = can("leader");
  const member = can("member");

  const head = h("div", { class: "song-head" },
    h("a", { class: "back", href: "#/songs" }, icon("left"), t("Songs")),
    h("h1", {}, song.title),
    song.artist ? h("div", { class: "artist" }, song.artist) : null);
  const keyNow = song.key ? transposeKey(song.key, semis) : "";
  const facts = h("div", { class: "facts" });
  if (song.key) facts.append(readout(t("Key"), keyNow));
  if (song.tempo_bpm != null) facts.append(readout(t("BPM"), fmtBpm(song.tempo_bpm)));
  if (song.time_signature) facts.append(readout(t("Time"), song.time_signature));
  if (song.capo != null && song.capo !== 0) facts.append(readout(t("Capo"), String(song.capo)));
  if (song.duration_secs) facts.append(readout(t("Length"), fmtDuration(song.duration_secs)));
  for (const tag of song.tags || []) facts.append(chip(tag));
  head.append(facts);
  if (song.notes) head.append(h("div", { class: "song-notes" }, song.notes));

  // Toolbar: transpose, simple chords, diagrams; edit, export, trash.
  const setSemis = (n) => {
    const v = ((((n + 6) % 12) + 12) % 12) - 6;
    songTranspose.set(id, v);
    render({ keepScroll: true });
  };
  const tr = h("div", { class: "transpose", role: "group", "aria-label": t("Transpose") },
    iconBtn("minus", t("Transpose down"), () => setSemis(semis - 1), { fk: "tr-down" }),
    readout(t("Transpose"), signed(semis)),
    iconBtn("plus", t("Transpose up"), () => setSemis(semis + 1), { fk: "tr-up" }));
  const bar = h("div", { class: "toolbar" }, tr);
  if (semis !== 0 && leader) {
    bar.append(btn(t("Keep this key"), busy(async () => {
      const ok = await confirmDialog(t("The chart's chords move for good; the key moves along."), t("Keep this key"));
      if (!ok) return;
      const out = await api.run("song.transpose", { id, semitones: semis });
      songTranspose.set(id, 0);
      if (out.result && out.result.key) toast(t("Song key is now {key}.", { key: out.result.key }), "ok");
      render({ keepScroll: true });
    }), { icon: "check", title: t("The chart's chords move for good; the key moves along.") }));
  }
  bar.append(
    btn(t("Simple chords"), () => { prefs.set("simple", !simple); render({ keepScroll: true }); }, { pressed: simple, icon: "simple", fk: "simple" }),
    btn(t("Chord diagrams"), () => { prefs.set("diagrams", !diagrams); render({ keepScroll: true }); }, { pressed: diagrams, icon: "grid", fk: "diagrams" }),
    h("span", { class: "grow" }));
  if (leader) bar.append(h("a", { class: "gc-btn", href: "#/song/" + encodeURIComponent(id) + "/edit" }, icon("edit"), h("span", {}, t("Edit"))));
  // Shown transposed: the semitones move any chart; the key (where the song has one) is printed.
  const exportParams = semis === 0 ? { id } : keyNow && keyNow !== song.key ? { id, transpose: semis, key: keyNow } : { id, transpose: semis };
  bar.append(menuButton(t("Export"), "export", () => [
    { label: t("Copy as text"), icon: "copy", run: async () => {
      const out = await api.run("export.song_text", exportParams);
      await copyText(out.result.text, song.title);
    } },
    { label: t("ChordPro file"), icon: "file", run: async () => {
      const out = await api.run("export.chordpro", { id });
      saveBlob(new Blob([out.result.text], { type: "text/plain;charset=utf-8" }), safeName(song.title) + ".cho");
    } },
    { label: t("PDF"), icon: "file", run: () => download("export.song_pdf", exportParams, safeName(song.title) + ".pdf") },
    { label: t("GigCraft package"), icon: "layers", run: () => download("export.package", { songs: [id], name: song.title }, safeName(song.title) + ".gigcraft") },
  ]));
  if (leader) {
    bar.append(iconBtn("trash", t("Move to trash"), busy(async () => {
      const ok = await confirmDialog(t("Move “{title}” to the library's trash? Undo brings it back.", { title: song.title }), t("Move to trash"), true);
      if (!ok) return;
      await api.run("song.trash", { id });
      toast(t("“{title}” moved to the library's trash (Undo brings it back).", { title: song.title }), "ok");
      go("#/songs");
    })));
  }

  // Chart and chord strip load together.
  const chartP = api.run("song.chart", { id, transpose: semis, simplify: simple });
  const stripP = diagrams ? chordStrip(ctx, id, semis, simple).catch((e) => { showError(e); return null; }) : Promise.resolve(null);
  const [chartOut, strip] = await Promise.all([chartP, stripP]);
  const chart = chartOut.result && chartOut.result.chart;
  const chartEl = renderChart(chart, {
    notes: song.chart_notes || [],
    songId: id,
    canNote: member,
    editAll: leader,
    onNote: (at, note) => noteDialog(id, at, note),
    empty: leader ? t("No chart. Edit the song to add one, or attach a PDF.") : t("No chart."),
  });
  const stripBox = h("div", { class: "strip-box" });
  if (strip) stripBox.append(strip);

  c.append(head, bar, stripBox, chartEl);

  // Attachments.
  const atts = got.attachments || [];
  if (atts.length || leader) {
    const list = h("ul", { class: "attachments" });
    for (const a of atts) {
      const li = h("li", {}, icon(a.kind === "audio" ? "songs" : "file"), h("span", { class: "name", title: a.file }, a.label || a.file), chip(t(a.kind || "other")));
      if (leader) {
        li.append(iconBtn("trash", t("Remove attachment"), busy(async () => {
          const ok = await confirmDialog(t("Remove the attachment “{name}”? The file goes to the library's trash.", { name: a.label || a.file }), t("Remove attachment"), true);
          if (ok) await api.run("song.detach", { id, file: a.file });
        }), { small: true }));
      }
      list.append(li);
    }
    c.append(h("h2", { class: "section-title" }, t("Attachments")), list);
    if (leader) {
      const attachBtn = btn(t("Attach file…"), async () => {
        const file = await pickFile();
        if (!file) return;
        attachBtn.disabled = true;
        try {
          toast(t("Uploading…"), "info", 30000);
          await upload("attach", file, { song: id });
          toast(t("File attached."), "ok");
        } catch (e) {
          showError(e);
        } finally {
          if (attachBtn.isConnected) attachBtn.disabled = false;
        }
      }, { icon: "clip" });
      c.append(h("div", { class: "toolbar" }, attachBtn));
    }
  }
  if (leader && got.issues && got.issues.length) {
    c.append(h("h2", { class: "section-title" }, t("Check")), h("ul", { class: "issues" }, got.issues.map((i) => h("li", {}, i.message))));
  }
}

function noteDialog(songId, at, note) {
  dialog(note ? t("Edit note") : t("Add note"), (body, close) => {
    let scope = note ? note.scope : prefs.get("noteScope", "mine");
    const area = h("textarea", { maxlength: "500", "aria-label": t("Note") });
    area.value = note ? note.text : "";
    const err = h("p", { class: "form-error", role: "alert" });
    const save = btn(t("Save"), busy(async () => {
      const text = area.value.trim();
      if (!text) { err.textContent = t("The note is empty."); return; }
      if (note) await api.run("song.note_update", { id: songId, note: note.id, text, scope });
      else await api.run("song.note_add", { id: songId, block: at.block, line: at.line, line_text: at.text, text, scope, author: state.me.user });
      prefs.set("noteScope", scope);
      close();
    }), { primary: true });
    const del = note ? btn(t("Delete note"), busy(async () => {
      await api.run("song.note_remove", { id: songId, note: note.id });
      close();
    }), { danger: true, icon: "trash" }) : null;
    body.append(
      at.text ? h("p", { class: "gc-muted" }, "“" + at.text + "”") : null,
      area,
      h("div", {}, h("div", { class: "hint" }, t("Who sees it")), segmented([["mine", t("Mine")], ["band", t("Band")]], scope, (v) => { scope = v; }, t("Who sees it")),
        h("p", { class: "hint" }, t("Band notes also show on stage and in live sessions."))),
      err,
      actions(del, h("span", { class: "grow" }), btn(t("Cancel"), close), save));
  });
}

// ---------------------------------------------------------------- song editor

async function viewSongEdit(c, scope, id) {
  scope.noRefresh = true;
  let song = { title: "" };
  let chartSrc = "";
  if (id) {
    const got = (await api.run("song.get", { id })).result;
    song = got.song;
    chartSrc = got.chart || "";
  }
  const input = (value, attrs) => h("input", { value: value == null ? "" : String(value), ...(attrs || {}) });
  const f = {
    title: input(song.title, { required: true, maxlength: "300" }),
    artist: input(song.artist, { maxlength: "300" }),
    key: input(song.key, { maxlength: "12", placeholder: "G, F#m…", autocapitalize: "none" }),
    tempo_bpm: input(song.tempo_bpm, { inputmode: "decimal", placeholder: "120" }),
    time_signature: input(song.time_signature, { maxlength: "12", placeholder: "4/4" }),
    duration: input(song.duration_secs ? fmtDuration(song.duration_secs) : "", { inputmode: "numeric", placeholder: "3:45" }),
    capo: input(song.capo, { inputmode: "numeric", placeholder: "0" }),
    tags: input((song.tags || []).join(", "), { maxlength: "500" }),
    notes: h("textarea", { maxlength: "5000" }),
    chart: h("textarea", { class: "code", spellcheck: "false", autocapitalize: "none", "aria-describedby": "chart-hint" }),
  };
  f.notes.value = song.notes || "";
  f.chart.value = chartSrc;
  const err = h("p", { class: "form-error", role: "alert" });
  const initial = JSON.stringify(Object.values(f).map((x) => x.value));
  const dirty = () => JSON.stringify(Object.values(f).map((x) => x.value)) !== initial;
  const back = id ? "#/song/" + encodeURIComponent(id) : "#/songs";

  const collect = () => {
    const title = f.title.value.trim();
    if (!title) throw new Error(t("A song needs a title."));
    const text = (el) => el.value.trim() || null;
    let tempo = null;
    if (f.tempo_bpm.value.trim()) {
      tempo = Number(f.tempo_bpm.value.trim().replace(",", "."));
      if (!isFinite(tempo) || tempo <= 0) throw new Error(t("Tempo “{value}” is not a number", { value: f.tempo_bpm.value.trim() }));
    }
    let capo = null;
    if (f.capo.value.trim()) {
      capo = Number(f.capo.value.trim());
      if (!Number.isInteger(capo) || capo < 0 || capo > 24) throw new Error(t("Capo must be a fret from 0 to 24."));
    }
    const dur = f.duration.value.trim();
    if (dur && !/^\d+(:\d{1,2}){0,2}$/.test(dur)) throw new Error(t("Duration must be m:ss or seconds."));
    return {
      title,
      artist: text(f.artist),
      key: text(f.key),
      tempo_bpm: tempo,
      time_signature: text(f.time_signature),
      duration: dur || null,
      capo,
      tags: f.tags.value.split(",").map((s) => s.trim()).filter(Boolean),
      notes: f.notes.value.trim() ? f.notes.value : null,
    };
  };
  const original = {
    title: song.title || "",
    artist: song.artist || null,
    key: song.key || null,
    tempo_bpm: song.tempo_bpm ?? null,
    time_signature: song.time_signature || null,
    duration: song.duration_secs ? fmtDuration(song.duration_secs) : null,
    capo: song.capo ?? null,
    tags: song.tags || [],
    notes: song.notes || null,
  };

  const save = async () => {
    err.textContent = "";
    let vals;
    try { vals = collect(); } catch (e) { err.textContent = e.message; return; }
    if (!id) {
      const params = { chart: f.chart.value };
      for (const [k, v] of Object.entries(vals)) if (v != null && !(Array.isArray(v) && !v.length)) params[k] = v;
      const out = await api.run("song.create", params);
      toast(t("Saved."), "ok", 2500);
      go("#/song/" + encodeURIComponent(out.result.id));
      return;
    }
    const fields = {};
    for (const [k, v] of Object.entries(vals)) {
      if (JSON.stringify(v) !== JSON.stringify(original[k])) fields[k] = v;
    }
    if ("tags" in fields && !fields.tags.length) fields.tags = null;
    const params = { id };
    if (Object.keys(fields).length) params.fields = fields;
    if (f.chart.value !== chartSrc) params.chart = f.chart.value;
    if (params.fields || params.chart != null) {
      await api.run("song.update", params);
      toast(t("Saved."), "ok", 2500);
    }
    go(back);
  };
  const cancel = async () => {
    if (dirty() && !(await confirmDialog(t("Discard your changes?"), t("Discard"), true))) return;
    go(back);
  };

  const form = h("form", { class: "song-edit" },
    h("div", { class: "page-head" }, h("h1", {}, id ? t("Edit song") : t("New song")),
      btn(t("Cancel"), cancel), btn(t("Save"), null, { primary: true, submit: true, icon: "check" })),
    err,
    h("div", { class: "form-grid" },
      field(t("Title"), f.title, "full"),
      field(t("Artist"), f.artist, "full")),
    h("div", { class: "form-grid four" },
      field(t("Key"), f.key), field(t("Tempo (BPM)"), f.tempo_bpm), field(t("Time"), f.time_signature), field(t("Duration (m:ss)"), f.duration),
      field(t("Capo"), f.capo), field(t("Tags (comma)"), f.tags, "full")),
    h("div", { class: "form-grid" }, field(t("Notes"), f.notes, "full")),
    h("div", { class: "form-grid" }, field(t("Chart (ChordPro)"), f.chart, "full")),
    h("p", { class: "hint", id: "chart-hint" }, t("Chords in [brackets] before the syllable, e.g. [G]Hello [C]world. Sections: {start_of_chorus} … {end_of_chorus}.")),
    h("div", { class: "toolbar" }, h("span", { class: "grow" }), btn(t("Cancel"), cancel), btn(t("Save"), null, { primary: true, submit: true, icon: "check" })));
  form.addEventListener("submit", (e) => {
    e.preventDefault();
    const b = form.querySelectorAll("button[type=submit]");
    b.forEach((x) => { x.disabled = true; });
    save().catch(showError).finally(() => b.forEach((x) => { if (x.isConnected) x.disabled = false; }));
  });
  form.addEventListener("keydown", (e) => {
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "s") {
      e.preventDefault();
      form.requestSubmit();
    }
  });
  const onUnload = (e) => { if (dirty()) { e.preventDefault(); e.returnValue = ""; } };
  window.addEventListener("beforeunload", onUnload);
  scope.onLeave(() => window.removeEventListener("beforeunload", onUnload));
  c.append(form);
  setTimeout(() => (id ? f.chart : f.title).focus({ preventScroll: true }), 0);
}

// ---------------------------------------------------------------- setlists

async function viewSetlists(c) {
  const lists = (await api.run("setlist.list", {})).result || [];
  const head = h("div", { class: "page-head" }, h("h1", {}, t("Setlists"), h("span", { class: "count" }, String(lists.length))));
  if (can("leader")) head.append(btn(t("New setlist"), newSetlistDialog, { icon: "plus", primary: true }));
  c.append(head);
  if (!lists.length) {
    c.append(h("p", { class: "empty-state" }, t("No setlists yet.")));
    return;
  }
  const list = h("ul", { class: "list" });
  for (const s of lists) {
    const sub = [s.date ? fmtDate(s.date) : null, t("{n} songs", { n: s.songs })].filter(Boolean).join(" · ");
    list.append(h("li", {}, h("a", { class: "row", href: "#/setlist/" + encodeURIComponent(s.id) },
      h("div", { class: "main" }, h("div", { class: "title" }, s.name), h("div", { class: "sub" }, sub)),
      h("div", { class: "side" }, readout(t("Total"), s.total || "0:00")))));
  }
  c.append(list);
}

function setlistForm(values, onSave, title, okLabel) {
  dialog(title, (body, close) => {
    const name = h("input", { value: values.name || "", maxlength: "200", required: true });
    const date = h("input", { type: "date", value: values.date || "" });
    const notes = h("textarea", { maxlength: "5000" });
    notes.value = values.notes || "";
    const err = h("p", { class: "form-error", role: "alert" });
    const form = h("form", {}, field(t("Name"), name), field(t("Date"), date), field(t("Notes"), notes), err,
      actions(btn(t("Cancel"), close), btn(okLabel, null, { primary: true, submit: true })));
    form.addEventListener("submit", async (e) => {
      e.preventDefault();
      if (!name.value.trim()) { err.textContent = t("A setlist needs a name."); return; }
      try {
        await onSave({ name: name.value.trim(), date: date.value || null, notes: notes.value });
        close();
      } catch (ex) {
        err.textContent = ex.message;
      }
    });
    body.append(form);
  });
}

function newSetlistDialog() {
  setlistForm({}, async (v) => {
    const params = { name: v.name };
    if (v.date) params.date = v.date;
    if (v.notes.trim()) params.notes = v.notes;
    const out = await api.run("setlist.create", params);
    setlistEditing.add(out.result.id);
    go("#/setlist/" + encodeURIComponent(out.result.id));
  }, t("New setlist"), t("Save"));
}

const setlistEditing = new Set();

function pdfLabels() {
  return { total: t("Total"), break: t("Break"), optional: t("optional"), missing: t("(missing song)"), no_songs: t("(no songs)") };
}

async function viewSetlist(c, scope, id) {
  const sl = (await api.run("setlist.get", { id })).result;
  const leader = can("leader");
  const editing = leader && setlistEditing.has(id);
  const run = (cmd, params) => api.run(cmd, { id, ...params });

  const head = h("div", {},
    h("a", { class: "back", href: "#/setlists" }, icon("left"), t("Setlists")),
    h("div", { class: "page-head" }, h("h1", {}, sl.name)));
  const facts = h("div", { class: "facts" });
  if (sl.date) facts.append(h("span", { class: "gc-chip" }, fmtDate(sl.date)));
  facts.append(readout(t("Total"), sl.total || "0:00"));
  if (sl.optional && sl.optional !== "0:00") facts.append(readout(t("Optional"), sl.optional));
  const songCount = sl.sets.reduce((n, s) => n + s.entries.filter((e) => e.type === "song").length, 0);
  facts.append(readout(t("Songs"), String(songCount)));
  if (sl.unknown_durations) facts.append(h("span", { class: "gc-muted" }, t("{n} songs without a length", { n: sl.unknown_durations })));
  head.append(facts);
  if (sl.notes) head.append(h("div", { class: "setlist-notes" }, sl.notes));

  const bar = h("div", { class: "toolbar" });
  if (leader) {
    bar.append(btn(t("Perform"), busy(async () => {
      await api.run("perform.start", { setlist: id });
      go("#/stage");
    }), { primary: true, icon: "play" }));
    bar.append(btn(editing ? t("Done") : t("Edit"), () => {
      if (editing) setlistEditing.delete(id); else setlistEditing.add(id);
      render({ keepScroll: true });
    }, { icon: editing ? "check" : "edit", pressed: editing, fk: "sl-edit" }));
  }
  bar.append(h("span", { class: "grow" }));
  bar.append(menuButton(t("Export"), "export", () => [
    { label: t("Copy as text"), icon: "copy", run: async () => copyText((await api.run("export.setlist_text", { id })).result.text, sl.name) },
    { label: t("PDF"), icon: "file", run: () => download("export.setlist_pdf", { id, labels: pdfLabels() }, safeName(sl.name) + ".pdf") },
    { label: t("PDF with all charts"), icon: "file", run: () => download("export.setlist_pdf", { id, charts: true, labels: pdfLabels() }, safeName(sl.name) + ".pdf") },
    { label: t("GigCraft package"), icon: "layers", run: () => download("export.package", { setlist: id, name: sl.name }, safeName(sl.name) + ".gigcraft") },
  ]));
  if (editing) {
    bar.append(btn(t("Name, date and notes"), () => setlistForm(sl, (v) => run("setlist.update", { fields: v }), t("Name, date and notes"), t("Save")), { icon: "pencil" }));
    bar.append(iconBtn("trash", t("Move to trash"), busy(async () => {
      const ok = await confirmDialog(t("Move “{name}” to the library's trash? Undo brings it back.", { name: sl.name }), t("Move to trash"), true);
      if (!ok) return;
      await run("setlist.trash", {});
      setlistEditing.delete(id);
      toast(t("Setlist moved to the library's trash (Undo brings it back)."), "ok");
      go("#/setlists");
    })));
  }
  c.append(head, bar);

  const total = sl.sets.reduce((n, s) => n + s.entries.length, 0);
  let flat = 0;
  sl.sets.forEach((set, si) => {
    const sec = h("section", { class: "set", "aria-label": set.name });
    const sh = h("div", { class: "set-head" }, h("h2", {}, set.name), readout(t("Length"), set.duration || "0:00"), h("span", { class: "grow" }));
    if (editing) {
      sh.append(iconBtn("pencil", t("Rename set"), busy(async () => {
        const name = await promptDialog(t("Rename set"), t("Set name"), set.name);
        if (name) await run("setlist.rename_set", { set: si, name });
      }), { small: true }));
      if (sl.sets.length > 1) {
        sh.append(iconBtn("trash", t("Remove set"), busy(async () => {
          if (await confirmDialog(t("Remove the set “{name}” and its songs?", { name: set.name }), t("Remove set"), true)) await run("setlist.remove_set", { set: si });
        }), { small: true }));
      }
    }
    sec.append(sh);
    const ol = h("ol", { class: "entries" });
    let num = 0;
    set.entries.forEach((e, ei) => {
      const flatIndex = flat++;
      const li = h("li", {});
      if (e.type === "song") {
        num += 1;
        li.append(h("span", { class: "num" }, String(num)));
        const main = h("div", { class: "main" });
        if (e.missing) main.append(h("div", { class: "title missing" }, t("(missing song)")));
        else {
          main.append(h("a", { class: "title", href: "#/song/" + encodeURIComponent(e.song) }, e.title || ""));
          const sub = [e.artist, e.tempo_bpm != null ? fmtBpm(e.tempo_bpm) + " BPM" : null].filter(Boolean).join(" · ");
          if (sub || e.optional) main.append(h("div", { class: "sub" }, sub, e.optional ? [" ", chip(t("optional"))] : null));
        }
        if (e.notes) main.append(h("div", { class: "gig-note" }, e.notes));
        li.append(main);
        if (e.duration_secs) li.append(h("span", { class: "len" }, fmtDuration(e.duration_secs)));
        if (e.key) li.append(readout(t("Key"), e.key));
      } else {
        li.append(h("span", { class: "num" }, ""));
        li.append(h("div", { class: "main brk" }, icon("coffee"), (e.label || t("Break"))));
        li.append(h("span", { class: "len" }, t("{n} min", { n: e.minutes })));
      }
      if (editing) {
        const tools = h("div", { class: "edit-tools" });
        const up = iconBtn("up", t("Move up"), busy(() => moveEntry(sl, si, ei, -1)), { small: true, fk: `up-${si}-${ei}` });
        const down = iconBtn("down", t("Move down"), busy(() => moveEntry(sl, si, ei, 1)), { small: true, fk: `down-${si}-${ei}` });
        up.disabled = flatIndex === 0;
        down.disabled = flatIndex === total - 1;
        tools.append(up, down,
          iconBtn("pencil", t("Change for this gig"), () => entryDialog(sl, si, ei, e), { small: true }),
          iconBtn("x", t("Remove"), busy(async () => {
            const what = e.type === "song" ? e.title || t("(missing song)") : e.label || t("Break");
            if (await confirmDialog(t("Remove “{title}” from this set?", { title: what }), t("Remove"), true)) await run("setlist.remove_entry", { set: si, index: ei });
          }), { small: true }));
        li.append(tools);
      }
      ol.append(li);
    });
    if (!set.entries.length) ol.append(h("li", { class: "empty-set" }, t("This set is empty.")));
    sec.append(ol);
    if (editing) {
      sec.append(h("div", { class: "set-tools" },
        btn(t("Add song"), () => addSongDialog(id, si), { icon: "plus", small: true }),
        btn(t("Add break"), busy(() => run("setlist.add_break", { set: si, minutes: 15 })), { icon: "coffee", small: true })));
    }
    c.append(sec);
  });
  if (editing) {
    c.append(h("div", { class: "toolbar" }, btn(t("Add set"), busy(async () => {
      const name = await promptDialog(t("Add set"), t("Set name"), t("Set {n}", { n: sl.sets.length + 1 }), t("Add set"));
      if (name) await run("setlist.add_set", { name });
    }), { icon: "layers" })));
  }
}

async function moveEntry(sl, si, ei, dir) {
  const sets = sl.sets;
  let p = null;
  if (dir < 0) {
    if (ei > 0) p = { from_set: si, from: ei, to_set: si, to: ei - 1 };
    else if (si > 0) p = { from_set: si, from: 0, to_set: si - 1, to: sets[si - 1].entries.length };
  } else if (ei < sets[si].entries.length - 1) p = { from_set: si, from: ei, to_set: si, to: ei + 1 };
  else if (si < sets.length - 1) p = { from_set: si, from: ei, to_set: si + 1, to: 0 };
  if (p) await api.run("setlist.move_entry", { id: sl.id, ...p });
}

function entryDialog(sl, si, ei, e) {
  dialog(t("Change for this gig"), (body, close) => {
    const err = h("p", { class: "form-error", role: "alert" });
    let form;
    if (e.type === "song") {
      const key = h("input", { value: e.key || "", maxlength: "12", autocapitalize: "none" });
      const note = h("textarea", { maxlength: "2000" });
      note.value = e.notes || "";
      const opt = h("input", { type: "checkbox", checked: !!e.optional });
      form = h("form", {}, h("p", { class: "gc-muted" }, e.title || ""),
        field(t("Key for this gig"), key), field(t("Note for this gig"), note),
        h("label", { class: "check" }, opt, h("span", {}, t("Play only if there is time"))), err,
        actions(btn(t("Cancel"), close), btn(t("Save"), null, { primary: true, submit: true })));
      form.addEventListener("submit", async (ev) => {
        ev.preventDefault();
        const fields = {};
        if (key.value.trim() !== (e.key || "")) fields.key = key.value.trim() || null;
        if (note.value !== (e.notes || "")) fields.notes = note.value;
        if (opt.checked !== !!e.optional) fields.optional = opt.checked;
        try {
          if (Object.keys(fields).length) await api.run("setlist.update_entry", { id: sl.id, set: si, index: ei, fields });
          close();
        } catch (ex) { err.textContent = ex.message; }
      });
    } else {
      const label = h("input", { value: e.label || "", maxlength: "200", placeholder: t("Break") });
      const mins = h("input", { type: "number", min: "0", max: "600", step: "1", value: String(e.minutes ?? 15), inputmode: "numeric" });
      form = h("form", {}, field(t("Label"), label), field(t("Minutes"), mins), err,
        actions(btn(t("Cancel"), close), btn(t("Save"), null, { primary: true, submit: true })));
      form.addEventListener("submit", async (ev) => {
        ev.preventDefault();
        const m = Number(mins.value);
        const fields = {};
        if (label.value !== (e.label || "")) fields.label = label.value;
        if (Number.isInteger(m) && m >= 0 && m !== e.minutes) fields.minutes = m;
        try {
          if (Object.keys(fields).length) await api.run("setlist.update_entry", { id: sl.id, set: si, index: ei, fields });
          close();
        } catch (ex) { err.textContent = ex.message; }
      });
    }
    body.append(form);
  });
}

async function addSongDialog(setlistId, si) {
  let songs;
  try { songs = (await api.run("song.list", {})).result || []; } catch (e) { showError(e); return; }
  dialog(t("Add song"), (body) => {
    const search = h("input", { type: "search", class: "gc-search", placeholder: t("Search songs"), "aria-label": t("Search songs"), autocomplete: "off" });
    const list = h("ul", { class: "picker-list" });
    const status = h("p", { class: "picker-status", role: "status" });
    const draw = () => {
      const words = normalize(search.value).split(/\s+/).filter(Boolean);
      list.replaceChildren();
      for (const s of songs) {
        const hay = normalize([s.title, s.artist, ...(s.tags || [])].join(" "));
        if (words.length && !words.every((w) => hay.includes(w))) continue;
        const b = h("button", { type: "button" }, h("span", { class: "t" }, s.title, s.artist ? h("small", {}, s.artist) : null), s.key ? readout(t("Key"), s.key) : null, icon("plus"));
        b.addEventListener("click", busy(async () => {
          await api.run("setlist.add_song", { id: setlistId, song: s.id, set: si });
          status.textContent = t("Added “{title}”.", { title: s.title });
        }));
        list.append(h("li", {}, b));
        if (list.children.length >= 200) break;
      }
      if (!list.children.length) list.append(h("li", { class: "row gc-muted" }, t("No song matches.")));
    };
    search.addEventListener("input", draw);
    search.addEventListener("keydown", (e) => {
      if (e.key === "Enter") {
        e.preventDefault();
        const first = list.querySelector("button");
        if (first) first.click();
      }
    });
    draw();
    body.append(h("div", { class: "search-box" }, icon("search"), search), status, list);
  }, { wide: true });
}

// ---------------------------------------------------------------- stage

async function viewStage(c, scope) {
  scope.noRefresh = true;
  const leader = can("leader");
  const wrap = h("div", { class: "stage" });
  let size = Number(prefs.get("stageSize", 26)) || 26;
  const applySize = () => wrap.style.setProperty("--size", size + "px");
  applySize();
  c.append(wrap);
  let lastJson = null;
  let lastIndex = null;
  let lastSnap = null;
  let ticking = false;
  let offline = false;
  let setlists = null;
  let socket = null;
  let pushes = 0;
  let members = [];
  let drawing = Promise.resolve();
  let polls = 0;

  const act = async (action) => {
    await api.run("perform.action", { action });
    await tick(true);
  };

  // One draw at a time: a push must not be overtaken by an older draw.
  const draw = (snap) => {
    lastSnap = snap;
    return (drawing = drawing.then(() => paint(snap)).catch(showError));
  };

  // Who is connected, once per name (guests get no list).
  const here = () => {
    const names = [...new Set(members.map((m) => m.name))];
    return names.length ? h("div", { class: "stage-here" }, t("Here: {names}", { names: names.join(", ") })) : null;
  };

  const paint = async (snap) => {
    const content = [];
    if (!snap) {
      content.push(h("div", { class: "page-head" }, h("h1", {}, t("Stage"))), h("p", { class: "empty-state" }, t("No show is running."),
        leader ? null : [h("br"), t("When the band leader starts a setlist, it shows here.")]));
      if (leader) {
        if (!setlists) {
          try { setlists = (await api.run("setlist.list", {})).result || []; } catch (e) { showError(e); setlists = []; }
        }
        if (setlists.length) {
          const grid = h("div", { class: "stage-start" });
          for (const s of setlists) {
            const b = h("button", { type: "button", class: "gc-card" }, icon("play"),
              h("span", { class: "t" }, s.name, h("small", {}, [s.date ? fmtDate(s.date) : null, t("{n} songs", { n: s.songs }), s.total].filter(Boolean).join(" · "))));
            b.addEventListener("click", busy(async () => {
              await api.run("perform.start", { setlist: s.id });
              await tick(true);
            }));
            grid.append(b);
          }
          content.push(h("h2", { class: "section-title" }, t("Start a setlist:")), grid);
        }
      }
      wrap.replaceChildren(...content, ...[here()].filter(Boolean));
      return;
    }
    setlists = null;
    const cur = snap.current;
    const top = h("div", { class: "stage-top" },
      h("span", { class: "led" + (offline ? " off" : ""), "aria-hidden": "true" }),
      h("span", { class: "name" }, snap.rehearsal ? t("Rehearsal") : snap.setlist_name || ""),
      h("span", {}, `${snap.index + 1} / ${snap.count}`),
      offline ? h("span", { class: "gc-accent" }, t("Offline – trying again…")) : null,
      h("span", { class: "grow" }));
    content.push(top);
    const who = here();
    if (who) content.push(who);
    if (cur && cur.type === "song") {
      content.push(h("h1", {}, cur.title || ""));
      if (cur.artist) content.push(h("div", { class: "artist" }, cur.artist));
      const facts = h("div", { class: "facts" });
      if (cur.key) facts.append(readout(t("Key"), cur.key, true));
      if (cur.tempo_bpm != null) facts.append(readout(t("BPM"), fmtBpm(cur.tempo_bpm), true));
      if (cur.time_signature) facts.append(readout(t("Time"), cur.time_signature, true));
      content.push(facts);
      if (cur.gig_notes) content.push(h("div", { class: "gig-note" }, cur.gig_notes));
      if (cur.part_names && cur.part_names.length > 1) {
        content.push(h("div", { class: "parts", "aria-label": t("Parts") }, cur.part_names.map((p, i) => h("span", { class: i === snap.part ? "now" : "" }, p))));
      }
      const simple = !!prefs.get("simple", false);
      content.push(renderChart(cur.chart, { notes: cur.notes || [], simple: simple ? cur.simple || {} : {}, songId: cur.song, empty: t("No chart.") }));
    } else if (cur && cur.type === "break") {
      content.push(h("div", { class: "stage-break" }, h("div", { class: "big" }, cur.label || t("Break")), h("div", { class: "mins" }, t("{n} min", { n: cur.minutes }))));
    } else if (cur) {
      content.push(h("div", { class: "stage-break" }, h("div", { class: "big" }, t("(missing song)")), h("p", { class: "gc-muted" }, t("This song is no longer in the library."))));
    }
    // Bottom bar: up next, controls.
    const nx = snap.next;
    let nextText;
    if (!nx) nextText = t("Last song");
    else if (nx.type === "song") nextText = t("Up next: {title}", { title: (nx.title || "") + (nx.key ? " (" + nx.key + ")" : "") });
    else if (nx.type === "break") nextText = t("Up next: break {minutes} min", { minutes: nx.minutes });
    else nextText = t("Up next: (missing song)");
    const controls = h("div", { class: "controls" });
    if (leader) {
      controls.append(
        btn(t("Previous"), busy(() => act("previous")), { icon: "left", fk: "st-prev" }),
        btn(t("Next"), busy(() => act("next")), { icon: "right", primary: true, fk: "st-next" }));
      controls.lastChild.classList.add("big-btn");
      controls.firstChild.classList.add("big-btn");
    }
    controls.append(h("span", { class: "grow" }));
    const simpleOn = !!prefs.get("simple", false);
    controls.append(
      btn(t("Simple chords"), () => { prefs.set("simple", !simpleOn); draw(lastSnap); }, { pressed: simpleOn, icon: "simple", small: true, fk: "st-simple" }),
      iconBtn("textSmall", t("Smaller text"), () => { size = Math.max(16, size - 2); prefs.set("stageSize", size); applySize(); }),
      iconBtn("textLarge", t("Larger text"), () => { size = Math.min(56, size + 2); prefs.set("stageSize", size); applySize(); }));
    if (leader) {
      controls.append(btn(t("Stop"), busy(async () => {
        if (!(await confirmDialog(t("Leave perform mode for everyone?"), t("Stop"), true))) return;
        await api.run("perform.stop", {});
        await tick(true);
      }), { icon: "stop", danger: true, small: true }));
    }
    content.push(h("div", { class: "stage-bar" }, h("div", { class: "next", title: leader ? t("Arrows: previous / next · Space, Page keys: scroll") : null }, nextText), controls));
    const fk = document.activeElement && wrap.contains(document.activeElement) ? document.activeElement.dataset.fk : null;
    wrap.replaceChildren(...content);
    if (fk) {
      const again = wrap.querySelector(`[data-fk="${CSS.escape(fk)}"]`);
      if (again) again.focus({ preventScroll: true });
    }
  };

  // Same show, same text, whichever way it came (key order differs).
  const keyOf = (snap) => JSON.stringify(snap, (_, v) =>
    v && typeof v === "object" && !Array.isArray(v) ? Object.fromEntries(Object.entries(v).sort()) : v);

  const show = async (snap) => {
    const json = keyOf(snap);
    const wasOffline = offline;
    offline = false;
    if (!scope.alive || (json === lastJson && !wasOffline)) return false;
    lastJson = json;
    const index = snap ? snap.index + ":" + snap.setlist : null;
    const moved = index !== lastIndex;
    lastIndex = index;
    await draw(snap);
    if (moved) window.scrollTo(0, 0);
    return true;
  };

  async function tick(force) {
    if (!scope.alive || (ticking && !force) || (document.hidden && !force)) return;
    // With a live connection only look now and then, in case it died silently.
    const live = !!socket && socket.readyState === WebSocket.OPEN && lastJson != null;
    if (live && !force && ++polls % 5) return;
    ticking = true;
    const before = pushes;
    try {
      const out = await api.run("perform.snapshot", {});
      // A push that arrived meanwhile is newer than this answer.
      if (before !== pushes) return;
      const changed = await show(out.result ? out.result.snapshot : null);
      // Something the connection did not bring: start it again.
      if (changed && live && !force && before === pushes && socket) socket.close();
    } catch (e) {
      if (e.status === 401) return;
      if (!offline && lastSnap !== undefined) {
        offline = true;
        if (scope.alive && lastJson != null) await draw(lastSnap);
      }
    } finally {
      ticking = false;
    }
  }

  // Live connection: the server pushes the show and who is there. Without it
  // (old proxy, network) the polling above carries on.
  let retry = null;
  let wait = 1000;
  const connect = () => {
    if (!scope.alive) return;
    const ws = new WebSocket((location.protocol === "https:" ? "wss://" : "ws://") + location.host + "/api/live/ws");
    socket = ws;
    ws.onopen = () => ws.send(JSON.stringify({ type: "join", protocol: 1, name: "" }));
    ws.onmessage = (ev) => {
      let msg;
      try { msg = JSON.parse(ev.data); } catch { return; }
      wait = 1000;
      if (msg.type === "state") {
        pushes++;
        show(msg.snapshot || null).catch(showError);
      } else if (msg.type === "roster") {
        members = msg.members || [];
        if (lastJson != null) draw(lastSnap);
      }
    };
    ws.onclose = () => {
      if (socket !== ws) return;
      socket = null;
      members = [];
      if (!scope.alive) return;
      if (lastJson != null) draw(lastSnap);
      retry = setTimeout(connect, wait);
      wait = Math.min(wait * 2, 15000);
    };
  };

  const page = (dir) => {
    const bar = wrap.querySelector(".stage-bar");
    const header = document.querySelector(".topbar");
    const step = (window.innerHeight - (bar ? bar.offsetHeight : 0) - (header ? header.offsetHeight : 0)) * 0.85;
    const max = document.documentElement.scrollHeight - window.innerHeight;
    const atEnd = dir > 0 ? window.scrollY >= max - 4 : window.scrollY <= 4;
    if (atEnd && leader && lastSnap) {
      act(dir > 0 ? "next" : "previous").catch(showError);
      return;
    }
    const reduce = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    window.scrollBy({ top: dir * step, behavior: reduce ? "auto" : "smooth" });
  };
  const onKey = (e) => {
    if (e.defaultPrevented || e.metaKey || e.ctrlKey || e.altKey) return;
    if (document.querySelector(".gc-dialog-backdrop, .gc-cd-scrim") || openMenu) return;
    const tag = e.target && e.target.tagName;
    if (/^(INPUT|TEXTAREA|SELECT)$/.test(tag) || (e.target && e.target.isContentEditable)) return;
    if (e.key === "ArrowRight" && leader && lastSnap) { e.preventDefault(); act("next").catch(showError); }
    else if (e.key === "ArrowLeft" && leader && lastSnap) { e.preventDefault(); act("previous").catch(showError); }
    else if (e.key === "PageDown" || (e.key === " " && !e.shiftKey && tag !== "BUTTON")) { e.preventDefault(); page(1); }
    else if (e.key === "PageUp" || (e.key === " " && e.shiftKey && tag !== "BUTTON")) { e.preventDefault(); page(-1); }
  };
  document.addEventListener("keydown", onKey);
  const timer = setInterval(() => tick(false), 1000);
  scope.onLeave(() => {
    clearInterval(timer);
    clearTimeout(retry);
    if (socket) socket.close();
    socket = null;
    document.removeEventListener("keydown", onKey);
  });
  await tick(true);
  connect();
}

// ---------------------------------------------------------------- reference

async function viewReference(c, scope) {
  scope.noRefresh = true;
  const body = h("div", { class: "reference" });
  c.append(h("div", { class: "page-head" }, h("h1", {}, t("Music reference"))), body);
  await renderReference(ctx, body);
}

// ---------------------------------------------------------------- users

const ROLES = ["viewer", "member", "leader", "admin"];

async function viewUsers(c) {
  if (!can("admin")) {
    c.append(h("p", { class: "empty-state" }, t("Not found.")));
    return;
  }
  const users = await api.get("/api/users");
  const reload = () => render({ keepScroll: true });
  c.append(h("div", { class: "page-head" }, h("h1", {}, t("Users"), h("span", { class: "count" }, String(users.length))),
    btn(t("Add user"), () => userDialog(null, reload), { icon: "plus", primary: true })),
  h("p", { class: "hint" }, t("Viewers read songs and setlists and follow the stage. Members also write notes. Leaders change everything. Admins also manage users.")));
  const tbody = h("tbody");
  for (const u of users) {
    const role = h("select", { "aria-label": t("Role") + ": " + u.name });
    for (const r of ROLES) role.append(h("option", { value: r, selected: r === u.role }, t(r)));
    role.addEventListener("change", async () => {
      try {
        await api.post("/api/users", { name: u.name, role: role.value });
        toast(t("User saved."), "ok", 2500);
        if (u.name === state.me.user) {
          state.me = await api.get("/api/me");
          renderShell();
        }
      } catch (e) {
        showError(e);
        role.value = u.role;
      }
      reload();
    });
    const isMe = u.name === state.me.user;
    tbody.append(h("tr", {},
      h("td", {}, h("b", {}, u.name), isMe ? h("span", { class: "gc-muted" }, " " + t("(you)")) : null),
      h("td", {}, role),
      h("td", { class: "actions" },
        btn(t("Reset password"), () => userDialog(u, reload), { small: true, icon: "key" }),
        " ",
        iconBtn("trash", t("Remove"), busy(async () => {
          if (!(await confirmDialog(t("{name} can no longer log in.", { name: u.name }), t("Remove {name}?", { name: u.name }), true))) return;
          await api.del("/api/users/" + encodeURIComponent(u.name));
          toast(t("User removed."), "ok", 2500);
          reload();
        }), { small: true }))));
  }
  c.append(h("div", { class: "gc-table-wrap" }, h("table", { class: "gc-table users" },
    h("thead", {}, h("tr", {}, h("th", {}, t("Name")), h("th", {}, t("Role")), h("th", {}, h("span", { class: "sr" }, t("Edit"))))), tbody)));
}

function userDialog(user, after) {
  dialog(user ? t("Reset password for {name}", { name: user.name }) : t("Add user"), (body, close) => {
    const name = h("input", { value: user ? user.name : "", maxlength: "64", autocapitalize: "none", spellcheck: "false", autocomplete: "off", readonly: !!user });
    const role = h("select", {});
    for (const r of ROLES) role.append(h("option", { value: r, selected: r === (user ? user.role : "member") }, t(r)));
    const pass = h("input", { type: "password", autocomplete: "new-password", minlength: "10" });
    const err = h("p", { class: "form-error", role: "alert" });
    const form = h("form", {}, field(t("Name"), name), user ? null : field(t("Role"), role), field(t("New password"), pass),
      h("p", { class: "hint" }, t("At least 10 characters.")), err,
      actions(btn(t("Cancel"), close), btn(t("Save"), null, { primary: true, submit: true })));
    form.addEventListener("submit", async (e) => {
      e.preventDefault();
      if (!name.value.trim()) { err.textContent = t("A user needs a name."); return; }
      if (pass.value.length < 10) { err.textContent = t("The new password needs at least 10 characters."); return; }
      try {
        await api.post("/api/users", { name: name.value.trim(), password: pass.value, role: user ? user.role : role.value });
        close();
        toast(t("User saved."), "ok", 2500);
        after();
      } catch (ex) {
        err.textContent = ex.message;
      }
    });
    body.append(form);
  });
}

// ---------------------------------------------------------------- start

document.getElementById("toast")?.addEventListener("click", hideToast);
window.addEventListener("hashchange", () => render());
document.addEventListener("visibilitychange", () => { if (!document.hidden && state.me) pollRevision(); });
document.addEventListener("keydown", (e) => {
  // Cmd/Ctrl+Z undoes, with Shift redoes (leaders), outside text fields.
  if (!state.me || !(e.metaKey || e.ctrlKey) || e.key.toLowerCase() !== "z" || !can("leader")) return;
  const tag = e.target && e.target.tagName;
  if (/^(INPUT|TEXTAREA|SELECT)$/.test(tag) || document.querySelector(".gc-dialog-backdrop, .gc-cd-scrim")) return;
  e.preventDefault();
  const id = e.shiftKey ? "edit.redo" : "edit.undo";
  if ((id === "edit.undo" && !state.undo) || (id === "edit.redo" && !state.redo)) return;
  api.run(id, {}).catch(showError);
});

async function boot() {
  document.documentElement.lang = lang;
  try {
    state.me = await api.get("/api/me");
  } catch (e) {
    if (e.status === 401) { showLogin(); return; }
    root().replaceChildren(h("div", { class: "login" }, h("div", { class: "login-card" },
      h("img", { class: "logo", src: "/icon.png", alt: "" }), h("h1", {}, "GigCraft"),
      h("p", { class: "form-error", role: "alert" }, e.message || t("The server cannot be reached.")),
      btn(t("Retry"), boot, { primary: true }))));
    return;
  }
  await startApp();
}

boot();
