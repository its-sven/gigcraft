//! Export menus: a song or a setlist as text, PDF or GigCraft package, and
//! the whole library as one package.

use crate::{GigCraftApp, icons};
use serde_json::{Value, json};

/// What to export, chosen in a menu.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Export {
    SongText,
    SongTextFile,
    SongPdf,
    SongChordPro,
    SongPackage,
    SetlistText,
    SetlistTextFile,
    SetlistPdf { charts: bool },
    SetlistPackage,
}

/// A file name from a title ("Harbour Lights.pdf").
pub(crate) fn file_name(title: &str, ext: &str) -> String {
    let clean: String = title
        .chars()
        .map(|c| {
            if "/\\:*?\"<>|".contains(c) || c.is_control() {
                ' '
            } else {
                c
            }
        })
        .collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let clean = if clean.is_empty() {
        "GigCraft".into()
    } else {
        clean
    };
    format!("{clean}.{ext}")
}

fn item(ui: &mut egui::Ui, icon: &str, label: &str, hover: &str) -> bool {
    let clicked = icons::button(ui, icon, label)
        .on_hover_text(hover)
        .clicked();
    if clicked {
        ui.close();
    }
    clicked
}

/// The export menu of a song.
pub(crate) fn song_menu(ui: &mut egui::Ui, files: bool) -> Option<Export> {
    let mut out = None;
    ui.menu_button(icons::with(icons::EXPORT, tr!("Export")), |ui| {
        if item(
            ui,
            icons::COPY,
            tr!("Copy as text"),
            tr!("Chords above the lyrics, for mail or chat"),
        ) {
            out = Some(Export::SongText);
        }
        if !files {
            return;
        }
        if item(
            ui,
            icons::FILE_ARROW_DOWN,
            tr!("PDF…"),
            tr!("A print-ready chart in the key shown"),
        ) {
            out = Some(Export::SongPdf);
        }
        if item(
            ui,
            icons::CLIPBOARD_TEXT,
            tr!("Text file…"),
            tr!("Chords above the lyrics"),
        ) {
            out = Some(Export::SongTextFile);
        }
        if item(
            ui,
            icons::MUSIC_NOTES,
            tr!("ChordPro file…"),
            tr!("For other chord apps"),
        ) {
            out = Some(Export::SongChordPro);
        }
        ui.separator();
        if item(
            ui,
            icons::ARCHIVE,
            tr!("GigCraft package…"),
            tr!("The song with its chart, notes, parts and files, for another GigCraft"),
        ) {
            out = Some(Export::SongPackage);
        }
    })
    .response
    .on_hover_text(tr!("Text, PDF, ChordPro or a GigCraft package"));
    out
}

/// The export menu of a setlist.
pub(crate) fn setlist_menu(ui: &mut egui::Ui, files: bool) -> Option<Export> {
    let mut out = None;
    ui.menu_button(icons::with(icons::EXPORT, tr!("Export")), |ui| {
        if item(ui, icons::COPY, tr!("Copy as text"), tr!("For mail, chat or printing")) {
            out = Some(Export::SetlistText);
        }
        if !files {
            return;
        }
        if item(
            ui,
            icons::FILE_ARROW_DOWN,
            tr!("PDF overview…"),
            tr!("Songs with keys, tempos and notes, breaks and set times"),
        ) {
            out = Some(Export::SetlistPdf { charts: false });
        }
        if item(
            ui,
            icons::FILE_ARROW_DOWN,
            tr!("PDF with all charts…"),
            tr!("The overview, then every chart in the gig's key"),
        ) {
            out = Some(Export::SetlistPdf { charts: true });
        }
        if item(ui, icons::CLIPBOARD_TEXT, tr!("Text file…"), tr!("For mail, chat or printing")) {
            out = Some(Export::SetlistTextFile);
        }
        ui.separator();
        if item(
            ui,
            icons::ARCHIVE,
            tr!("GigCraft package…"),
            tr!("The setlist and all its songs with charts, notes, parts and files, for another GigCraft"),
        ) {
            out = Some(Export::SetlistPackage);
        }
    })
    .response
    .on_hover_text(tr!("Text, PDF or a GigCraft package"));
    out
}

/// Words printed in setlist PDFs, in the app's language.
fn labels() -> Value {
    json!({
        "total": tr!("Total"),
        "break": tr!("Break"),
        "optional": tr!("optional"),
        "missing": tr!("(missing song)"),
        "no_songs": tr!("(no songs)"),
    })
}

impl GigCraftApp {
    /// Ask where to save `name`; `None` if there is no dialog or the user cancels.
    fn save_path(&self, name: &str) -> Option<std::path::PathBuf> {
        self.hooks.save_file.as_ref().and_then(|f| f(name))
    }

