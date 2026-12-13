//! Band on stage: lead a live session (web viewer, QR code, roster, cues) or
//! follow one (own chart and own presets for the leader's current song).
//!
//! The network is behind [`LiveIo`], provided by the shell (desktop: the
//! `gigcraft-live-net` WebSocket server and client), so this crate still
//! builds for the web.

use crate::{GigCraftApp, chart_view};
use gigcraft_live::{
    ConnId, Cue, Follower, FollowerEvent, Leader, LeaderEvent, LeaderOut, Slot, Snapshot, Spot,
};
use gigcraft_model::SongId;
use serde_json::Value;

/// Network events of a hosted session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostEvent {
    Connected { conn: u64, peer: String },
    Text { conn: u64, text: String },
    Closed { conn: u64 },
}

/// Network events of a joined session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JoinEvent {
    Connected,
    Text(String),
    Closed(String),
}

/// A started host: where band members find it, and a unique session id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hosted {
    pub urls: Vec<String>,
    pub session: String,
}

/// The local network, provided by the shell.
pub trait LiveIo {
    /// Start serving the web viewer and the live WebSocket, announced on the
    /// network under `name`.
    fn host(&mut self, name: &str) -> Result<Hosted, String>;
    /// Leaders found on the local network: (name, address).
    fn browse(&mut self) -> Vec<(String, String)>;
    fn stop_host(&mut self);
    fn poll_host(&mut self) -> Vec<HostEvent>;
    fn send(&mut self, conn: u64, text: String);
    fn close(&mut self, conn: u64);
    /// Connect to a leader (`192.168.1.20:8787` or the viewer address).
    fn join(&mut self, address: &str);
    fn leave(&mut self);
    fn poll_join(&mut self) -> Vec<JoinEvent>;
    fn send_to_leader(&mut self, text: String);
    /// Dark/light modules of a QR code for `text`.
    fn qr(&self, text: &str) -> Option<Vec<Vec<bool>>>;
}

#[derive(Debug, Default)]
pub(crate) enum Mode {
    #[default]
    Off,
    Leading {
        leader: Leader,
        urls: Vec<String>,
        /// (setlist, index, part, running) last published.
        published: Option<String>,
    },
    Following {
        follower: Follower,
        address: String,
        connected: bool,
        status: String,
    },
}

/// Live state of the app.
#[derive(Debug, Default)]
pub(crate) struct LiveUi {
    pub(crate) open: bool,
    pub(crate) mode: Mode,
    pub(crate) name: String,
    pub(crate) instrument: String,
    pub(crate) address: String,
    cue_text: String,
    /// Latest cue and when it arrived (egui time).
    banner: Option<(Cue, f64)>,
    log: Vec<String>,
    /// Following: do not follow the leader's scrolling.
    pub(crate) own_scrolling: bool,
    /// Where this device's chart is (for "Mark here").
    pub(crate) view: ChartPos,
    /// A new band mark: scroll there once.
    pub(crate) jump: Option<Spot>,
    /// This device's cue buttons; `None`: the built-in ones, translated.
    pub(crate) cues: Option<Vec<String>>,
    /// Leading: give the band my cue buttons too.
    pub(crate) share_cues: bool,
    /// The cue button editor is open.
    edit_cues: bool,
    /// Where the Live panel sits.
    pub(crate) place: Place,
    /// A rehearsal runs while the stage view is closed: the last
    /// `perform.*` result (songs shared so far, the current one).
    pub(crate) rehearsal: Option<Value>,
    /// "Save as setlist": the name being typed.
    save_name: Option<String>,
    /// Following: a suggested change being written.
    pub(crate) draft: Option<crate::suggest_ui::Draft>,
    /// Leading: the suggestion whose changes are shown.
    pub(crate) open_suggestion: Option<u32>,
}

/// Where the Live panel sits.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Place {
    /// A window inside the app window.
    #[default]
    Float,
    /// Docked at the right edge of the app window.
    Side,
    /// A window of its own, to put anywhere (another screen).
    Apart,
}

impl Place {
    fn store(self) -> &'static str {
        match self {
            Self::Float => "float",
            Self::Side => "side",
            Self::Apart => "apart",
        }
    }

    fn parse(s: &str) -> Self {
        match s {
            "side" => Self::Side,
            "apart" => Self::Apart,
            _ => Self::Float,
        }
    }
}

/// Where the Live panel sits: "window", "side" or "apart" (start option).
pub(crate) fn set_place(app: &mut GigCraftApp, place: &str) {
    app.live.place = Place::parse(place);
}

impl LiveUi {
    /// This device's cue buttons.
    pub(crate) fn my_cues(&self) -> Vec<String> {
        match &self.cues {
            Some(list) => list.clone(),
            None => gigcraft_live::DEFAULT_CUES
                .iter()
                .map(|c| crate::i18n::t(c).to_string())
                .collect(),
        }
    }
}

/// Where a chart view is: block tops, height, scroll offset.
#[derive(Debug, Default, Clone)]
pub(crate) struct ChartPos {
    pub(crate) song: Option<gigcraft_model::SongId>,
    pub(crate) tops: Vec<f32>,
    pub(crate) content: f32,
    pub(crate) offset: f32,
    /// The leader's spot last applied (following).
    applied: Option<Spot>,
}

impl ChartPos {
    fn spot(&self) -> Spot {
        Spot::at(self.offset, &self.tops, self.content)
    }
}

/// The band's mark for `song`, ready for the chart view.
pub(crate) fn band_mark(
    app: &GigCraftApp,
    song: gigcraft_model::SongId,
) -> Option<(usize, f32, String)> {
    let mark = match &app.live.mode {
        Mode::Leading { leader, .. } => leader.mark(),
        Mode::Following { follower, .. } => follower.mark(),
        Mode::Off => None,
    }?;
    if mark.song != song {
        return None;
    }
    let label = if mark.text.is_empty() {
        tr!("From here – {name}", name = mark.from)
    } else {
        format!("{} – {}", mark.text, mark.from)
    };
    Some((mark.spot.block, mark.spot.fraction, label))
}

/// After a frame of a chart view: remember where it is and, when leading,
/// tell the band.
pub(crate) fn chart_shown(
    app: &mut GigCraftApp,
    song: gigcraft_model::SongId,
    tops: &[f32],
    content: f32,
    offset: f32,
    time: f64,
) {
    let applied = app
        .live
        .view
        .applied
        .filter(|_| app.live.view.song == Some(song));
    app.live.view = ChartPos {
        song: Some(song),
        tops: tops.to_vec(),
        content,
        offset,
        applied,
    };
    if let Mode::Leading { leader, .. } = &mut app.live.mode {
        let outs = leader.scroll(song, app.live.view.spot());
        carry_out(app, outs, time);
    }
}

