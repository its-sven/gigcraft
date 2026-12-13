//! ChordPro charts as a simple display model.
//!
//! Parsing is done by ChordSketch (`chordsketch-chordpro`, MIT). This crate
//! turns its AST into what a stage UI needs: blocks (verse, chorus…) of lines,
//! each line a list of chord/lyric segments. It keeps the ChordSketch API out
//! of the rest of GigCraft, so the parser can be replaced without touching UIs.
//!
//! Nothing here runs external programs: ChordSketch's ABC/Lilypond helpers are
//! never called, notation blocks are shown as plain text.

pub mod diagram;
pub mod theory;

use chordsketch_chordpro as cs;
use chordsketch_chordpro::ast::{CommentStyle, DirectiveKind, Line};
use serde::Serialize;

/// Largest chart accepted (1 MiB). Larger input yields an empty chart and a warning.
pub const MAX_SOURCE_BYTES: usize = 1 << 20;

/// A chart ready to display.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct Chart {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub key: Option<String>,
    pub tempo: Option<String>,
    pub time: Option<String>,
    pub capo: Option<String>,
    pub duration: Option<String>,
    pub blocks: Vec<Block>,
}

/// A run of lines: a section (verse, chorus…) or the lines between sections.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Block {
    pub kind: BlockKind,
    /// Heading to show ("Chorus", "Verse: 2"), if any.
    pub label: Option<String>,
    pub lines: Vec<ChartLine>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BlockKind {
    Plain,
    Verse,
    Chorus,
    Bridge,
    Tab,
    Grid,
    /// `{chorus}`: repeat the chorus here.
    ChorusRecall,
    Other,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ChartLine {
    Lyrics { segments: Vec<Segment> },
    Comment { text: String, emphasis: bool },
    Empty,
}

/// A chord (shown above) and the lyric text that follows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Segment {
    pub chord: Option<String>,
    pub text: String,
}

/// The result of parsing: always a chart, plus warnings for what was skipped.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Parsed {
    pub chart: Chart,
    pub warnings: Vec<String>,
}

/// Parse ChordPro leniently, transposing chords by `semitones` (−11…11).
#[must_use]
pub fn parse(source: &str, semitones: i8) -> Parsed {
    if source.len() > MAX_SOURCE_BYTES {
        return Parsed {
            chart: Chart::default(),
            warnings: vec![format!(
                "chart is larger than {MAX_SOURCE_BYTES} bytes; not shown"
            )],
        };
    }
    let result = cs::parse_lenient(source);
    let warnings = result.errors.iter().map(ToString::to_string).collect();
    let song = if semitones % 12 == 0 {
        result.song
    } else {
        cs::transpose::transpose(&result.song, semitones.clamp(-11, 11))
    };
    let mut chart = to_chart(&song);
    // The key as it sounds now.
    if semitones % 12 != 0 {
        chart.key = chart.key.as_deref().map(|k| transposed_key(k, semitones));
    }
    Parsed { chart, warnings }
}

/// A key moved by `semitones`, in the usual spelling (Eb rather than D#).
fn transposed_key(key: &str, semitones: i8) -> String {
    cs::transpose::canonical_transposed_key(Some(key), semitones.clamp(-11, 11))
        // "Eb major" / "C minor" → "Eb" / "Cm".
        .and_then(|c| {
            let mut words = c.split_whitespace();
            let root = words.next()?.to_string();
            if words.next() != Some("minor") {
                return Some(root);
            }
            // Minor keys musicians write with sharps: F#m, C#m, G#m.
            let root = match root.as_str() {
                "Gb" => "F#".to_string(),
                "Db" => "C#".to_string(),
                "Ab" => "G#".to_string(),
                _ => root,
            };
            Some(root + "m")
        })
        .unwrap_or_else(|| transpose_chord_name(key, semitones, None))
}

