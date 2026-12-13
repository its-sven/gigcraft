//! Chord diagrams: where to put the fingers on a guitar or ukulele, which keys
//! to press on a piano.
//!
//! Fretted shapes are searched out from the chord's tones (ChordSketch's
//! `chord_tones`) on the instrument's tuning, so every chord the parser
//! understands gets diagrams – several, from the open position up the neck –
//! and alternative guitar tunings (Drop D, DADGAD, open G…) work too. In
//! standard tuning ChordSketch's own table of common shapes and the chart's
//! `{define}` lines come first. Nothing here is copied from chord books or
//! websites: the shapes follow from the notes.

use chordsketch_chordpro as cs;
use serde::Serialize;

/// The instrument a diagram is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Instrument {
    #[default]
    Guitar,
    Ukulele,
    Piano,
}

impl Instrument {
    pub const ALL: [Instrument; 3] = [Instrument::Guitar, Instrument::Ukulele, Instrument::Piano];

    /// From "guitar", "ukulele", "piano" (also "uke", "keys", "keyboard").
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "guitar" | "gitarre" => Some(Self::Guitar),
            "ukulele" | "uke" => Some(Self::Ukulele),
            "piano" | "keys" | "keyboard" | "klavier" => Some(Self::Piano),
            _ => None,
        }
    }

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Guitar => "guitar",
            Self::Ukulele => "ukulele",
            Self::Piano => "piano",
        }
    }
}

/// Open strings as MIDI notes, lowest-numbered (leftmost in a diagram) first.
pub const GUITAR_STANDARD: [u8; 6] = [40, 45, 50, 55, 59, 64];
/// Re-entrant ukulele tuning g C E A (the g above middle C).
pub const UKULELE_STANDARD: [u8; 4] = [67, 60, 64, 69];
const DROP_D: [u8; 6] = [38, 45, 50, 55, 59, 64];

/// One way to play a chord on a fretted instrument.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Fingering {
    /// Fret per string, leftmost string first: −1 muted, 0 open, 1… fretted.
    pub frets: Vec<i8>,
    /// Finger per string (1 index … 4 little finger, 0 none).
    pub fingers: Vec<u8>,
    /// Fret drawn as the top row (1 = the nut is shown).
    pub base_fret: u8,
    /// A barre: fret and the strings it covers (indexes, inclusive).
    pub barre: Option<Barre>,
    /// Note name each string sounds ("" for a muted string).
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Barre {
    pub fret: u8,
    pub from: u8,
    pub to: u8,
}

/// Everything to draw a chord for one instrument.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChordDiagrams {
    /// The chord as asked for ("F#m7").
    pub name: String,
    pub instrument: Instrument,
    /// Chord tones spelled for this chord ("F#", "A", "C#", "E"), root first;
    /// a slash bass that is not a chord tone comes last.
    pub notes: Vec<String>,
    /// The interval of each tone above the root ("1", "b3", "5", "b7").
    pub intervals: Vec<String>,
    /// Open-string names, leftmost first (fretted instruments).
    pub strings: Vec<String>,
    /// Fretted shapes, the most common first.
    pub fingerings: Vec<Fingering>,
    /// Piano voicings as MIDI notes (root position, then inversions); the
    /// first note is the bass.
    pub voicings: Vec<Vec<u8>>,
}

const SHARP_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];
const FLAT_NAMES: [&str; 12] = [
    "C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B",
];
const INTERVALS: [&str; 12] = [
    "1", "b2", "2", "b3", "3", "4", "b5", "5", "#5", "6", "b7", "7",
];

/// A pitch class (0 = C) as a name, with flats or sharps.
#[must_use]
pub fn note_name(pc: u8, flats: bool) -> &'static str {
    let pc = usize::from(pc % 12);
    if flats {
        FLAT_NAMES[pc]
    } else {
        SHARP_NAMES[pc]
    }
}