/// Where this device's chart should scroll to this frame: a new band mark
/// (once), or the leader's position when following it.
pub(crate) fn scroll_target(app: &mut GigCraftApp, song: gigcraft_model::SongId) -> Option<f32> {
    let view = &app.live.view;
    if view.song != Some(song) || view.tops.is_empty() {
        return None;
    }
    if let Some(spot) = app.live.jump.take() {
        return if spot.is_top() {
            Some(0.0)
        } else {
            spot.offset(&view.tops, view.content)
        };
    }
    let Mode::Following { follower, .. } = &app.live.mode else {
        return None;
    };
    if app.live.own_scrolling {
        return None;
    }
    let (s, spot) = follower.leader_scroll()?;
    if s != song || view.applied == Some(spot) {
        return None;
    }
    app.live.view.applied = Some(spot);
    if spot.is_top() {
        return Some(0.0);
    }
    spot.offset(&app.live.view.tops, app.live.view.content)
}

/// The band's notes for `song` from the leader (following only; a leader has
/// them in its own library).
pub(crate) fn band_notes(
    app: &GigCraftApp,
    song: gigcraft_model::SongId,
) -> Vec<gigcraft_model::ChartNote> {
    match &app.live.mode {
        Mode::Following { follower, .. } => follower
            .snapshot()
            .and_then(Snapshot::song)
            .filter(|s| s.song == song)
            .map(|s| s.notes.clone())
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// Following a leader: send a note for the band (the leader keeps it with the
/// song). False when not following.
pub(crate) fn send_note(
    app: &mut GigCraftApp,
    song: gigcraft_model::SongId,
    block: usize,
    line: usize,
    words: &str,
    text: &str,
) -> bool {
    let Mode::Following { follower, .. } = &app.live.mode else {
        return false;
    };
    let msg = follower.note(song, block, line, words, text);
    if let Some(io) = app.hooks.live.as_mut() {
        io.send_to_leader(msg);
    }
    true
}

/// Mark where this device's chart is, for the whole band.
fn mark_here(app: &mut GigCraftApp, time: f64) {
    let Some(song) = app.live.view.song else {
        return;
    };
    let spot = app.live.view.spot();
    match &mut app.live.mode {
        Mode::Leading { leader, .. } => {
            let outs = leader.set_mark(Some((song, spot, "")));
            carry_out(app, outs, time);
        }
        Mode::Following { follower, .. } => {
            let msg = follower.mark_spot(song, spot, "");
            if let Some(io) = app.hooks.live.as_mut() {
                io.send_to_leader(msg);
            }
        }
        Mode::Off => {}
    }
}

fn clear_mark(app: &mut GigCraftApp, time: f64) {
    match &mut app.live.mode {
        Mode::Leading { leader, .. } => {
            let outs = leader.set_mark(None);
            carry_out(app, outs, time);
        }
        Mode::Following { follower, .. } => {
            let msg = follower.clear_mark();
            if let Some(io) = app.hooks.live.as_mut() {
                io.send_to_leader(msg);
            }
        }
        Mode::Off => {}
    }
}

/// "Mark here" and "Clear mark", for the stage and follow views.
pub(crate) fn mark_buttons(app: &mut GigCraftApp, ui: &mut egui::Ui, time: f64) {
    if matches!(app.live.mode, Mode::Off) {
        return;
    }
    if crate::icons::button(ui, crate::icons::MAP_PIN, tr!("Mark here"))
        .on_hover_text(tr!(
            "Mark the place at the top of your chart for the whole band, e.g. where a rehearsal goes on"
        ))
        .clicked()
    {
        mark_here(app, time);
    }
    let has_mark = match &app.live.mode {
        Mode::Leading { leader, .. } => leader.mark().is_some(),
        Mode::Following { follower, .. } => follower.mark().is_some(),
        Mode::Off => false,
    };
    if has_mark
        && crate::icons::button(ui, crate::icons::X, tr!("Clear mark"))
            .on_hover_text(tr!("Remove the mark for everyone"))
            .clicked()
    {
        clear_mark(app, time);
    }
}

impl LiveUi {
    /// Leading or following.
    pub(crate) fn active(&self) -> bool {
        !matches!(self.mode, Mode::Off)
    }

    pub(crate) fn following(&self) -> bool {
        matches!(self.mode, Mode::Following { .. })
    }

    /// "3 connected · 2 ready" while leading.
    pub(crate) fn summary(&self) -> Option<String> {
        match &self.mode {
            Mode::Leading { leader, .. } => Some(tr!(
                "Live: {members} in the band, {ready} ready",
                members = leader.members().len(),
                ready = leader.ready_count()
            )),
            _ => None,
        }
    }
}

pub(crate) fn log_line(app: &mut GigCraftApp, line: String) {
    log(app, line);
}

/// Show `cue` big for a few seconds.
pub(crate) fn show_banner(app: &mut GigCraftApp, cue: Cue, time: f64) {
    app.live.banner = Some((cue, time));
}

/// Hand the leader's messages to the network.
pub(crate) fn send_outs(app: &mut GigCraftApp, outs: Vec<LeaderOut>) {
    carry_out(app, outs, 0.0);
}

fn log(app: &mut GigCraftApp, line: String) {
    let log = &mut app.live.log;
    log.push(line);
    if log.len() > 100 {
        log.drain(..log.len() - 100);
    }
}

fn now_ms(time: f64) -> u64 {
    (time * 1000.0) as u64
}

/// Every frame: network in, show changes out.
pub(crate) fn pump(app: &mut GigCraftApp, ctx: &egui::Context, time: f64) {
    if app.hooks.live.is_none() || matches!(app.live.mode, Mode::Off) {
        return;
    }
    ctx.request_repaint_after(std::time::Duration::from_millis(100));
    if matches!(app.live.mode, Mode::Leading { .. }) {
        sync_band_cues(app, time);
        lead_pump(app, time);
    } else {
        follow_pump(app, time);
    }
}

fn carry_out(app: &mut GigCraftApp, outs: Vec<LeaderOut>, time: f64) {
    for out in outs {
        match out {
            LeaderOut::Send { conn, text } => {
                if let Some(io) = app.hooks.live.as_mut() {
                    io.send(conn, text);
                }
            }
            LeaderOut::Close { conn } => {
                if let Some(io) = app.hooks.live.as_mut() {
                    io.close(conn);
                }
            }
            LeaderOut::Event(ev) => match ev {
                LeaderEvent::Joined(m) => log(app, tr!("{name} joined", name = member_label(&m))),
                LeaderEvent::Left(m) => log(app, tr!("{name} left", name = member_label(&m))),
                LeaderEvent::ReadyChanged(_) => {}
                LeaderEvent::Cue(cue) => app.live.banner = Some((cue, time)),
                LeaderEvent::Mark(mark) => {
                    if let Some(m) = mark {
                        log(app, tr!("{name} marked a place", name = m.from));
                        app.live.jump = Some(m.spot);
                    }
                }
                LeaderEvent::Note {
                    song,
                    block,
                    line,
                    line_text,
                    text,
                    from,
                } => {
                    // Kept with the song as a band note, so everyone gets it.
                    let params = serde_json::json!({
                        "id": song.to_string(), "block": block, "line": line,
                        "line_text": line_text, "text": text, "scope": "band", "author": from,
                    });
                    if app.run("song.note_add", params).is_some() {
                        log(app, tr!("{name} added a note", name = from));
                    }
                }
                LeaderEvent::Suggested(s) => crate::suggest_ui::on_suggested(app, &s, time),
                LeaderEvent::Rejected { conn, reason } => {
                    log(app, format!("#{conn}: {reason}"));
                }
            },
        }
    }
}

fn member_label(m: &gigcraft_live::Member) -> String {
    if m.instrument.is_empty() {
        m.name.clone()
    } else {
        format!("{} ({})", m.name, m.instrument)
    }
}

/// The key of what the leader last published, to send only on change.
fn show_key(app: &GigCraftApp) -> String {
    match app
        .perform
        .as_ref()
        .map(|p| p.state())
        .or(app.live.rehearsal.as_ref())
    {
        Some(st) => {
            let rev = app.engine.as_ref().map_or(0, |e| e.revision());
            format!(
                "{}/{}/{}/{}/{rev}",
                st["setlist"], st["index"], st["part"], st["count"]
            )
        }
        None => "off".into(),
    }
}

fn lead_pump(app: &mut GigCraftApp, time: f64) {
    let events = app
        .hooks
        .live
        .as_mut()
        .map(|io| io.poll_host())
        .unwrap_or_default();
    for ev in events {
        let outs = match (&mut app.live.mode, ev) {
            (Mode::Leading { leader, .. }, HostEvent::Text { conn, text }) => {
                leader.on_text(conn as ConnId, &text, now_ms(time))
            }
            (Mode::Leading { leader, .. }, HostEvent::Closed { conn }) => {
                leader.disconnected(conn as ConnId)
            }
            _ => Vec::new(),
        };
        carry_out(app, outs, time);
    }
    let key = show_key(app);
    let changed = matches!(&app.live.mode, Mode::Leading { published, .. } if published.as_deref() != Some(key.as_str()));
    if changed {
        let snapshot: Option<Snapshot> = if app.perform.is_some() || app.live.rehearsal.is_some() {
            app.run("perform.snapshot", Value::Null)
                .and_then(|o| serde_json::from_value(o.result["snapshot"].clone()).ok())
        } else {
            None
        };
        let outs = match &mut app.live.mode {
            Mode::Leading {
                leader, published, ..
            } => {
                *published = Some(key);
                leader.set_snapshot(snapshot)
            }
            _ => Vec::new(),
        };
        carry_out(app, outs, time);
    }
}

fn follow_pump(app: &mut GigCraftApp, time: f64) {
    let events = app
        .hooks
        .live
        .as_mut()
        .map(|io| io.poll_join())
        .unwrap_or_default();
    for ev in events {
        match ev {
            JoinEvent::Connected => {
                let join = match &mut app.live.mode {
                    Mode::Following {
                        follower,
                        connected,
                        status,
                        ..
                    } => {
                        *connected = true;
                        *status = tr!("connected").to_string();
                        Some(follower.join())
                    }
                    _ => None,
                };
                if let (Some(text), Some(io)) = (join, app.hooks.live.as_mut()) {
                    io.send_to_leader(text);
                }
            }
            JoinEvent::Text(text) => {
                let result = match &mut app.live.mode {
                    Mode::Following { follower, .. } => follower.on_text(&text),
                    _ => Ok(Vec::new()),
                };
                match result {
                    Ok(evs) => {
                        for e in evs {
                            follower_event(app, e, time);
                        }
                    }
                    Err(e) => log(app, e),
                }
            }
            JoinEvent::Closed(reason) => {
                if let Mode::Following {
                    connected, status, ..
                } = &mut app.live.mode
                {
                    *connected = false;
                    *status = tr!("disconnected: {reason}", reason = reason);
                }
            }
        }
    }
}

fn follower_event(app: &mut GigCraftApp, e: FollowerEvent, time: f64) {
    match e {
        FollowerEvent::Joined { leader } => log(app, tr!("Following {leader}", leader = leader)),
        FollowerEvent::Moved { part_changed, .. } => {
            app.chart_cache = chart_view::Cache::default();
            if part_changed {
                send_own_presets(app, time);
            }
        }
        FollowerEvent::Roster | FollowerEvent::Scrolled | FollowerEvent::BandCues => {}
        FollowerEvent::Marked => {
            let mark = match &app.live.mode {
                Mode::Following { follower, .. } => follower.mark().cloned(),
                _ => None,
            };
            if let Some(m) = mark {
                log(app, tr!("{name} marked a place", name = m.from));
                app.live.jump = Some(m.spot);
            }
        }
        FollowerEvent::Cue(cue) => app.live.banner = Some((cue, time)),
        FollowerEvent::Suggestion { state, .. } => crate::suggest_ui::on_answer(app, state, time),
        FollowerEvent::Ended { reason } => {
            log(app, tr!("Session ended: {reason}", reason = reason));
            if let Mode::Following { status, .. } = &mut app.live.mode {
                *status = tr!("Session ended: {reason}", reason = reason);
            }
        }
    }
}

/// The follower's own presets for the leader's current part, from this
/// library, for the devices in this computer's rig only.
fn send_own_presets(app: &mut GigCraftApp, time: f64) {
    let Mode::Following { follower, .. } = &app.live.mode else {
        return;
    };
    let Some(snap) = follower.snapshot() else {
        return;
    };
    let Some(slot) = snap.song() else {
        return;
    };
    let Some(song) = app
        .engine
        .as_ref()
        .and_then(|e| e.library().song(slot.song))
    else {
        return;
    };
    let devices: Vec<String> = app
        .rig
        .config()
        .devices
        .iter()
        .map(|d| d.name.clone())
        .collect();
    let actions: Vec<_> = song
        .parts
        .get(snap.part)
        .map(|p| p.actions.clone())
        .unwrap_or_default()
        .into_iter()
        .filter(|a| devices.contains(&a.device))
        .collect();
    if actions.is_empty() {
        return;
    }
    let outs = app.rig.send_part(&actions, crate::rig_ui::now_ms(time));
    crate::rig_ui::handle(app, outs, time);
}

pub(crate) fn start_host(app: &mut GigCraftApp) {
    let name = if app.live.name.trim().is_empty() {
        tr!("Band leader").to_string()
    } else {
        app.live.name.clone()
    };
    let Some(io) = app.hooks.live.as_mut() else {
        return;
    };
    match io.host(&name) {
        Ok(h) => {
            app.live.mode = Mode::Leading {
                leader: Leader::new(h.session, name),
                urls: h.urls,
                published: None,
            };
            log(app, tr!("Live session started").to_string());
        }
        Err(e) => app.message = Some((tr!("Could not start: {error}", error = e), true)),
    }
}

fn stop(app: &mut GigCraftApp, time: f64) {
    match std::mem::take(&mut app.live.mode) {
        Mode::Leading { mut leader, .. } => {
            let outs = leader.stop(tr!("The leader ended the session"));
            app.live.mode = Mode::Leading {
                leader,
                urls: Vec::new(),
                published: None,
            };
            carry_out(app, outs, time);
            app.live.mode = Mode::Off;
            if let Some(io) = app.hooks.live.as_mut() {
                io.stop_host();
            }
        }
        Mode::Following { .. } => {
            if let Some(io) = app.hooks.live.as_mut() {
                io.leave();
            }
        }
        Mode::Off => {}
    }
    app.live.banner = None;
}

pub(crate) fn start_join(app: &mut GigCraftApp) {
    let address = app.live.address.trim().to_string();
    if address.is_empty() {
        return;
    }
    if let Some(io) = app.hooks.live.as_mut() {
        io.join(&address);
    }
    app.live.mode = Mode::Following {
        follower: Follower::new(&app.live.name, &app.live.instrument),
        address,
        connected: false,
        status: tr!("connecting…").to_string(),
    };
    app.live.open = false;
}

/// Send a cue to the band (leader or follower).
fn send_cue(app: &mut GigCraftApp, text: &str, time: f64) {
    match &mut app.live.mode {
        Mode::Leading { leader, .. } => {
            let outs = leader.cue(text, now_ms(time));
            carry_out(app, outs, time);
        }
        Mode::Following { follower, .. } => {
            let msg = follower.cue(text);
            if let Some(io) = app.hooks.live.as_mut() {
                io.send_to_leader(msg);
            }
        }
        Mode::Off => {}
    }
}

/// Leading with "give the band my cue buttons": keep the band's set current.
fn sync_band_cues(app: &mut GigCraftApp, time: f64) {
    let list = if app.live.share_cues {
        app.live.my_cues()
    } else {
        Vec::new()
    };
    if let Mode::Leading { leader, .. } = &mut app.live.mode {
        let outs = leader.set_band_cues(&list);
        if !outs.is_empty() {
            carry_out(app, outs, time);
        }
    }
}

fn cue_buttons(app: &mut GigCraftApp, ui: &mut egui::Ui, time: f64) {
    let mut send = None;
    let band: Vec<String> = match &app.live.mode {
        Mode::Following { follower, .. } => follower.band_cues().to_vec(),
        _ => Vec::new(),
    };
    if !band.is_empty() {
        ui.small(tr!("From the leader"));
        ui.horizontal_wrapped(|ui| {
            for c in &band {
                if ui
                    .button(c)
                    .on_hover_text(tr!("Show this to the whole band"))
                    .clicked()
                {
                    send = Some(c.clone());
                }
            }
        });
        ui.small(tr!("Mine"));
    }
    ui.horizontal_wrapped(|ui| {
        for c in app.live.my_cues() {
            if ui
                .button(&c)
                .on_hover_text(tr!("Show this to the whole band"))
                .clicked()
            {
                send = Some(c);
            }
        }
        let label = if app.live.edit_cues {
            tr!("Done")
        } else {
            tr!("Edit cues")
        };
        if crate::named(
            ui.small_button(crate::icons::with(crate::icons::PENCIL_SIMPLE, label)),
            label,
        )
        .on_hover_text(tr!("Add, change, sort or remove your cue buttons"))
        .clicked()
        {
            app.live.edit_cues = !app.live.edit_cues;
        }
    });
    if app.live.edit_cues {
        cue_editor(app, ui);
    }
    if matches!(app.live.mode, Mode::Leading { .. }) {
        ui.checkbox(
            &mut app.live.share_cues,
            tr!("Give the band my cue buttons"),
        )
        .on_hover_text(tr!(
            "Everyone sees your buttons next to their own, in the apps and in the browser"
        ));
    }
    ui.horizontal(|ui| {
        let r = ui.add(
            egui::TextEdit::singleline(&mut app.live.cue_text)
                .hint_text(tr!("Cue to the band"))
                .desired_width(260.0),
        );
        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if (crate::icons::button(ui, crate::icons::MEGAPHONE, tr!("Send"))
            .on_hover_text(tr!("Send the text to every band member (Enter)"))
            .clicked()
            || enter)
            && !app.live.cue_text.trim().is_empty()
        {
            send = Some(std::mem::take(&mut app.live.cue_text));
        }
    });
    if let Some(text) = send {
        send_cue(app, &text, time);
    }
}

/// Edit this device's cue buttons: text, order, remove, add, reset.
fn cue_editor(app: &mut GigCraftApp, ui: &mut egui::Ui) {
    let mut list = app.live.my_cues();
    let before = list.clone();
    let mut remove = None;
    let mut swap = None;
    let n = list.len();
    egui::Frame::group(ui.style()).show(ui, |ui| {
        for (i, c) in list.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(c)
                        .desired_width(220.0)
                        .char_limit(gigcraft_live::MAX_CUE_CHARS),
                );
                let up = ui.add_enabled(i > 0, egui::Button::new(crate::icons::ARROW_UP).small());
                if crate::named(up, tr!("Move up")).clicked() {
                    swap = Some((i, i - 1));
                }
                let down = ui.add_enabled(
                    i + 1 < n,
                    egui::Button::new(crate::icons::ARROW_DOWN).small(),
                );
                if crate::named(down, tr!("Move down")).clicked() {
                    swap = Some((i, i + 1));
                }
                if crate::named(ui.small_button(crate::icons::TRASH), tr!("Remove"))
                    .on_hover_text(tr!("Remove"))
                    .clicked()
                {
                    remove = Some(i);
                }
            });
        }
        ui.horizontal(|ui| {
            if n < gigcraft_live::MAX_CUE_TEMPLATES
                && crate::icons::button(ui, crate::icons::PLUS, tr!("Add cue")).clicked()
            {
                list.push(tr!("New cue").to_string());
            }
            if crate::icons::button(
                ui,
                crate::icons::ARROW_COUNTER_CLOCKWISE,
                tr!("Built-in cues"),
            )
            .on_hover_text(tr!("Go back to the cue buttons GigCraft comes with"))
            .clicked()
            {
                app.live.cues = None;
                list = app.live.my_cues();
            }
        });
    });
    if let Some((a, b)) = swap {
        list.swap(a, b);
    }
    if let Some(i) = remove {
        list.remove(i);
    }
    if list != before {
        // Empty texts stay while typing; they are left out when shown or sent.
        app.live.cues = Some(list);
    }
}