/// Song metadata declared by a chart's directives, as written.
///
/// Values keep the source order; `keys`, `tempos` and `times` list every
/// declaration (a song may change key), so the first one is the song's start.
/// Aliases are resolved by ChordSketch (`{t}`, `{st}`, `{meta: artist …}`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct Metadata {
    pub title: Option<String>,
    pub subtitles: Vec<String>,
    pub artists: Vec<String>,
    pub keys: Vec<String>,
    pub tempos: Vec<String>,
    pub times: Vec<String>,
    pub capo: Option<String>,
    pub duration: Option<String>,
    pub tags: Vec<String>,
}

/// Read the metadata directives of a ChordPro chart (title, artist, key…).
///
/// Lenient like [`parse`]; input larger than [`MAX_SOURCE_BYTES`] yields empty metadata.
#[must_use]
pub fn metadata(source: &str) -> Metadata {
    if source.len() > MAX_SOURCE_BYTES {
        return Metadata::default();
    }
    let m = cs::parse_lenient(source).song.metadata;
    let clean = |v: Vec<String>| -> Vec<String> {
        v.into_iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    };
    let one = |v: Option<String>| v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    Metadata {
        title: one(m.title),
        subtitles: clean(m.subtitles),
        artists: clean(m.artists),
        keys: clean(m.keys),
        tempos: clean(m.tempos),
        times: clean(m.times),
        capo: one(m.capo),
        duration: one(m.duration),
        tags: clean(m.tags),
    }
}

fn kind_of(k: &DirectiveKind) -> BlockKind {
    match k {
        DirectiveKind::StartOfVerse => BlockKind::Verse,
        DirectiveKind::StartOfChorus => BlockKind::Chorus,
        DirectiveKind::StartOfBridge => BlockKind::Bridge,
        DirectiveKind::StartOfTab => BlockKind::Tab,
        DirectiveKind::StartOfGrid => BlockKind::Grid,
        _ => BlockKind::Other,
    }
}

fn to_chart(song: &cs::ast::Song) -> Chart {
    let m = &song.metadata;
    let mut chart = Chart {
        title: m.title.clone(),
        artist: (!m.artists.is_empty()).then(|| m.artists.join(", ")),
        key: m.key.clone(),
        tempo: m.tempo.clone(),
        time: m.time.clone(),
        capo: m.capo.clone(),
        duration: m.duration.clone(),
        blocks: Vec::new(),
    };
    let mut current = Block {
        kind: BlockKind::Plain,
        label: None,
        lines: Vec::new(),
    };
    let flush = |chart: &mut Chart, block: &mut Block, next: Block| {
        let done = std::mem::replace(block, next);
        if !done.lines.iter().all(|l| *l == ChartLine::Empty) || done.label.is_some() {
            chart.blocks.push(done);
        }
    };
    for line in &song.lines {
        match line {
            Line::Lyrics(l) => current.lines.push(ChartLine::Lyrics {
                segments: l
                    .segments
                    .iter()
                    .map(|s| Segment {
                        chord: s
                            .chord
                            .as_ref()
                            .map(|c| c.display.clone().unwrap_or_else(|| c.name.clone())),
                        text: s.text.clone(),
                    })
                    .collect(),
            }),
            Line::Comment(style, text) => current.lines.push(ChartLine::Comment {
                text: text.clone(),
                emphasis: !matches!(style, CommentStyle::Normal),
            }),
            Line::Empty => current.lines.push(ChartLine::Empty),
            Line::Directive(d) if d.is_section_start() => {
                let label = d.section_heading().map(|h| match h.value {
                    Some(v) if !v.is_empty() => format!("{}: {v}", h.label),
                    _ => h.label.into_owned(),
                });
                let next = Block {
                    kind: kind_of(&d.kind),
                    label,
                    lines: Vec::new(),
                };
                flush(&mut chart, &mut current, next);
            }
            Line::Directive(d) if d.is_section_end() => {
                let next = Block {
                    kind: BlockKind::Plain,
                    label: None,
                    lines: Vec::new(),
                };
                flush(&mut chart, &mut current, next);
            }
            Line::Directive(d) if d.kind == DirectiveKind::Chorus => {
                let label = Some(
                    d.value
                        .clone()
                        .filter(|v| !v.is_empty())
                        .unwrap_or_else(|| "Chorus".into()),
                );
                let recall = Block {
                    kind: BlockKind::ChorusRecall,
                    label,
                    lines: Vec::new(),
                };
                flush(&mut chart, &mut current, recall);
                let next = Block {
                    kind: BlockKind::Plain,
                    label: None,
                    lines: Vec::new(),
                };
                flush(&mut chart, &mut current, next);
            }
            Line::Directive(_) => {}
        }
    }
    flush(
        &mut chart,
        &mut current,
        Block {
            kind: BlockKind::Plain,
            label: None,
            lines: Vec::new(),
        },
    );
    chart
}

