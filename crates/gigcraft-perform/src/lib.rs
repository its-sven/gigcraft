//! Perform mode: what is on stage right now.
//!
//! A [`Show`] is a setlist flattened into a running order of songs and
//! breaks, with a position (item and song part). Stage [`Action`]s move the
//! position and return [`Effect`]s for the UI and the MIDI layer to carry out
//! (send this part's presets, turn a page, stop everything). Nothing here does
//! I/O and nothing depends on time, so the same logic drives every platform
//! and can be tested completely.
//!
//! [`Keymap`] maps keys (computer keyboards, Bluetooth page turners) with a
//! gesture (press, double press, hold) to actions.

mod keymap;

pub use keymap::{Binding, Gesture, Keymap};

use gigcraft_model::{Entry, Setlist, SetlistId, Song, SongId};
use serde::{Deserialize, Serialize};

/// Something the musician (or a pedal, MIDI message, remote) asks for on stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// Next part of the song; after the last part, the next song.
    Next,
    /// Previous part; before the first part, the previous song (at its last part).
    Previous,
    NextSong,
    PreviousSong,
    /// Scroll the chart forward by a page (UI).
    PageForward,
    PageBack,
    /// Send the current part's presets again.
    Resend,
    /// All notes off, stop audio (later), cancel pending preset changes.
    Panic,
    /// Leave perform mode.
    Exit,
    /// Start or stop the current song's backing tracks and click.
    Playback,
    /// Start or stop scrolling the chart by itself (UI).
    AutoScroll,
}

impl Action {
    pub const ALL: [Action; 11] = [
        Action::Next,
        Action::Previous,
        Action::NextSong,
        Action::PreviousSong,
        Action::PageForward,
        Action::PageBack,
        Action::Resend,
        Action::Panic,
        Action::Exit,
        Action::Playback,
        Action::AutoScroll,
    ];

    /// Human-readable name.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Action::Next => "Next",
            Action::Previous => "Previous",
            Action::NextSong => "Next song",
            Action::PreviousSong => "Previous song",
            Action::PageForward => "Page forward",
            Action::PageBack => "Page back",
            Action::Resend => "Send presets again",
            Action::Panic => "Panic",
            Action::Exit => "Exit perform mode",
            Action::Playback => "Play/stop backing tracks",
            Action::AutoScroll => "Start/stop auto-scroll",
        }
    }
}

/// What the platform should do after an action.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Effect {
    /// Show item `index` (a song or a break).
    Show {
        index: usize,
    },
    /// Send the MIDI actions of this song part.
    SendPart {
        song: SongId,
        part: usize,
    },
    /// A break starts: show a countdown.
    Break {
        minutes: u32,
    },
    PageForward,
    PageBack,
    Panic,
    Exit,
    /// Start or stop the backing tracks (the platform's audio engine).
    Playback,
    /// Start or stop auto-scroll (the platform's chart view).
    AutoScroll,
    /// Already at the start or end; nothing changed.
    Edge,
}

/// The part a section marker belongs to: same name ("Chorus"), or the
/// marker starts with the part's name and a separator ("Verse: 2" → "Verse").
#[must_use]
pub fn part_for_marker(part_names: &[String], marker: &str) -> Option<usize> {
    let m = marker.trim().to_lowercase();
    part_names
        .iter()
        .position(|p| p.trim().to_lowercase() == m)
        .or_else(|| {
            part_names.iter().position(|p| {
                let p = p.trim().to_lowercase();
                !p.is_empty()
                    && m.strip_prefix(&p)
                        .is_some_and(|rest| rest.starts_with(|c: char| !c.is_alphanumeric()))
            })
        })
}