fn qr_image(ui: &mut egui::Ui, modules: &[Vec<bool>], size: f32) {
    let n = modules.len() as f32 + 8.0; // quiet zone of 4 modules
    let (rect, response) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Image, true, tr!("QR code of the address"))
    });
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, egui::Color32::WHITE);
    let cell = size / n;
    for (y, row) in modules.iter().enumerate() {
        for (x, dark) in row.iter().enumerate() {
            if *dark {
                let min = rect.min + egui::vec2((x as f32 + 4.0) * cell, (y as f32 + 4.0) * cell);
                painter.rect_filled(
                    egui::Rect::from_min_size(min, egui::vec2(cell.ceil(), cell.ceil())),
                    0.0,
                    egui::Color32::BLACK,
                );
            }
        }
    }
}

/// The Live panel: start a session or join one. It floats, docks at the
/// right edge or has a window of its own (see [`Place`]).
/// Below this window width a docked panel leaves the song too little room;
/// the panel floats instead.
const SIDE_MIN_WINDOW: f32 = 900.0;

/// The side panel fits next to the song in a window this wide.
fn side_fits(ctx: &egui::Context) -> bool {
    ctx.content_rect().width() >= SIDE_MIN_WINDOW
}

pub(crate) fn window(app: &mut GigCraftApp, ctx: &egui::Context, time: f64) {
    if !app.live.open || (app.live.place == Place::Side && side_fits(ctx)) {
        return;
    }
    let mut open = true;
    let mut action = None;
    if app.live.place == Place::Apart {
        let builder = egui::ViewportBuilder::default()
            .with_title(tr!("GigCraft – Live"))
            .with_inner_size([460.0, 760.0]);
        ctx.show_viewport_immediate(
            egui::ViewportId::from_hash_of("gigcraft-live"),
            builder,
            |ui, _class| {
                if ui.input(|i| i.viewport().close_requested()) {
                    open = false;
                }
                egui::CentralPanel::default().show(ui, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        action = body(app, ui, time);
                    });
                });
            },
        );
    } else {
        egui::Window::new(tr!("Live: play together"))
            .open(&mut open)
            .default_width(520.0)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    action = body(app, ui, time);
                });
            });
    }
    app.live.open = open;
    act(app, action, time);
}

