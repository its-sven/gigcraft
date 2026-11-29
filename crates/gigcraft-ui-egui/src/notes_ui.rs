//! Notes at places in a chart: only on this device, on all my devices (kept
//! with the song), or for the band (also sent to everyone in a live session).

use crate::GigCraftApp;
use crate::chart_view::{NoteAction, NoteKind, ShownNote};
use gigcraft_chordpro::Chart;
use gigcraft_model::{ChartNote, NoteScope, SongId};
use serde_json::json;
use std::collections::BTreeMap;

const STORAGE_KEY: &str = "gigcraft.device_notes";

/// Notes state of the app.
#[derive(Debug, Default)]
pub(crate) struct NotesUi {
    /// Notes only on this device, per song.
    device: BTreeMap<SongId, Vec<ChartNote>>,
    editor: Option<Editor>,
}

#[derive(Debug, Clone)]
struct Editor {
    song: SongId,
    block: usize,
    line: usize,
    words: String,
    text: String,
    kind: NoteKind,
    /// Changing a note: its id and where it was kept.
    editing: Option<(String, NoteKind)>,
}

pub(crate) fn load(app: &mut GigCraftApp, storage: &dyn eframe::Storage) {
    if let Some(v) = storage.get_string(STORAGE_KEY)
        && let Ok(map) = serde_json::from_str(&v)
    {
        app.notes.device = map;
    }
}

pub(crate) fn save(app: &GigCraftApp, storage: &mut dyn eframe::Storage) {
    if let Ok(v) = serde_json::to_string(&app.notes.device) {
        storage.set_string(STORAGE_KEY, v);
    }
}

/// The notes to show on `chart` of `song`: this device's, the library's, and
/// the band's from a live leader (`live`), each placed at its line.
pub(crate) fn shown(
    app: &GigCraftApp,
    song: SongId,
    chart: &Chart,
    live: &[ChartNote],
) -> Vec<ShownNote> {
    let place = |n: &ChartNote, kind: NoteKind, editable: bool| {
        let (block, line) = gigcraft_chordpro::find_line(chart, n.block, n.line, &n.line_text)?;
        Some(ShownNote {
            id: n.id.clone(),
            block,
            line,
            text: n.text.clone(),
            author: n.author.clone(),
            kind,
            editable,
        })
    };
    let mut out: Vec<ShownNote> = app
        .notes
        .device
        .get(&song)
        .into_iter()
        .flatten()
        .filter_map(|n| place(n, NoteKind::Device, true))
        .collect();
    let stored = app
        .engine
        .as_ref()
        .and_then(|e| e.library().song(song).map(|s| s.chart_notes.clone()))
        .unwrap_or_default();
    for n in &stored {
        let kind = match n.scope {
            NoteScope::Mine => NoteKind::Mine,
            NoteScope::Band => NoteKind::Band,
        };
        out.extend(place(n, kind, true));
    }
    for n in live.iter().filter(|n| !stored.iter().any(|s| s.id == n.id)) {
        out.extend(place(n, NoteKind::Band, false));
    }
    out
}

fn in_library(app: &GigCraftApp, song: SongId) -> bool {
    app.engine
        .as_ref()
        .is_some_and(|e| e.library().song(song).is_some())
}

/// Act on what the user chose on a chart of `song`.
pub(crate) fn handle(app: &mut GigCraftApp, song: SongId, action: Option<NoteAction>) {
    match action {
        None => {}
        Some(NoteAction::Add { block, line, words }) => {
            let kind = if in_library(app, song) {
                NoteKind::Mine
            } else {
                NoteKind::Device
            };
            app.notes.editor = Some(Editor {
                song,
                block,
                line,
                words,
                text: String::new(),
                kind,
                editing: None,
            });
        }
        Some(NoteAction::Edit(id)) => {
            if let Some((note, kind)) = find(app, song, &id) {
                app.notes.editor = Some(Editor {
                    song,
                    block: note.block,
                    line: note.line,
                    words: note.line_text.clone(),
                    text: note.text.clone(),
                    kind,
                    editing: Some((id, kind)),
                });
            }
        }
        Some(NoteAction::Delete(id)) => remove(app, song, &id),
    }
}

/// A note of `song` this device may change, and where it is kept.
fn find(app: &GigCraftApp, song: SongId, id: &str) -> Option<(ChartNote, NoteKind)> {
    if let Some(n) = app
        .notes
        .device
        .get(&song)
        .and_then(|v| v.iter().find(|n| n.id == id))
    {
        return Some((n.clone(), NoteKind::Device));
    }
    let lib = app.engine.as_ref()?.library();
    let n = lib.song(song)?.chart_notes.iter().find(|n| n.id == id)?;
    let kind = match n.scope {
        NoteScope::Mine => NoteKind::Mine,
        NoteScope::Band => NoteKind::Band,
    };
    Some((n.clone(), kind))
}