/// One position in the running order.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Item {
    Song {
        song: SongId,
        title: String,
        artist: String,
        /// Key for this gig (override) or the song's key.
        key: Option<String>,
        tempo_bpm: Option<f64>,
        /// Note for this gig only.
        gig_notes: String,
        part_names: Vec<String>,
        optional: bool,
        set: usize,
        /// Number within the set, from 1 (0 for a song added during the show).
        number: usize,
        /// Added during the show (a request), not in the setlist.
        #[serde(default)]
        extra: bool,
    },
    Break {
        label: String,
        minutes: u32,
        set: usize,
    },
    /// A setlist entry whose song is no longer in the library.
    Missing { song: SongId, set: usize },
}

/// The running order of a setlist and the current position.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Show {
    pub setlist: SetlistId,
    pub name: String,
    pub set_names: Vec<String>,
    pub items: Vec<Item>,
    pub index: usize,
    pub part: usize,
    /// A rehearsal: no setlist behind it; songs are added as the leader
    /// shares them ([`Show::share`]).
    pub rehearsal: bool,
}

impl Show {
    /// An empty rehearsal called `name`; [`Show::share`] fills it.
    #[must_use]
    pub fn rehearsal(name: impl Into<String>) -> Self {
        Self {
            setlist: SetlistId::new(),
            name: name.into(),
            set_names: Vec::new(),
            items: Vec::new(),
            index: 0,
            part: 0,
            rehearsal: true,
        }
    }

    /// Share `song` with the band: a rehearsal goes to it, adding it at the
    /// end the first time; a setlist plays it now as a request.
    pub fn share(&mut self, song: &Song) -> Vec<Effect> {
        if !self.rehearsal {
            return match self.find(song.id) {
                Some(i) if i == self.index => self.goto(i, self.part),
                _ => self.insert(song, true),
            };
        }
        if let Some(i) = self.find(song.id) {
            return self.goto(i, if i == self.index { self.part } else { 0 });
        }
        let number = self.items.len() + 1;
        self.items.push(Item::Song {
            song: song.id,
            title: song.title.clone(),
            artist: song.artist.clone(),
            key: song.key.clone(),
            tempo_bpm: song.tempo_bpm,
            gig_notes: String::new(),
            part_names: song.parts.iter().map(|p| p.name.clone()).collect(),
            optional: false,
            set: 0,
            number,
            extra: false,
        });
        self.goto(self.items.len() - 1, 0)
    }

    /// Take item `index` out of a rehearsal; the current song stays on
    /// (removing it moves on to the one now in its place).
    pub fn remove(&mut self, index: usize) -> Vec<Effect> {
        if index >= self.items.len() {
            return Vec::new();
        }
        self.items.remove(index);
        self.renumber();
        if self.items.is_empty() {
            self.index = 0;
            self.part = 0;
            return vec![Effect::Edge];
        }
        if index < self.index {
            self.index -= 1;
            Vec::new()
        } else if index == self.index {
            let i = self.index.min(self.items.len() - 1);
            self.goto(i, 0)
        } else {
            Vec::new()
        }
    }

    /// Number a rehearsal's songs 1, 2, 3… in their order.
    fn renumber(&mut self) {
        let mut n = 0;
        for item in &mut self.items {
            if let Item::Song { number, .. } = item {
                n += 1;
                *number = n;
            }
        }
    }

    /// The show as a setlist called `name`: one set, songs with their gig
    /// key and notes, breaks as they are.
    #[must_use]
    pub fn to_setlist(&self, name: &str) -> Setlist {
        let mut list = Setlist::new(name);
        let mut set = gigcraft_model::Set {
            name: "Set 1".into(),
            entries: Vec::new(),
        };
        for item in &self.items {
            match item {
                Item::Song {
                    song,
                    key,
                    tempo_bpm,
                    gig_notes,
                    optional,
                    ..
                } => set.entries.push(Entry::Song(gigcraft_model::SongEntry {
                    song: *song,
                    key: key.clone(),
                    tempo_bpm: *tempo_bpm,
                    notes: gig_notes.clone(),
                    optional: *optional,
                })),
                Item::Break { label, minutes, .. } => set.entries.push(Entry::Break {
                    label: label.clone(),
                    minutes: *minutes,
                }),
                Item::Missing { song, .. } => {
                    set.entries.push(Entry::Song(gigcraft_model::SongEntry {
                        song: *song,
                        key: None,
                        tempo_bpm: None,
                        notes: String::new(),
                        optional: false,
                    }));
                }
            }
        }
        list.sets = vec![set];
        list
    }

