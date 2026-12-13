//! GigCraft's desktop and web interface in egui.
//!
//! Library browser and editors for songs and setlists, and perform mode for
//! the stage. Every change goes through `gigcraft-commands`, like the CLI and
//! MCP. Platform services (folder dialogs) are passed in as [`Hooks`], so this
//! crate also builds for the web.

#[macro_use]
pub mod i18n;
mod audio_ui;
mod auto_scroll;
mod chart_view;
mod chord_ui;
mod export_ui;
mod help;
mod icons;
mod live_ui;
mod notes_ui;
mod perform;
mod reference_ui;
mod rig_ui;
mod setlist_view;
mod song_view;
mod stage_display;
mod suggest_ui;
mod theme;

use gigcraft_commands::{Engine, Outcome};
use gigcraft_model::{SetlistId, SongId};
use gigcraft_perform::Keymap;
use gigcraft_rig::{Rig, RigConfig};
use gigcraft_store::Library;

pub use audio_ui::{AudioDevice, AudioHost};
pub use live_ui::{HostEvent, Hosted, JoinEvent, LiveIo};
pub use rig_ui::MidiIo;
use serde_json::{Value, json};
use std::path::PathBuf;

const LAST_LIBRARY_KEY: &str = "gigcraft.last_library";
const FONT_SIZE_KEY: &str = "gigcraft.font_size";
const KEYMAP_KEY: &str = "gigcraft.keymap";
const RIG_KEY: &str = "gigcraft.rig";
const LANGUAGE_KEY: &str = "gigcraft.language";

/// Give a widget whose text is a symbol (− +) a name for screen readers.
pub(crate) fn named(r: egui::Response, name: &str) -> egui::Response {
    let enabled = r.enabled();
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, name));
    r
}

/// This computer's settings as one file (moving to another computer).
#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct SettingsFile {
    gigcraft_settings: u32,
    rig: RigConfig,
    keymap: Keymap,
    language: String,
    font_size: f32,
}

/// Loads a page on a worker; the answer arrives on the receiver.
pub type FetchPage = Box<dyn Fn(String) -> std::sync::mpsc::Receiver<Result<String, String>>>;

/// A save dialog: suggested file name → chosen path.
pub type SaveDialog = Box<dyn Fn(&str) -> Option<PathBuf>>;

/// A finished backup: (made by hand?, the file or why it failed).
type BackupDone = (bool, Result<Option<PathBuf>, String>);

/// Platform services the shell can offer.
#[derive(Default)]
pub struct Hooks {
    /// Ask the user for a folder (open or create a library).
    pub pick_folder: Option<Box<dyn Fn() -> Option<PathBuf>>>,
    /// Ask the user for a file (attachments, imports).
    pub pick_file: Option<Box<dyn Fn() -> Option<PathBuf>>>,
    /// Ask where to save a file (suggested name).
    pub save_file: Option<SaveDialog>,
    /// Load a web page in the background (an Ultimate Guitar playlist the user shared).
    pub fetch_page: Option<FetchPage>,
    /// MIDI ports (desktop).
    pub midi: Option<Box<dyn MidiIo>>,
    /// Local network for live sessions (desktop).
    pub live: Option<Box<dyn LiveIo>>,
    /// Audio output for backing tracks and click (desktop).
    pub audio: Option<Box<dyn AudioHost>>,
    /// Folder for the daily automatic backups (outside the library).
    pub backup_dir: Option<PathBuf>,
}

impl std::fmt::Debug for Hooks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Hooks")
            .field("pick_folder", &self.pick_folder.is_some())
            .field("pick_file", &self.pick_file.is_some())
            .field("save_file", &self.save_file.is_some())
            .field("fetch_page", &self.fetch_page.is_some())
            .field("midi", &self.midi.is_some())
            .field("live", &self.live.is_some())
            .field("audio", &self.audio.is_some())
            .field("backup_dir", &self.backup_dir)
            .finish()
    }
}

