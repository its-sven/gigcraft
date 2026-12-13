//! Editing together, live: band members suggest a change to the current
//! song's chart, the leader sees what changed and takes it or not. Taken
//! changes land in the leader's library (undoable) and reach everyone with
//! the next snapshot.

use crate::GigCraftApp;
use crate::live_ui::Mode;
use gigcraft_live::{Cue, DiffKind, DiffLine, Suggestion, SuggestionState};
use gigcraft_model::SongId;
use serde_json::json;

/// A member's change being written.
#[derive(Debug, Clone)]
pub(crate) struct Draft {
    song: SongId,
    title: String,
    /// The leader's chart it started from.
    base: String,
    text: String,
}

/// Lines of unchanged text shown around a change.
const CONTEXT: usize = 2;

fn title_of(app: &GigCraftApp, song: SongId) -> String {
    app.engine
        .as_ref()
        .and_then(|e| e.library().song(song).map(|s| s.title.clone()))
        .unwrap_or_else(|| tr!("(deleted song)").into())
}

fn chart_of(app: &GigCraftApp, song: SongId) -> String {
    app.engine
        .as_ref()
        .and_then(|e| e.library().chart(song).map(str::to_string))
        .unwrap_or_default()
}

/// Leading: a member's suggestion arrived.
pub(crate) fn on_suggested(app: &mut GigCraftApp, s: &Suggestion, time: f64) {
    let title = title_of(app, s.song);
    let text = tr!("suggests a change to \"{title}\"", title = title);
    crate::live_ui::log_line(app, format!("{}: {text}", s.from));
    crate::live_ui::show_banner(
        app,
        Cue {
            from: s.from.clone(),
            text,
            at_ms: 0,
        },
        time,
    );
    app.live.open_suggestion = Some(s.id);
    // The leader sees it even with the Live panel closed.
    app.live.open = true;
}

/// Following: the leader answered.
pub(crate) fn on_answer(app: &mut GigCraftApp, state: SuggestionState, time: f64) {
    let (text, short) = match state {
        SuggestionState::Received => return,
        SuggestionState::Accepted => (tr!("The leader took your change."), tr!("Change taken")),
        SuggestionState::Declined => (
            tr!("The leader kept their version."),
            tr!("Change declined"),
        ),
    };
    crate::live_ui::log_line(app, text.to_string());
    let from = match &app.live.mode {
        Mode::Following { follower, .. } => follower.leader().to_string(),
        _ => String::new(),
    };
    crate::live_ui::show_banner(
        app,
        Cue {
            from,
            text: short.into(),
            at_ms: 0,
        },
        time,
    );
}

/// Leading: the band's suggestions, each with what it changes.
pub(crate) fn leader_section(app: &mut GigCraftApp, ui: &mut egui::Ui) {
    let list = match &app.live.mode {
        Mode::Leading { leader, .. } => leader.suggestions(),
        _ => return,
    };
    if list.is_empty() {
        return;
    }
    let mut answer: Option<(Suggestion, bool)> = None;
    crate::theme::section(ui, tr!("Suggested changes"));
    ui.small(tr!(
        "Band members changed the chart. Take a change and it is in your library and on every screen (undo works as usual)."
    ));
    for s in &list {
        let current = chart_of(app, s.song);
        let diff = gigcraft_live::line_diff(&current, &s.chart);
        let (added, removed) = gigcraft_live::diff_counts(&diff);
        let title = title_of(app, s.song);
        let open = app.live.open_suggestion == Some(s.id);
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(&s.from).strong());
            ui.label(&title);
            let p = crate::theme::pal(ui);
            ui.colored_label(p.ok, format!("+{added}"));
            ui.colored_label(p.bad, format!("−{removed}"));
            let (icon, tip) = if open {
                (crate::icons::EYE_SLASH, tr!("Hide the changes"))
            } else {
                (crate::icons::EYE, tr!("Show the changes"))
            };
            if ui.small_button(icon).on_hover_text(tip).clicked() {
                app.live.open_suggestion = if open { None } else { Some(s.id) };
            }
        });
        if open {
            if !s.base.is_empty() && s.base != current {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    tr!("You changed this chart after {name} started; taking it replaces your newer lines (shown in red).", name = s.from),
                );
            }
            diff_view(ui, &diff);
        }
        ui.horizontal(|ui| {
            if ui
                .add(crate::theme::primary(&crate::icons::with(
                    crate::icons::CHECK,
                    tr!("Take it"),
                )))
                .on_hover_text(tr!(
                    "Save this chart in your library and show it to everyone"
                ))
                .clicked()
            {
                answer = Some((s.clone(), true));
            }
            if crate::icons::button(ui, crate::icons::X, tr!("Decline"))
                .on_hover_text(tr!("Keep your version; the member is told"))
                .clicked()
            {
                answer = Some((s.clone(), false));
            }
        });
        ui.add_space(4.0);
    }
    if let Some((s, take)) = answer {
        answer_suggestion(app, &s, take);
    }
}

