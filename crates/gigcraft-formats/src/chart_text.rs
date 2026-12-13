//! A chart as chords above lyrics, for text and print.
//!
//! Chord columns count characters (not pixels), so the result lines up in any
//! monospaced font: in a mail, a chat, a text file or the PDF export.

use crate::text::format_tempo;
use gigcraft_chordpro::{BlockKind, Chart, ChartLine};
use gigcraft_model::Song;

/// What a line of the printed chart is, for styling.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    /// A section heading ("Chorus", "Verse: 2").
    Heading,
    /// Chords, placed above the lyrics line that follows.
    Chords,
    Lyrics,
    /// A comment ("Solo over verse chords").
    Comment,
    Empty,
}

/// One printed line of a chart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextLine {
    pub kind: LineKind,
    pub text: String,
    /// A chords line kept on the same page as the lyrics below it.
    pub keep_with_next: bool,
}

impl TextLine {
    fn new(kind: LineKind, text: impl Into<String>) -> Self {
        Self {
            kind,
            text: text.into(),
            keep_with_next: false,
        }
    }
}

/// Key, tempo, time, capo and length of a song in one line ("G · 96 BPM · 4/4 · Capo 2").
#[must_use]
pub fn song_facts(song: &Song, key: Option<&str>) -> String {
    let mut facts = Vec::new();
    if let Some(k) = key.or(song.key.as_deref()) {
        facts.push(k.trim().to_string());
    }
    if let Some(t) = song.tempo_bpm {
        facts.push(format!("{} BPM", format_tempo(t)));
    }
    if let Some(t) = &song.time_signature {
        facts.push(t.trim().to_string());
    }
    if let Some(c) = song.capo.filter(|c| *c > 0) {
        facts.push(format!("Capo {c}"));
    }
    if let Some(d) = song.duration_secs {
        facts.push(gigcraft_model::format_duration(d));
    }
    facts.retain(|f| !f.is_empty());
    facts.join(" · ")
}

/// The chart's lines, chords above lyrics; lines longer than `width`
/// characters are broken between words (continuations indented by two).
#[must_use]
pub fn chart_lines(chart: &Chart, width: usize) -> Vec<TextLine> {
    let width = width.max(20);
    let mut out: Vec<TextLine> = Vec::new();
    for block in &chart.blocks {
        if !out.is_empty() && out.last().is_some_and(|l| l.kind != LineKind::Empty) {
            out.push(TextLine::new(LineKind::Empty, ""));
        }
        if let Some(label) = block
            .label
            .as_deref()
            .map(str::trim)
            .filter(|l| !l.is_empty())
        {
            let label = if block.kind == BlockKind::ChorusRecall {
                format!("({label})")
            } else {
                label.to_string()
            };
            out.push(TextLine::new(LineKind::Heading, label));
        }
        for line in &block.lines {
            match line {
                ChartLine::Empty => {
                    if out.last().is_some_and(|l| l.kind != LineKind::Empty) {
                        out.push(TextLine::new(LineKind::Empty, ""));
                    }
                }
                ChartLine::Comment { text, .. } => {
                    for part in wrap_plain(text.trim(), width) {
                        out.push(TextLine::new(LineKind::Comment, part));
                    }
                }
                ChartLine::Lyrics { segments } => {
                    let (chords, lyrics) = columns(segments);
                    out.extend(wrap_pair(&chords, &lyrics, width));
                }
            }
        }
    }
    while out.last().is_some_and(|l| l.kind == LineKind::Empty) {
        out.pop();
    }
    out
}

/// A song as text: title, artist, facts, then the chart (chords above lyrics).
#[must_use]
pub fn export_song_text(song: &Song, chart: &Chart, key: Option<&str>) -> String {
    let mut out = String::new();
    out.push_str(song.title.trim());
    out.push('\n');
    if !song.artist.trim().is_empty() {
        out.push_str(song.artist.trim());
        out.push('\n');
    }
    let facts = song_facts(song, key);
    if !facts.is_empty() {
        out.push_str(&facts);
        out.push('\n');
    }
    let lines = chart_lines(chart, usize::MAX / 4);
    if !lines.is_empty() {
        out.push('\n');
    }
    for l in lines {
        out.push_str(l.text.trim_end());
        out.push('\n');
    }
    out
}

