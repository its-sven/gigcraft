use serde::Serialize;

/// Description of a command, for `commands --json`, MCP tool lists and help.
#[derive(Debug, Clone, Serialize)]
pub struct CommandSpec {
    pub id: &'static str,
    pub summary: &'static str,
    pub mutates: bool,
    pub params: &'static [ParamSpec],
}

#[derive(Debug, Clone, Serialize)]
pub struct ParamSpec {
    pub name: &'static str,
    /// JSON type: string, integer, number, boolean, object, array.
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub required: bool,
    pub doc: &'static str,
}

const fn p(name: &'static str, kind: &'static str, required: bool, doc: &'static str) -> ParamSpec {
    ParamSpec {
        name,
        kind,
        required,
        doc,
    }
}

const ID: ParamSpec = p("id", "string", true, "id of the record");

const SONG_FIELDS: &[ParamSpec] = &[
    p("title", "string", true, "song title"),
    p("artist", "string", false, "artist"),
    p("key", "string", false, "musical key, e.g. G or F#m"),
    p("tempo_bpm", "number", false, "tempo in BPM"),
    p("time_signature", "string", false, "e.g. 4/4"),
    p("duration", "string", false, "length as m:ss or seconds"),
    p("capo", "integer", false, "capo fret"),
    p("tags", "array", false, "list of tags"),
    p("notes", "string", false, "notes"),
    p(
        "parts",
        "array",
        false,
        "parts with MIDI actions: [{name, actions:[{device, type, channel, ...}]}]",
    ),
    p("links", "array", false, "links: [{url, label}]"),
    p("custom", "object", false, "custom fields as name → text"),
    p(
        "tracks",
        "array",
        false,
        "backing tracks: [{file (an attachment), label, role: backing|click|guide|stem, gain_db, pan −1…1, bus (stereo pair, 0 = outputs 1/2), mute}]",
    ),
    p(
        "click",
        "object",
        false,
        "built-in click using the song's tempo and time signature: {enabled, bus, count_in_bars, volume_db}; null removes it",
    ),
    p(
        "markers",
        "array",
        false,
        "named points and regions in the tracks: [{name, at_secs, end_secs}]",
    ),
    p("chart", "string", false, "ChordPro chart text"),
];

/// All commands, in a stable order.
#[must_use]
pub fn specs() -> &'static [CommandSpec] {
    SPECS
}