/// The Live panel docked at the right edge (call before the central panel).
pub(crate) fn side_panel(app: &mut GigCraftApp, ui: &mut egui::Ui, time: f64) {
    if !app.live.open || app.live.place != Place::Side || !side_fits(ui.ctx()) {
        return;
    }
    let mut action = None;
    // At most half the window, so the song stays readable next to it.
    let room = ui.available_width();
    let max = (room * 0.5).max(280.0);
    egui::Panel::right("live-side")
        .default_size(380.0_f32.min(max))
        .size_range(280.0_f32.min(max)..=max)
        .resizable(true)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.strong(tr!("Live: play together"));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if crate::named(ui.small_button(crate::icons::X), tr!("Close"))
                        .on_hover_text(tr!("Close"))
                        .clicked()
                    {
                        app.live.open = false;
                    }
                });
            });
            ui.separator();
            egui::ScrollArea::vertical().show(ui, |ui| {
                action = body(app, ui, time);
            });
        });
    act(app, action, time);
}

fn act(app: &mut GigCraftApp, action: Option<&str>, time: f64) {
    match action {
        Some("host") => start_host(app),
        Some("join") => start_join(app),
        Some("stop") => stop(app, time),
        _ => {}
    }
}

/// Share a song with the band (song view, library): a rehearsal starts if
/// nothing runs; on stage it plays now.
pub(crate) fn share(app: &mut GigCraftApp, song: SongId, time: f64) {
    let name = tr!("Rehearsal").to_string();
    crate::perform::run_show(
        app,
        "perform.share",
        serde_json::json!({ "song": song.to_string(), "name": name }),
        time,
    );
    let title = app
        .live
        .rehearsal
        .as_ref()
        .or(app.perform.as_ref().map(|p| p.state()))
        .and_then(|s| s["current"]["title"].as_str().map(str::to_string));
    if let Some(t) = title {
        app.live
            .log
            .push(tr!("Shared with the band: {title}", title = t).to_string());
    }
}