/// One lyrics line as a chords line and a lyrics line of matching columns.
fn columns(segments: &[gigcraft_chordpro::Segment]) -> (Vec<char>, Vec<char>) {
    let mut chords: Vec<char> = Vec::new();
    let mut lyrics: Vec<char> = Vec::new();
    for seg in segments {
        if let Some(chord) = seg
            .chord
            .as_deref()
            .map(str::trim)
            .filter(|c| !c.is_empty())
        {
            // The chord starts where its syllable starts, after the previous chord.
            let gap = usize::from(!chords.is_empty());
            let at = lyrics.len().max(chords.len() + gap);
            if lyrics.len() < at {
                // Mid-word, keep the word together with a dash, else spaces.
                let mid_word = lyrics.last().is_some_and(|c| !c.is_whitespace())
                    && seg.text.chars().next().is_some_and(|c| !c.is_whitespace());
                let fill = if mid_word { '-' } else { ' ' };
                lyrics.resize(at, fill);
            }
            chords.resize(at, ' ');
            chords.extend(chord.chars());
        }
        lyrics.extend(seg.text.chars().filter(|c| *c != '\n' && *c != '\r'));
    }
    while lyrics.last().is_some_and(|c| c.is_whitespace()) {
        lyrics.pop();
    }
    (chords, lyrics)
}

/// Break a chords/lyrics pair into lines of at most `width` characters.
fn wrap_pair(chords: &[char], lyrics: &[char], width: usize) -> Vec<TextLine> {
    let mut out = Vec::new();
    let (mut c, mut l): (&[char], &[char]) = (chords, lyrics);
    let mut first = true;
    loop {
        let indent = if first { 0 } else { 2 };
        let room = width - indent;
        let len = c.len().max(l.len());
        let cut = if len <= room {
            len
        } else {
            // The last space in the lyrics where no chord is cut in half.
            (1..=room)
                .rev()
                .find(|&i| {
                    l.get(i).is_none_or(|ch| *ch == ' ') && c.get(i).is_none_or(|ch| *ch == ' ')
                })
                .unwrap_or(room)
        };
        let take = |s: &[char]| -> String {
            let end = cut.min(s.len());
            let pad: String = " ".repeat(indent);
            format!("{pad}{}", s[..end].iter().collect::<String>())
                .trim_end()
                .to_string()
        };
        let chord_text = take(c);
        let lyric_text = take(l);
        let has_chords = !chord_text.trim().is_empty();
        let has_lyrics = !lyric_text.trim().is_empty();
        if has_chords {
            out.push(TextLine {
                kind: LineKind::Chords,
                text: chord_text,
                keep_with_next: has_lyrics,
            });
        }
        if has_lyrics || !has_chords {
            out.push(TextLine::new(LineKind::Lyrics, lyric_text));
        }
        // Skip the spaces at the break, alike in both lines.
        let skip = |s: &[char]| -> usize {
            let mut i = cut;
            while s.get(i) == Some(&' ') {
                i += 1;
            }
            i
        };
        let next = match (c.len() > cut, l.len() > cut) {
            (true, true) => skip(c).min(skip(l)),
            (true, false) => skip(c),
            (false, true) => skip(l),
            (false, false) => cut,
        };
        c = &c[next.min(c.len())..];
        l = &l[next.min(l.len())..];
        if c.is_empty() && l.is_empty() {
            break;
        }
        first = false;
    }
    out
}

/// Plain text broken between words into lines of at most `width` characters.
pub(crate) fn wrap_plain(text: &str, width: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let n = line.chars().count();
        if n > 0 && n + 1 + word.chars().count() > width {
            out.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() || out.is_empty() {
        out.push(line);
    }
    out
}