/// German H/Hm → B/Bm, so the parser knows it.
fn normalise(name: &str) -> String {
    let t = name.trim();
    match t.strip_prefix('H') {
        Some(rest) if !rest.starts_with(['b', '♭']) => format!("B{rest}"),
        _ => t.to_string(),
    }
}

/// Spelling of each pitch class of the chord, from the chord's own structure.
fn spelling(name: &str, tones: &cs::chord::ChordTones) -> [Option<String>; 12] {
    let mut out: [Option<String>; 12] = Default::default();
    if let Some(staff) = cs::chord::chord_staff_notes(name) {
        for n in staff {
            // Double sharps and flats read badly on a chart: F## is shown as G.
            let acc = match n.accidental {
                0 => "",
                1 => "#",
                -1 => "b",
                _ => continue,
            };
            out[usize::from(n.midi % 12)] = Some(format!("{}{acc}", n.letter));
        }
    }
    let detail = cs::chord::parse_chord(name);
    let flats = detail.as_ref().is_some_and(|d| {
        matches!(d.root_accidental, Some(cs::chord::Accidental::Flat))
            || (d.root_accidental.is_none() && d.root == cs::chord::Note::F)
    });
    if let Some((note, acc)) = detail.and_then(|d| d.bass_note) {
        let mut s = note.to_string();
        if let Some(a) = acc {
            s.push_str(&a.to_string());
        }
        out[usize::from(tones.bass_pc % 12)] = Some(s);
    }
    for (pc, slot) in out.iter_mut().enumerate() {
        if slot.is_none() {
            *slot = Some(note_name(pc as u8, flats).to_string());
        }
    }
    out
}

/// A guitar tuning from a song's tuning text: note names ("D A D G B E",
/// "DADGAD", "Eb Ab Db Gb Bb Eb") or a common name ("Drop D", "Half step
/// down", "Open G"). Shapes for a standard tuning moved down (Eb, D standard)
/// are the standard shapes, as charts name them; likewise Drop C/C# use the
/// Drop D shapes. `None` when the text is not understood (use standard).
#[must_use]
pub fn guitar_tuning(text: &str) -> Option<Vec<u8>> {
    let t = text.trim().to_ascii_lowercase();
    if t.is_empty() || t.starts_with("standard") || t.contains("half step") || t == "eb" {
        return Some(GUITAR_STANDARD.to_vec());
    }
    let named: &[(&str, &str)] = &[
        ("drop d", "D A D G B E"),
        ("drop c", "D A D G B E"),
        ("whole step", "E A D G B E"),
        ("d standard", "E A D G B E"),
        ("dadgad", "D A D G A D"),
        ("open g", "D G D G B D"),
        ("open d", "D A D F# A D"),
        ("open e", "E B E G# B E"),
        ("open c", "C G C G C E"),
        ("open a", "E A E A C# E"),
    ];
    let notes = named
        .iter()
        .find(|(n, _)| t.starts_with(n))
        .map_or(text, |(_, notes)| notes);
    let pcs = tuning_pcs(notes)?;
    if pcs.len() != 6 {
        return None;
    }
    // Octaves: the low string between C2 and B2, each next string the next
    // higher note of its name.
    let mut midi = Vec::with_capacity(6);
    let mut prev = 36 + i32::from(pcs[0]);
    if prev < 36 + 4 - 6 {
        prev += 12;
    }
    midi.push(prev);
    for &pc in &pcs[1..] {
        let mut m = (prev / 12) * 12 + i32::from(pc);
        while m <= prev {
            m += 12;
        }
        midi.push(m);
        prev = m;
    }
    let steps: Vec<i32> = midi.windows(2).map(|w| w[1] - w[0]).collect();
    if steps == [5, 5, 5, 4, 5] {
        return Some(GUITAR_STANDARD.to_vec());
    }
    if steps == [7, 5, 5, 4, 5] {
        return Some(DROP_D.to_vec());
    }
    midi.into_iter().map(|m| u8::try_from(m).ok()).collect()
}