/// The song the band is on right now, if a show or rehearsal runs.
pub(crate) fn shared_song(app: &GigCraftApp) -> Option<SongId> {
    let st = app
        .perform
        .as_ref()
        .map(|p| p.state())
        .or(app.live.rehearsal.as_ref())?;
    st["current"]["song"].as_str()?.parse().ok()
}

/// Leading: the songs shared in this session, a rehearsal you can keep.
fn rehearsal_section(app: &mut GigCraftApp, ui: &mut egui::Ui, time: f64) {
    enum Do {
        Goto(usize),
        Remove(usize),
        Stage,
        Save(String),
        End,
    }
    let state = app
        .perform
        .as_ref()
        .map(|p| p.state().clone())
        .or_else(|| app.live.rehearsal.clone());
    let on_stage = app.perform.is_some();
    let mut todo: Option<Do> = None;
    crate::theme::section(ui, tr!("Songs in this session"));
    match &state {
        None => {
            ui.small(tr!(
                "No setlist needed: open a song and press \"Share\" – the band jumps to it. Every song you share is added here."
            ));
        }
        Some(st) if st["rehearsal"] != true => {
            ui.small(tr!(
                "The band follows your setlist \"{name}\". \"Share\" on a song plays it now as a request.",
                name = st["name"].as_str().unwrap_or_default()
            ));
        }
        Some(st) => {
            let index = st["index"].as_u64().unwrap_or(0) as usize;
            let items = st["items"].as_array().cloned().unwrap_or_default();
            for (i, item) in items.iter().enumerate() {
                ui.horizontal(|ui| {
                    let mut text =
                        format!("{}. {}", i + 1, item["title"].as_str().unwrap_or_default());
                    if let Some(k) = item["key"].as_str() {
                        text.push_str(&format!("  ·  {k}"));
                    }
                    if ui
                        .selectable_label(i == index, text)
                        .on_hover_text(tr!("The band jumps to this song"))
                        .clicked()
                        && i != index
                    {
                        todo = Some(Do::Goto(i));
                    }
                    if crate::icons::icon_button(ui, crate::icons::X, tr!("Take it off the list"))
                        .clicked()
                    {
                        todo = Some(Do::Remove(i));
                    }
                });
            }
            ui.horizontal_wrapped(|ui| {
                if !on_stage
                    && crate::icons::button(ui, crate::icons::MICROPHONE_STAGE, tr!("On stage"))
                        .on_hover_text(tr!("Big stage view with parts, presets and backing tracks"))
                        .clicked()
                {
                    todo = Some(Do::Stage);
                }
                if crate::icons::button(ui, crate::icons::FLOPPY_DISK, tr!("Save as setlist…"))
                    .on_hover_text(tr!("Keep these songs in this order as a new setlist"))
                    .clicked()
                {
                    let date = gigcraft_store::format_date(
                        std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map_or(0, |d| d.as_secs()),
                    );
                    app.live.save_name = Some(tr!("Rehearsal {date}", date = date).to_string());
                }
                if crate::icons::button(ui, crate::icons::STOP, tr!("End rehearsal"))
                    .on_hover_text(tr!("The band waits for the next song or setlist"))
                    .clicked()
                {
                    todo = Some(Do::End);
                }
            });
            if let Some(mut name) = app.live.save_name.take() {
                let mut keep = true;
                ui.horizontal(|ui| {
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut name)
                            .desired_width(220.0)
                            .hint_text(tr!("Setlist name")),
                    );
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if (crate::icons::button(ui, crate::icons::CHECK, tr!("Save")).clicked()
                        || enter)
                        && !name.trim().is_empty()
                    {
                        todo = Some(Do::Save(name.trim().to_string()));
                    }
                    if crate::icons::icon_button(ui, crate::icons::X, tr!("Cancel")).clicked() {
                        keep = false;
                    }
                });
                if keep {
                    app.live.save_name = Some(name);
                }
            }
        }
    }
    match todo {
        Some(Do::Goto(i)) => {
            crate::perform::run_show(app, "perform.goto", serde_json::json!({ "index": i }), time)
        }
        Some(Do::Remove(i)) => crate::perform::run_show(
            app,
            "perform.remove",
            serde_json::json!({ "index": i }),
            time,
        ),
        Some(Do::Stage) => crate::perform::enter(app),
        Some(Do::Save(name)) => {
            if app
                .run("setlist.from_show", serde_json::json!({ "name": name }))
                .is_some()
            {
                app.live.save_name = None;
                app.live
                    .log
                    .push(tr!("Saved as setlist: {name}", name = name).to_string());
            }
        }
        Some(Do::End) => {
            crate::perform::run_show(app, "perform.stop", Value::Null, time);
        }
        None => {}
    }
}