fn remove(app: &mut GigCraftApp, song: SongId, id: &str) {
    if let Some(v) = app.notes.device.get_mut(&song)
        && let Some(i) = v.iter().position(|n| n.id == id)
    {
        v.remove(i);
        if v.is_empty() {
            app.notes.device.remove(&song);
        }
        return;
    }
    app.run(
        "song.note_remove",
        json!({"id": song.to_string(), "note": id}),
    );
}

/// Keep a new note where `kind` says.
fn add(app: &mut GigCraftApp, ed: &Editor) {
    match ed.kind {
        NoteKind::Device => {
            let mut n = ChartNote::new(ed.block, ed.line, ed.text.trim(), NoteScope::Mine);
            n.line_text = ed.words.clone();
            app.notes.device.entry(ed.song).or_default().push(n);
        }
        NoteKind::Band
            if crate::live_ui::send_note(app, ed.song, ed.block, ed.line, &ed.words, &ed.text) =>
        {
            // Following a leader: the leader keeps it and sends it to everyone.
        }
        NoteKind::Mine | NoteKind::Band => {
            let scope = if ed.kind == NoteKind::Band {
                "band"
            } else {
                "mine"
            };
            let author = if ed.kind == NoteKind::Band {
                app.live.name.trim().to_string()
            } else {
                String::new()
            };
            app.run(
                "song.note_add",
                json!({
                    "id": ed.song.to_string(), "block": ed.block, "line": ed.line,
                    "text": ed.text, "scope": scope, "author": author,
                }),
            );
        }
    }
}

fn save_editor(app: &mut GigCraftApp, ed: Editor) {
    if ed.text.trim().is_empty() {
        return;
    }
    match &ed.editing {
        None => add(app, &ed),
        // Still kept in the library: change it there.
        Some((id, was)) if *was != NoteKind::Device && ed.kind != NoteKind::Device => {
            let scope = if ed.kind == NoteKind::Band {
                "band"
            } else {
                "mine"
            };
            app.run(
                "song.note_update",
                json!({"id": ed.song.to_string(), "note": id, "text": ed.text, "scope": scope}),
            );
        }
        Some((id, NoteKind::Device)) if ed.kind == NoteKind::Device => {
            if let Some(n) = app
                .notes
                .device
                .get_mut(&ed.song)
                .and_then(|v| v.iter_mut().find(|n| &n.id == id))
            {
                n.text = ed.text.trim().to_string();
            }
        }
        // Moved between this device and the library.
        Some((id, _)) => {
            let id = id.clone();
            remove(app, ed.song, &id);
            add(app, &ed);
        }
    }
}

/// The note editor, when open.
pub(crate) fn window(app: &mut GigCraftApp, ctx: &egui::Context) {
    let Some(mut ed) = app.notes.editor.take() else {
        return;
    };
    let in_lib = in_library(app, ed.song);
    let live = app.live.active();
    let mut open = true;
    let mut save = false;
    let mut cancel = false;
    let title = if ed.editing.is_some() {
        tr!("Edit note")
    } else {
        tr!("Add note")
    };
    egui::Window::new(title)
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(380.0)
        .show(ctx, |ui| {
            if !ed.words.is_empty() {
                ui.label(
                    egui::RichText::new(format!("“{}”", ed.words))
                        .italics()
                        .weak(),
                );
            }
            let r = ui.add(
                egui::TextEdit::multiline(&mut ed.text)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY)
                    .hint_text(tr!("e.g. watch the break, capo off")),
            );
            if ed.text.is_empty() && !r.has_focus() {
                r.request_focus();
            }
            ui.add_space(4.0);
            ui.label(tr!("Who sees it"));
            ui.radio_value(&mut ed.kind, NoteKind::Device, tr!("Only this device"));
            ui.add_enabled_ui(in_lib, |ui| {
                ui.radio_value(&mut ed.kind, NoteKind::Mine, tr!("All my devices"))
                    .on_disabled_hover_text(tr!("Only for songs in this library"));
            });
            ui.add_enabled_ui(in_lib || live, |ui| {
                ui.radio_value(&mut ed.kind, NoteKind::Band, tr!("The band"))
                    .on_hover_text(tr!(
                        "Kept with the song and shown to everyone in a live session"
                    ));
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                save = ui
                    .add_enabled(
                        !ed.text.trim().is_empty(),
                        crate::theme::primary(&crate::icons::with(
                            crate::icons::FLOPPY_DISK,
                            tr!("Save"),
                        )),
                    )
                    .clicked();
                cancel = crate::icons::button(ui, crate::icons::X, tr!("Cancel")).clicked();
            });
        });
    if save {
        save_editor(app, ed);
    } else if open && !cancel {
        app.notes.editor = Some(ed);
    }
}