/// What to show first (from the command line).
#[derive(Debug, Clone, Default)]
pub struct Start {
    pub library: Option<PathBuf>,
    /// Song title (first match) or id.
    pub song: Option<String>,
    /// Setlist name (first match) or id.
    pub setlist: Option<String>,
    /// Open the song in the editor.
    pub edit: bool,
    /// Start perform mode with the setlist.
    pub perform: bool,
    /// Open the rig window.
    pub rig: bool,
    /// Interface language for this run (`en`, `de`, `auto`); otherwise the saved setting.
    pub language: Option<String>,
    /// Start leading a live session.
    pub live: bool,
    /// Join a live session at this address.
    pub join: Option<String>,
    /// Open the help window.
    pub help: bool,
    /// Open the Live window (without starting or joining).
    pub show_live: bool,
    /// Open screen 2: "chart" or "lyrics".
    pub screen2: Option<String>,
    /// Press Play once the first song's backing tracks are loaded.
    pub play: bool,
    /// Where the Live panel sits for this run: "window", "side" or "apart".
    pub live_panel: Option<String>,
    /// Leading: share the `song` with the band right away (a rehearsal).
    pub share: bool,
    /// Open the music reference window.
    pub reference: bool,
    /// Open the chord window for this chord (of the `song`, if one is shown).
    pub chord: Option<String>,
    /// Chord diagrams for this instrument (guitar, ukulele, piano).
    pub instrument: Option<String>,
    /// Show the song's chord diagrams above the chart.
    pub chord_strip: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum View {
    Songs,
    Setlists,
}

/// The application state.
#[derive(Debug)]
pub struct GigCraftApp {
    engine: Option<Engine>,
    hooks: Hooks,
    view: View,
    query: String,
    song: Option<SongId>,
    setlist: Option<SetlistId>,
    transpose: i8,
    /// Auto-scroll speed (1.0 = as long as the song), for every view.
    scroll_factor: f32,
    /// Auto-scroll in the song view.
    song_scroll: auto_scroll::State,
    font_size: f32,
    message: Option<(String, bool)>,
    chart_cache: chart_view::Cache,
    song_draft: Option<song_view::Draft>,
    setlist_ui: setlist_view::State,
    perform: Option<perform::PerformUi>,
    keymap: Keymap,
    /// Code of the last failed command (e.g. "conflict").
    last_error: Option<&'static str>,
    /// When the library folder was last checked for outside changes (egui time).
    last_disk_check: f64,
    /// Outside changes seen while editing (reload waits until the editor closes).
    pending_reload: bool,
    rig: Rig,
    rig_ui: rig_ui::RigUi,
    /// The rig configuration changed and must be saved.
    rig_dirty: bool,
    /// Text of the "Paste" window (ChordPro, chords over lyrics, Ultimate Guitar links), if open.
    paste: Option<String>,
    /// Interface language setting.
    language: i18n::Setting,
    live: live_ui::LiveUi,
    help: help::HelpUi,
    /// Chord diagrams: the chord window, the instrument, the strip.
    pub(crate) chords: chord_ui::ChordUi,
    /// The musician's reference window.
    reference: reference_ui::ReferenceUi,
    notes: notes_ui::NotesUi,
    /// The history window is open.
    show_history: bool,
    audio: audio_ui::AudioUi,
    stage: stage_display::StageUi,
    /// Backups running in the background: (manual?, result).
    backups: Vec<std::sync::mpsc::Receiver<BackupDone>>,
    /// A playlist page being loaded: (its address, the answer).
    playlist_fetch: Option<(String, std::sync::mpsc::Receiver<Result<String, String>>)>,
    /// Tab pages still to load for song details: (song id, address).
    details_queue: std::collections::VecDeque<(String, String, bool)>,
    /// Ultimate Guitar imports also bring the chart (chords and lyrics).
    pub(crate) ug_charts: bool,
    /// The song view shows notes (folded away when false).
    pub(crate) show_notes: bool,
    /// Chords reduced to major/minor everywhere (like "simplify" on tab sites).
    pub(crate) simple_chords: bool,
    /// The tab page being loaded now.
    details_fetch: Option<DetailsFetch>,
    /// egui's clock at the last frame shown, and when that was (egui's input
    /// stands still while the window is hidden).
    #[cfg(not(target_arch = "wasm32"))]
    clock: Option<(f64, std::time::Instant)>,
}

/// A tab page being loaded: (song id, also the chart?, the answer).
type DetailsFetch = (
    String,
    bool,
    std::sync::mpsc::Receiver<Result<String, String>>,
);

/// Settings key: Ultimate Guitar imports bring the chart.
const UG_CHARTS_KEY: &str = "gigcraft.ug_charts";
/// Settings key: simplified chords.
const SIMPLE_KEY: &str = "gigcraft.simple_chords";
/// Settings key: the song view shows notes.
const NOTES_KEY: &str = "gigcraft.show_notes";

impl GigCraftApp {
    /// Create the app; opens `start.library` or the last library used.
    pub fn new(cc: &eframe::CreationContext<'_>, start: Start, hooks: Hooks) -> Self {
        theme::install(&cc.egui_ctx);
        let mut app = Self {
            engine: None,
            hooks,
            view: View::Songs,
            query: String::new(),
            song: None,
            setlist: None,
            transpose: 0,
            scroll_factor: 1.0,
            song_scroll: auto_scroll::State::default(),
            font_size: 20.0,
            message: None,
            chart_cache: chart_view::Cache::default(),
            #[cfg(not(target_arch = "wasm32"))]
            clock: None,
            song_draft: None,
            setlist_ui: setlist_view::State::default(),
            perform: None,
            keymap: Keymap::default(),
            last_error: None,
            last_disk_check: 0.0,
            pending_reload: false,
            rig: Rig::new(RigConfig::demo()),
            rig_ui: rig_ui::RigUi::default(),
            rig_dirty: false,
            paste: None,
            language: i18n::Setting::System,
            live: live_ui::LiveUi::default(),
            help: help::HelpUi::default(),
            chords: chord_ui::ChordUi::default(),
            reference: reference_ui::ReferenceUi::default(),
            notes: notes_ui::NotesUi::default(),
            show_history: false,
            audio: audio_ui::AudioUi::default(),
            stage: stage_display::StageUi::default(),
            backups: Vec::new(),
            playlist_fetch: None,
            details_queue: std::collections::VecDeque::new(),
            ug_charts: true,
            show_notes: true,
            simple_chords: false,
            details_fetch: None,
        };
        if let Some(storage) = cc.storage {
            if let Some(lang) = storage.get_string(LANGUAGE_KEY) {
                app.language = i18n::Setting::parse(&lang);
            }
            i18n::set(app.language.lang());
            live_ui::load(&mut app, storage);
            notes_ui::load(&mut app, storage);
            chord_ui::load(&mut app, storage);
            if storage.get_string(UG_CHARTS_KEY).as_deref() == Some("off") {
                app.ug_charts = false;
            }
            if storage.get_string(NOTES_KEY).as_deref() == Some("hidden") {
                app.show_notes = false;
            }
            app.simple_chords = storage.get_string(SIMPLE_KEY).as_deref() == Some("on");
            audio_ui::load_settings(&mut app, storage);
            if let Some(size) = storage
                .get_string(FONT_SIZE_KEY)
                .and_then(|s| s.parse().ok())
            {
                app.font_size = size;
            }
            if let Some(km) = storage
                .get_string(KEYMAP_KEY)
                .and_then(|s| serde_json::from_str(&s).ok())
            {
                app.keymap = km;
            }
            if let Some(cfg) = storage
                .get_string(RIG_KEY)
                .and_then(|s| serde_json::from_str::<RigConfig>(&s).ok())
            {
                app.rig = Rig::new(cfg);
            }
            let last = storage.get_string(LAST_LIBRARY_KEY).map(PathBuf::from);
            if start.library.is_none()
                && let Some(path) = last.filter(|p| p.is_dir())
            {
                app.open(path);
            }
        }
        if let Some(code) = &start.language {
            app.language = i18n::Setting::parse(code);
        }
        i18n::set(app.language.lang());
        if let Some(path) = start.library.clone() {
            app.open(path);
        }
        app.select(&start);
        app.start_live(&start);
        app.help.open = start.help;
        app.reference.open = start.reference;
        if let Some(i) = start
            .instrument
            .as_deref()
            .and_then(gigcraft_chordpro::diagram::Instrument::parse)
        {
            app.chords.instrument = i;
        }
        if start.chord_strip {
            app.chords.strip = true;
        }
        if let Some(chord) = start.chord.clone() {
            match app.song {
                Some(id) => chord_ui::open_for_song(&mut app, id, chord),
                None => app.chords.show(chord_ui::Open {
                    chord,
                    tuning: None,
                    capo: None,
                    defines: Vec::new(),
                }),
            }
        }
        if start.show_live {
            app.live.open = true;
        }
        if let Some(place) = &start.live_panel {
            live_ui::set_place(&mut app, place);
        }
        if start.share
            && let Some(id) = app.song
        {
            live_ui::share(&mut app, id, 0.0);
        }
        app.stage.mode = match start.screen2.as_deref() {
            Some("chart") => stage_display::Mode::Chart,
            Some("lyrics") => stage_display::Mode::Lyrics,
            _ => stage_display::Mode::Off,
        };
        app.audio.autoplay = start.play;
        app
    }