/// Pitch class (0–11) of a key or chord root such as "G", "F#m", "Bb", "Hm" (German H = B).
#[must_use]
pub fn pitch_class(key: &str) -> Option<i8> {
    let mut chars = key.trim().chars();
    let base: i8 = match chars.next()?.to_ascii_uppercase() {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' | 'H' => 11,
        _ => return None,
    };
    let shift = match chars.next() {
        Some('#' | '♯') => 1,
        Some('b' | '♭') => -1,
        _ => 0,
    };
    Some((base + shift).rem_euclid(12))
}

/// Semitones (−5…6) to transpose a chart written in `from` so it sounds in `to`.
#[must_use]
pub fn semitones_between(from: &str, to: &str) -> Option<i8> {
    let d = (pitch_class(to)? - pitch_class(from)?).rem_euclid(12);
    Some(if d > 6 { d - 12 } else { d })
}

impl ChartLine {
    /// Chord line and lyric line as aligned monospace text (for plain views and tests).
    #[must_use]
    pub fn to_two_lines(&self) -> (String, String) {
        match self {
            ChartLine::Lyrics { segments } => {
                let (mut chords, mut lyrics) = (String::new(), String::new());
                for seg in segments {
                    let start = lyrics.chars().count().max(chords.chars().count());
                    pad(&mut chords, start);
                    pad(&mut lyrics, start);
                    if let Some(c) = &seg.chord {
                        chords.push_str(c);
                        chords.push(' ');
                    }
                    lyrics.push_str(&seg.text);
                }
                (chords.trim_end().to_string(), lyrics.trim_end().to_string())
            }
            ChartLine::Comment { text, .. } => (String::new(), text.clone()),
            ChartLine::Empty => (String::new(), String::new()),
        }
    }
}

fn pad(s: &mut String, width: usize) {
    let n = s.chars().count();
    if n < width {
        s.extend(std::iter::repeat_n(' ', width - n));
    }
}

/// The words of a chart line (lyrics without chords, or a comment's text).
#[must_use]
pub fn line_words(line: &ChartLine) -> String {
    match line {
        ChartLine::Lyrics { segments } => segments
            .iter()
            .map(|s| s.text.as_str())
            .collect::<String>()
            .trim()
            .to_string(),
        ChartLine::Comment { text, .. } => text.trim().to_string(),
        ChartLine::Empty => String::new(),
    }
}