static SPECS: &[CommandSpec] = &[
    CommandSpec {
        id: "library.info",
        summary: "Name, location, counts and load problems of the library",
        mutates: false,
        params: &[],
    },
    CommandSpec {
        id: "library.backup",
        summary: "Write the library (without its trash) as a ZIP into a folder",
        mutates: false,
        params: &[
            p("dir", "string", true, "folder for the backup"),
            p(
                "now",
                "integer",
                false,
                "Unix time for the name (default: now)",
            ),
        ],
    },
    CommandSpec {
        id: "library.auto_backup",
        summary: "The daily backup: once a day into a folder, keeping the newest",
        mutates: false,
        params: &[
            p("dir", "string", true, "folder for automatic backups"),
            p("keep", "integer", false, "how many to keep (default 14)"),
            p("now", "integer", false, "Unix time (default: now)"),
        ],
    },
    CommandSpec {
        id: "library.reload",
        summary: "Read the library from disk again (clears undo)",
        mutates: false,
        params: &[],
    },
    CommandSpec {
        id: "song.list",
        summary: "List songs, optionally filtered (words, \"phrases\", -exclusions)",
        mutates: false,
        params: &[p("query", "string", false, "search text")],
    },
    CommandSpec {
        id: "song.get",
        summary: "A song with its chart and validation issues",
        mutates: false,
        params: &[ID],
    },
    CommandSpec {
        id: "song.create",
        summary: "Create a song",
        mutates: true,
        params: SONG_FIELDS,
    },
    CommandSpec {
        id: "song.update",
        summary: "Change fields of a song (null clears a field) and/or its chart",
        mutates: true,
        params: &[
            ID,
            p(
                "fields",
                "object",
                false,
                "fields to change, same names as song.create",
            ),
            p("chart", "string", false, "new ChordPro chart"),
        ],
    },
    CommandSpec {
        id: "song.trash",
        summary: "Move a song to the library's trash",
        mutates: true,
        params: &[ID],
    },
    CommandSpec {
        id: "song.chart",
        summary: "The song's chart as blocks and chord/lyric segments, optionally transposed",
        mutates: false,
        params: &[
            ID,
            p("transpose", "integer", false, "semitones, −11…11"),
            p(
                "simplify",
                "boolean",
                false,
                "chords reduced to major/minor (no 7, sus, add, bass)",
            ),
        ],
    },
    CommandSpec {
        id: "song.transpose",
        summary: "Transpose a song for good: every chord and the key move, the rest of the chart stays as written",
        mutates: true,
        params: &[ID, p("semitones", "integer", true, "−11…11")],
    },
    CommandSpec {
        id: "setlist.list",
        summary: "List setlists with date, song count and running time",
        mutates: false,
        params: &[],
    },
    CommandSpec {
        id: "setlist.get",
        summary: "A setlist with sets, resolved songs, breaks and timing",
        mutates: false,
        params: &[ID],
    },
    CommandSpec {
        id: "setlist.create",
        summary: "Create a setlist with one empty set",
        mutates: true,
        params: &[
            p("name", "string", true, "name"),
            p("date", "string", false, "gig date YYYY-MM-DD"),
            p("notes", "string", false, "notes"),
        ],
    },
    CommandSpec {
        id: "setlist.from_show",
        summary: "Keep the running show (a rehearsal, say) as a new setlist",
        mutates: true,
        params: &[p("name", "string", true, "name of the new setlist")],
    },
    CommandSpec {
        id: "setlist.update",
        summary: "Change name, date or notes of a setlist",
        mutates: true,
        params: &[ID, p("fields", "object", true, "name, date, notes")],
    },
    CommandSpec {
        id: "setlist.trash",
        summary: "Move a setlist to the library's trash",
        mutates: true,
        params: &[ID],
    },
    CommandSpec {
        id: "setlist.add_set",
        summary: "Append a set (e.g. Encore)",
        mutates: true,
        params: &[ID, p("name", "string", false, "set name")],
    },
    CommandSpec {
        id: "setlist.rename_set",
        summary: "Rename a set",
        mutates: true,
        params: &[
            ID,
            p("set", "integer", true, "set index from 0"),
            p("name", "string", true, "new name"),
        ],
    },
    CommandSpec {
        id: "setlist.remove_set",
        summary: "Remove a set and its entries",
        mutates: true,
        params: &[ID, p("set", "integer", true, "set index from 0")],
    },
    CommandSpec {
        id: "setlist.add_song",
        summary: "Add a song to a set (same song may appear twice)",
        mutates: true,
        params: &[
            ID,
            p("song", "string", true, "song id"),
            p("set", "integer", false, "set index, default last"),
            p(
                "position",
                "integer",
                false,
                "index in the set, default end",
            ),
            p("key", "string", false, "key for this gig"),
            p("tempo_bpm", "number", false, "tempo for this gig"),
            p("notes", "string", false, "note for this gig"),
            p("optional", "boolean", false, "play only if there is time"),
        ],
    },
    CommandSpec {
        id: "setlist.add_break",
        summary: "Add a break with a duration",
        mutates: true,
        params: &[
            ID,
            p("minutes", "integer", false, "length, default 15"),
            p("label", "string", false, "label"),
            p("set", "integer", false, "set index, default last"),
            p(
                "position",
                "integer",
                false,
                "index in the set, default end",
            ),
        ],
    },
    CommandSpec {
        id: "setlist.move_entry",
        summary: "Move an entry within or between sets",
        mutates: true,
        params: &[
            ID,
            p("from_set", "integer", true, "source set"),
            p("from", "integer", true, "source index"),
            p("to_set", "integer", false, "target set, default same"),
            p("to", "integer", true, "target index"),
        ],
    },
    CommandSpec {
        id: "setlist.remove_entry",
        summary: "Remove an entry from a set",
        mutates: true,
        params: &[
            ID,
            p("set", "integer", true, "set index"),
            p("index", "integer", true, "entry index"),
        ],
    },
    CommandSpec {
        id: "setlist.update_entry",
        summary: "Change one entry for this gig: key, tempo, note, optional (songs) or label (breaks)",
        mutates: true,
        params: &[
            ID,
            p("set", "integer", false, "set index, default 0"),
            p("index", "integer", false, "entry index, default 0"),
            p(
                "fields",
                "object",
                true,
                "{key, tempo_bpm, notes, optional} for a song, {label} for a break; null clears",
            ),
        ],
    },
    CommandSpec {
        id: "song.attach",
        summary: "Copy a file (PDF, image, audio) into the song's folder and attach it",
        mutates: true,
        params: &[
            ID,
            p("path", "string", true, "the file to copy"),
            p("label", "string", false, "label to show"),
        ],
    },
    CommandSpec {
        id: "song.detach",
        summary: "Remove an attachment (the file goes to the library's trash)",
        mutates: true,
        params: &[
            ID,
            p("file", "string", true, "file name in the song's folder"),
        ],
    },
    CommandSpec {
        id: "song.note_add",
        summary: "Add a note at a line of the chart, kept with the song (mine or the band's)",
        mutates: true,
        params: &[
            ID,
            p("block", "integer", true, "chart section, from 0"),
            p("line", "integer", false, "line in the section, from 0"),
            p(
                "line_text",
                "string",
                false,
                "the line's words on another device's chart: the line is found by them",
            ),
            p("text", "string", true, "the note"),
            p("scope", "string", false, "mine (default) or band"),
            p("author", "string", false, "who wrote it"),
        ],
    },
    CommandSpec {
        id: "song.note_update",
        summary: "Change a chart note's text or scope",
        mutates: true,
        params: &[
            ID,
            p("note", "string", true, "note id"),
            p("text", "string", false, "new text"),
            p("scope", "string", false, "mine or band"),
        ],
    },
    CommandSpec {
        id: "song.note_remove",
        summary: "Remove a chart note",
        mutates: true,
        params: &[ID, p("note", "string", true, "note id")],
    },
    CommandSpec {
        id: "import.file",
        summary: "Import a file: ChordPro, OnSong, OpenSong, text, BandHelper TSV, CSV, Cuebook library, web link (.webloc, .url) or saved Ultimate Guitar page",
        mutates: true,
        params: &[p("path", "string", true, "the file")],
    },
    CommandSpec {
        id: "import.text",
        summary: "Import text: a song, Ultimate Guitar tab links, or a playlist link (answered with {kind: fetch_playlist, url})",
        mutates: true,
        params: &[
            p("text", "string", true, "the text"),
            p("name", "string", false, "file name hint for the format"),
        ],
    },
    CommandSpec {
        id: "import.ultimate_guitar",
        summary: "One song per Ultimate Guitar tab link in the text (link, title, artist; never the chart)",
        mutates: true,
        params: &[p("links", "string", true, "text with links")],
    },
    CommandSpec {
        id: "import.ultimate_guitar_playlist",
        summary: "A shared Ultimate Guitar playlist page (HTML) as a setlist; existing songs are reused",
        mutates: true,
        params: &[
            p("html", "string", true, "the page"),
            p("url", "string", false, "its address, noted in the setlist"),
        ],
    },
    CommandSpec {
        id: "import.ultimate_guitar_details",
        summary: "Fill title, artist, key, capo and tuning of a song from its tab page (HTML), where still empty; with chart: true also the chart, if the song has none",
        mutates: true,
        params: &[
            ID,
            p("html", "string", true, "the tab page"),
            p(
                "chart",
                "boolean",
                false,
                "also take the chart (only into an empty song)",
            ),
        ],
    },
    CommandSpec {
        id: "export.chordpro",
        summary: "A song as ChordPro text",
        mutates: false,
        params: &[ID],
    },
    CommandSpec {
        id: "export.setlist_text",
        summary: "A setlist as plain text for mail or chat",
        mutates: false,
        params: &[ID],
    },
    CommandSpec {
        id: "export.song_text",
        summary: "A song as text: title, facts, chords above lyrics",
        mutates: false,
        params: &[
            ID,
            p(
                "key",
                "string",
                false,
                "print in this key (default: the song's)",
            ),
            p(
                "transpose",
                "integer",
                false,
                "semitones, −11…11, when the song's key or `key` is unknown",
            ),
        ],
    },
    CommandSpec {
        id: "export.song_pdf",
        summary: "A song's chart as a print-ready PDF file",
        mutates: false,
        params: &[
            ID,
            p("path", "string", true, "where to write the PDF"),
            p(
                "key",
                "string",
                false,
                "print in this key (default: the song's)",
            ),
            p(
                "transpose",
                "integer",
                false,
                "semitones, −11…11, when the song's key or `key` is unknown",
            ),
        ],
    },
    CommandSpec {
        id: "export.setlist_pdf",
        summary: "A setlist as a PDF file: overview with keys, notes and set times; with charts: true every chart after it, in the gig's keys",
        mutates: false,
        params: &[
            ID,
            p("path", "string", true, "where to write the PDF"),
            p("charts", "boolean", false, "add every song's chart"),
            p(
                "labels",
                "object",
                false,
                "printed words: total, break, optional, missing, no_songs",
            ),
        ],
    },
    CommandSpec {
        id: "export.package",
        summary: "Songs, a setlist with its songs, or the whole library as one GigCraft package (.gigcraft) with charts, notes, parts and files",
        mutates: false,
        params: &[
            p("path", "string", true, "where to write the package"),
            p("songs", "array", false, "song ids"),
            p(
                "setlist",
                "string",
                false,
                "a setlist id (its songs come along)",
            ),
            p("all", "boolean", false, "the whole library"),
            p("name", "string", false, "name of the package"),
        ],
    },
    CommandSpec {
        id: "import.package",
        summary: "Take a GigCraft package (.gigcraft) into the library; songs already there are updated",
        mutates: true,
        params: &[p("path", "string", true, "the package file")],
    },
    CommandSpec {
        id: "export.bandhelper_tsv",
        summary: "All songs as a BandHelper-compatible TSV table",
        mutates: false,
        params: &[],
    },
    CommandSpec {
        id: "library.check",
        summary: "Count changes made on disk by other devices or programs",
        mutates: false,
        params: &[],
    },
    CommandSpec {
        id: "perform.start",
        summary: "Start perform mode for a setlist; returns the position and effects (show, send presets)",
        mutates: false,
        params: &[
            p("setlist", "string", true, "setlist id"),
            p("index", "integer", false, "start at this entry"),
            p("part", "integer", false, "start at this part"),
        ],
    },
    CommandSpec {
        id: "perform.action",
        summary: "A stage action: next, previous, next_song, previous_song, page_forward, page_back, resend, panic, exit, playback, auto_scroll",
        mutates: false,
        params: &[p("action", "string", true, "the action")],
    },
    CommandSpec {
        id: "perform.goto",
        summary: "Jump to an entry and part",
        mutates: false,
        params: &[
            p("index", "integer", false, "entry, default 0"),
            p("part", "integer", false, "part, default 0"),
        ],
    },
    CommandSpec {
        id: "history.list",
        summary: "What was played on stage, newest first (a song counts after 30 s on stage)",
        mutates: false,
        params: &[
            p("limit", "integer", false, "how many, default 200"),
            p("song", "string", false, "only this song"),
        ],
    },
    CommandSpec {
        id: "perform.insert",
        summary: "Play a song from the library that is not in the setlist: now, or next (the setlist does not change)",
        mutates: false,
        params: &[
            p("song", "string", true, "song id"),
            p(
                "now",
                "boolean",
                false,
                "go there now (default) or put it next",
            ),
        ],
    },
    CommandSpec {
        id: "perform.share",
        summary: "Share a song with the band: without a show this starts a rehearsal that grows as songs are shared; in a setlist it plays now as a request",
        mutates: false,
        params: &[
            p("song", "string", true, "song id"),
            p(
                "name",
                "string",
                false,
                "name of a new rehearsal (default \"Rehearsal\")",
            ),
        ],
    },
    CommandSpec {
        id: "perform.remove",
        summary: "Take a song out of the running rehearsal",
        mutates: false,
        params: &[p(
            "index",
            "integer",
            true,
            "position in the rehearsal, from 0",
        )],
    },
    CommandSpec {
        id: "perform.state",
        summary: "Where the show is: current and next entry, part",
        mutates: false,
        params: &[],
    },
    CommandSpec {
        id: "perform.track_position",
        summary: "The backing track reached this time: switch to the part of its section",
        mutates: false,
        params: &[p("secs", "number", true, "position in seconds")],
    },
    CommandSpec {
        id: "perform.snapshot",
        summary: "The show for band members (live sessions): position, songs, chart, band notes",
        mutates: false,
        params: &[],
    },
    CommandSpec {
        id: "perform.stop",
        summary: "Leave perform mode",
        mutates: false,
        params: &[],
    },
    CommandSpec {
        id: "edit.undo",
        summary: "Undo the last change",
        mutates: true,
        params: &[],
    },
    CommandSpec {
        id: "edit.redo",
        summary: "Redo the last undone change",
        mutates: true,
        params: &[],
    },
    CommandSpec {
        id: "commands.list",
        summary: "This list (answered by the automation layer)",
        mutates: false,
        params: &[],
    },
];

#[cfg(test)]
mod tests {
    /// Every command the engine answers is described here (CLI help, MCP tools).
    #[test]
    fn every_command_has_a_spec() {
        let ids: Vec<&str> = super::specs().iter().map(|s| s.id).collect();
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src");
        let mut missing = Vec::new();
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.file_name().and_then(|n| n.to_str()) == Some("tests.rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            for line in text.lines() {
                let t = line.trim_start();
                // `"song.create" =>` and `"a.b" | "c.d" =>` arms.
                if !(t.starts_with('"') && t.contains("=>")) {
                    continue;
                }
                for part in t.split("=>").next().unwrap_or_default().split('|') {
                    let id = part.trim().trim_matches('"');
                    if id.contains('.') && !id.contains(' ') && !ids.contains(&id) {
                        missing.push(id.to_string());
                    }
                }
            }
        }
        assert!(missing.is_empty(), "commands without a spec: {missing:?}");
    }
}