/// "D A D G B E" / "DADGAD" / "Eb Ab Db Gb Bb Eb" → pitch classes.
fn tuning_pcs(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() || c == ',' || c == '-' {
            i += 1;
            continue;
        }
        let base: i8 = match c.to_ascii_uppercase() {
            'C' => 0,
            'D' => 2,
            'E' => 4,
            'F' => 5,
            'G' => 7,
            'A' => 9,
            'B' | 'H' => 11,
            _ => return None,
        };
        i += 1;
        let mut shift = 0;
        if let Some(&n) = chars.get(i) {
            if n == '#' || n == '♯' {
                shift = 1;
                i += 1;
            } else if n == 'b' || n == '♭' {
                shift = -1;
                i += 1;
            }
        }
        out.push(u8::try_from((base + shift).rem_euclid(12)).ok()?);
    }
    (!out.is_empty()).then_some(out)
}

/// Diagrams for `chord` on `instrument`. `tuning` is the guitar tuning
/// (default standard); `defines` are the chart's `{define}` lines (see
/// [`chart_defines`]). `None` when the chord name is not understood.
#[must_use]
pub fn chord_diagrams(
    chord: &str,
    instrument: Instrument,
    tuning: Option<&[u8]>,
    defines: &[(String, String)],
) -> Option<ChordDiagrams> {
    let name = normalise(chord);
    let tones = cs::chord::chord_tones(&name)?;
    let spelled = spelling(&name, &tones);
    // The chord's own tones (without a slash bass that is none of them),
    // root first and upwards, tensions (9, 11, 13) above; the bass last.
    let upper = upper_tones(&name, &tones);
    let foreign_bass = !upper.iter().any(|&(p, _)| p == tones.bass_pc);
    let mut pcs: Vec<u8> = upper.iter().map(|&(p, _)| p).collect();
    let mut intervals: Vec<String> = upper.iter().map(|&(_, l)| l.to_string()).collect();
    if foreign_bass {
        pcs.push(tones.bass_pc);
        intervals
            .push(INTERVALS[usize::from((tones.bass_pc + 12 - tones.root_pc) % 12)].to_string());
    }
    let notes: Vec<String> = pcs
        .iter()
        .map(|&p| spelled[usize::from(p)].clone().unwrap_or_default())
        .collect();

    let mut out = ChordDiagrams {
        name: chord.trim().to_string(),
        instrument,
        notes,
        intervals,
        strings: Vec::new(),
        fingerings: Vec::new(),
        voicings: Vec::new(),
    };
    match instrument {
        Instrument::Piano => out.voicings = piano_voicings(&upper, &tones),
        Instrument::Guitar | Instrument::Ukulele => {
            let (tuning, standard): (Vec<u8>, bool) = match instrument {
                Instrument::Ukulele => (UKULELE_STANDARD.to_vec(), true),
                _ => {
                    let t = tuning.map_or_else(|| GUITAR_STANDARD.to_vec(), <[u8]>::to_vec);
                    let std = t == GUITAR_STANDARD;
                    (t, std)
                }
            };
            out.strings = tuning
                .iter()
                .map(|&m| note_name(m % 12, false).to_string())
                .collect();
            let mut shapes: Vec<Vec<i8>> = Vec::new();
            if standard {
                // The chart's own {define} first, then the table of common
                // shapes (ChordSketch's own search is not used: ours below
                // gives fuller shapes).
                let inst = instrument.as_str();
                let defined = defines.iter().any(|(n, _)| normalise(n) == name);
                let known = if defined {
                    cs::voicings::lookup_diagram(&name, defines, inst, 5)
                } else if instrument == Instrument::Ukulele {
                    cs::voicings::ukulele_voicing(&name)
                } else {
                    cs::voicings::guitar_voicing(&name)
                };
                if let Some(d) = known {
                    let abs: Vec<i8> = d
                        .frets
                        .iter()
                        .map(|&f| {
                            if f <= 0 {
                                f.max(-1) as i8
                            } else {
                                (f + d.base_fret as i32 - 1).clamp(0, 24) as i8
                            }
                        })
                        .collect();
                    if abs.len() == tuning.len() && sounds_chord(&abs, &tuning, &tones) {
                        shapes.push(abs);
                    }
                }
            }
            let ukulele = instrument == Instrument::Ukulele;
            for s in search(&tuning, &tones, ukulele) {
                if !shapes.contains(&s) {
                    shapes.push(s);
                }
            }
            out.fingerings = pick_variants(shapes, 6)
                .into_iter()
                .map(|frets| fingering(frets, &tuning, &spelled))
                .collect();
        }
    }
    Some(out)
}