/// Where a note set at `block`/`line` on a line with these `words` belongs in
/// `chart` now: the same place if its words still match, else the first line
/// with these words, else the same place if it still exists, else the last line
/// of the nearest block. `None` for an empty chart.
#[must_use]
pub fn find_line(chart: &Chart, block: usize, line: usize, words: &str) -> Option<(usize, usize)> {
    let at = |b: usize, l: usize| chart.blocks.get(b).and_then(|bl| bl.lines.get(l));
    let words = words.trim();
    if let Some(l) = at(block, line)
        && (words.is_empty() || line_words(l) == words)
    {
        return Some((block, line));
    }
    if !words.is_empty() {
        for (bi, b) in chart.blocks.iter().enumerate() {
            if let Some(li) = b.lines.iter().position(|l| line_words(l) == words) {
                return Some((bi, li));
            }
        }
    }
    if at(block, line).is_some() {
        return Some((block, line));
    }
    let b = block.min(chart.blocks.len().checked_sub(1)?);
    let lines = chart.blocks[b].lines.len();
    Some((b, lines.saturating_sub(1)))
}

/// `name` transposed by `semitones`; with `prefer_flat` set, black keys are
/// spelled with flats (else sharps); `None` keeps the chord's own spelling.
/// Unknown chord names stay as they are.
#[must_use]
pub fn transpose_chord_name(name: &str, semitones: i8, prefer_flat: Option<bool>) -> String {
    let chord = cs::ast::Chord::new(name);
    if chord.detail.is_none() || semitones % 12 == 0 {
        return name.to_string();
    }
    let s = semitones.clamp(-11, 11);
    match prefer_flat {
        Some(flat) => cs::transpose::transpose_chord_with_style(&chord, s, flat).name,
        None => cs::transpose::transpose_chord(&chord, s).name,
    }
}

/// Keys whose signature uses flats (F, Bb, Eb… and Dm, Gm, Cm…).
fn flat_key(key: &str) -> bool {
    let Some(pc) = pitch_class(key) else {
        return false;
    };
    let minor = key
        .trim()
        .trim_start_matches(|c: char| c.is_ascii_alphabetic() && c.is_ascii_uppercase())
        .trim_start_matches(['#', 'b', '♯', '♭'])
        .starts_with('m')
        && !key.contains("maj");
    if minor {
        matches!(pc, 2 | 7 | 0 | 5 | 10 | 3)
    } else {
        matches!(pc, 5 | 10 | 3 | 8 | 1 | 6)
    }
}

/// The ChordPro text with every chord – and the `{key}` – moved by
/// `semitones`; everything else stays exactly as written. Sharps or flats
/// follow the new key. Returns the new text and the new key, if there was one.
#[must_use]
pub fn transpose_source(source: &str, semitones: i8) -> (String, Option<String>) {
    let key = metadata(source).keys.into_iter().next();
    if semitones % 12 == 0 {
        return (source.to_string(), key);
    }
    // The new key in the usual spelling (Eb rather than D#).
    let new_key = key.as_deref().map(|k| transposed_key(k, semitones));
    let style = new_key.as_deref().map(flat_key);
    let mut out = String::with_capacity(source.len());
    for line in source.split_inclusive('\n') {
        let t = line.trim_start();
        if t.starts_with('{') {
            // Only the key directive changes.
            let lower = t.to_lowercase();
            if (lower.starts_with("{key:")
                || lower.starts_with("{key ")
                || lower.starts_with("{k:"))
                && let (Some(old), Some(new)) = (key.as_deref(), new_key.as_deref())
            {
                out.push_str(&line.replacen(old, new, 1));
            } else {
                out.push_str(line);
            }
            continue;
        }
        let mut rest = line;
        while let Some(open) = rest.find('[') {
            let Some(close) = rest[open..].find(']') else {
                break;
            };
            out.push_str(&rest[..=open]);
            let chord = &rest[open + 1..open + close];
            out.push_str(&transpose_chord_name(chord, semitones, style));
            out.push(']');
            rest = &rest[open + close + 1..];
        }
        out.push_str(rest);
    }
    (out, new_key)
}

/// A chord reduced to its triad: major, minor, diminished or augmented;
/// extensions (7, maj7, add9, sus4…) and the bass note are dropped. Unknown
/// names stay as they are.
#[must_use]
pub fn simplify_chord(name: &str) -> String {
    let Some(detail) = cs::chord::parse_chord(name) else {
        return name.to_string();
    };
    let mut out = detail.root.to_string();
    if let Some(acc) = &detail.root_accidental {
        out.push_str(&acc.to_string());
    }
    out.push_str(&detail.quality.to_string());
    out
}