/// Float, dock or own window.
fn place_buttons(app: &mut GigCraftApp, ui: &mut egui::Ui) {
    ui.horizontal_wrapped(|ui| {
        ui.small(tr!("Show as"));
        for (place, icon, label, hint) in [
            (
                Place::Float,
                crate::icons::BROWSER,
                tr!("Window"),
                tr!("A window inside GigCraft"),
            ),
            (
                Place::Side,
                crate::icons::SIDEBAR_SIMPLE,
                tr!("Side panel"),
                tr!("Docked at the right edge, next to your song or setlist"),
            ),
            (
                Place::Apart,
                crate::icons::ARROW_SQUARE_OUT,
                tr!("Own window"),
                tr!("A window of its own: put it anywhere, also on another screen"),
            ),
        ] {
            if crate::named(
                ui.selectable_label(app.live.place == place, crate::icons::with(icon, label)),
                label,
            )
            .on_hover_text(hint)
            .clicked()
            {
                app.live.place = place;
            }
        }
    });
    ui.separator();
}

/// What the Live panel shows; returns the button pressed ("host", "join", "stop").
fn body(app: &mut GigCraftApp, ui: &mut egui::Ui, time: f64) -> Option<&'static str> {
    let mut action: Option<&'static str> = None;
    place_buttons(app, ui);
    if app.hooks.live.is_none() {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            tr!("Live sessions need the desktop app."),
        );
        return None;
    }
    egui::Grid::new("live-me").num_columns(2).show(ui, |ui| {
        let w = (ui.available_width() - 110.0).clamp(120.0, 280.0);
        ui.label(tr!("Your name"));
        ui.add(egui::TextEdit::singleline(&mut app.live.name).desired_width(w));
        ui.end_row();
        ui.label(tr!("Instrument"));
        ui.add(egui::TextEdit::singleline(&mut app.live.instrument).desired_width(w));
        ui.end_row();
    });
    ui.separator();
    match &app.live.mode {
        Mode::Off => {
            crate::theme::section(ui, tr!("Lead the band"));
            ui.label(tr!("Band members follow your setlist on their phones, tablets or computers – on the same Wi-Fi, no app needed."));
            if crate::named(
                ui.add(crate::theme::primary(&crate::icons::with(
                    crate::icons::BROADCAST,
                    tr!("Start live session"),
                ))),
                tr!("Start live session"),
            )
            .on_hover_text(tr!(
                "Serve the band viewer on this network and show its address and QR code"
            ))
            .clicked()
            {
                action = Some("host");
            }
            ui.add_space(8.0);
            crate::theme::section(ui, tr!("Follow a leader"));
            let found = app
                .hooks
                .live
                .as_mut()
                .map(|io| io.browse())
                .unwrap_or_default();
            if found.is_empty() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.small(tr!("Looking for leaders on this network…"));
                });
            }
            for (name, address) in &found {
                ui.horizontal(|ui| {
                    let p = crate::theme::pal(ui);
                    crate::theme::led(ui, p.ok, name);
                    ui.label(egui::RichText::new(name).strong());
                    ui.small(address);
                    if crate::named(
                        ui.add(crate::theme::primary(&crate::icons::with(
                            crate::icons::USERS_THREE,
                            tr!("Join"),
                        ))),
                        tr!("Join"),
                    )
                    .on_hover_text(tr!("Follow this leader"))
                    .clicked()
                    {
                        app.live.address = address.clone();
                        action = Some("join");
                    }
                });
            }
            ui.small(tr!("Or enter the address the leader's screen shows:"));
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut app.live.address)
                        .hint_text("192.168.1.20:8787")
                        .desired_width(220.0),
                );
                if crate::icons::button(ui, crate::icons::USERS_THREE, tr!("Join"))
                    .on_hover_text(tr!("Follow the leader at this address"))
                    .clicked()
                {
                    action = Some("join");
                }
            });
            ui.small(tr!("You see the leader's song with your own chart and key, and your own presets are sent for your devices."));
        }
        Mode::Leading { leader, urls, .. } => {
            let first = urls.first().cloned();
            // Smaller in a docked panel.
            let narrow = ui.available_width() < 460.0;
            // Very narrow (a docked panel): the code above the addresses.
            let layout = if ui.available_width() < 400.0 {
                egui::Layout::top_down(egui::Align::Min)
            } else {
                egui::Layout::left_to_right(egui::Align::Min)
            };
            ui.with_layout(layout, |ui| {
                if let Some(url) = &first
                    && let Some(q) = app.hooks.live.as_ref().and_then(|io| io.qr(url))
                {
                    qr_image(ui, &q, if narrow { 120.0 } else { 180.0 });
                }
                ui.vertical(|ui| {
                    ui.label(tr!("Band members open this address on the same Wi-Fi:"));
                    for url in urls {
                        ui.label(egui::RichText::new(url).monospace().size(if narrow {
                            13.0
                        } else {
                            18.0
                        }));
                    }
                    if urls.is_empty() {
                        ui.colored_label(
                            ui.visuals().warn_fg_color,
                            tr!("No network found. Connect to a Wi-Fi or a router."),
                        );
                    }
                    ui.add_space(6.0);
                    ui.label(tr!(
                        "Other GigCraft apps: Live…, then Join with this address."
                    ));
                });
            });
            ui.separator();
            let members = leader.members();
            ui.strong(trn!(members.len(), "{n} band member", "{n} band members"));
            for m in &members {
                ui.horizontal(|ui| {
                    ui.label(member_label(m));
                    let p = crate::theme::pal(ui);
                    if m.ready {
                        crate::theme::led(ui, p.ok, tr!("ready"));
                        ui.colored_label(p.ok, tr!("ready"));
                    } else {
                        crate::theme::led(ui, p.dim, tr!("not ready"));
                    }
                });
            }
            ui.separator();
            if crate::icons::button(ui, crate::icons::STOP, tr!("End live session"))
                .on_hover_text(tr!("Tell everyone the session is over and stop serving"))
                .clicked()
            {
                action = Some("stop");
            }
        }
        Mode::Following {
            address, status, ..
        } => {
            ui.label(tr!("Following {address}", address = address));
            ui.label(status.as_str());
            if crate::icons::button(ui, crate::icons::SIGN_OUT, tr!("Leave"))
                .on_hover_text(tr!("Stop following the leader"))
                .clicked()
            {
                action = Some("stop");
            }
        }
    }
    if matches!(app.live.mode, Mode::Leading { .. }) {
        ui.separator();
        crate::suggest_ui::leader_section(app, ui);
        rehearsal_section(app, ui, time);
    }
    if !matches!(app.live.mode, Mode::Off) {
        ui.separator();
        crate::theme::section(ui, tr!("Cues"));
        cue_buttons(app, ui, time);
    }
    egui::CollapsingHeader::new(tr!("Log")).show(ui, |ui| {
        for line in &app.live.log {
            ui.small(line);
        }
    });
    action
}

