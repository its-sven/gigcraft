//! Drawing a chart: chords above lyrics, sections with headings.

use gigcraft_chordpro::{BlockKind, Chart, ChartLine, Parsed};
use gigcraft_model::SongId;
use gigcraft_store::Library;

/// Parsed chart of the selected song, kept until song, transposition or text change.
#[derive(Debug, Default)]
pub(crate) struct Cache {
    key: Option<(SongId, i8, bool, u64)>,
    parsed: Parsed,
    /// Chords reduced to major/minor (the app's setting, set every frame).
    pub(crate) simplify: bool,
}

fn fingerprint(text: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    h.finish()
}

impl Cache {
    pub(crate) fn get(&mut self, lib: &Library, id: SongId, transpose: i8) -> Parsed {
        let text = lib.chart(id).unwrap_or_default();
        let key = Some((id, transpose, self.simplify, fingerprint(text)));
        if self.key != key {
            self.parsed = gigcraft_chordpro::parse(text, transpose);
            if self.simplify {
                gigcraft_chordpro::simplify_chart(&mut self.parsed.chart);
            }
            self.key = key;
        }
        self.parsed.clone()
    }
}

pub(crate) fn show(ui: &mut egui::Ui, chart: &Chart, size: f32) {
    show_with(ui, chart, size, Options::default());
}

/// How to draw a chart.
#[derive(Debug, Clone, Default)]
pub(crate) struct Options {
    /// Mark this block (the section the backing track is in).
    pub highlight: Option<usize>,
    /// Lyrics without chords (singers, audience screens).
    pub lyrics_only: bool,
    /// The band's mark: block, how far into it (0–1), and its label.
    pub mark: Option<(usize, f32, String)>,
    /// Notes to show under their lines.
    pub notes: Vec<ShownNote>,
    /// Lines offer "Add note…" (right-click).
    pub can_note: bool,
}

/// Who sees a note (and its colour).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NoteKind {
    /// Only this device.
    Device,
    /// All my devices (kept in the library).
    Mine,
    /// The band.
    Band,
}

/// A note placed at a line of the chart being shown.
#[derive(Debug, Clone)]
pub(crate) struct ShownNote {
    pub id: String,
    pub block: usize,
    pub line: usize,
    pub text: String,
    pub author: String,
    pub kind: NoteKind,
    /// This device may change or delete it.
    pub editable: bool,
}

/// What the user asked for on the chart.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum NoteAction {
    Add {
        block: usize,
        line: usize,
        words: String,
    },
    Edit(String),
    Delete(String),
}

/// What drawing the chart gave: block tops (relative to the chart's start)
/// and a note action, if one was chosen.
#[derive(Debug, Default)]
pub(crate) struct Shown {
    pub tops: Vec<f32>,
    pub action: Option<NoteAction>,
}

/// Draw `chart`; returns the top of each block, relative to where the chart starts.
pub(crate) fn show_with(ui: &mut egui::Ui, chart: &Chart, size: f32, opts: Options) -> Vec<f32> {
    show_full(ui, chart, size, opts).tops
}

/// A note under its line: a coloured bar, the text, who wrote it.
fn note_view(ui: &mut egui::Ui, note: &ShownNote, size: f32, action: &mut Option<NoteAction>) {
    let p = crate::theme::pal(ui);
    let color = match note.kind {
        NoteKind::Device => ui.visuals().weak_text_color(),
        NoteKind::Mine => p.chord,
        NoteKind::Band => p.accent,
    };
    let mut text = note.text.clone();
    if !note.author.is_empty() {
        text = format!("{text}  – {}", note.author);
    }
    let r = egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(text)
                    .size((size * 0.7).max(12.0))
                    .color(color),
            );
        })
        .response;
    ui.painter().rect_filled(
        egui::Rect::from_min_max(
            r.rect.left_top(),
            egui::pos2(r.rect.left() + 3.0, r.rect.bottom()),
        ),
        1.5,
        color,
    );
    let who = match note.kind {
        NoteKind::Device => tr!("Note on this device"),
        NoteKind::Mine => tr!("Note on all my devices"),
        NoteKind::Band => tr!("Note for the band"),
    };
    let r = ui
        .interact(
            r.rect,
            ui.scope_id().with(("note", &note.id)),
            egui::Sense::click(),
        )
        .on_hover_text(who);
    if note.editable {
        r.context_menu(|ui| {
            if ui.button(tr!("Edit note…")).clicked() {
                *action = Some(NoteAction::Edit(note.id.clone()));
                ui.close();
            }
            if ui.button(tr!("Delete note")).clicked() {
                *action = Some(NoteAction::Delete(note.id.clone()));
                ui.close();
            }
        });
    }
}