    fn start_live(&mut self, start: &Start) {
        if let Some(addr) = &start.join {
            self.live.address = addr.clone();
            live_ui::start_join(self);
        } else if start.live {
            live_ui::start_host(self);
            self.live.open = true;
        }
    }

    fn select(&mut self, start: &Start) {
        self.rig_ui.open = start.rig;
        let Some(engine) = &self.engine else { return };
        let lib = engine.library();
        let norm = gigcraft_store::normalize;
        if let Some(want) = &start.song {
            let w = norm(want);
            self.song = lib
                .songs()
                .into_iter()
                .find(|s| s.id.to_string() == *want || norm(&s.title).contains(&w))
                .map(|s| s.id);
            self.view = View::Songs;
        }
        if let Some(want) = &start.setlist {
            let w = norm(want);
            self.setlist = lib
                .setlists()
                .into_iter()
                .find(|s| s.id.to_string() == *want || norm(&s.name).contains(&w))
                .map(|s| s.id);
            self.view = View::Setlists;
        }
        if start.edit
            && let Some(id) = self.song
        {
            self.song_draft = song_view::Draft::load(self, id);
            self.view = View::Songs;
        }
        if start.edit && start.song.is_none() && self.setlist.is_some() {
            self.setlist_ui = setlist_view::State::editing();
        }
        if start.perform
            && let Some(id) = self.setlist
        {
            perform::start(self, id, None);
        }
    }

    fn open(&mut self, path: PathBuf) {
        match Library::open(&path) {
            Ok(lib) => {
                let problems = lib.problems().len();
                self.engine = Some(Engine::new(lib));
                if let Some(dir) = self.hooks.backup_dir.clone() {
                    self.start_backup(path.clone(), dir, false);
                }
                self.song = None;
                self.setlist = None;
                self.song_draft = None;
                self.perform = None;
                self.message = (problems > 0).then(|| {
                    (
                        trn!(
                            problems,
                            "{n} file could not be read – see library.info",
                            "{n} files could not be read – see library.info"
                        ),
                        true,
                    )
                });
            }
            Err(e) => self.message = Some((e.to_string(), true)),
        }
    }

    /// Back up the library at `root` into `dir` on a worker thread (the daily
    /// automatic one, or `manual` now).
    fn start_backup(&mut self, root: PathBuf, dir: PathBuf, manual: bool) {
        let (tx, rx) = std::sync::mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("gigcraft-backup".into())
            .spawn(move || {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                let result = Library::open(&root).and_then(|lib| {
                    if manual {
                        lib.backup(&dir, now).map(Some)
                    } else {
                        lib.auto_backup(&dir, now, 14)
                    }
                });
                let _ = tx.send((manual, result.map_err(|e| e.to_string())));
            });
        if spawned.is_ok() {
            self.backups.push(rx);
        }
    }

    /// Save rig, keymap, language and text size to a file.
    pub(crate) fn export_settings(&mut self) {
        let Some(path) = self
            .hooks
            .save_file
            .as_ref()
            .and_then(|f| f("GigCraft-settings.json"))
        else {
            return;
        };
        let file = SettingsFile {
            gigcraft_settings: 1,
            rig: self.rig.config().clone(),
            keymap: self.keymap.clone(),
            language: self.language.store(),
            font_size: self.font_size,
        };
        let result = serde_json::to_string_pretty(&file)
            .map_err(|e| e.to_string())
            .and_then(|text| std::fs::write(&path, text).map_err(|e| e.to_string()));
        match result {
            Ok(()) => self.notify(tr!("Settings saved: {path}", path = path.display())),
            Err(e) => self.message = Some((e, true)),
        }
    }

    /// Load settings saved by `export_settings`.
    pub(crate) fn import_settings(&mut self, now: u64) {
        let Some(path) = self.hooks.pick_file.as_ref().and_then(|f| f()) else {
            return;
        };
        let parsed = std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|t| serde_json::from_str::<SettingsFile>(&t).map_err(|e| e.to_string()));
        match parsed {
            Ok(file) => {
                let outs = self.rig.set_config(file.rig, now);
                rig_ui::handle(self, outs, now as f64 / 1000.0);
                self.keymap = file.keymap;
                self.language = i18n::Setting::parse(&file.language);
                i18n::set(self.language.lang());
                self.font_size = file.font_size.clamp(12.0, 48.0);
                self.rig_dirty = true;
                self.notify(tr!("Settings loaded"));
            }
            Err(e) => {
                self.message = Some((
                    tr!("Not a GigCraft settings file: {error}", error = e),
                    true,
                ));
            }
        }
    }

