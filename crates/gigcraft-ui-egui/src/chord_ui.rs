//! Chord diagrams on the desktop: the chord window (click a chord in a
//! chart), the strip of the song's chords above the chart, and the drawings
//! of a fretboard and a piano keyboard.

use crate::GigCraftApp;
use gigcraft_chordpro::diagram::{self as dg, ChordDiagrams, Fingering, Instrument};
use std::collections::HashMap;

/// Settings key: the instrument diagrams are drawn for.
const INSTRUMENT_KEY: &str = "gigcraft.chord_instrument";
/// Settings key: the song view shows its chords above the chart.
const STRIP_KEY: &str = "gigcraft.chord_strip";

/// A chord whose window is open, with what it needs from its song.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Open {
    pub chord: String,
    /// The song's tuning text ("Drop D"), if it has one.
    pub tuning: Option<String>,
    /// The song's capo fret.
    pub capo: Option<u8>,
    /// `{define}` lines of the chart.
    pub defines: Vec<(String, String)>,
}

#[derive(Debug, Default)]
pub(crate) struct ChordUi {
    pub instrument: Instrument,
    pub open: Option<Open>,
    /// Which fingering or voicing is shown in the window.
    pub variant: usize,
    /// The song view shows the song's chords above the chart.
    pub strip: bool,
    cache: HashMap<(String, Instrument, Option<String>, usize), Option<ChordDiagrams>>,
}

impl ChordUi {
    /// Diagrams for a chord (kept, since the strip draws many every frame).
    pub(crate) fn diagrams(
        &mut self,
        chord: &str,
        instrument: Instrument,
        tuning: Option<&str>,
        defines: &[(String, String)],
    ) -> Option<ChordDiagrams> {
        let key = (
            chord.to_string(),
            instrument,
            tuning.map(str::to_string),
            defines.len(),
        );
        if self.cache.len() > 300 {
            self.cache.clear();
        }
        self.cache
            .entry(key)
            .or_insert_with(|| {
                let t = tuning.and_then(dg::guitar_tuning);
                dg::chord_diagrams(chord, instrument, t.as_deref(), defines)
            })
            .clone()
    }

    /// Open the window for `chord`.
    pub(crate) fn show(&mut self, open: Open) {
        if self.open.as_ref() != Some(&open) {
            self.variant = 0;
        }
        self.open = Some(open);
    }
}

/// Open the chord window for a chord of a song (its tuning, capo and
/// `{define}` lines come along). A song this library does not have (a live
/// leader's) gets standard tuning.
pub(crate) fn open_for_song(app: &mut GigCraftApp, song: gigcraft_model::SongId, chord: String) {
    let (tuning, capo, defines) = app
        .engine
        .as_ref()
        .map(|e| {
            let lib = e.library();
            let s = lib.song(song);
            (
                s.and_then(|s| s.custom.get("Tuning").cloned()),
                s.and_then(|s| s.capo),
                lib.chart(song).map(dg::chart_defines).unwrap_or_default(),
            )
        })
        .unwrap_or_default();
    app.chords.show(Open {
        chord,
        tuning,
        capo,
        defines,
    });
}

pub(crate) fn load(app: &mut GigCraftApp, storage: &dyn eframe::Storage) {
    if let Some(i) = storage
        .get_string(INSTRUMENT_KEY)
        .and_then(|s| Instrument::parse(&s))
    {
        app.chords.instrument = i;
    }
    app.chords.strip = storage.get_string(STRIP_KEY).as_deref() == Some("on");
}

pub(crate) fn save(app: &GigCraftApp, storage: &mut dyn eframe::Storage) {
    storage.set_string(INSTRUMENT_KEY, app.chords.instrument.as_str().into());
    storage.set_string(
        STRIP_KEY,
        if app.chords.strip { "on" } else { "off" }.into(),
    );
}

pub(crate) fn instrument_name(i: Instrument) -> &'static str {
    match i {
        Instrument::Guitar => tr!("Guitar"),
        Instrument::Ukulele => tr!("Ukulele"),
        Instrument::Piano => tr!("Piano"),
    }
}