/// The latest cue, big, for eight seconds.
pub(crate) fn cue_banner(live: &mut LiveUi, ui: &mut egui::Ui, time: f64, size: f32) {
    let Some((cue, at)) = live.banner.clone() else {
        return;
    };
    if time - at > 8.0 {
        live.banner = None;
        return;
    }
    let fill = egui::Color32::from_rgb(255, 181, 71);
    let r = egui::Frame::new()
        .fill(fill)
        .corner_radius(8.0)
        .inner_margin(10.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                egui::RichText::new(format!("{}: {}", cue.from, cue.text))
                    .size(size * 1.1)
                    .strong()
                    .color(egui::Color32::BLACK),
            );
        })
        .response
        .interact(egui::Sense::click());
    if r.clicked() {
        live.banner = None;
    }
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(250));
}

/// The follower's stage view.
pub(crate) fn follow_view(app: &mut GigCraftApp, ui: &mut egui::Ui) {
    let time = ui.input(|i| i.time);
    let size = app.font_size * 1.25;
    let (snap, leader, connected, status, ready) = match &app.live.mode {
        Mode::Following {
            follower,
            connected,
            status,
            ..
        } => (
            follower.snapshot().cloned(),
            follower.leader().to_string(),
            *connected,
            status.clone(),
            follower.ready(),
        ),
        _ => return,
    };
    let mut leave = false;
    let mut toggle_ready = false;
    egui::Panel::top("follow-top").show(ui, |ui| {
        ui.horizontal(|ui| {
            let p = crate::theme::pal(ui);
            crate::theme::led(ui, if connected { p.ok } else { p.bad }, &status);
            if let Some(s) = &snap {
                ui.label(egui::RichText::new(&s.setlist_name).strong());
                crate::theme::readout(
                    ui,
                    tr!("Song"),
                    &format!("{}/{}", s.index + 1, s.count),
                    15.0,
                );
            }
            if !leader.is_empty() {
                ui.label(tr!("Leader: {name}", name = leader));
            }
            if !connected {
                ui.label(status.as_str());
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if crate::icons::button(ui, crate::icons::SIGN_OUT, tr!("Leave"))
                    .on_hover_text(tr!("Stop following the leader"))
                    .clicked()
                {
                    leave = true;
                }
            });
        });
    });
    egui::Panel::bottom("follow-bottom").show(ui, |ui| {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let pal = crate::theme::palette(true);
            let button = if ready {
                egui::Button::new(egui::RichText::new(tr!("Ready")).size(size))
                    .stroke(egui::Stroke::new(2.0, pal.ok))
            } else {
                egui::Button::new(
                    egui::RichText::new(tr!("Ready"))
                        .size(size)
                        .color(pal.on_accent),
                )
                .fill(pal.accent)
            };
            if ready {
                crate::theme::led(ui, pal.ok, tr!("ready"));
            }
            if ui
                .add(button.min_size(egui::vec2(160.0, size * 2.0)))
                .on_hover_text(tr!("Tell the band you are ready for this song"))
                .clicked()
            {
                toggle_ready = true;
            }
            ui.separator();
            let next = snap.as_ref().and_then(|s| s.next.as_ref());
            let text = match next {
                Some(Slot::Song(n)) => tr!(
                    "Up next: {title}",
                    title = format!(
                        "{}{}",
                        n.title,
                        n.key
                            .as_ref()
                            .map(|k| format!("  [{k}]"))
                            .unwrap_or_default()
                    )
                ),
                Some(Slot::Break { minutes, .. }) => {
                    tr!("Up next: break {minutes} min", minutes = minutes)
                }
                Some(Slot::Missing) => tr!("Up next: (missing song)").into(),
                None if snap.as_ref().is_some_and(|s| s.rehearsal) => {
                    tr!("Rehearsal: the leader picks the next song").into()
                }
                None => tr!("Last song").into(),
            };
            ui.label(egui::RichText::new(text).size(size * 0.8));
        });
        ui.add_space(4.0);
        cue_buttons(app, ui, time);
        ui.horizontal(|ui| {
            mark_buttons(app, ui, time);
            ui.separator();
            let mut follow = !app.live.own_scrolling;
            if ui
                .checkbox(&mut follow, tr!("Scroll with the leader"))
                .on_hover_text(tr!(
                    "Your chart moves to where the leader's chart is; off: scroll yourself"
                ))
                .changed()
            {
                app.live.own_scrolling = !follow;
            }
        });
        ui.add_space(6.0);
    });
    let mut shown = None;
    let mut note_action = None;
    let mut chord_click = None;
    egui::CentralPanel::default().show(ui, |ui| {
        cue_banner(&mut app.live, ui, time, size);
        let Some(s) = &snap else {
            ui.vertical_centered(|ui| {
                ui.add_space(60.0);
                ui.label(egui::RichText::new(tr!("Waiting for the show to start…")).size(size));
            });
            return;
        };
        match &s.current {
            Some(Slot::Song(song)) => {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(&song.title).size(size * 1.6).strong());
                    ui.add_space(8.0);
                    if let Some(k) = &song.key {
                        crate::theme::readout(ui, tr!("Key"), k, size * 0.8);
                    }
                    if let Some(t) = song.tempo_bpm {
                        crate::theme::readout(ui, "BPM", &format!("{t:.0}"), size * 0.8);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        crate::suggest_ui::follower_button(app, ui, song);
                    });
                });
                if song.part_names.len() > 1 {
                    ui.horizontal_wrapped(|ui| {
                        for (i, name) in song.part_names.iter().enumerate() {
                            let _ = ui.selectable_label(
                                i == s.part,
                                egui::RichText::new(name).size(size * 0.8),
                            );
                        }
                    });
                }
                if !song.gig_notes.is_empty() {
                    ui.label(
                        egui::RichText::new(&song.gig_notes)
                            .size(size)
                            .color(ui.visuals().warn_fg_color),
                    );
                }
                ui.separator();
                // Own chart if this library has the song, else the leader's.
                let own = app.engine.as_ref().and_then(|e| {
                    let lib = e.library();
                    let stored = lib.song(song.song)?;
                    let semis = match (stored.key.as_deref(), song.key.as_deref()) {
                        (Some(from), Some(to)) => {
                            gigcraft_chordpro::semitones_between(from, to).unwrap_or(0)
                        }
                        _ => 0,
                    };
                    Some(app.chart_cache.get(lib, song.song, semis))
                });
                let parsed = own.or_else(|| {
                    song.chart_source.as_deref().map(|src| {
                        let mut p = gigcraft_chordpro::parse(src, song.semitones);
                        if app.simple_chords {
                            gigcraft_chordpro::simplify_chart(&mut p.chart);
                        }
                        p
                    })
                });
                let mut area = egui::ScrollArea::vertical().auto_shrink(false);
                if let Some(o) = scroll_target(app, song.song) {
                    area = area.vertical_scroll_offset(o);
                }
                let live_notes = band_notes(app, song.song);
                let opts = chart_view::Options {
                    highlight: None,
                    lyrics_only: false,
                    mark: band_mark(app, song.song),
                    notes: parsed
                        .as_ref()
                        .map(|p| crate::notes_ui::shown(app, song.song, &p.chart, &live_notes))
                        .unwrap_or_default(),
                    can_note: true,
                    chord_click: true,
                };
                let out = area.show(ui, |ui| match parsed {
                    Some(p) => chart_view::show_full(ui, &p.chart, size, opts),
                    None => {
                        ui.label(tr!("No chart yet."));
                        chart_view::Shown::default()
                    }
                });
                note_action = out.inner.action.map(|a| (song.song, a));
                chord_click = out.inner.chord.clone().map(|c| (song.song, c));
                shown = Some((
                    song.song,
                    out.inner.tops,
                    out.content_size.y,
                    out.state.clamped_offset().y,
                ));
            }
            Some(Slot::Break { label, minutes }) => {
                ui.vertical_centered(|ui| {
                    ui.add_space(60.0);
                    let label = if label.is_empty() {
                        tr!("Break")
                    } else {
                        label
                    };
                    ui.label(egui::RichText::new(label).size(size * 2.0).strong());
                    ui.label(
                        egui::RichText::new(tr!("{minutes} min", minutes = minutes))
                            .size(size * 1.5),
                    );
                });
            }
            Some(Slot::Missing) => {
                ui.label(
                    egui::RichText::new(tr!("This song is no longer in the library.")).size(size),
                );
            }
            None => {
                ui.label(egui::RichText::new(tr!("This setlist is empty.")).size(size));
            }
        }
    });
    if let Some((song, tops, content, offset)) = shown {
        chart_shown(app, song, &tops, content, offset, time);
    }
    if let Some((song, chord)) = chord_click {
        crate::chord_ui::open_for_song(app, song, chord);
    }
    if let Some((song, action)) = note_action {
        crate::notes_ui::handle(app, song, Some(action));
    }
    if toggle_ready {
        let msg = match &mut app.live.mode {
            Mode::Following { follower, .. } => {
                let now = follower.ready();
                Some(follower.set_ready(!now))
            }
            _ => None,
        };
        if let (Some(msg), Some(io)) = (msg, app.hooks.live.as_mut()) {
            io.send_to_leader(msg);
        }
    }
    crate::suggest_ui::draft_window(app, ui.ctx());
    if leave {
        stop(app, time);
        app.live.mode = Mode::Off;
        app.live.draft = None;
    }
}