/// The `{define}` lines of a chart, for [`chord_diagrams`].
#[must_use]
pub fn chart_defines(source: &str) -> Vec<(String, String)> {
    if !source.contains("{define") && !source.contains("{chord") {
        return Vec::new();
    }
    cs::parse(source)
        .map(|s| s.fretted_defines())
        .unwrap_or_default()
}

/// Every chord of a chart in the order it first appears.
#[must_use]
pub fn chart_chords(chart: &crate::Chart) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for block in &chart.blocks {
        for line in &block.lines {
            if let crate::ChartLine::Lyrics { segments } = line {
                for seg in segments {
                    if let Some(c) = &seg.chord {
                        let c = c.trim();
                        if !c.is_empty()
                            && !out.iter().any(|o| o == c)
                            && cs::chord::chord_tones(&normalise(c)).is_some()
                        {
                            out.push(c.to_string());
                        }
                    }
                }
            }
        }
    }
    out
}

/// True when the shape sounds only chord tones, every essential one, and
/// (guitar) the bass lowest.
fn sounds_chord(frets: &[i8], tuning: &[u8], tones: &cs::chord::ChordTones) -> bool {
    let sounded: Vec<u8> = frets
        .iter()
        .zip(tuning)
        .filter(|(f, _)| **f >= 0)
        .map(|(f, t)| (t + *f as u8) % 12)
        .collect();
    !sounded.is_empty()
        && sounded.iter().all(|p| tones.pitch_classes.contains(p))
        && tones.essential.iter().all(|e| sounded.contains(e))
}

const SPAN: i8 = 3;
const MAX_FRET: i8 = 12;

/// Every playable shape for the chord, best first.
fn search(tuning: &[u8], tones: &cs::chord::ChordTones, ukulele: bool) -> Vec<Vec<i8>> {
    let n = tuning.len();
    let mut found: Vec<(i32, Vec<i8>)> = Vec::new();
    for lo in 1..=MAX_FRET {
        // Per string: muted (−1), open (0, low positions only) or a fret in the window.
        let options: Vec<Vec<i8>> = tuning
            .iter()
            .map(|&t| {
                let mut o = Vec::new();
                if !ukulele {
                    o.push(-1);
                }
                if lo <= 4 && tones.pitch_classes.contains(&(t % 12)) {
                    o.push(0);
                }
                for f in lo..=lo + SPAN {
                    if tones.pitch_classes.contains(&((t + f as u8) % 12)) {
                        o.push(f);
                    }
                }
                o
            })
            .collect();
        if options.iter().any(Vec::is_empty) {
            continue;
        }
        let mut idx = vec![0usize; n];
        loop {
            let frets: Vec<i8> = idx.iter().zip(&options).map(|(&i, o)| o[i]).collect();
            // Only shapes whose lowest fretted note is this window's first fret
            // (or that have none), so each shape is found once.
            let min_fretted = frets.iter().copied().filter(|&f| f > 0).min();
            if (min_fretted == Some(lo) || (min_fretted.is_none() && lo == 1))
                && let Some(score) = evaluate(&frets, tuning, tones, ukulele)
            {
                found.push((score, frets));
            }
            // Next combination.
            let mut k = 0;
            while k < n {
                idx[k] += 1;
                if idx[k] < options[k].len() {
                    break;
                }
                idx[k] = 0;
                k += 1;
            }
            if k == n {
                break;
            }
        }
    }
    found.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    found.into_iter().map(|(_, f)| f).collect()
}

