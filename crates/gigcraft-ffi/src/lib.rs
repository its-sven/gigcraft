//! The GigCraft core for Swift (and later Kotlin), via UniFFI.
//!
//! A deliberately small surface: open or create a library, typed helpers for
//! the song list and charts, and `run` for every other command as JSON, so new
//! features rarely need new bindings (ADR-0009).

use gigcraft_commands::Engine;
use gigcraft_model::{SongId, format_duration};
use gigcraft_store::Library;
use std::sync::{Arc, Mutex, MutexGuard};

uniffi::setup_scaffolding!();

mod audio;
mod leader;
pub mod realtime;

pub use audio::{AudioCore, AudioStatus};
pub use leader::LeaderCore;

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum CoreError {
    #[error("{message}")]
    Failed { code: String, message: String },
}

impl CoreError {
    fn new(code: &str, message: impl ToString) -> Self {
        Self::Failed {
            code: code.to_string(),
            message: message.to_string(),
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct SongSummary {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub key: Option<String>,
    pub tempo_bpm: Option<f64>,
    pub duration: Option<String>,
    /// The song's Ultimate Guitar link, if it has one.
    pub ultimate_guitar: Option<String>,
    pub capo: Option<u8>,
    /// A tuning other than standard ("Half Step Down").
    pub tuning: Option<String>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct ChartSegment {
    pub chord: Option<String>,
    pub text: String,
}

#[derive(Debug, Clone, uniffi::Enum)]
pub enum ChartLine {
    Lyrics { segments: Vec<ChartSegment> },
    Comment { text: String },
    Empty,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct ChartBlock {
    /// plain, verse, chorus, bridge, tab, grid, chorus_recall, other
    pub kind: String,
    pub label: Option<String>,
    pub lines: Vec<ChartLine>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct Chart {
    pub key: Option<String>,
    pub blocks: Vec<ChartBlock>,
    pub warnings: Vec<String>,
}

/// An open library. Thread-safe; calls are serialised.
#[derive(Debug, uniffi::Object)]
pub struct Core {
    engine: Mutex<Engine>,
}

#[uniffi::export]
impl Core {
    /// Open the library in `path`.
    #[uniffi::constructor]
    pub fn open(path: String) -> Result<Arc<Self>, CoreError> {
        let lib = Library::open(path).map_err(|e| CoreError::new("storage", e))?;
        Ok(Arc::new(Self {
            engine: Mutex::new(Engine::new(lib)),
        }))
    }

    /// Open the library in `path`, or create it there with the demo content.
    #[uniffi::constructor]
    pub fn open_or_create_demo(path: String, name: String) -> Result<Arc<Self>, CoreError> {
        let dir = std::path::PathBuf::from(&path);
        if dir.join(gigcraft_store::MANIFEST).is_file() {
            return Self::open(path);
        }
        let lib = Library::create(&dir, &name).map_err(|e| CoreError::new("storage", e))?;
        let mut engine = Engine::new(lib);
        gigcraft_commands::demo::populate(&mut engine).map_err(|e| CoreError::new(e.code(), e))?;
        Ok(Arc::new(Self {
            engine: Mutex::new(engine),
        }))
    }

    /// Open the library in `path`, or create an empty one there.
    #[uniffi::constructor]
    pub fn open_or_create(path: String, name: String) -> Result<Arc<Self>, CoreError> {
        let dir = std::path::PathBuf::from(&path);
        if dir.join(gigcraft_store::MANIFEST).is_file() {
            return Self::open(path);
        }
        let lib = Library::create(&dir, &name).map_err(|e| CoreError::new("storage", e))?;
        Ok(Arc::new(Self {
            engine: Mutex::new(Engine::new(lib)),
        }))
    }

    /// Folder of the open library.
    pub fn library_path(&self) -> String {
        self.lock().library().root().display().to_string()
    }

    pub fn library_name(&self) -> String {
        self.lock().library().info().name.clone()
    }

    /// Songs matching `query` (empty: all), sorted by title.
    pub fn songs(&self, query: String) -> Vec<SongSummary> {
        let engine = self.lock();
        engine
            .library()
            .search(&query)
            .into_iter()
            .map(|s| SongSummary {
                id: s.id.to_string(),
                title: s.title.clone(),
                artist: s.artist.clone(),
                key: s.key.clone(),
                tempo_bpm: s.tempo_bpm,
                duration: s.duration_secs.map(format_duration),
                ultimate_guitar: s
                    .links
                    .iter()
                    .find(|l| gigcraft_formats::ultimate_guitar::is_ultimate_guitar(&l.url))
                    .map(|l| l.url.clone()),
                capo: s.capo.filter(|c| *c > 0),
                tuning: s.custom.get("Tuning").cloned(),
            })
            .collect()
    }

    /// The chart of a song, transposed by `semitones`; with `simplify`, chords
    /// reduced to major/minor.
    pub fn chart(
        &self,
        song_id: String,
        semitones: i8,
        simplify: bool,
    ) -> Result<Chart, CoreError> {
        let id: SongId = song_id
            .parse()
            .map_err(|_| CoreError::new("invalid_params", "bad song id"))?;
        let engine = self.lock();
        let text = engine
            .library()
            .chart(id)
            .ok_or_else(|| CoreError::new("not_found", "no such song"))?;
        let mut parsed = gigcraft_chordpro::parse(text, semitones);
        if simplify {
            gigcraft_chordpro::simplify_chart(&mut parsed.chart);
        }
        Ok(convert(parsed))
    }

    /// Run any command: `command` is its id, `params_json` a JSON object (or "").
    /// Returns the outcome as JSON: `{"result": …, "changes": […]}`.
    pub fn run(&self, command: String, params_json: String) -> Result<String, CoreError> {
        let params = if params_json.trim().is_empty() {
            serde_json::Value::Null
        } else {
            serde_json::from_str(&params_json).map_err(|e| CoreError::new("invalid_params", e))?
        };
        let mut engine = self.lock();
        let out = engine
            .run(&command, &params)
            .map_err(|e| CoreError::new(e.code(), e))?;
        serde_json::to_string(&out).map_err(|e| CoreError::new("internal", e))
    }
}

impl Core {
    pub(crate) fn lock(&self) -> MutexGuard<'_, Engine> {
        // A panic while holding the lock cannot leave the library half-written
        // (saves are atomic), so recovering the guard is safe.
        self.engine
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// Parse a ChordPro text that is not saved yet (editor preview).
#[uniffi::export]
pub fn preview_chart(source: String) -> Chart {
    convert(gigcraft_chordpro::parse(&source, 0))
}

/// A ChordPro text transposed by `semitones` (a live leader's chart for a song
/// this library does not have).
#[uniffi::export]
pub fn transposed_chart(source: String, semitones: i8, simplify: bool) -> Chart {
    let mut parsed = gigcraft_chordpro::parse(&source, semitones);
    if simplify {
        gigcraft_chordpro::simplify_chart(&mut parsed.chart);
    }
    convert(parsed)
}

/// A shared Ultimate Guitar playlist (or other page that lists tabs) in pasted
/// text, when the text holds no tab links itself.
#[uniffi::export]
pub fn ug_playlist_link(text: String) -> Option<String> {
    if !gigcraft_formats::ultimate_guitar::links_in_text(&text).is_empty() {
        return None;
    }
    gigcraft_formats::ultimate_guitar::page_link_in_text(&text)
}

/// `ws://host:port/ws` for an address a person typed or scanned, if it is one.
#[uniffi::export]
pub fn live_ws_url(address: String) -> Option<String> {
    gigcraft_live::ws_url(&address)
}

/// A band member following a live leader (`gigcraft-live`). The WebSocket
/// stays in Swift; this object keeps the state and makes the messages.
#[derive(Debug, uniffi::Object)]
pub struct FollowerCore {
    inner: Mutex<gigcraft_live::Follower>,
}

#[uniffi::export]
impl FollowerCore {
    #[uniffi::constructor]
    pub fn new(name: String, instrument: String) -> Arc<Self> {
        Arc::new(Self {
            inner: Mutex::new(gigcraft_live::Follower::new(&name, &instrument)),
        })
    }

    /// The first message after connecting.
    pub fn join_message(&self) -> String {
        self.lock().join()
    }

    /// Say ready or not; returns the message to send.
    pub fn set_ready(&self, ready: bool) -> String {
        self.lock().set_ready(ready)
    }

    pub fn ready(&self) -> bool {
        self.lock().ready()
    }

    pub fn joined(&self) -> bool {
        self.lock().joined()
    }

    pub fn leader(&self) -> String {
        self.lock().leader().to_string()
    }

    /// A cue button list made safe (trimmed, no empty entries or duplicates).
    pub fn clean_cue_templates(&self, list: Vec<String>) -> Vec<String> {
        gigcraft_live::cue_templates(&list)
    }

    /// A cue to the band; returns the message to send.
    pub fn cue_message(&self, text: String) -> String {
        self.lock().cue(&text)
    }

    /// Text from the leader → events as JSON: `[{"type":"joined","leader":…},
    /// {"type":"moved","song_changed":…,"part_changed":…}, {"type":"roster"},
    /// {"type":"cue","from":…,"text":…}, {"type":"ended","reason":…}]`.
    pub fn on_text(&self, text: String) -> Result<String, CoreError> {
        use gigcraft_live::FollowerEvent as E;
        let events = self
            .lock()
            .on_text(&text)
            .map_err(|e| CoreError::new("invalid_message", e))?;
        let json: Vec<serde_json::Value> = events
            .into_iter()
            .map(|e| match e {
                E::Joined { leader } => serde_json::json!({"type": "joined", "leader": leader}),
                E::Moved {
                    song_changed,
                    part_changed,
                } => serde_json::json!({"type": "moved", "song_changed": song_changed, "part_changed": part_changed}),
                E::Roster => serde_json::json!({"type": "roster"}),
                E::Cue(c) => serde_json::json!({"type": "cue", "from": c.from, "text": c.text}),
                E::Scrolled => serde_json::json!({"type": "scrolled"}),
                E::Marked => serde_json::json!({"type": "marked"}),
                E::BandCues => serde_json::json!({"type": "band_cues"}),
                E::Suggestion { song, state } => serde_json::json!({"type": "suggestion", "song": song, "state": state}),
                E::Ended { reason } => serde_json::json!({"type": "ended", "reason": reason}),
            })
            .collect();
        serde_json::to_string(&json).map_err(|e| CoreError::new("internal", e))
    }

    /// The leader's show (`gigcraft_live::Snapshot` as JSON), if it is running.
    pub fn snapshot_json(&self) -> Option<String> {
        self.lock()
            .snapshot()
            .and_then(|s| serde_json::to_string(s).ok())
    }

    /// The cue buttons the leader gives everyone.
    pub fn band_cues(&self) -> Vec<String> {
        self.lock().band_cues().to_vec()
    }

    /// The band (`[{"id","name","instrument","ready"}]`).
    pub fn roster_json(&self) -> String {
        serde_json::to_string(self.lock().roster()).unwrap_or_else(|_| "[]".into())
    }

    /// The band's mark (`gigcraft_live::Mark` as JSON), if one is set.
    pub fn mark_json(&self) -> Option<String> {
        self.lock()
            .mark()
            .and_then(|m| serde_json::to_string(m).ok())
    }

    /// Where the leader's chart is: `{"song":…,"spot":{"block":…,"fraction":…}}`.
    pub fn leader_scroll_json(&self) -> Option<String> {
        self.lock()
            .leader_scroll()
            .map(|(song, spot)| serde_json::json!({"song": song, "spot": spot}).to_string())
    }

    /// The message with a note for the band at a line (the leader keeps it).
    pub fn note_message(
        &self,
        song_id: String,
        block: u32,
        line: u32,
        line_text: String,
        text: String,
    ) -> Option<String> {
        let song = song_id.parse().ok()?;
        Some(
            self.lock()
                .note(song, block as usize, line as usize, &line_text, &text),
        )
    }

    /// The message with a suggested chart for `song_id` (changed from `base`,
    /// the leader's chart); the leader takes it or not.
    pub fn suggest_message(&self, song_id: String, chart: String, base: String) -> Option<String> {
        let song = song_id.parse().ok()?;
        Some(self.lock().suggest(song, &chart, &base))
    }

    /// What became of the last suggestion for `song_id`: "sent" (no answer
    /// yet), "received", "accepted", "declined", or nothing.
    pub fn suggestion_state(&self, song_id: String) -> Option<String> {
        let song = song_id.parse().ok()?;
        self.lock().suggestion(song).map(|state| match state {
            None => "sent".to_string(),
            Some(s) => serde_json::to_value(s)
                .ok()
                .and_then(|v| v.as_str().map(str::to_string))
                .unwrap_or_default(),
        })
    }

    /// The message that marks a place for everyone (`song_id` empty: clear it).
    pub fn mark_message(&self, song_id: String, block: u32, fraction: f32, text: String) -> String {
        let f = self.lock();
        match song_id.parse() {
            Ok(song) => f.mark_spot(
                song,
                gigcraft_live::Spot {
                    block: block as usize,
                    fraction,
                },
                &text,
            ),
            Err(_) => f.clear_mark(),
        }
    }
}

impl FollowerCore {
    fn lock(&self) -> MutexGuard<'_, gigcraft_live::Follower> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// Semitones to transpose a chart written in `from` so it sounds in `to` (e.g. "G" → "A" = 2).
#[uniffi::export]
pub fn semitones_between(from: String, to: String) -> Option<i8> {
    gigcraft_chordpro::semitones_between(&from, &to)
}

/// The rig (MIDI devices, pedals, MIDI Learn) for the iOS app. CoreMIDI stays
/// in Swift; this object only turns events into outputs. Every method returns
/// the outputs as JSON: `[{"type":"send","port":…,"bytes":[…]}, {"type":"notice",…},
/// {"type":"action","action":"next"}, {"type":"learned",…}, {"type":"config_changed"}]`.
#[derive(Debug, uniffi::Object)]
pub struct RigCore {
    rig: Mutex<gigcraft_rig::Rig>,
}

fn outs_json(outs: Vec<gigcraft_rig::RigOut>) -> String {
    serde_json::to_string(&outs).unwrap_or_else(|_| "[]".into())
}

#[uniffi::export]
impl RigCore {
    /// A rig from its saved JSON configuration; an empty or invalid one gives the demo rig (simulated pedal).
    #[uniffi::constructor]
    pub fn new(config_json: String) -> Arc<Self> {
        let cfg = serde_json::from_str::<gigcraft_rig::RigConfig>(&config_json)
            .unwrap_or_else(|_| gigcraft_rig::RigConfig::demo());
        Arc::new(Self {
            rig: Mutex::new(gigcraft_rig::Rig::new(cfg)),
        })
    }

    pub fn config_json(&self) -> String {
        serde_json::to_string(self.lock().config()).unwrap_or_default()
    }

    pub fn set_config_json(&self, config_json: String, now_ms: u64) -> Result<String, CoreError> {
        let cfg =
            serde_json::from_str(&config_json).map_err(|e| CoreError::new("invalid_params", e))?;
        Ok(outs_json(self.lock().set_config(cfg, now_ms)))
    }

    pub fn ports_changed(&self, outputs: Vec<String>, now_ms: u64) -> String {
        outs_json(self.lock().ports_changed(&outputs, now_ms))
    }

    /// `actions_json`: the `actions` array of a `send_part` perform effect.
    pub fn send_part(&self, actions_json: String, now_ms: u64) -> String {
        let actions: Vec<gigcraft_model::MidiAction> =
            serde_json::from_str(&actions_json).unwrap_or_default();
        outs_json(self.lock().send_part(&actions, now_ms))
    }

    pub fn on_input(&self, port: String, bytes: Vec<u8>, now_ms: u64) -> String {
        outs_json(self.lock().on_input(&port, &bytes, now_ms))
    }

    pub fn tick(&self, now_ms: u64) -> String {
        outs_json(self.lock().tick(now_ms))
    }

    pub fn next_deadline(&self) -> Option<u64> {
        self.lock().next_deadline()
    }

    pub fn panic(&self, now_ms: u64) -> String {
        outs_json(self.lock().panic(now_ms))
    }

    /// The current song's tempo (none in a break or outside perform mode);
    /// devices with MIDI clock follow it (`clock` outputs).
    pub fn set_tempo(&self, bpm: Option<f64>) -> String {
        outs_json(self.lock().set_tempo(bpm))
    }

    /// Backing tracks started or stopped (Start/Stop and clock for "while playing").
    pub fn playback(&self, playing: bool) -> String {
        outs_json(self.lock().playback(playing))
    }

    pub fn learn(&self, on: bool) {
        self.lock().learn(on);
    }

    /// Map a learned trigger (JSON from a `learned` output) to an action ("next", "previous"…).
    pub fn add_mapping(&self, trigger_json: String, action: String) -> Result<String, CoreError> {
        let trigger =
            serde_json::from_str(&trigger_json).map_err(|e| CoreError::new("invalid_params", e))?;
        let action = serde_json::from_value(serde_json::Value::String(action))
            .map_err(|e| CoreError::new("invalid_params", e))?;
        Ok(outs_json(self.lock().add_mapping(gigcraft_rig::Mapping {
            trigger,
            action,
            port: None,
        })))
    }

    pub fn status_json(&self) -> String {
        serde_json::to_string(&self.lock().status()).unwrap_or_else(|_| "[]".into())
    }
}

impl RigCore {
    fn lock(&self) -> MutexGuard<'_, gigcraft_rig::Rig> {
        self.rig
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

fn convert(parsed: gigcraft_chordpro::Parsed) -> Chart {
    use gigcraft_chordpro::{BlockKind, ChartLine as L};
    let blocks = parsed
        .chart
        .blocks
        .into_iter()
        .map(|b| ChartBlock {
            kind: match b.kind {
                BlockKind::Plain => "plain",
                BlockKind::Verse => "verse",
                BlockKind::Chorus => "chorus",
                BlockKind::Bridge => "bridge",
                BlockKind::Tab => "tab",
                BlockKind::Grid => "grid",
                BlockKind::ChorusRecall => "chorus_recall",
                BlockKind::Other => "other",
            }
            .to_string(),
            label: b.label,
            lines: b
                .lines
                .into_iter()
                .map(|l| match l {
                    L::Lyrics { segments } => ChartLine::Lyrics {
                        segments: segments
                            .into_iter()
                            .map(|s| ChartSegment {
                                chord: s.chord,
                                text: s.text,
                            })
                            .collect(),
                    },
                    L::Comment { text, .. } => ChartLine::Comment { text },
                    L::Empty => ChartLine::Empty,
                })
                .collect(),
        })
        .collect();
    Chart {
        key: parsed.chart.key,
        blocks,
        warnings: parsed.warnings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_round_trip_through_the_ffi_surface() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("lib").display().to_string();
        let core = Core::open_or_create_demo(path.clone(), "Demo".into()).unwrap();
        let songs = core.songs(String::new());
        assert_eq!(songs.len(), 5);
        let chart = core.chart(songs[0].id.clone(), 2, false).unwrap();
        assert!(!chart.blocks.is_empty());
        let out = core
            .run("song.list".into(), r#"{"query":"waltz"}"#.into())
            .unwrap();
        assert!(out.contains("Lantern Waltz"));
        assert!(core.run("nope".into(), String::new()).is_err());
        // Opening again does not add the demo twice.
        let again = Core::open_or_create_demo(path, "Demo".into()).unwrap();
        assert_eq!(again.songs(String::new()).len(), 5);
    }
}

/// One way to play a chord on a fretted instrument (see `gigcraft_chordpro::diagram`).
#[derive(Debug, Clone, uniffi::Record)]
pub struct ChordFingering {
    /// Fret per string, leftmost first: −1 muted, 0 open.
    pub frets: Vec<i8>,
    pub fingers: Vec<u8>,
    /// Fret drawn as the top row (1 = nut shown).
    pub base_fret: u8,
    /// Barre: fret, first and last string, if there is one.
    pub barre_fret: Option<u8>,
    pub barre_from: u8,
    pub barre_to: u8,
    /// Note each string sounds ("" when muted).
    pub notes: Vec<String>,
}

/// Diagrams of one chord for one instrument.
#[derive(Debug, Clone, uniffi::Record)]
pub struct ChordDiagram {
    pub name: String,
    pub notes: Vec<String>,
    pub intervals: Vec<String>,
    /// Open strings, leftmost first.
    pub strings: Vec<String>,
    pub fingerings: Vec<ChordFingering>,
    /// Piano voicings (MIDI notes, bass first).
    pub voicings: Vec<Vec<u8>>,
}

/// Diagrams for `chord` on `instrument` ("guitar", "ukulele", "piano").
/// `tuning` is the song's tuning text (guitar only), `chart` its ChordPro
/// text (for `{define}` lines). `None` when the chord is not understood.
#[uniffi::export]
pub fn chord_diagram(
    chord: String,
    instrument: String,
    tuning: Option<String>,
    chart: Option<String>,
) -> Option<ChordDiagram> {
    use gigcraft_chordpro::diagram as dg;
    let inst = dg::Instrument::parse(&instrument).unwrap_or_default();
    let tuning = tuning.as_deref().and_then(dg::guitar_tuning);
    let defines = chart.as_deref().map(dg::chart_defines).unwrap_or_default();
    let d = dg::chord_diagrams(&chord, inst, tuning.as_deref(), &defines)?;
    Some(ChordDiagram {
        name: d.name,
        notes: d.notes,
        intervals: d.intervals,
        strings: d.strings,
        fingerings: d
            .fingerings
            .into_iter()
            .map(|f| ChordFingering {
                frets: f.frets,
                fingers: f.fingers,
                base_fret: f.base_fret,
                barre_fret: f.barre.map(|b| b.fret),
                barre_from: f.barre.map_or(0, |b| b.from),
                barre_to: f.barre.map_or(0, |b| b.to),
                notes: f.notes,
            })
            .collect(),
        voicings: d.voicings,
    })
}

/// Every chord of a ChordPro text (as shown: transposed, simplified) that
/// has a diagram, in the order it first appears.
#[uniffi::export]
pub fn chart_chords(source: String, semitones: i8, simplify: bool) -> Vec<String> {
    let mut parsed = gigcraft_chordpro::parse(&source, semitones);
    if simplify {
        gigcraft_chordpro::simplify_chart(&mut parsed.chart);
    }
    gigcraft_chordpro::diagram::chart_chords(&parsed.chart)
}

/// An entry of the musician's reference.
#[derive(Debug, Clone, uniffi::Record)]
pub struct RefItem {
    pub id: String,
    pub title: String,
    pub text: String,
    /// First row is the header.
    pub table: Vec<Vec<String>>,
    /// MIDI notes to show on a small keyboard.
    pub keys: Vec<u8>,
    /// "circle_of_fifths" or none.
    pub visual: Option<String>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct RefSection {
    pub id: String,
    pub title: String,
    pub intro: String,
    pub items: Vec<RefItem>,
}

/// The musician's reference in `lang` ("de…" German, else English),
/// filtered by `query` (every word must appear; empty gives all).
#[uniffi::export]
pub fn music_reference(lang: String, query: String) -> Vec<RefSection> {
    use gigcraft_chordpro::theory;
    theory::search(theory::Lang::from_code(&lang), &query)
        .into_iter()
        .map(|s| RefSection {
            id: s.id,
            title: s.title,
            intro: s.intro,
            items: s
                .items
                .into_iter()
                .map(|i| RefItem {
                    id: i.id,
                    title: i.title,
                    text: i.text,
                    table: i.table,
                    keys: i.keys,
                    visual: i.visual,
                })
                .collect(),
        })
        .collect()
}