/// Settings kept between runs.
pub(crate) fn load(app: &mut GigCraftApp, storage: &dyn eframe::Storage) {
    if let Some(v) = storage.get_string(NAME_KEY) {
        app.live.name = v;
    }
    if let Some(v) = storage.get_string(INSTRUMENT_KEY) {
        app.live.instrument = v;
    }
    if let Some(v) = storage.get_string(ADDRESS_KEY) {
        app.live.address = v;
    }
    if let Some(list) = storage
        .get_string(CUES_KEY)
        .and_then(|s| serde_json::from_str::<Vec<String>>(&s).ok())
    {
        app.live.cues = Some(gigcraft_live::cue_templates(&list));
    }
    app.live.share_cues = storage.get_string(SHARE_CUES_KEY).as_deref() == Some("on");
    if let Some(v) = storage.get_string(PLACE_KEY) {
        app.live.place = Place::parse(&v);
    }
}

pub(crate) fn save(app: &GigCraftApp, storage: &mut dyn eframe::Storage) {
    storage.set_string(NAME_KEY, app.live.name.clone());
    storage.set_string(INSTRUMENT_KEY, app.live.instrument.clone());
    storage.set_string(ADDRESS_KEY, app.live.address.clone());
    match &app.live.cues {
        Some(list) => storage.set_string(
            CUES_KEY,
            serde_json::to_string(&gigcraft_live::cue_templates(list)).unwrap_or_default(),
        ),
        None => storage.set_string(CUES_KEY, String::new()),
    }
    storage.set_string(
        SHARE_CUES_KEY,
        if app.live.share_cues { "on" } else { "off" }.into(),
    );
    storage.set_string(PLACE_KEY, app.live.place.store().into());
}

const NAME_KEY: &str = "gigcraft.live_name";
const INSTRUMENT_KEY: &str = "gigcraft.live_instrument";
const ADDRESS_KEY: &str = "gigcraft.live_address";
const CUES_KEY: &str = "gigcraft.live_cues";
const SHARE_CUES_KEY: &str = "gigcraft.live_share_cues";
const PLACE_KEY: &str = "gigcraft.live_place";