/// Fingers a shape needs and its barre, if it has one.
fn fingers_and_barre(frets: &[i8]) -> (Vec<u8>, Option<Barre>) {
    let mut fingers = vec![0u8; frets.len()];
    let Some(min) = frets.iter().copied().filter(|&f| f > 0).min() else {
        return (fingers, None);
    };
    let at_min: Vec<usize> = (0..frets.len()).filter(|&i| frets[i] == min).collect();
    let mut barre = None;
    // Open strings mean single fingers (D: 1 3 2, Em: 2 3), not a barre.
    if at_min.len() >= 2 && !frets.contains(&0) {
        let (a, b) = (at_min[0], at_min[at_min.len() - 1]);
        // A barre lies across every string between its ends: none of them
        // may be open or muted.
        if (a..=b).all(|i| frets[i] >= min) {
            barre = Some(Barre {
                fret: min as u8,
                from: a as u8,
                to: b as u8,
            });
        }
    }
    let mut next = 1u8;
    if barre.is_some() {
        for &i in &at_min {
            fingers[i] = 1;
        }
        next = 2;
    }
    let mut rest: Vec<(i8, usize)> = (0..frets.len())
        .filter(|&i| frets[i] > 0 && fingers[i] == 0)
        .map(|i| (frets[i], i))
        .collect();
    rest.sort_unstable();
    for (_, i) in rest {
        fingers[i] = next;
        next = next.saturating_add(1);
    }
    (fingers, barre)
}

/// Score of a valid shape (lower is better), `None` when it is not playable
/// or not this chord.
fn evaluate(
    frets: &[i8],
    tuning: &[u8],
    tones: &cs::chord::ChordTones,
    ukulele: bool,
) -> Option<i32> {
    let n = frets.len();
    let sounding: Vec<usize> = (0..n).filter(|&i| frets[i] >= 0).collect();
    let min_sounding = if ukulele {
        n
    } else {
        n.saturating_sub(2).max(3)
    };
    if sounding.len() < min_sounding {
        return None;
    }
    let pitch = |i: usize| i32::from(tuning[i]) + i32::from(frets[i]);
    let pcs: Vec<u8> = sounding.iter().map(|&i| (pitch(i) % 12) as u8).collect();
    if !tones.essential.iter().all(|e| pcs.contains(e)) {
        return None;
    }
    let mut muted_inside = 0;
    if !ukulele {
        // The lowest note is the bass.
        let lowest = sounding.iter().copied().min_by_key(|&i| pitch(i))?;
        if (pitch(lowest) % 12) as u8 != tones.bass_pc {
            return None;
        }
        // Muted strings at the low end are normal; one inside is allowed.
        let first = sounding[0];
        muted_inside = (first..n).filter(|&i| frets[i] < 0).count();
        if muted_inside > 1 {
            return None;
        }
    }
    let (fingers, barre) = fingers_and_barre(frets);
    let used = fingers.iter().copied().max().unwrap_or(0);
    if used > 4 {
        return None;
    }
    let fretted: Vec<i8> = frets.iter().copied().filter(|&f| f > 0).collect();
    let low = fretted.iter().copied().min().unwrap_or(0);
    let high = fretted.iter().copied().max().unwrap_or(0);
    let open = frets.iter().filter(|&&f| f == 0).count() as i32;
    let muted = (n - sounding.len()) as i32;
    let missing = tones
        .pitch_classes
        .iter()
        .filter(|p| !pcs.contains(p))
        .count() as i32;
    let mut score = 0;
    score += i32::from(low.max(1) - 1) * 4;
    score += i32::from(high - low) * 2;
    score += i32::from(used) * 2;
    score += muted * 3 + muted_inside as i32 * 12;
    score += missing * 5;
    if barre.is_some() {
        score += 4;
    }
    if low <= 3 {
        score -= open * 2;
    }
    // A full sound: a root on the low strings, the bass not doubled above
    // it in a cramped spot.
    if ukulele && open == n as i32 {
        score -= 2;
    }
    Some(score)
}