/// Guitar / Ukulele / Piano as a row of buttons.
pub(crate) fn instrument_picker(ui: &mut egui::Ui, instrument: &mut Instrument) {
    for i in Instrument::ALL {
        ui.selectable_value(instrument, i, instrument_name(i));
    }
}

/// A fretboard with the fingering, `width` points wide.
pub(crate) fn fretboard(
    ui: &mut egui::Ui,
    f: &Fingering,
    strings: &[String],
    width: f32,
) -> egui::Response {
    let p = crate::theme::pal(ui);
    let n = f.frets.len().max(2);
    let rows = f
        .frets
        .iter()
        .map(|&x| i32::from(x) - i32::from(f.base_fret) + 1)
        .max()
        .unwrap_or(4)
        .max(4) as usize;
    let gap = width / (n as f32 + 1.0);
    let fret_h = gap * 1.25;
    let top = gap * 1.1;
    let label_w = if f.base_fret > 1 { gap * 0.9 } else { 0.0 };
    let height = top + fret_h * rows as f32 + gap * 0.9;
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width + label_w, height), egui::Sense::click());
    let painter = ui.painter_at(rect);
    let x0 = rect.left() + label_w + gap;
    let y0 = rect.top() + top;
    let x = |s: usize| x0 + gap * s as f32;
    let y = |row: f32| y0 + fret_h * row;
    let line = egui::Stroke::new(1.0, p.dim);
    // Strings and frets.
    for s in 0..n {
        painter.line_segment(
            [egui::pos2(x(s), y(0.0)), egui::pos2(x(s), y(rows as f32))],
            line,
        );
    }
    for r in 0..=rows {
        painter.line_segment(
            [
                egui::pos2(x(0), y(r as f32)),
                egui::pos2(x(n - 1), y(r as f32)),
            ],
            line,
        );
    }
    let small = egui::FontId::proportional((gap * 0.55).max(9.0));
    if f.base_fret <= 1 {
        painter.line_segment(
            [egui::pos2(x(0), y(0.0)), egui::pos2(x(n - 1), y(0.0))],
            egui::Stroke::new((gap * 0.18).max(2.5), p.text),
        );
    } else {
        painter.text(
            egui::pos2(x(0) - gap * 0.45, y(0.5)),
            egui::Align2::RIGHT_CENTER,
            format!("{}", f.base_fret),
            small.clone(),
            p.dim,
        );
    }
    let dot_r = gap * 0.36;
    let row_of = |fret: i8| f32::from(fret) - f32::from(f.base_fret) + 0.5;
    if let Some(b) = f.barre {
        let yy = y(row_of(b.fret as i8));
        painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(x(b.from as usize) - dot_r, yy - dot_r * 0.8),
                egui::pos2(x(b.to as usize) + dot_r, yy + dot_r * 0.8),
            ),
            dot_r,
            p.chord,
        );
    }
    let finger_font = egui::FontId::proportional((gap * 0.48).max(8.0));
    for (s, &fret) in f.frets.iter().enumerate() {
        let above = egui::pos2(x(s), y0 - gap * 0.5);
        match fret {
            -1 => {
                painter.text(
                    above,
                    egui::Align2::CENTER_CENTER,
                    "×",
                    small.clone(),
                    p.dim,
                );
            }
            0 => {
                painter.circle_stroke(above, gap * 0.2, egui::Stroke::new(1.3, p.text));
            }
            _ => {
                let c = egui::pos2(x(s), y(row_of(fret)));
                painter.circle_filled(c, dot_r, p.chord);
                let finger = f.fingers.get(s).copied().unwrap_or(0);
                if finger > 0 {
                    painter.text(
                        c,
                        egui::Align2::CENTER_CENTER,
                        finger.to_string(),
                        finger_font.clone(),
                        p.bg,
                    );
                }
            }
        }
        if let Some(name) = strings.get(s) {
            painter.text(
                egui::pos2(x(s), y(rows as f32) + gap * 0.45),
                egui::Align2::CENTER_CENTER,
                name,
                small.clone(),
                p.dim,
            );
        }
    }
    let spoken: Vec<String> = f
        .frets
        .iter()
        .zip(strings)
        .map(|(&fr, s)| match fr {
            -1 => format!("{s}: ×"),
            0 => format!("{s}: 0"),
            _ => format!("{s}: {fr}"),
        })
        .collect();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, spoken.join(", ")));
    response
}

