//! Notes at a place in a chart ("watch the break", "capo off here").

use serde::{Deserialize, Serialize};

/// Who sees a note kept with the song.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoteScope {
    /// Everyone using this library (all my devices).
    #[default]
    Mine,
    /// The band: also sent to everyone in a live session.
    Band,
}

/// A note at one line of the chart. Notes only for one device are the same
/// record, kept by the app outside the library.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChartNote {
    /// Unique within the song.
    pub id: String,
    /// Chart block (section), from 0.
    pub block: usize,
    /// Line in that block, from 0.
    pub line: usize,
    /// The line's words when the note was set, to find the line again after
    /// the chart was edited.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub line_text: String,
    pub text: String,
    /// Who wrote it (band notes).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub author: String,
    #[serde(default)]
    pub scope: NoteScope,
}

impl ChartNote {
    /// A new note with a fresh id.
    #[must_use]
    pub fn new(block: usize, line: usize, text: impl Into<String>, scope: NoteScope) -> Self {
        Self {
            id: uuid::Uuid::new_v4().simple().to_string()[..12].to_string(),
            block,
            line,
            line_text: String::new(),
            text: text.into(),
            author: String::new(),
            scope,
        }
    }
}

/// Longest note, in characters.
pub const MAX_NOTE_CHARS: usize = 500;