/// Up to `max` shapes: the best one, then the best in each other place on
/// the neck, so the choices really differ.
fn pick_variants(shapes: Vec<Vec<i8>>, max: usize) -> Vec<Vec<i8>> {
    let pos = |s: &Vec<i8>| s.iter().copied().filter(|&f| f > 0).min().unwrap_or(0);
    let mut out: Vec<Vec<i8>> = Vec::new();
    for s in shapes {
        if out.len() >= max {
            break;
        }
        let p = pos(&s);
        let clash = out.iter().any(|o| {
            let diff = o.iter().zip(&s).filter(|(a, b)| a != b).count();
            // Nearly the same shape, or the same region of the neck and only
            // a little different.
            diff <= 2 && (diff <= 1 || (pos(o) - p).abs() < 3)
        });
        if !clash {
            out.push(s);
        }
    }
    out
}

fn fingering(frets: Vec<i8>, tuning: &[u8], spelled: &[Option<String>; 12]) -> Fingering {
    let (fingers, barre) = fingers_and_barre(&frets);
    let high = frets.iter().copied().max().unwrap_or(0);
    let low = frets.iter().copied().filter(|&f| f > 0).min().unwrap_or(1);
    let base_fret = if high <= 4 { 1 } else { low as u8 };
    let notes = frets
        .iter()
        .zip(tuning)
        .map(|(&f, &t)| {
            if f < 0 {
                String::new()
            } else {
                spelled[usize::from((t + f as u8) % 12)]
                    .clone()
                    .unwrap_or_default()
            }
        })
        .collect();
    Fingering {
        frets,
        fingers,
        base_fret,
        barre,
        notes,
    }
}