const BLACK: [bool; 12] = [
    false, true, false, true, false, false, true, false, true, false, true, false,
];

/// A piano keyboard with `keys` (MIDI) pressed; the first one is the bass.
pub(crate) fn keyboard(ui: &mut egui::Ui, keys: &[u8], width: f32) -> egui::Response {
    let p = crate::theme::pal(ui);
    let lo = keys.iter().copied().min().unwrap_or(60);
    let hi = keys.iter().copied().max().unwrap_or(71);
    let start = lo - lo % 12;
    let mut end = hi - hi % 12 + 11;
    if end - start < 23 {
        end = start + 23;
    }
    let whites: Vec<u8> = (start..=end)
        .filter(|k| !BLACK[usize::from(k % 12)])
        .collect();
    let ww = width / whites.len() as f32;
    let h = ww * 4.2;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, h), egui::Sense::click());
    let painter = ui.painter_at(rect);
    let bass = keys.first().copied();
    let fill = |k: u8, base: egui::Color32| {
        if Some(k) == bass {
            p.accent
        } else if keys.contains(&k) {
            p.chord
        } else {
            base
        }
    };
    let white_base = egui::Color32::from_gray(0xF4);
    for (i, &k) in whites.iter().enumerate() {
        let r = egui::Rect::from_min_size(
            egui::pos2(rect.left() + ww * i as f32, rect.top()),
            egui::vec2(ww, h),
        )
        .shrink2(egui::vec2(0.5, 0.0));
        painter.rect_filled(r, 2.0, fill(k, white_base));
        painter.rect_stroke(
            r,
            2.0,
            egui::Stroke::new(1.0, egui::Color32::from_gray(0x60)),
            egui::StrokeKind::Inside,
        );
    }
    for k in start..=end {
        if !BLACK[usize::from(k % 12)] {
            continue;
        }
        let left_whites = whites.iter().filter(|&&w| w < k).count() as f32;
        let r = egui::Rect::from_center_size(
            egui::pos2(rect.left() + ww * left_whites, rect.top() + h * 0.31),
            egui::vec2(ww * 0.6, h * 0.62),
        );
        painter.rect_filled(r, 2.0, fill(k, egui::Color32::from_gray(0x1A)));
    }
    let names: Vec<&str> = keys.iter().map(|&k| dg::note_name(k % 12, false)).collect();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, names.join(" ")));
    response
}

/// A small card for the strip: the chord's name and its first diagram.
fn card(ui: &mut egui::Ui, d: &ChordDiagrams, width: f32) -> egui::Response {
    let r = ui
        .vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(
                egui::RichText::new(&d.name)
                    .strong()
                    .color(crate::theme::pal(ui).chord),
            );
            match d.instrument {
                Instrument::Piano => {
                    if let Some(v) = d.voicings.first() {
                        keyboard(ui, v, width * 2.2);
                    }
                }
                _ => {
                    if let Some(f) = d.fingerings.first() {
                        fretboard(ui, f, &d.strings, width);
                    }
                }
            }
        })
        .response;
    ui.interact(
        r.rect,
        ui.scope_id().with(("chord-card", &d.name)),
        egui::Sense::click(),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
    .on_hover_text(tr!(
        "Show {chord} larger, with other ways to play it",
        chord = d.name
    ))
}