    fn write_text(&mut self, name: &str, text: &str) {
        let Some(path) = self.save_path(name) else {
            return;
        };
        match std::fs::write(&path, text) {
            Ok(()) => self.notify(tr!("Saved: {path}", path = path.display())),
            Err(e) => self.message = Some((e.to_string(), true)),
        }
    }

    /// Run an export of song `id`; `key`: the key shown, if transposed.
    pub(crate) fn export_song(
        &mut self,
        ctx: &egui::Context,
        what: &Export,
        id: gigcraft_model::SongId,
        title: &str,
        key: Option<String>,
    ) {
        let sid = id.to_string();
        match what {
            Export::SongText | Export::SongTextFile => {
                let Some(out) = self.run("export.song_text", json!({"id": sid, "key": key})) else {
                    return;
                };
                let text = out.result["text"].as_str().unwrap_or_default().to_string();
                if *what == Export::SongText {
                    ctx.copy_text(text);
                    self.notify(tr!("Song copied as text."));
                } else {
                    self.write_text(&file_name(title, "txt"), &text);
                }
            }
            Export::SongChordPro => {
                if let Some(out) = self.run("export.chordpro", json!({"id": sid})) {
                    let text = out.result["text"].as_str().unwrap_or_default().to_string();
                    self.write_text(&file_name(title, "cho"), &text);
                }
            }
            Export::SongPdf => {
                let Some(path) = self.save_path(&file_name(title, "pdf")) else {
                    return;
                };
                let p = json!({"id": sid, "key": key, "path": path.display().to_string()});
                if self.run("export.song_pdf", p).is_some() {
                    self.notify(tr!("Saved: {path}", path = path.display()));
                }
            }
            Export::SongPackage => {
                let Some(path) = self.save_path(&file_name(title, "gigcraft")) else {
                    return;
                };
                let p = json!({"songs": [sid], "path": path.display().to_string()});
                if let Some(out) = self.run("export.package", p) {
                    self.after_package(&out.result, &path);
                }
            }
            _ => {}
        }
    }

    /// Run an export of setlist `id`.
    pub(crate) fn export_setlist(
        &mut self,
        ctx: &egui::Context,
        what: &Export,
        id: &str,
        name: &str,
    ) {
        match what {
            Export::SetlistText | Export::SetlistTextFile => {
                let Some(out) = self.run("export.setlist_text", json!({"id": id})) else {
                    return;
                };
                let text = out.result["text"].as_str().unwrap_or_default().to_string();
                if *what == Export::SetlistText {
                    ctx.copy_text(text);
                    self.notify(tr!("Setlist copied as text."));
                } else {
                    self.write_text(&file_name(name, "txt"), &text);
                }
            }
            Export::SetlistPdf { charts } => {
                let Some(path) = self.save_path(&file_name(name, "pdf")) else {
                    return;
                };
                let p = json!({
                    "id": id,
                    "charts": charts,
                    "labels": labels(),
                    "path": path.display().to_string(),
                });
                if self.run("export.setlist_pdf", p).is_some() {
                    self.notify(tr!("Saved: {path}", path = path.display()));
                }
            }
            Export::SetlistPackage => {
                let Some(path) = self.save_path(&file_name(name, "gigcraft")) else {
                    return;
                };
                let p = json!({"setlist": id, "path": path.display().to_string()});
                if let Some(out) = self.run("export.package", p) {
                    self.after_package(&out.result, &path);
                }
            }
            _ => {}
        }
    }

    /// The whole library as one package.
    pub(crate) fn export_library(&mut self) {
        let name = self
            .engine
            .as_ref()
            .map(|e| e.library().info().name.clone())
            .unwrap_or_default();
        let Some(path) = self.save_path(&file_name(&name, "gigcraft")) else {
            return;
        };
        let p = json!({"all": true, "path": path.display().to_string()});
        if let Some(out) = self.run("export.package", p) {
            self.after_package(&out.result, &path);
        }
    }

    fn after_package(&mut self, r: &Value, path: &std::path::Path) {
        let songs = r["songs"].as_u64().unwrap_or(0);
        let mut text = trn_songs(songs, path);
        let missing = r["missing_files"].as_array().map_or(0, Vec::len);
        if missing > 0 {
            text.push(' ');
            text.push_str(&trn!(
                missing,
                "{n} attached file was not found and is missing.",
                "{n} attached files were not found and are missing."
            ));
        }
        self.notify(text);
    }
}

fn trn_songs(songs: u64, path: &std::path::Path) -> String {
    trn!(
        songs,
        "Package with {n} song saved: {path}",
        "Package with {n} songs saved: {path}"
    )
    .replace("{path}", &path.display().to_string())
}