    fn poll_backups(&mut self) {
        let mut done = Vec::new();
        self.backups.retain(|rx| match rx.try_recv() {
            Ok(r) => {
                done.push(r);
                false
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => true,
            Err(_) => false,
        });
        for (manual, result) in done {
            match result {
                Ok(Some(path)) if manual => {
                    self.notify(tr!("Backup saved: {path}", path = path.display()))
                }
                Ok(_) => {}
                Err(e) => self.message = Some((tr!("Backup failed: {error}", error = e), true)),
            }
        }
    }

    fn create_demo(&mut self, path: PathBuf) {
        let target = path.join("GigCraft Demo");
        let result = Library::create(&target, "GigCraft Demo")
            .map(Engine::new)
            .and_then(|mut e| {
                gigcraft_commands::demo::populate(&mut e).map_err(|err| {
                    gigcraft_store::StoreError::Format {
                        path: target.clone(),
                        message: err.to_string(),
                    }
                })?;
                Ok(e)
            });
        match result {
            Ok(engine) => {
                self.engine = Some(engine);
                self.message = Some((
                    tr!("Demo library created in {path}", path = target.display()),
                    false,
                ));
            }
            Err(e) => self.message = Some((e.to_string(), true)),
        }
    }

    /// Run a command and report errors in the status line.
    pub(crate) fn run(&mut self, id: &str, params: Value) -> Option<Outcome> {
        let engine = self.engine.as_mut()?;
        match engine.run(id, &params) {
            Ok(out) => {
                self.last_error = None;
                Some(out)
            }
            Err(e) => {
                self.last_error = Some(e.code());
                self.message = Some((i18n::dynamic(&e.to_string()), true));
                None
            }
        }
    }

    /// Every few seconds: pick up changes made by another device or program
    /// (iCloud Drive, Nextcloud, Syncthing, the CLI). Not while performing;
    /// while editing, only after the editor is closed.
    fn watch_disk(&mut self, now: f64) {
        if self.engine.is_none() || self.perform.is_some() || now - self.last_disk_check < 3.0 {
            return;
        }
        self.last_disk_check = now;
        let changed = self
            .engine
            .as_mut()
            .and_then(|e| e.run("library.check", &Value::Null).ok())
            .and_then(|o| o.result["external_changes"].as_u64())
            .unwrap_or(0);
        if changed > 0 || self.pending_reload {
            if self.song_draft.is_some() || self.setlist_ui.editing {
                self.pending_reload = true;
                return;
            }
            self.pending_reload = false;
            if self.run("library.reload", Value::Null).is_some() {
                self.chart_cache = chart_view::Cache::default();
                self.notify(trn!(
                    changed,
                    "Updated from disk ({n} change from another device or program).",
                    "Updated from disk ({n} changes from another device or program)."
                ));
            }
        }
    }

    pub(crate) fn notify(&mut self, text: impl Into<String>) {
        self.message = Some((text.into(), false));
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let mut want_demo = None;
            if self.hooks.pick_folder.is_some() {
                // The library menu carries the library's name.
                let name = self
                    .engine
                    .as_ref()
                    .map_or_else(|| tr!("Library").to_string(), |e| e.library().info().name.clone());
                ui.menu_button(icons::with(icons::FOLDER_OPEN, &name), |ui| {
                    if icons::button(ui, icons::FOLDER, tr!("Open library…"))
                        .on_hover_text(tr!("Open a folder with GigCraft songs and setlists – also one shared through iCloud Drive, Nextcloud or Syncthing"))
                        .clicked()
                    {
                        want_demo = Some(false);
                        ui.close();
                    }
                    if icons::button(ui, icons::STAR, tr!("New demo library…"))
                        .on_hover_text(tr!(
                            "Creates a folder “GigCraft Demo” in the folder you pick"
                        ))
                        .clicked()
                    {
                        want_demo = Some(true);
                        ui.close();
                    }
                    ui.separator();
                    if ui
                        .add_enabled(
                            self.engine.is_some(),
                            egui::Button::new(icons::with(icons::CLOCK_COUNTER_CLOCKWISE, tr!("History…"))),
                        )
                        .on_hover_text(tr!("What was played when (a song counts after 30 seconds on stage)"))
                        .clicked()
                    {
                        self.show_history = true;
                        ui.close();
                    }
                    let open = self.engine.as_ref().map(|e| e.library().root().to_path_buf());
                    if ui
                        .add_enabled(
                            open.is_some(),
                            egui::Button::new(icons::with(icons::ARCHIVE, tr!("Back up now…"))),
                        )
                        .on_hover_text(tr!("Save the whole library as one ZIP file in a folder you pick"))
                        .clicked()
                    {
                        if let (Some(root), Some(dir)) =
                            (open, self.hooks.pick_folder.as_ref().and_then(|pick| pick()))
                        {
                            self.start_backup(root, dir, true);
                        }
                        ui.close();
                    }
                    if let Some(dir) = self.hooks.backup_dir.clone()
                        && icons::button(ui, icons::FOLDER_OPEN, tr!("Open backups folder"))
                            .on_hover_text(tr!("GigCraft saves each library once a day there and keeps the last 14"))
                            .clicked()
                    {
                        let _ = std::fs::create_dir_all(&dir);
                        ui.ctx().open_url(egui::OpenUrl::new_tab(format!("file://{}", dir.display())));
                        ui.close();
                    }
                });
                ui.separator();
            }
            if let Some(demo) = want_demo
                && let Some(path) = self.hooks.pick_folder.as_ref().and_then(|pick| pick())
            {
                if demo {
                    self.create_demo(path);
                } else {
                    self.open(path);
                }
            }
            let (undo, redo) = self.engine.as_ref().map_or((None, None), |e| {
                (
                    e.undo_label().map(str::to_string),
                    e.redo_label().map(str::to_string),
                )
            });
            let undo_tip = undo
                .as_ref()
                .map_or_else(|| tr!("Undo").to_string(), |l| format!("{}: {l}", tr!("Undo")));
            if crate::named(
                ui.add_enabled(undo.is_some(), egui::Button::new(egui::RichText::new(icons::ARROW_COUNTER_CLOCKWISE).size(16.0))),
                tr!("Undo"),
            )
            .on_hover_text(undo_tip)
            .on_disabled_hover_text(tr!("Undo"))
            .clicked()
            {
                self.run("edit.undo", Value::Null);
                self.song_draft = None;
            }
            let redo_tip = redo
                .as_ref()
                .map_or_else(|| tr!("Redo").to_string(), |l| format!("{}: {l}", tr!("Redo")));
            if crate::named(
                ui.add_enabled(redo.is_some(), egui::Button::new(egui::RichText::new(icons::ARROW_CLOCKWISE).size(16.0))),
                tr!("Redo"),
            )
            .on_hover_text(redo_tip)
            .on_disabled_hover_text(tr!("Redo"))
            .clicked()
            {
                self.run("edit.redo", Value::Null);
                self.song_draft = None;
            }
            ui.separator();
            if icons::button(ui, icons::BROADCAST, tr!("Live"))
                .on_hover_text(tr!("Play together: the band follows your setlist"))
                .clicked()
            {
                self.live.open = !self.live.open;
            }
            if icons::button(ui, icons::SLIDERS_HORIZONTAL, tr!("Rig"))
                .on_hover_text(tr!("MIDI devices, pedals, footswitches and the audio output"))
                .clicked()
            {
                self.rig_ui.open = !self.rig_ui.open;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icons::icon_button(ui, icons::QUESTION, tr!("Help"))
                    .on_hover_text(tr!("How GigCraft works, and keyboard shortcuts (F1)"))
                    .clicked()
                {
                    self.help.open = !self.help.open;
                }
                if icons::icon_button(ui, icons::BOOK_OPEN, tr!("Music reference"))
                    .on_hover_text(tr!(
                        "Keys, circle of fifths, scales, intervals, chords, notation, tunings"
                    ))
                    .clicked()
                {
                    self.reference.open = !self.reference.open;
                }
                self.language_picker(ui);
                ui.add(egui::Slider::new(&mut self.font_size, 12.0..=48.0).show_value(false))
                    .on_hover_text(tr!("Text size"))
                    .widget_info(|| {
                        egui::WidgetInfo::slider(true, f64::from(self.font_size), tr!("Text size"))
                    });
                ui.label(egui::RichText::new(icons::TEXT_AA).size(16.0))
                    .on_hover_text(tr!("Text size"));
            });
        });
    }

    fn language_picker(&mut self, ui: &mut egui::Ui) {
        let current = match &self.language {
            i18n::Setting::System => tr!("System language").to_string(),
            i18n::Setting::Code(code) => i18n::languages()
                .into_iter()
                .find(|(c, _)| c == code)
                .map_or_else(|| code.clone(), |(_, name)| name.to_string()),
        };
        let mut pick = None;
        egui::ComboBox::from_id_salt("language")
            .selected_text(icons::with(icons::GLOBE, &current))
            .show_ui(ui, |ui| {
                if ui
                    .selectable_label(
                        self.language == i18n::Setting::System,
                        tr!("System language"),
                    )
                    .clicked()
                {
                    pick = Some(i18n::Setting::System);
                }
                for (code, name) in i18n::languages() {
                    let setting = i18n::Setting::Code(code);
                    if ui
                        .selectable_label(self.language == setting, name)
                        .clicked()
                    {
                        pick = Some(setting);
                    }
                }
            })
            .response
            .on_hover_text(tr!("Language"))
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, tr!("Language")));
        if let Some(setting) = pick {
            i18n::set(setting.lang());
            self.language = setting;
        }
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.selectable_value(
                &mut self.view,
                View::Songs,
                icons::with(icons::MUSIC_NOTES, tr!("Songs")),
            )
            .on_hover_text(tr!("All songs in the library"));
            ui.selectable_value(
                &mut self.view,
                View::Setlists,
                icons::with(icons::LIST_NUMBERS, tr!("Setlists")),
            )
            .on_hover_text(tr!("Running orders for gigs and rehearsals"));
        });
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            let (label, cmd) = match self.view {
                View::Songs => (tr!("New song"), "song"),
                View::Setlists => (tr!("New setlist"), "setlist"),
            };
            if crate::named(ui.add(theme::primary(&icons::with(icons::PLUS, label))), label)
                .on_hover_text(tr!("Create one and open the editor"))
                .clicked()
            {
                self.create(cmd);
            }
            if self.view == View::Songs {
                let mut pick = false;
                let mut paste = false;
                let mut export_all = false;
                ui.menu_button(icons::with(icons::DOWNLOAD_SIMPLE, tr!("Import")), |ui| {
                    if self.hooks.pick_file.is_some()
                        && icons::button(ui, icons::FILE_ARROW_DOWN, tr!("Import file…"))
                            .on_hover_text(tr!(
                                "GigCraft packages, ChordPro, OnSong, OpenSong, text, BandHelper TSV, CSV, Cuebook, web links (.webloc, .url) and saved Ultimate Guitar pages. You can also drop files on the window."
                            ))
                            .clicked()
                    {
                        pick = true;
                        ui.close();
                    }
                    if icons::button(ui, icons::CLIPBOARD_TEXT, tr!("Paste…"))
                        .on_hover_text(tr!("A song, Ultimate Guitar links or a shared playlist link"))
                        .clicked()
                    {
                        paste = true;
                        ui.close();
                    }
                    if self.hooks.save_file.is_some() {
                        ui.separator();
                        if icons::button(ui, icons::EXPORT, tr!("Export library as package…"))
                            .on_hover_text(tr!(
                                "All songs and setlists with charts, notes, parts and files in one .gigcraft file, for another GigCraft"
                            ))
                            .clicked()
                        {
                            export_all = true;
                            ui.close();
                        }
                    }
                    ui.separator();
                    ui.label(egui::RichText::new(tr!("Or drop files on the window.")).small().weak());
                });
                if pick && let Some(path) = self.hooks.pick_file.as_ref().and_then(|p| p()) {
                    self.import_path(path);
                }
                if paste {
                    self.paste = Some(String::new());
                }
                if export_all {
                    self.export_library();
                }
            }
        });
        ui.separator();
        let Some(engine) = &self.engine else { return };
        let mut pick_song = None;
        let mut pick_list = None;
        match self.view {
            View::Songs => {
                ui.add(
                    egui::TextEdit::singleline(&mut self.query)
                        .hint_text(icons::with(
                            icons::MAGNIFYING_GLASS,
                            tr!("Search: words, \"phrase\", -not"),
                        ))
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(4.0);
                egui::ScrollArea::vertical()
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        for song in engine.library().search(&self.query) {
                            let selected = self.song == Some(song.id);
                            let has_ug = song.links.iter().any(|l| {
                                gigcraft_formats::ultimate_guitar::is_ultimate_guitar(&l.url)
                            });
                            let sub: Vec<String> = [
                                song.artist.clone(),
                                song.key
                                    .clone()
                                    .map(|k| tr!("Key {key}", key = k))
                                    .unwrap_or_default(),
                            ]
                            .into_iter()
                            .filter(|s| !s.is_empty())
                            .collect();
                            let r = theme::list_row(
                                ui,
                                selected,
                                &song.title,
                                &sub.join(" · "),
                                has_ug.then_some(icons::LINK),
                            );
                            let r = if has_ug {
                                r.on_hover_text(tr!("Has its Ultimate Guitar link"))
                            } else {
                                r
                            };
                            if r.clicked() {
                                pick_song = Some(song.id);
                            }
                        }
                    });
            }
            View::Setlists => {
                egui::ScrollArea::vertical()
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        for list in engine.library().setlists() {
                            let songs = list.song_entries().count();
                            let mut sub = trn!(songs, "{n} song", "{n} songs");
                            if let Some(d) = &list.date {
                                sub = format!("{d} · {sub}");
                            }
                            let total = list
                                .timing(|id| {
                                    engine.library().song(id).and_then(|s| s.duration_secs)
                                })
                                .total;
                            if total > 0 {
                                sub.push_str(" · ");
                                sub.push_str(&tr!(
                                    "{total} total",
                                    total = gigcraft_model::format_duration(total)
                                ));
                            }
                            if theme::list_row(
                                ui,
                                self.setlist == Some(list.id),
                                &list.name,
                                &sub,
                                None,
                            )
                            .clicked()
                            {
                                pick_list = Some(list.id);
                            }
                        }
                    });
            }
        }
        if let Some(id) = pick_song {
            self.song = Some(id);
            self.transpose = 0;
            self.song_draft = None;
            self.song_scroll = auto_scroll::State::default();
        }
        if let Some(id) = pick_list {
            self.setlist = Some(id);
            self.setlist_ui = setlist_view::State::default();
        }
    }

    fn create(&mut self, what: &str) {
        match what {
            "song" => {
                if let Some(out) = self.run("song.create", json!({
                    "title": tr!("New song"),
                    "chart": format!("{{title: {}}}\n\n{}\n", tr!("New song"), tr!("[C]Lyrics with [G]chords")),
                }))
                    && let Some(id) = out.result["id"].as_str().and_then(|s| s.parse().ok())
                {
                    self.song = Some(id);
                    self.view = View::Songs;
                    self.song_draft = song_view::Draft::load(self, id);
                }
            }
            _ => {
                if let Some(out) = self.run("setlist.create", json!({"name": tr!("New setlist")}))
                    && let Some(id) = out.result["id"].as_str().and_then(|s| s.parse().ok())
                {
                    self.setlist = Some(id);
                    self.view = View::Setlists;
                    self.setlist_ui = setlist_view::State::editing();
                }
            }
        }
    }

    /// What was played when, grouped by day; a click opens the song.
    fn history_window(&mut self, ctx: &egui::Context) {
        if !self.show_history {
            return;
        }
        let Some(engine) = &self.engine else { return };
        let lib = engine.library();
        let rows: Vec<(String, gigcraft_model::SongId, String, String, bool)> = lib
            .history()
            .iter()
            .take(1000)
            .map(|h| {
                (
                    gigcraft_store::format_date(h.at),
                    h.song,
                    h.title.clone(),
                    h.setlist_name.clone(),
                    lib.song(h.song).is_some(),
                )
            })
            .collect();
        let mut open = true;
        let mut pick = None;
        egui::Window::new(tr!("History"))
            .open(&mut open)
            .default_width(420.0)
            .default_height(480.0)
            .show(ctx, |ui| {
                if rows.is_empty() {
                    ui.label(tr!(
                        "Nothing played yet. A song counts after 30 seconds on stage in perform mode."
                    ));
                    return;
                }
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let mut day = String::new();
                    for (date, song, title, setlist, known) in &rows {
                        if *date != day {
                            day.clone_from(date);
                            ui.add_space(6.0);
                            crate::theme::section(ui, date);
                        }
                        ui.horizontal(|ui| {
                            let r = ui.add_enabled(*known, egui::Button::new(title).frame(false));
                            if r.on_hover_text(tr!("Open the song")).clicked() {
                                pick = Some(*song);
                            }
                            if !setlist.is_empty() {
                                ui.label(egui::RichText::new(setlist).weak().small());
                            }
                        });
                    }
                });
            });
        self.show_history = open && pick.is_none();
        if let Some(id) = pick {
            self.song = Some(id);
            self.view = View::Songs;
        }
    }

    /// A file picked or dropped: charts, libraries, web shortcuts, saved pages.
    fn import_path(&mut self, path: PathBuf) {
        if let Some(out) = self.run("import.file", json!({"path": path.display().to_string()})) {
            self.after_any_import(&out.result);
        }
    }

    /// Pasted text: a song, tab links or a playlist link.
    fn import_text(&mut self, text: &str) -> bool {
        match self.run("import.text", json!({"text": text})) {
            Some(out) => {
                self.after_any_import(&out.result);
                true
            }
            None => false,
        }
    }

    /// What an import made, whatever it was.
    fn after_any_import(&mut self, r: &Value) {
        match r["kind"].as_str() {
            Some("fetch_playlist") => {
                let url = r["url"].as_str().unwrap_or_default().to_string();
                if let Some(fetch) = &self.hooks.fetch_page {
                    let rx = fetch(url.clone());
                    self.playlist_fetch = Some((url, rx));
                    self.notify(tr!("Loading the playlist…"));
                }
            }
            Some("playlist") => self.after_playlist(r),
            Some("links") => {
                let n = r["created"].as_array().map_or(0, Vec::len);
                let skipped = r["skipped_existing"].as_u64().unwrap_or(0);
                let mut text = if n > 0 {
                    trn!(
                        n,
                        "{n} song added with its Ultimate Guitar link.",
                        "{n} songs added with their Ultimate Guitar links."
                    )
                } else {
                    String::new()
                };
                if skipped > 0 {
                    if !text.is_empty() {
                        text.push(' ');
                    }
                    text.push_str(&trn!(
                        skipped,
                        "{n} was already in the library.",
                        "{n} were already in the library."
                    ));
                }
                self.notify(text);
                if let Some(id) = r["first_song"].as_str().and_then(|s| s.parse().ok()) {
                    self.song = Some(id);
                    self.view = View::Songs;
                }
                self.queue_details(r);
            }
            _ => self.after_import(r),
        }
    }

    /// Load the new songs' tab pages one by one for title, artist, key, capo.
    fn queue_details(&mut self, r: &Value) {
        if self.hooks.fetch_page.is_none() {
            return;
        }
        for f in r["fetch"].as_array().into_iter().flatten() {
            if let (Some(song), Some(url)) = (f["song"].as_str(), f["url"].as_str()) {
                self.details_queue
                    .push_back((song.to_string(), url.to_string(), self.ug_charts));
            }
        }
    }

    /// Load a song's chart (and details) from its Ultimate Guitar page now.
    pub(crate) fn load_ug_chart(&mut self, song: gigcraft_model::SongId, url: &str) {
        if self.hooks.fetch_page.is_some() {
            self.details_queue
                .push_back((song.to_string(), url.to_string(), true));
            self.notify(tr!("Loading the chart from Ultimate Guitar…"));
        }
    }

    fn poll_details(&mut self, ctx: &egui::Context) {
        if self.details_fetch.is_none() {
            let Some((song, url, chart)) = self.details_queue.pop_front() else {
                return;
            };
            let Some(fetch) = &self.hooks.fetch_page else {
                self.details_queue.clear();
                return;
            };
            self.details_fetch = Some((song, chart, fetch(url)));
        }
        let Some((song, chart, rx)) = self.details_fetch.take() else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(html)) => {
                // Quietly: a page without details just leaves the song as it is.
                if let Some(engine) = self.engine.as_mut() {
                    let _ = engine.run(
                        "import.ultimate_guitar_details",
                        &json!({"id": song, "html": html, "chart": chart}),
                    );
                }
                ctx.request_repaint();
            }
            Ok(Err(_)) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                ctx.request_repaint();
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                self.details_fetch = Some((song, chart, rx));
                ctx.request_repaint_after(std::time::Duration::from_millis(200));
            }
        }
    }

    /// An Ultimate Guitar playlist page → a setlist (and songs with their links).
    fn import_playlist(&mut self, html: &str, url: &str) {
        let Some(out) = self.run(
            "import.ultimate_guitar_playlist",
            json!({"html": html, "url": url}),
        ) else {
            return;
        };
        self.after_playlist(&out.result);
    }

    fn after_playlist(&mut self, r: &Value) {
        self.queue_details(r);
        self.notify(tr!(
            "Setlist “{name}”: {songs} songs, {new} new in the library.",
            name = r["name"].as_str().unwrap_or_default(),
            songs = r["songs"],
            new = r["created"]
        ));
        if let Some(id) = r["setlist"].as_str().and_then(|s| s.parse().ok()) {
            self.setlist = Some(id);
            self.view = View::Setlists;
            self.setlist_ui = setlist_view::State::default();
        }
    }

    fn poll_playlist(&mut self, ctx: &egui::Context) {
        let Some((url, rx)) = self.playlist_fetch.take() else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(html)) => self.import_playlist(&html, &url),
            Ok(Err(e)) => {
                self.message = Some((
                    tr!(
                        "Could not load the playlist: {error}. Save the page in the browser and use Import file….",
                        error = e
                    ),
                    true,
                ));
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                self.playlist_fetch = Some((url, rx));
                ctx.request_repaint_after(std::time::Duration::from_millis(200));
            }
            Err(_) => {}
        }
    }

    fn after_import(&mut self, r: &Value) {
        let warnings = r["warnings"].as_array().map_or(0, Vec::len);
        let mut text = tr!(
            "Imported: {new} new and {updated} updated songs, {setlists} setlists.",
            new = r["songs_created"],
            updated = r["songs_updated"],
            setlists = r["setlists"]
        );
        if warnings > 0 {
            text.push(' ');
            text.push_str(&trn!(
                warnings,
                "{n} warning – see the songs' notes.",
                "{n} warnings – see the songs' notes."
            ));
        }
        self.notify(text);
        if let Some(id) = r["first_setlist"].as_str().and_then(|s| s.parse().ok()) {
            self.setlist = Some(id);
            self.view = View::Setlists;
        } else if let Some(id) = r["first_song"].as_str().and_then(|s| s.parse().ok()) {
            self.song = Some(id);
            self.view = View::Songs;
        }
    }

    fn paste_window(&mut self, ctx: &egui::Context) {
        let Some(mut text) = self.paste.take() else {
            return;
        };
        let mut open = true;
        let mut action = false;
        egui::Window::new(tr!("Paste songs"))
            .open(&mut open)
            .default_width(520.0)
            .show(ctx, |ui| {
                ui.label(tr!(
                    "Paste a song (ChordPro or chords over lyrics), Ultimate Guitar tab links or a shared Ultimate Guitar playlist link."
                ));
                ui.add(
                    egui::TextEdit::multiline(&mut text)
                        .code_editor()
                        .desired_rows(14)
                        .desired_width(f32::INFINITY),
                );
                ui.horizontal(|ui| {
                    if crate::named(ui.add(crate::theme::primary(&crate::icons::with(crate::icons::DOWNLOAD_SIMPLE, tr!("Import")))), tr!("Import"))
                        .on_hover_text(tr!(
                            "GigCraft sees what it is: a song, tab links (one song each, with title, artist, key and capo) or a playlist (a setlist)"
                        ))
                        .clicked()
                    {
                        action = true;
                    }
                });
                ui.checkbox(&mut self.ug_charts, tr!("Ultimate Guitar: also load chords and lyrics"))
                    .on_hover_text(tr!(
                        "Each song gets its chart from the tab page, for your own use. Off: only title, artist, key, capo and the link."
                    ));
            });
        if action && self.import_text(&text) {
            return;
        }
        if open {
            self.paste = Some(text);
        }
    }

    fn welcome(&mut self, ui: &mut egui::Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(80.0);
            ui.heading(egui::RichText::new(tr!("Welcome to GigCraft")).size(28.0));
            ui.add_space(4.0);
            ui.label(tr!(
                "Setlists, chord charts and your pedal presets – on stage and with the band."
            ));
            ui.add_space(16.0);
            ui.label(tr!(
                "Open a library folder, or create the demo library to look around."
            ));
            ui.add_space(8.0);
            welcome_buttons(self, ui);
            if self.hooks.pick_folder.is_none() {
                ui.label(tr!("Start with: gigcraft <library folder>"));
            }
        });
    }
}