/// Every chord of `chart` simplified (see [`simplify_chord`]).
pub fn simplify_chart(chart: &mut Chart) {
    for block in &mut chart.blocks {
        for line in &mut block.lines {
            if let ChartLine::Lyrics { segments } = line {
                for seg in segments {
                    if let Some(c) = &seg.chord {
                        seg.chord = Some(simplify_chord(c));
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEMO: &str = "{title: Harbour Lights}\n{artist: The Demo Band}\n{key: G}\n{tempo: 96}\n\n\
{start_of_verse: 1}\n[G]Lanterns on the [C]water\n[D]boats are coming [G]home\n{end_of_verse}\n\n\
{start_of_chorus}\n[Em]Sing it [C]low\n{end_of_chorus}\n{comment: Solo over verse chords}\n{chorus}\n";

    #[test]
    fn notes_find_their_line_after_an_edit() {
        let chart = parse(DEMO, 0).chart;
        assert_eq!(
            line_words(&chart.blocks[0].lines[1]),
            "boats are coming home"
        );
        assert_eq!(
            find_line(&chart, 0, 1, "boats are coming home"),
            Some((0, 1))
        );
        // A line was added above: the note moves with its words.
        let edited = DEMO.replace(
            "{start_of_verse: 1}\n",
            "{start_of_verse: 1}\n[G]A new first line\n",
        );
        let chart2 = parse(&edited, 0).chart;
        assert_eq!(
            find_line(&chart2, 0, 1, "boats are coming home"),
            Some((0, 2))
        );
        // Words gone: same place; place gone: last line of the nearest block.
        assert_eq!(find_line(&chart2, 0, 0, "nothing like it"), Some((0, 0)));
        assert_eq!(
            find_line(&chart, 9, 9, ""),
            Some((
                chart.blocks.len() - 1,
                chart.blocks.last().unwrap().lines.len().saturating_sub(1)
            ))
        );
        assert_eq!(find_line(&Chart::default(), 0, 0, "x"), None);
    }

    #[test]
    fn parses_metadata_and_blocks() {
        let p = parse(DEMO, 0);
        assert!(p.warnings.is_empty(), "{:?}", p.warnings);
        let c = &p.chart;
        assert_eq!(c.title.as_deref(), Some("Harbour Lights"));
        assert_eq!(c.artist.as_deref(), Some("The Demo Band"));
        assert_eq!(c.key.as_deref(), Some("G"));
        let kinds: Vec<BlockKind> = c.blocks.iter().map(|b| b.kind).collect();
        assert_eq!(
            kinds,
            [
                BlockKind::Verse,
                BlockKind::Chorus,
                BlockKind::Plain,
                BlockKind::ChorusRecall
            ]
        );
        assert_eq!(c.blocks[0].label.as_deref(), Some("Verse: 1"));
        let (chords, lyrics) = c.blocks[0].lines[0].to_two_lines();
        assert_eq!(chords, "G               C");
        assert_eq!(lyrics, "Lanterns on the water");
    }

    #[test]
    fn the_shown_key_moves_with_the_chords() {
        assert_eq!(parse("{key: G}\n[G]x", 1).chart.key.as_deref(), Some("Ab"));
        assert_eq!(
            parse("{key: Em}\n[Em]x", 2).chart.key.as_deref(),
            Some("F#m")
        );
        assert_eq!(parse("{key: G}\n[G]x", 0).chart.key.as_deref(), Some("G"));
    }

    #[test]
    fn simplifies_chords() {
        for (from, to) in [
            ("Cadd9", "C"),
            ("Am7", "Am"),
            ("D/F#", "D"),
            ("Gsus4", "G"),
            ("Bbmaj7", "Bb"),
            ("F#m7b5", "F#m"),
            ("Bdim", "Bdim"),
            ("N.C.", "N.C."),
        ] {
            assert_eq!(simplify_chord(from), to, "{from}");
        }
        let mut c = parse("[Cadd9]One [D/F#]two", 0).chart;
        simplify_chart(&mut c);
        assert_eq!(c.blocks[0].lines[0].to_two_lines().0.trim_end(), "C   D");
    }

    #[test]
    fn transposes_the_source_and_keeps_the_rest() {
        let src = "{title: X}\n{key: G}\n# a comment [not]\n[G]Lan[C]terns on the [D/F#]water\n";
        let (out, key) = transpose_source(src, 2);
        assert_eq!(key.as_deref(), Some("A"));
        assert_eq!(
            out,
            "{title: X}\n{key: A}\n# a comment [not]\n[A]Lan[D]terns on the [E/G#]water\n"
        );
        // Into a flat key: flats.
        let (out, key) = transpose_source("{key: C}\n[C]a [G]b [A7]c\n", 3);
        assert_eq!(key.as_deref(), Some("Eb"));
        assert!(out.contains("[Eb]a [Bb]b [C7]c"), "{out}");
        assert_eq!(transpose_source(src, 12).0, src);
    }

    #[test]
    fn transposes_chords() {
        let p = parse(DEMO, 2);
        let ChartLine::Lyrics { segments } = &p.chart.blocks[0].lines[0] else {
            panic!("expected lyrics");
        };
        let chords: Vec<_> = segments.iter().filter_map(|s| s.chord.clone()).collect();
        assert_eq!(chords, ["A", "D"]);
    }

    #[test]
    fn key_distances() {
        assert_eq!(semitones_between("G", "A"), Some(2));
        assert_eq!(semitones_between("G", "F"), Some(-2));
        assert_eq!(semitones_between("Em", "Gm"), Some(3));
        assert_eq!(semitones_between("Bb", "H"), Some(1));
        assert_eq!(semitones_between("C", "F#"), Some(6));
        assert_eq!(semitones_between("C", "x"), None);
        assert_eq!(semitones_between("", "C"), None);
    }

    #[test]
    fn reads_metadata_with_aliases_and_repeats() {
        let m = metadata(
            "{t: Grüße vom Hafen}\n{st: Die Demo-Band}\n{meta: artist Anna}\n{key: G}\n\
             [G]Hello\n{key: A}\n{tempo: 96}\n{time: 3/4}\n{capo: 2}\n{duration: 3:30}\n\
             {tag: Folk}\n{tag: Ballad}\n",
        );
        assert_eq!(m.title.as_deref(), Some("Grüße vom Hafen"));
        assert_eq!(m.subtitles, ["Die Demo-Band"]);
        assert_eq!(m.artists, ["Anna"]);
        assert_eq!(m.keys, ["G", "A"]);
        assert_eq!(m.tempos, ["96"]);
        assert_eq!(m.times, ["3/4"]);
        assert_eq!(m.capo.as_deref(), Some("2"));
        assert_eq!(m.duration.as_deref(), Some("3:30"));
        assert_eq!(m.tags, ["Folk", "Ballad"]);
        assert_eq!(metadata(""), Metadata::default());
        assert_eq!(metadata("{title: }").title, None);
        assert_eq!(
            metadata(&"x".repeat(MAX_SOURCE_BYTES + 1)),
            Metadata::default()
        );
    }

    #[test]
    fn survives_garbage() {
        for input in [
            "",
            "{",
            "[[[",
            "{start_of_chorus}\n{end_of_verse}",
            "\u{0}\u{1}",
        ] {
            let _ = parse(input, 5);
        }
        let huge = "a".repeat(MAX_SOURCE_BYTES + 1);
        assert_eq!(parse(&huge, 0).warnings.len(), 1);
    }
}