/// The song's chords in a row; clicking one opens its window. Returns the
/// chord clicked.
pub(crate) fn strip(
    app: &mut GigCraftApp,
    ui: &mut egui::Ui,
    chords: &[String],
    tuning: Option<&str>,
    defines: &[(String, String)],
) -> Option<String> {
    let mut clicked = None;
    let inst = app.chords.instrument;
    let diagrams: Vec<ChordDiagrams> = chords
        .iter()
        .filter_map(|c| app.chords.diagrams(c, inst, tuning, defines))
        .collect();
    if diagrams.is_empty() {
        return None;
    }
    egui::ScrollArea::horizontal()
        .id_salt("chord-strip")
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                for d in &diagrams {
                    if card(ui, d, 84.0).clicked() {
                        clicked = Some(d.name.clone());
                    }
                }
            });
        });
    clicked
}

/// The chord window.
pub(crate) fn window(app: &mut GigCraftApp, ctx: &egui::Context) {
    let Some(open) = app.chords.open.clone() else {
        return;
    };
    let mut keep = true;
    let mut inst = app.chords.instrument;
    let diagrams = app
        .chords
        .diagrams(&open.chord, inst, open.tuning.as_deref(), &open.defines);
    let mut variant = app.chords.variant;
    egui::Window::new(tr!("Chord {chord}", chord = open.chord))
        .id(egui::Id::unique("chord-window"))
        .open(&mut keep)
        .resizable(false)
        .collapsible(false)
        .default_width(280.0)
        .default_pos(ctx.content_rect().right_top() + egui::vec2(-320.0, 110.0))
        .show(ctx, |ui| {
            ui.horizontal(|ui| instrument_picker(ui, &mut inst));
            ui.separator();
            let Some(d) = &diagrams else {
                ui.label(tr!("GigCraft does not know this chord."));
                return;
            };
            ui.horizontal(|ui| {
                ui.heading(egui::RichText::new(&d.name).color(crate::theme::pal(ui).chord));
                if inst != Instrument::Piano {
                    if let Some(c) = open.capo.filter(|c| *c > 0) {
                        ui.label(tr!("Capo {fret}", fret = c));
                    }
                    if let Some(t) = &open.tuning
                        && inst == Instrument::Guitar
                    {
                        ui.label(egui::RichText::new(t).weak());
                    }
                }
            });
            let count = match inst {
                Instrument::Piano => d.voicings.len(),
                _ => d.fingerings.len(),
            };
            variant = variant.min(count.saturating_sub(1));
            match inst {
                Instrument::Piano => {
                    if let Some(v) = d.voicings.get(variant) {
                        keyboard(ui, v, 260.0);
                    }
                }
                _ => {
                    if let Some(f) = d.fingerings.get(variant) {
                        ui.horizontal(|ui| {
                            ui.add_space(30.0);
                            fretboard(ui, f, &d.strings, 180.0);
                        });
                    }
                }
            }
            if count > 1 {
                ui.horizontal(|ui| {
                    if crate::icons::icon_button(ui, crate::icons::CARET_LEFT, tr!("Previous"))
                        .clicked()
                    {
                        variant = (variant + count - 1) % count;
                    }
                    let what = if inst == Instrument::Piano {
                        if variant == 0 {
                            tr!("Root position").to_string()
                        } else {
                            tr!("Inversion {n}", n = variant)
                        }
                    } else {
                        tr!("Shape {n} of {count}", n = variant + 1, count = count)
                    };
                    ui.label(what);
                    if crate::icons::icon_button(ui, crate::icons::CARET_RIGHT, tr!("Next"))
                        .clicked()
                    {
                        variant = (variant + 1) % count;
                    }
                });
            }
            ui.add_space(4.0);
            egui::Grid::new("chord-notes").show(ui, |ui| {
                ui.label(egui::RichText::new(tr!("Chord tones")).weak());
                ui.label(d.notes.join("  "));
                ui.end_row();
                ui.label(egui::RichText::new(tr!("Intervals")).weak());
                ui.label(d.intervals.join("  "));
                ui.end_row();
            });
        });
    app.chords.instrument = inst;
    app.chords.variant = variant;
    if !keep {
        app.chords.open = None;
    }
}
