//! The musician's reference window: keys and the circle of fifths, scales,
//! intervals, chords, notation and tunings, searchable.

use crate::GigCraftApp;
use gigcraft_chordpro::theory::{self, Lang, RefItem, RefSection};

#[derive(Debug, Default)]
pub(crate) struct ReferenceUi {
    pub open: bool,
    query: String,
    /// The chapter shown (by id); none = the first.
    section: Option<String>,
    /// Built for (language, query).
    cache: Option<(Lang, String, Vec<RefSection>)>,
}

fn lang() -> Lang {
    Lang::from_code(crate::i18n::current_code())
}

/// The circle of fifths from the entry's table (major, minor, signature).
fn circle(ui: &mut egui::Ui, item: &RefItem, size: f32) {
    let p = crate::theme::pal(ui);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    let c = rect.center();
    let r_out = size * 0.47;
    let r_mid = size * 0.33;
    let r_in = size * 0.2;
    painter.circle_stroke(c, r_out, egui::Stroke::new(1.0, p.stroke));
    painter.circle_stroke(c, r_mid, egui::Stroke::new(1.0, p.stroke));
    painter.circle_stroke(c, r_in, egui::Stroke::new(1.0, p.stroke));
    let rows = item.table.iter().skip(1).take(12);
    for (i, row) in rows.enumerate() {
        let a = (i as f32) / 12.0 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
        let dir = egui::vec2(a.cos(), a.sin());
        // Spokes between the keys.
        let b = a + std::f32::consts::TAU / 24.0;
        let spoke = egui::vec2(b.cos(), b.sin());
        painter.line_segment(
            [c + spoke * r_in, c + spoke * r_out],
            egui::Stroke::new(1.0, p.stroke),
        );
        let major = row.first().map_or("", String::as_str);
        let minor = row.get(1).map_or("", String::as_str);
        let sig = row.get(2).map_or("", String::as_str);
        painter.text(
            c + dir * (r_out + r_mid) * 0.5,
            egui::Align2::CENTER_CENTER,
            major,
            egui::FontId::proportional(size * 0.05),
            p.text,
        );
        painter.text(
            c + dir * (r_mid + r_in) * 0.5,
            egui::Align2::CENTER_CENTER,
            minor,
            egui::FontId::proportional(size * 0.036),
            p.chord,
        );
        painter.text(
            c + dir * r_in * 0.6,
            egui::Align2::CENTER_CENTER,
            sig,
            egui::FontId::proportional(size * 0.026),
            p.dim,
        );
    }
}

fn table(ui: &mut egui::Ui, id: &str, rows: &[Vec<String>]) {
    let Some(head) = rows.first() else {
        return;
    };
    egui::ScrollArea::horizontal()
        .id_salt(("ref-table", id))
        .auto_shrink([false, true])
        .show(ui, |ui| {
            egui::Grid::new(("ref-grid", id))
                .striped(true)
                .spacing(egui::vec2(16.0, 4.0))
                .show(ui, |ui| {
                    for h in head {
                        ui.label(egui::RichText::new(h).strong());
                    }
                    ui.end_row();
                    for row in &rows[1..] {
                        for cell in row {
                            ui.label(cell);
                        }
                        ui.end_row();
                    }
                });
        });
}

fn entry(ui: &mut egui::Ui, item: &RefItem) {
    ui.add_space(10.0);
    ui.label(egui::RichText::new(&item.title).size(18.0).strong());
    ui.label(&item.text);
    if item.visual.as_deref() == Some("circle_of_fifths") {
        ui.add_space(4.0);
        circle(ui, item, 340.0);
    }
    if !item.keys.is_empty() {
        ui.add_space(4.0);
        crate::chord_ui::keyboard(ui, &item.keys, 300.0);
    }
    if !item.table.is_empty() && item.visual.as_deref() != Some("circle_of_fifths") {
        ui.add_space(4.0);
        table(ui, &item.id, &item.table);
    }
}

/// The reference window (button "Reference" in the top bar).
pub(crate) fn window(app: &mut GigCraftApp, ctx: &egui::Context) {
    let ui_state = &mut app.reference;
    if !ui_state.open {
        return;
    }
    let lang = lang();
    let fresh = ui_state
        .cache
        .as_ref()
        .is_none_or(|(l, q, _)| *l != lang || *q != ui_state.query);
    if fresh {
        let sections = theory::search(lang, &ui_state.query);
        ui_state.cache = Some((lang, ui_state.query.clone(), sections));
    }
    let mut open = ui_state.open;
    egui::Window::new(tr!("Music reference"))
        .id(egui::Id::unique("reference-window"))
        .open(&mut open)
        .default_size(egui::vec2(820.0, 620.0))
        .min_width(480.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(crate::icons::MAGNIFYING_GLASS);
                let r = ui.add(
                    egui::TextEdit::singleline(&mut ui_state.query)
                        .hint_text(tr!("Search: dorian, drop d, maj7, fermata…"))
                        .desired_width(320.0),
                );
                crate::named(r, tr!("Search the reference"));
                if !ui_state.query.is_empty() && ui.button(tr!("Clear")).clicked() {
                    ui_state.query.clear();
                }
            });
            ui.separator();
            let sections = ui_state
                .cache
                .as_ref()
                .map(|(_, _, s)| s.clone())
                .unwrap_or_default();
            if sections.is_empty() {
                ui.label(egui::RichText::new(tr!("Nothing found.")).weak());
                return;
            }
            let searching = !ui_state.query.trim().is_empty();
            egui::Panel::left("reference-chapters")
                .resizable(false)
                .exact_size(180.0)
                .show(ui, |ui| {
                    for s in &sections {
                        let selected = !searching
                            && ui_state.section.as_deref().unwrap_or(&sections[0].id) == s.id;
                        if ui.selectable_label(selected, &s.title).clicked() {
                            ui_state.section = Some(s.id.clone());
                            if searching {
                                ui_state.query.clear();
                            }
                        }
                    }
                });
            egui::ScrollArea::vertical()
                .id_salt("reference-body")
                .auto_shrink(false)
                .show(ui, |ui| {
                    let shown: Vec<&RefSection> = if searching {
                        sections.iter().collect()
                    } else {
                        let id = ui_state
                            .section
                            .clone()
                            .unwrap_or_else(|| sections[0].id.clone());
                        sections.iter().filter(|s| s.id == id).collect()
                    };
                    for s in shown {
                        ui.heading(&s.title);
                        ui.label(egui::RichText::new(&s.intro).weak());
                        for item in &s.items {
                            entry(ui, item);
                        }
                        ui.add_space(16.0);
                    }
                });
        });
    app.reference.open = open;
}