fn answer_suggestion(app: &mut GigCraftApp, s: &Suggestion, take: bool) {
    if take {
        let params = json!({"id": s.song.to_string(), "chart": s.chart});
        if app.run("song.update", params).is_none() {
            return;
        }
        let title = title_of(app, s.song);
        crate::live_ui::log_line(
            app,
            tr!(
                "Took {name}'s change to \"{title}\"",
                name = s.from,
                title = title
            ),
        );
    }
    let outs = match &mut app.live.mode {
        Mode::Leading { leader, .. } => leader.answer(s.id, take),
        _ => Vec::new(),
    };
    crate::live_ui::send_outs(app, outs);
    if app.live.open_suggestion == Some(s.id) {
        app.live.open_suggestion = None;
    }
}

/// Changed lines with a little unchanged text around them.
fn diff_view(ui: &mut egui::Ui, diff: &[DiffLine]) {
    let p = crate::theme::pal(ui);
    let near = |i: usize| {
        let lo = i.saturating_sub(CONTEXT);
        let hi = (i + CONTEXT + 1).min(diff.len());
        diff[lo..hi].iter().any(|d| d.kind != DiffKind::Same)
    };
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        egui::ScrollArea::vertical()
            .id_salt("suggestion-diff")
            .max_height(260.0)
            .show(ui, |ui| {
                let mut skipped = false;
                for (i, d) in diff.iter().enumerate() {
                    if d.kind == DiffKind::Same && !near(i) {
                        if !skipped {
                            ui.weak("…");
                            skipped = true;
                        }
                        continue;
                    }
                    skipped = false;
                    let (sign, color) = match d.kind {
                        DiffKind::Same => (" ", p.dim),
                        DiffKind::Added => ("+", p.ok),
                        DiffKind::Removed => ("−", p.bad),
                    };
                    ui.label(
                        egui::RichText::new(format!("{sign} {}", d.text))
                            .monospace()
                            .color(color),
                    );
                }
            });
    });
}

/// Following: the button that opens the editor, and what became of the last
/// suggestion for this song.
pub(crate) fn follower_button(
    app: &mut GigCraftApp,
    ui: &mut egui::Ui,
    slot: &gigcraft_live::SongSlot,
) {
    let state = match &app.live.mode {
        Mode::Following { follower, .. } => follower.suggestion(slot.song),
        _ => return,
    };
    if crate::icons::button(ui, crate::icons::NOTE_PENCIL, tr!("Suggest a change"))
        .on_hover_text(tr!(
            "Change the leader's chart of this song; the leader sees your change and takes it or not"
        ))
        .clicked()
    {
        let base = slot.chart_source.clone().unwrap_or_default();
        app.live.draft = Some(Draft {
            song: slot.song,
            title: slot.title.clone(),
            text: base.clone(),
            base,
        });
    }
    let status = match state {
        Some(None | Some(SuggestionState::Received)) => tr!("Sent – the leader decides"),
        Some(Some(SuggestionState::Accepted)) => tr!("The leader took your change."),
        Some(Some(SuggestionState::Declined)) => tr!("The leader kept their version."),
        None => return,
    };
    ui.small(status);
}

/// Following: the editor for a suggestion.
pub(crate) fn draft_window(app: &mut GigCraftApp, ctx: &egui::Context) {
    let Some(mut draft) = app.live.draft.take() else {
        return;
    };
    let mut open = true;
    let mut send = false;
    let mut cancel = false;
    egui::Window::new(tr!("Suggest a change to \"{title}\"", title = draft.title))
        .id(egui::Id::unique("suggest-window"))
        .open(&mut open)
        .default_width(560.0)
        .default_height(520.0)
        .show(ctx, |ui| {
            ui.small(tr!(
                "This is the leader's chart (ChordPro: chords in [brackets] before the syllable). The leader sees what you changed."
            ));
            egui::ScrollArea::vertical()
                .max_height(ui.available_height() - 40.0)
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut draft.text)
                            .code_editor()
                            .desired_rows(18)
                            .desired_width(f32::INFINITY),
                    );
                });
            ui.horizontal(|ui| {
                let changed = draft.text != draft.base && !draft.text.trim().is_empty();
                if ui
                    .add_enabled(
                        changed,
                        crate::theme::primary(&crate::icons::with(
                            crate::icons::CHECK,
                            tr!("Send to the leader"),
                        )),
                    )
                    .clicked()
                {
                    send = true;
                }
                if ui.button(tr!("Cancel")).clicked() {
                    cancel = true;
                }
            });
        });
    if send {
        let msg = match &mut app.live.mode {
            Mode::Following { follower, .. } => {
                Some(follower.suggest(draft.song, &draft.text, &draft.base))
            }
            _ => None,
        };
        if let (Some(msg), Some(io)) = (msg, app.hooks.live.as_mut()) {
            io.send_to_leader(msg);
        }
        crate::live_ui::log_line(
            app,
            tr!(
                "Sent your change to \"{title}\" to the leader",
                title = draft.title
            ),
        );
        return;
    }
    if open && !cancel {
        app.live.draft = Some(draft);
    }
}