    /// Flatten `setlist`, looking songs up with `song`. Starts at the first item.
    pub fn new<'a>(setlist: &Setlist, song: impl Fn(SongId) -> Option<&'a Song>) -> Self {
        let mut items = Vec::new();
        for (si, set) in setlist.sets.iter().enumerate() {
            let mut number = 0;
            for entry in &set.entries {
                match entry {
                    Entry::Song(e) => match song(e.song) {
                        Some(s) => {
                            number += 1;
                            items.push(Item::Song {
                                song: s.id,
                                title: s.title.clone(),
                                artist: s.artist.clone(),
                                key: e.key.clone().or_else(|| s.key.clone()),
                                tempo_bpm: e.tempo_bpm.or(s.tempo_bpm),
                                gig_notes: e.notes.clone(),
                                part_names: s.parts.iter().map(|p| p.name.clone()).collect(),
                                optional: e.optional,
                                set: si,
                                number,
                                extra: false,
                            });
                        }
                        None => items.push(Item::Missing {
                            song: e.song,
                            set: si,
                        }),
                    },
                    Entry::Break { label, minutes } => {
                        items.push(Item::Break {
                            label: label.clone(),
                            minutes: *minutes,
                            set: si,
                        });
                    }
                }
            }
        }
        Self {
            setlist: setlist.id,
            name: setlist.name.clone(),
            set_names: setlist.sets.iter().map(|s| s.name.clone()).collect(),
            items,
            index: 0,
            part: 0,
            rehearsal: false,
        }
    }

    #[must_use]
    pub fn current(&self) -> Option<&Item> {
        self.items.get(self.index)
    }

    /// The next item after the current one (for "up next" displays).
    #[must_use]
    pub fn up_next(&self) -> Option<&Item> {
        self.items.get(self.index + 1)
    }

    fn part_count(&self, index: usize) -> usize {
        match self.items.get(index) {
            Some(Item::Song { part_names, .. }) => part_names.len().max(1),
            _ => 1,
        }
    }

    /// Effects for arriving at the current position.
    fn arrive(&self) -> Vec<Effect> {
        let mut out = vec![Effect::Show { index: self.index }];
        match self.current() {
            Some(Item::Song { song, .. }) => out.push(Effect::SendPart {
                song: *song,
                part: self.part,
            }),
            Some(Item::Break { minutes, .. }) => out.push(Effect::Break { minutes: *minutes }),
            _ => {}
        }
        out
    }

    /// Effects for the start of the show (first item).
    #[must_use]
    pub fn start(&self) -> Vec<Effect> {
        if self.items.is_empty() {
            vec![Effect::Edge]
        } else {
            self.arrive()
        }
    }

    /// Jump to item `index`, part `part` (clamped).
    pub fn goto(&mut self, index: usize, part: usize) -> Vec<Effect> {
        if self.items.is_empty() {
            return vec![Effect::Edge];
        }
        self.index = index.min(self.items.len() - 1);
        self.part = part.min(self.part_count(self.index) - 1);
        self.arrive()
    }

    /// Apply a stage action.
    pub fn apply(&mut self, action: Action) -> Vec<Effect> {
        if self.items.is_empty() {
            return match action {
                Action::Panic => vec![Effect::Panic],
                Action::Exit => vec![Effect::Exit],
                Action::Playback => vec![Effect::Playback],
                Action::AutoScroll => vec![Effect::AutoScroll],
                _ => vec![Effect::Edge],
            };
        }
        match action {
            Action::Next => {
                if self.part + 1 < self.part_count(self.index) {
                    self.part += 1;
                    self.part_changed()
                } else {
                    self.apply(Action::NextSong)
                }
            }
            Action::Previous => {
                if self.part > 0 {
                    self.part -= 1;
                    self.part_changed()
                } else if self.index > 0 {
                    self.index -= 1;
                    self.part = self.part_count(self.index) - 1;
                    self.arrive()
                } else {
                    vec![Effect::Edge]
                }
            }
            Action::NextSong => {
                if self.index + 1 < self.items.len() {
                    self.index += 1;
                    self.part = 0;
                    self.arrive()
                } else {
                    vec![Effect::Edge]
                }
            }
            Action::PreviousSong => {
                if self.index > 0 {
                    self.index -= 1;
                    self.part = 0;
                    self.arrive()
                } else if self.part > 0 {
                    // First song: back to its start.
                    self.part = 0;
                    self.part_changed()
                } else {
                    vec![Effect::Edge]
                }
            }
            Action::PageForward => vec![Effect::PageForward],
            Action::PageBack => vec![Effect::PageBack],
            Action::Resend => self.part_changed(),
            Action::Panic => vec![Effect::Panic],
            Action::Exit => vec![Effect::Exit],
            Action::Playback => vec![Effect::Playback],
            Action::AutoScroll => vec![Effect::AutoScroll],
        }
    }

    fn part_changed(&self) -> Vec<Effect> {
        match self.current() {
            Some(Item::Song { song, .. }) => vec![Effect::SendPart {
                song: *song,
                part: self.part,
            }],
            _ => Vec::new(),
        }
    }

    /// A song that is not in the setlist (a request): put it right after the
    /// current item and, with `now`, go there; else it simply comes next.
    /// The setlist itself does not change.
    pub fn insert(&mut self, song: &Song, now: bool) -> Vec<Effect> {
        if self.rehearsal {
            // A rehearsal has no setlist to protect: "now" shares it, "next"
            // puts it right after the current song as a regular entry.
            if now || self.items.is_empty() || self.find(song.id).is_some() {
                return self.share(song);
            }
            let at = self.index + 1;
            self.items.insert(
                at,
                Item::Song {
                    song: song.id,
                    title: song.title.clone(),
                    artist: song.artist.clone(),
                    key: song.key.clone(),
                    tempo_bpm: song.tempo_bpm,
                    gig_notes: String::new(),
                    part_names: song.parts.iter().map(|p| p.name.clone()).collect(),
                    optional: false,
                    set: 0,
                    number: 0,
                    extra: false,
                },
            );
            self.renumber();
            return Vec::new();
        }
        let set = match self.current() {
            Some(Item::Song { set, .. } | Item::Break { set, .. } | Item::Missing { set, .. }) => {
                *set
            }
            None => 0,
        };
        let at = if self.items.is_empty() {
            0
        } else {
            self.index + 1
        };
        self.items.insert(
            at,
            Item::Song {
                song: song.id,
                title: song.title.clone(),
                artist: song.artist.clone(),
                key: song.key.clone(),
                tempo_bpm: song.tempo_bpm,
                gig_notes: String::new(),
                part_names: song.parts.iter().map(|p| p.name.clone()).collect(),
                optional: false,
                set,
                number: 0,
                extra: true,
            },
        );
        if now || self.items.len() == 1 {
            self.goto(at, 0)
        } else {
            // Stays where it is; only "up next" changed.
            Vec::new()
        }
    }

    /// Index of the item `song` first appears at, if any.
    #[must_use]
    pub fn find(&self, song: SongId) -> Option<usize> {
        self.items
            .iter()
            .position(|i| matches!(i, Item::Song { song: s, .. } if *s == song))
    }
}

#[cfg(test)]
mod tests;