/// The chord's tones without a slash bass that is none of them, in
/// voicing order (root, third, fifth, seventh, then tensions an octave up),
/// each with its interval name.
fn upper_tones(name: &str, tones: &cs::chord::ChordTones) -> Vec<(u8, &'static str)> {
    let chord_part = name.split('/').next().unwrap_or(name);
    let own = cs::chord::chord_tones(chord_part)
        .map_or_else(|| tones.pitch_classes.clone(), |t| t.pitch_classes);
    let ivs: Vec<u8> = own.iter().map(|&p| (p + 12 - tones.root_pc) % 12).collect();
    let third = ivs.contains(&3) || ivs.contains(&4);
    let seventh = ivs.contains(&10) || ivs.contains(&11);
    let dim7 = ivs.contains(&3) && ivs.contains(&6) && ivs.contains(&9) && !seventh;
    let mut out: Vec<(u8, u8, &'static str)> = ivs
        .iter()
        .map(|&iv| {
            let (key, label) = match iv {
                1 if seventh || third => (13, "b9"),
                2 if third => (14, "9"),
                3 if ivs.contains(&4) => (15, "#9"),
                5 if third => (17, "11"),
                6 if ivs.contains(&7) => (18, "#11"),
                8 if ivs.contains(&7) => (20, "b13"),
                9 if dim7 => (9, "bb7"),
                9 if seventh => (21, "13"),
                _ => (iv, INTERVALS[usize::from(iv)]),
            };
            ((tones.root_pc + iv) % 12, key, label)
        })
        .collect();
    out.sort_by_key(|&(_, k, _)| k);
    out.into_iter().map(|(p, _, l)| (p, l)).collect()
}

/// Root position and the inversions, in a comfortable range around middle C;
/// a slash chord keeps its bass below.
fn piano_voicings(upper: &[(u8, &str)], tones: &cs::chord::ChordTones) -> Vec<Vec<u8>> {
    let order: Vec<u8> = upper.iter().map(|&(p, _)| p).collect();
    let slash = tones.bass_pc != tones.root_pc;
    // Inversions only move chord tones up (not tensions).
    let core = upper
        .iter()
        .filter(|(_, l)| {
            matches!(
                *l,
                "1" | "b3" | "3" | "2" | "4" | "b5" | "5" | "#5" | "6" | "bb7" | "b7" | "7"
            )
        })
        .count()
        .clamp(1, 4);
    let mut out = Vec::new();
    // Big chords (9, 11, 13) only in root position: inversions would put
    // the tensions out of reach.
    let inversions = if order.len() > 4 { 1 } else { core };
    for inv in 0..inversions {
        let mut o = order.clone();
        o[..core].rotate_left(inv);
        if slash && o[0] == tones.bass_pc && inv > 0 {
            continue;
        }
        // Stack upwards from the first note, which sits between F3 and E4.
        let mut m = 48 + i32::from(o[0]);
        if m < 53 {
            m += 12;
        }
        let mut keys = Vec::new();
        if slash {
            let mut b = 36 + i32::from(tones.bass_pc);
            if b < 41 {
                b += 12;
            }
            keys.push(b as u8);
        }
        let mut prev = m - 1;
        for &p in &o {
            let mut k = (prev / 12) * 12 + i32::from(p);
            while k <= prev {
                k += 12;
            }
            keys.push(k as u8);
            prev = k;
        }
        out.push(keys);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn first(chord: &str, inst: Instrument, tuning: Option<&[u8]>) -> Vec<i8> {
        chord_diagrams(chord, inst, tuning, &[]).unwrap().fingerings[0]
            .frets
            .clone()
    }

    #[test]
    fn common_guitar_chords_get_their_usual_shapes() {
        let cases: &[(&str, [i8; 6])] = &[
            ("C", [-1, 3, 2, 0, 1, 0]),
            ("A", [-1, 0, 2, 2, 2, 0]),
            ("D", [-1, -1, 0, 2, 3, 2]),
            ("E", [0, 2, 2, 1, 0, 0]),
            ("Am", [-1, 0, 2, 2, 1, 0]),
            ("Em", [0, 2, 2, 0, 0, 0]),
            ("Dm", [-1, -1, 0, 2, 3, 1]),
            ("F", [1, 3, 3, 2, 1, 1]),
            ("Bm", [-1, 2, 4, 4, 3, 2]),
            ("G7", [3, 2, 0, 0, 0, 1]),
            ("D/F#", [2, 0, 0, 2, 3, 2]),
            ("Asus2", [-1, 0, 2, 2, 0, 0]),
            ("Hm", [-1, 2, 4, 4, 3, 2]),
        ];
        for (chord, frets) in cases {
            assert_eq!(first(chord, Instrument::Guitar, None), frets, "{chord}");
        }
    }

    #[test]
    fn fingers_and_barres_like_a_chord_book() {
        let d = chord_diagrams("D", Instrument::Guitar, None, &[]).unwrap();
        assert_eq!(d.fingerings[0].fingers, [0, 0, 0, 1, 3, 2]);
        assert!(d.fingerings[0].barre.is_none());
        let em = chord_diagrams("Em", Instrument::Guitar, None, &[]).unwrap();
        assert_eq!(em.fingerings[0].fingers, [0, 1, 2, 0, 0, 0]);
        let f = chord_diagrams("F", Instrument::Guitar, None, &[]).unwrap();
        assert_eq!(
            f.fingerings[0].barre,
            Some(Barre {
                fret: 1,
                from: 0,
                to: 5
            })
        );
        assert_eq!(f.fingerings[0].fingers, [1, 3, 4, 2, 1, 1]);
    }

    #[test]
    fn common_ukulele_chords_get_their_usual_shapes() {
        for (chord, frets) in [
            ("C", [0, 0, 0, 3]),
            ("G", [0, 2, 3, 2]),
            ("F", [2, 0, 1, 0]),
            ("Am", [2, 0, 0, 0]),
            ("G7", [0, 2, 1, 2]),
        ] {
            assert_eq!(first(chord, Instrument::Ukulele, None), frets, "{chord}");
        }
    }

    #[test]
    fn every_shape_sounds_the_chord_and_fits_a_hand() {
        for chord in [
            "C", "C#m", "Eb", "F#7", "Abmaj7", "Bbm7", "Bm7b5", "Ddim7", "Caug", "Gsus4", "E7sus4",
            "Cadd9", "C9", "E7#9", "G13", "Am/G", "C/E", "F#m11", "Dm6",
        ] {
            for inst in [Instrument::Guitar, Instrument::Ukulele] {
                let d = chord_diagrams(chord, inst, None, &[]).unwrap();
                assert!(!d.fingerings.is_empty(), "{chord} {inst:?}");
                let tones = cs::chord::chord_tones(&normalise(chord)).unwrap();
                let tuning: &[u8] = if inst == Instrument::Guitar {
                    &GUITAR_STANDARD
                } else {
                    &UKULELE_STANDARD
                };
                for f in &d.fingerings {
                    assert!(sounds_chord(&f.frets, tuning, &tones), "{chord} {f:?}");
                    assert!(f.fingers.iter().all(|&x| x <= 4), "{chord} {f:?}");
                    let fretted: Vec<i8> = f.frets.iter().copied().filter(|&x| x > 0).collect();
                    if let (Some(lo), Some(hi)) = (fretted.iter().min(), fretted.iter().max()) {
                        assert!(hi - lo <= SPAN, "{chord} {f:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn notes_intervals_and_piano() {
        let d = chord_diagrams("Cmaj9", Instrument::Piano, None, &[]).unwrap();
        assert_eq!(d.notes, ["C", "E", "G", "B", "D"]);
        assert_eq!(d.intervals, ["1", "3", "5", "7", "9"]);
        assert_eq!(d.voicings[0], [60, 64, 67, 71, 74]);
        let d = chord_diagrams("Ebm7", Instrument::Piano, None, &[]).unwrap();
        assert_eq!(d.notes, ["Eb", "Gb", "Bb", "Db"]);
        // A slash chord keeps its bass below.
        let d = chord_diagrams("Am/G", Instrument::Piano, None, &[]).unwrap();
        assert_eq!(d.voicings[0], [43, 57, 60, 64]);
        let d = chord_diagrams("D/F#", Instrument::Piano, None, &[]).unwrap();
        assert_eq!(d.notes, ["D", "F#", "A"]);
        assert_eq!(d.voicings[0][0] % 12, 6);
        assert!(chord_diagrams("N.C.", Instrument::Guitar, None, &[]).is_none());
    }

    #[test]
    fn tunings_from_song_text() {
        assert_eq!(guitar_tuning("Half Step Down").unwrap(), GUITAR_STANDARD);
        assert_eq!(guitar_tuning("Eb Ab Db Gb Bb Eb").unwrap(), GUITAR_STANDARD);
        assert_eq!(guitar_tuning("Drop D").unwrap(), DROP_D);
        assert_eq!(guitar_tuning("C# G# C# F# A# D#").unwrap(), DROP_D);
        assert_eq!(guitar_tuning("DADGAD").unwrap(), [38, 45, 50, 55, 57, 62]);
        assert_eq!(guitar_tuning("Open G").unwrap(), [38, 43, 50, 55, 59, 62]);
        assert!(guitar_tuning("whatever").is_none());
        // Drop D: D on the low string, played open.
        let d = first("D", Instrument::Guitar, Some(&DROP_D));
        assert_eq!(d[0], 0);
    }

    #[test]
    fn chart_defines_come_first() {
        let src = "{define: G base-fret 1 frets 3 2 0 0 3 3}\n[G]Hello";
        let defines = chart_defines(src);
        let d = chord_diagrams("G", Instrument::Guitar, None, &defines).unwrap();
        assert_eq!(d.fingerings[0].frets, [3, 2, 0, 0, 3, 3]);
        let chart = crate::parse("[G]One [D/F#]two [G]three [N.C.]", 0).chart;
        assert_eq!(chart_chords(&chart), ["G", "D/F#"]);
    }
}