/// Draw `chart` with notes; lines and notes answer a right-click when
/// `opts.can_note`.
pub(crate) fn show_full(ui: &mut egui::Ui, chart: &Chart, size: f32, opts: Options) -> Shown {
    let mut tops = Vec::with_capacity(chart.blocks.len());
    let mut action = None;
    if chart.blocks.is_empty() {
        ui.label(egui::RichText::new(tr!("No chart yet.")).weak());
        return Shown { tops, action };
    }
    let origin = ui.cursor().top();
    let chord_color = ui.visuals().hyperlink_color;
    let accent = crate::theme::pal(ui).accent;
    for (bi, block) in chart.blocks.iter().enumerate() {
        let top = ui.cursor().top();
        tops.push(top - origin);
        if let Some(label) = &block.label {
            ui.add_space(size * 0.4);
            let text = egui::RichText::new(label).size(size * 0.8).strong();
            if block.kind == BlockKind::ChorusRecall {
                ui.label(text.italics());
                continue;
            }
            ui.label(text);
        }
        let indent = if block.kind == BlockKind::Chorus {
            size
        } else {
            0.0
        };
        ui.horizontal(|ui| {
            ui.add_space(indent);
            ui.vertical(|ui| {
                for (li, line) in block.lines.iter().enumerate() {
                    let line_rect = ui
                        .scope(|ui| match line {
                            ChartLine::Empty => {
                                ui.add_space(size * 0.5);
                            }
                            ChartLine::Comment { text, emphasis } => {
                                let mut t = egui::RichText::new(text).size(size * 0.85).italics();
                                if *emphasis {
                                    t = t.strong();
                                }
                                ui.label(t.weak());
                            }
                            ChartLine::Lyrics { segments } if opts.lyrics_only => {
                                let text: String =
                                    segments.iter().map(|s| s.text.as_str()).collect();
                                ui.label(egui::RichText::new(text.trim()).size(size));
                            }
                            ChartLine::Lyrics { segments } => {
                                let any_chord = segments.iter().any(|s| s.chord.is_some());
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                                    for seg in segments {
                                        ui.vertical(|ui| {
                                            if any_chord {
                                                let chord = seg.chord.as_deref().unwrap_or(" ");
                                                ui.label(
                                                    egui::RichText::new(format!("{chord} "))
                                                        .size(size)
                                                        .strong()
                                                        .color(chord_color),
                                                );
                                            }
                                            let text = if seg.text.is_empty() {
                                                " "
                                            } else {
                                                seg.text.as_str()
                                            };
                                            ui.label(egui::RichText::new(text).size(size));
                                        });
                                    }
                                });
                            }
                        })
                        .response
                        .rect;
                    if opts.can_note {
                        let r = ui.interact(
                            line_rect,
                            ui.scope_id().with(("line", bi, li)),
                            egui::Sense::click(),
                        );
                        r.context_menu(|ui| {
                            if ui.button(tr!("Add note…")).clicked() {
                                action = Some(NoteAction::Add {
                                    block: bi,
                                    line: li,
                                    words: gigcraft_chordpro::line_words(line),
                                });
                                ui.close();
                            }
                        });
                    }
                    for note in opts.notes.iter().filter(|n| n.block == bi && n.line == li) {
                        note_view(ui, note, size, &mut action);
                    }
                }
            });
        });
        if opts.highlight == Some(bi) {
            let bottom = ui.cursor().top();
            let x = ui.min_rect().left() - 6.0;
            ui.painter().rect_filled(
                egui::Rect::from_min_max(egui::pos2(x, top), egui::pos2(x + 3.0, bottom)),
                2.0,
                accent,
            );
        }
    }
    if let Some((block, fraction, label)) = &opts.mark
        && let Some(top) = tops.get(*block)
    {
        // A line across the chart with the mark's label, where it was set.
        let end = ui.cursor().top() - origin;
        let next = tops.get(block + 1).copied().unwrap_or(end);
        let y = origin + top + (next - top) * fraction.clamp(0.0, 1.0);
        let left = ui.min_rect().left() - 6.0;
        let right = ui.max_rect().right();
        let painter = ui.painter();
        painter.line_segment(
            [egui::pos2(left, y), egui::pos2(right, y)],
            egui::Stroke::new(2.0, accent),
        );
        let galley = painter.layout_no_wrap(
            label.clone(),
            egui::FontId::proportional((size * 0.6).max(11.0)),
            egui::Color32::BLACK,
        );
        let rect = egui::Rect::from_min_size(
            egui::pos2(right - galley.size().x - 14.0, y - galley.size().y - 4.0),
            galley.size() + egui::vec2(10.0, 4.0),
        );
        painter.rect_filled(rect, 4.0, accent);
        painter.galley(
            rect.min + egui::vec2(5.0, 2.0),
            galley,
            egui::Color32::BLACK,
        );
    }
    Shown { tops, action }
}