/// The first steps: demo library, own folder, help.
pub(crate) fn welcome_buttons(app: &mut GigCraftApp, ui: &mut egui::Ui) {
    let big = |t: &str| {
        egui::Button::new(egui::RichText::new(t).size(18.0)).min_size(egui::vec2(220.0, 40.0))
    };
    let mut want_demo = None;
    ui.horizontal(|ui| {
        if app.hooks.pick_folder.is_some() {
            if ui
                .add(big(tr!("New demo library…")))
                .on_hover_text(tr!("Creates a folder “GigCraft Demo” in the folder you pick"))
                .clicked()
            {
                want_demo = Some(true);
            }
            if ui
                .add(big(tr!("Open library…")))
                .on_hover_text(tr!("Open a folder with GigCraft songs and setlists – also one shared through iCloud Drive, Nextcloud or Syncthing"))
                .clicked()
            {
                want_demo = Some(false);
            }
        }
        if ui
            .add(big(tr!("Help")))
            .on_hover_text(tr!("How GigCraft works, and keyboard shortcuts (F1)"))
            .clicked()
        {
            app.help.show(help::Topic::Start);
        }
    });
    if let Some(demo) = want_demo
        && let Some(path) = app.hooks.pick_folder.as_ref().and_then(|pick| pick())
    {
        if demo {
            app.create_demo(path);
        } else {
            app.open(path);
        }
    }
}

impl GigCraftApp {
    /// Seconds on egui's clock, running on while the window is hidden.
    fn clock(&mut self, ctx: &egui::Context) -> f64 {
        let t = ctx.input(|i| i.time);
        #[cfg(not(target_arch = "wasm32"))]
        {
            let now = std::time::Instant::now();
            match self.clock {
                Some((shown, at)) if shown == t => return t + now.duration_since(at).as_secs_f64(),
                _ => self.clock = Some((t, now)),
            }
        }
        t
    }
}

impl eframe::App for GigCraftApp {
    /// Pedals and the band keep working while the window is hidden or
    /// covered (eframe then calls only this, not `ui`).
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let time = self.clock(ctx);
        rig_ui::pump(self, ctx, time);
        live_ui::pump(self, ctx, time);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let time = ui.input(|i| i.time);
        self.chart_cache.simplify = self.simple_chords;
        rig_ui::window(self, ui.ctx(), time);
        self.poll_backups();
        self.poll_playlist(ui.ctx());
        self.poll_details(ui.ctx());
        // Files dropped on the window: import each.
        let dropped: Vec<PathBuf> = ui.ctx().input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .filter(|p| !p.as_os_str().is_empty())
                .collect()
        });
        if self.engine.is_some() {
            for path in dropped {
                self.import_path(path);
            }
        }
        audio_ui::pump(self, ui.ctx());
        live_ui::window(self, ui.ctx(), time);
        live_ui::side_panel(self, ui, time);
        help::window(self, ui.ctx());
        chord_ui::window(self, ui.ctx());
        reference_ui::window(self, ui.ctx());
        notes_ui::window(self, ui.ctx());
        self.history_window(ui.ctx());
        stage_display::show(self, ui.ctx());
        self.paste_window(ui.ctx());
        if self.live.following() {
            live_ui::follow_view(self, ui);
            return;
        }
        if self.perform.is_some() {
            perform::show(self, ui);
            return;
        }
        let now = ui.input(|i| i.time);
        self.watch_disk(now);
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs(3));
        let typing = ui.ctx().memory(|m| m.focused().is_some());
        let (undo, redo) = ui.input(|i| {
            let cmd = i.modifiers.command;
            (
                cmd && !i.modifiers.shift && i.key_pressed(egui::Key::Z),
                cmd && i.modifiers.shift && i.key_pressed(egui::Key::Z),
            )
        });
        if !typing && undo {
            self.run("edit.undo", Value::Null);
            self.song_draft = None;
        }
        if !typing && redo {
            self.run("edit.redo", Value::Null);
            self.song_draft = None;
        }
        egui::Panel::top("top").show(ui, |ui| self.top_bar(ui));
        if let Some((msg, is_error)) = self.message.clone() {
            egui::Panel::bottom("status").show(ui, |ui| {
                ui.horizontal(|ui| {
                    let color = if is_error {
                        ui.visuals().error_fg_color
                    } else {
                        ui.visuals().text_color()
                    };
                    ui.colored_label(color, msg);
                    if crate::named(
                        ui.small_button(crate::icons::with(crate::icons::X, tr!("Close"))),
                        tr!("Close"),
                    )
                    .clicked()
                    {
                        self.message = None;
                    }
                });
            });
        }
        if self.engine.is_some() {
            egui::Panel::left("library")
                .default_size(260.0)
                .resizable(true)
                .show(ui, |ui| self.sidebar(ui));
        }
        egui::CentralPanel::default().show(ui, |ui| match (self.engine.is_some(), self.view) {
            (false, _) => self.welcome(ui),
            (true, View::Songs) => match self.song {
                Some(id) if self.song_draft.is_some() => song_view::editor(self, ui, id),
                Some(id) => song_view::view(self, ui, id),
                None => {
                    ui.label(tr!("Pick a song, or create one with “New song”."));
                }
            },
            (true, View::Setlists) => match self.setlist {
                Some(id) => setlist_view::view(self, ui, id),
                None => {
                    ui.label(tr!("Pick a setlist, or create one with “New setlist”."));
                }
            },
        });
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        if let Some(e) = &self.engine {
            storage.set_string(LAST_LIBRARY_KEY, e.library().root().display().to_string());
        }
        storage.set_string(FONT_SIZE_KEY, self.font_size.to_string());
        storage.set_string(LANGUAGE_KEY, self.language.store());
        live_ui::save(self, storage);
        notes_ui::save(self, storage);
        chord_ui::save(self, storage);
        storage.set_string(
            UG_CHARTS_KEY,
            if self.ug_charts { "on" } else { "off" }.into(),
        );
        storage.set_string(
            SIMPLE_KEY,
            if self.simple_chords { "on" } else { "off" }.into(),
        );
        storage.set_string(
            NOTES_KEY,
            if self.show_notes { "shown" } else { "hidden" }.into(),
        );
        audio_ui::save_settings(self, storage);
        if let Ok(km) = serde_json::to_string(&self.keymap) {
            storage.set_string(KEYMAP_KEY, km);
        }
        if let Ok(rig) = serde_json::to_string(self.rig.config()) {
            storage.set_string(RIG_KEY, rig);
            self.rig_dirty = false;
        }
    }
}
