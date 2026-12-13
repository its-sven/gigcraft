//! The musician's reference: keys and the circle of fifths, scales and
//! modes, intervals, how chords are built, notation basics and tunings – in
//! English and German, offline. Tables of notes are computed (spelled the
//! way a musician writes them), the words are our own.

use serde::Serialize;

/// Language of the reference texts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    En,
    De,
}

impl Lang {
    /// "de…" is German, anything else English.
    #[must_use]
    pub fn from_code(code: &str) -> Self {
        if code.trim().to_ascii_lowercase().starts_with("de") {
            Self::De
        } else {
            Self::En
        }
    }
}

/// A chapter of the reference.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RefSection {
    pub id: String,
    pub title: String,
    pub intro: String,
    pub items: Vec<RefItem>,
}

/// One entry: a heading, text, an optional table (first row is the header)
/// and notes to show on a small keyboard (MIDI, lowest first).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RefItem {
    pub id: String,
    pub title: String,
    pub text: String,
    pub table: Vec<Vec<String>>,
    pub keys: Vec<u8>,
    /// A picture the app draws: "circle_of_fifths" (from `table`) or
    /// "chord_diagram" (`text` holds nothing special; `title` is the chord).
    pub visual: Option<String>,
}

fn item(id: &str, title: String, text: String) -> RefItem {
    RefItem {
        id: id.to_string(),
        title,
        text,
        table: Vec::new(),
        keys: Vec::new(),
        visual: None,
    }
}

fn row(cells: &[&str]) -> Vec<String> {
    cells.iter().map(|c| (*c).to_string()).collect()
}

/// English or German.
fn t(lang: Lang, en: &str, de: &str) -> String {
    match lang {
        Lang::En => en.to_string(),
        Lang::De => de.to_string(),
    }
}

const LETTERS: [char; 7] = ['C', 'D', 'E', 'F', 'G', 'A', 'B'];
const LETTER_PC: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];

/// (letter index, pitch class) of a note name such as "F#" or "Bb".
fn parse_note(name: &str) -> Option<(usize, i32)> {
    let mut chars = name.chars();
    let first = chars.next()?;
    let l = LETTERS.iter().position(|&c| c == first)?;
    let mut pc = LETTER_PC[l];
    for c in chars {
        match c {
            '#' => pc += 1,
            'b' => pc -= 1,
            _ => return None,
        }
    }
    Some((l, pc.rem_euclid(12)))
}

/// Notes of a scale on `tonic`: `steps` are semitones above the tonic,
/// `letters` the letter steps (0 = same letter, 2 = a third up…).
fn spell(tonic: &str, steps: &[i32], letters: &[usize]) -> Vec<String> {
    let Some((l0, pc0)) = parse_note(tonic) else {
        return Vec::new();
    };
    steps
        .iter()
        .zip(letters)
        .map(|(&s, &k)| {
            let l = (l0 + k) % 7;
            let target = (pc0 + s).rem_euclid(12);
            let mut acc = (target - LETTER_PC[l]).rem_euclid(12);
            if acc > 6 {
                acc -= 12;
            }
            let mark = match acc {
                0 => "",
                1 => "#",
                2 => "##",
                -1 => "b",
                -2 => "bb",
                _ => "?",
            };
            format!("{}{mark}", LETTERS[l])
        })
        .collect()
}

/// MIDI notes of a scale from the tonic around middle C, up to the octave.
fn scale_keys(tonic: &str, steps: &[i32]) -> Vec<u8> {
    let pc = parse_note(tonic).map_or(0, |(_, p)| p);
    let mut keys: Vec<u8> = steps.iter().map(|&s| (60 + pc + s) as u8).collect();
    keys.push((72 + pc) as u8);
    keys
}

const MAJOR: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
const SEVEN: [usize; 7] = [0, 1, 2, 3, 4, 5, 6];

/// The major keys round the circle, clockwise from C, with their relative minor.
const CIRCLE: [(&str, &str, &str); 12] = [
    ("C", "Am", "0"),
    ("G", "Em", "1#"),
    ("D", "Bm", "2#"),
    ("A", "F#m", "3#"),
    ("E", "C#m", "4#"),
    ("B", "G#m", "5#"),
    ("F#/Gb", "Ebm", "6#/6b"),
    ("Db", "Bbm", "5b"),
    ("Ab", "Fm", "4b"),
    ("Eb", "Cm", "3b"),
    ("Bb", "Gm", "2b"),
    ("F", "Dm", "1b"),
];

/// The whole reference in `lang`.
#[must_use]
pub fn reference(lang: Lang) -> Vec<RefSection> {
    vec![
        keys(lang),
        scales(lang),
        intervals(lang),
        chords(lang),
        notation(lang),
        tunings(lang),
    ]
}

/// Sections and entries whose words contain every word of `query` (case
/// ignored). An empty query gives everything.
#[must_use]
pub fn search(lang: Lang, query: &str) -> Vec<RefSection> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    let all = reference(lang);
    if words.is_empty() {
        return all;
    }
    all.into_iter()
        .filter_map(|mut s| {
            let section_hit = words
                .iter()
                .all(|w| s.title.to_lowercase().contains(w.as_str()));
            if !section_hit {
                s.items.retain(|it| {
                    let mut hay = format!("{} {} {}", s.title, it.title, it.text).to_lowercase();
                    for r in &it.table {
                        for c in r {
                            hay.push(' ');
                            hay.push_str(&c.to_lowercase());
                        }
                    }
                    words.iter().all(|w| hay.contains(w.as_str()))
                });
            }
            (!s.items.is_empty()).then_some(s)
        })
        .collect()
}

fn keys(lang: Lang) -> RefSection {
    let mut circle = item(
        "circle",
        t(lang, "Circle of fifths", "Quintenzirkel"),
        t(
            lang,
            "The twelve major keys in a circle, a fifth apart. Clockwise each key has one sharp more (C, G, D, A…), anticlockwise one flat more (C, F, Bb, Eb…). Inside each major key is its relative minor: the same notes, starting on the sixth degree (C major – A minor). Neighbours on the circle share six of seven notes, so songs often change to them; the three chords next to each other (F, C, G) are a key's IV, I and V.",
            "Die zwölf Dur-Tonarten im Kreis, jeweils eine Quinte auseinander. Im Uhrzeigersinn kommt je ein Kreuz dazu (C, G, D, A…), gegen den Uhrzeigersinn je ein b (C, F, B, Es…). Innen steht die parallele Molltonart: dieselben Töne, beginnend auf der sechsten Stufe (C-Dur – a-Moll). Nachbarn im Kreis teilen sechs von sieben Tönen, darum wechseln Songs gern dorthin; die drei nebeneinander liegenden Akkorde (F, C, G) sind Stufe IV, I und V einer Tonart.",
        ),
    );
    circle.visual = Some("circle_of_fifths".into());
    circle.table.push(vec![
        t(lang, "Major", "Dur"),
        t(lang, "Minor", "Moll"),
        t(lang, "Signature", "Vorzeichen"),
    ]);
    for (maj, min, sig) in CIRCLE {
        circle.table.push(row(&[maj, min, sig]));
    }

    let mut sigs = item(
        "signatures",
        t(
            lang,
            "Key signatures and scales",
            "Vorzeichen und Tonleitern",
        ),
        t(
            lang,
            "Sharps are added in the order F C G D A E B, flats in the order B E A D G C F. The last sharp is a semitone below the key's name (F# → G major); the second-to-last flat names the key (Bb Eb → Bb major).",
            "Kreuze kommen in der Reihenfolge F C G D A E H dazu, b in der Reihenfolge B E A D G C F. Das letzte Kreuz liegt einen Halbton unter dem Grundton (Fis → G-Dur); das vorletzte b nennt die Tonart (B Es → B-Dur).",
        ),
    );
    sigs.table.push(vec![
        t(lang, "Key", "Tonart"),
        t(lang, "Relative minor", "Parallele Molltonart"),
        t(lang, "Signature", "Vorzeichen"),
        t(lang, "Scale", "Tonleiter"),
    ]);
    for (key, minor, sig) in [
        ("C", "Am", "–"),
        ("G", "Em", "F#"),
        ("D", "Bm", "F# C#"),
        ("A", "F#m", "F# C# G#"),
        ("E", "C#m", "F# C# G# D#"),
        ("B", "G#m", "F# C# G# D# A#"),
        ("F#", "D#m", "F# C# G# D# A# E#"),
        ("F", "Dm", "Bb"),
        ("Bb", "Gm", "Bb Eb"),
        ("Eb", "Cm", "Bb Eb Ab"),
        ("Ab", "Fm", "Bb Eb Ab Db"),
        ("Db", "Bbm", "Bb Eb Ab Db Gb"),
        ("Gb", "Ebm", "Bb Eb Ab Db Gb Cb"),
    ] {
        sigs.table.push(row(&[
            key,
            minor,
            sig,
            &spell(key, &MAJOR, &SEVEN).join(" "),
        ]));
    }

    let mut diatonic = item(
        "diatonic",
        t(lang, "Chords in a key", "Akkorde einer Tonart"),
        t(
            lang,
            "Stacking thirds on each note of the major scale gives its seven chords: I, IV and V are major, ii, iii and vi minor, vii° diminished. As seventh chords: Imaj7, ii7, iii7, IVmaj7, V7, vi7, viiø7. In a minor key: i, ii°, III, iv, v (often V), VI, VII.",
            "Terzen auf jedem Ton der Dur-Tonleiter geschichtet ergeben ihre sieben Akkorde: I, IV und V sind Dur, ii, iii und vi Moll, vii° vermindert. Als Septakkorde: Imaj7, ii7, iii7, IVmaj7, V7, vi7, viiø7. In Moll: i, ii°, III, iv, v (oft V), VI, VII.",
        ),
    );
    diatonic
        .table
        .push(row(&["", "I", "ii", "iii", "IV", "V", "vi", "vii°"]));
    for key in [
        "C", "G", "D", "A", "E", "B", "F", "Bb", "Eb", "Ab", "Db", "F#",
    ] {
        let n = spell(key, &MAJOR, &SEVEN);
        let q = ["", "m", "m", "", "", "m", "dim"];
        let mut r = vec![key.to_string()];
        r.extend(n.iter().zip(q).map(|(a, b)| format!("{a}{b}")));
        diatonic.table.push(r);
    }

    let mut nashville = item(
        "nashville",
        t(lang, "Nashville numbers", "Nashville-Nummern"),
        t(
            lang,
            "Chords written as degrees of the key, so a chart works in every key: 1 = I, 4 = IV, 5 = V, 6- (or 6m) = vi. A slash gives the bass (1/3 = C/E in C), a diamond (<>) a chord held, a dot or underline splits a bar. In G, 1 4 1 5 is G C G D; in E it is E A E B.",
            "Akkorde als Stufen der Tonart, damit ein Chart in jeder Tonart passt: 1 = I, 4 = IV, 5 = V, 6- (oder 6m) = vi. Ein Schrägstrich nennt den Bass (1/3 = C/E in C), eine Raute (<>) einen gehaltenen Akkord, Punkt oder Unterstrich teilen einen Takt. In G heißt 1 4 1 5 G C G D, in E heißt es E A E H.",
        ),
    );
    nashville
        .table
        .push(row(&["", "1", "2-", "3-", "4", "5", "6-", "7°"]));
    for key in ["C", "G", "D", "A", "E"] {
        let n = spell(key, &MAJOR, &SEVEN);
        let q = ["", "m", "m", "", "", "m", "dim"];
        let mut r = vec![key.to_string()];
        r.extend(n.iter().zip(q).map(|(a, b)| format!("{a}{b}")));
        nashville.table.push(r);
    }

    let mut progressions = item(
        "progressions",
        t(lang, "Common progressions", "Häufige Akkordfolgen"),
        t(
            lang,
            "Progressions that carry countless songs. The numbers work in every key.",
            "Folgen, die unzählige Songs tragen. Die Stufen passen in jeder Tonart.",
        ),
    );
    progressions.table.push(vec![
        t(lang, "Name", "Name"),
        t(lang, "Degrees", "Stufen"),
        t(lang, "In C", "In C"),
        t(lang, "In G", "In G"),
    ]);
    for (en, de, deg, c, g) in [
        ("Pop", "Pop", "I V vi IV", "C G Am F", "G D Em C"),
        (
            "Fifties / doo-wop",
            "Fifties / Doo-Wop",
            "I vi IV V",
            "C Am F G",
            "G Em C D",
        ),
        (
            "Jazz turnaround",
            "Jazz-Kadenz",
            "ii V I",
            "Dm7 G7 Cmaj7",
            "Am7 D7 Gmaj7",
        ),
        (
            "Turnaround",
            "Turnaround",
            "I vi ii V",
            "C Am Dm G",
            "G Em Am D",
        ),
        ("Three chords", "Drei Akkorde", "I IV V", "C F G", "G C D"),
        (
            "Minor descent",
            "Moll abwärts",
            "vi IV I V",
            "Am F C G",
            "Em C G D",
        ),
        (
            "Andalusian",
            "Andalusische Kadenz",
            "i VII VI V (in minor)",
            "Am G F E",
            "Em D C B",
        ),
        (
            "Blues (12 bars)",
            "Blues (12 Takte)",
            "I I I I · IV IV I I · V IV I V",
            "C7 F7 G7",
            "G7 C7 D7",
        ),
    ] {
        progressions
            .table
            .push(vec![t(lang, en, de), deg.into(), c.into(), g.into()]);
    }

    let transpose = item(
        "transpose",
        t(lang, "Transposing", "Transponieren"),
        t(
            lang,
            "Moving a song up or down moves every chord by the same number of semitones: up 2 from G gives A, C becomes D, Em becomes F#m. Pick the key from the singer's highest and lowest note. In GigCraft, + and − in the song view transpose while you look, \"Keep this key\" writes it into the chart.",
            "Ein Song nach oben oder unten verschiebt jeden Akkord um gleich viele Halbtöne: 2 hoch von G ergibt A, aus C wird D, aus Em wird F#m. Die Tonart richtet sich nach dem höchsten und tiefsten Ton der Stimme. In GigCraft transponieren + und − in der Songansicht beim Anschauen, „Diese Tonart behalten“ schreibt sie ins Chart.",
        ),
    );

    RefSection {
        id: "keys".into(),
        title: t(lang, "Keys", "Tonarten"),
        intro: t(
            lang,
            "Which notes and chords belong together, and how keys relate.",
            "Welche Töne und Akkorde zusammengehören und wie Tonarten verwandt sind.",
        ),
        items: vec![circle, sigs, diatonic, nashville, progressions, transpose],
    }
}

struct Scale {
    id: &'static str,
    en: &'static str,
    de: &'static str,
    steps: &'static [i32],
    letters: &'static [usize],
    formula: &'static str,
    text_en: &'static str,
    text_de: &'static str,
}

const SCALES: &[Scale] = &[
    Scale {
        id: "major",
        en: "Major (Ionian)",
        de: "Dur (Ionisch)",
        steps: &[0, 2, 4, 5, 7, 9, 11],
        letters: &SEVEN,
        formula: "1 2 3 4 5 6 7",
        text_en: "Whole, whole, half, whole, whole, whole, half. Bright and settled; the scale most songs are built on.",
        text_de: "Ganz, ganz, halb, ganz, ganz, ganz, halb. Hell und ruhend; darauf bauen die meisten Songs.",
    },
    Scale {
        id: "minor",
        en: "Natural minor (Aeolian)",
        de: "Natürliches Moll (Äolisch)",
        steps: &[0, 2, 3, 5, 7, 8, 10],
        letters: &SEVEN,
        formula: "1 2 b3 4 5 b6 b7",
        text_en: "Whole, half, whole, whole, half, whole, whole. Dark and sad; the relative minor of a major scale.",
        text_de: "Ganz, halb, ganz, ganz, halb, ganz, ganz. Dunkel und traurig; die Parallele einer Dur-Tonleiter.",
    },
    Scale {
        id: "harmonic_minor",
        en: "Harmonic minor",
        de: "Harmonisches Moll",
        steps: &[0, 2, 3, 5, 7, 8, 11],
        letters: &SEVEN,
        formula: "1 2 b3 4 5 b6 7",
        text_en: "Minor with a raised seventh, so the V chord is major (E7 in A minor). The step from b6 to 7 sounds oriental.",
        text_de: "Moll mit erhöhter Septime, damit Stufe V ein Dur-Akkord ist (E7 in a-Moll). Der Schritt von b6 zu 7 klingt orientalisch.",
    },
    Scale {
        id: "melodic_minor",
        en: "Melodic minor (jazz minor)",
        de: "Melodisches Moll (Jazz-Moll)",
        steps: &[0, 2, 3, 5, 7, 9, 11],
        letters: &SEVEN,
        formula: "1 2 b3 4 5 6 7",
        text_en: "Minor with a major sixth and seventh. In classical music only going up; in jazz both ways.",
        text_de: "Moll mit großer Sexte und Septime. Klassisch nur aufwärts, im Jazz in beide Richtungen.",
    },
    Scale {
        id: "major_pentatonic",
        en: "Major pentatonic",
        de: "Dur-Pentatonik",
        steps: &[0, 2, 4, 7, 9],
        letters: &[0, 1, 2, 4, 5],
        formula: "1 2 3 5 6",
        text_en: "Five notes, no half steps: hard to play a wrong note. Country, pop and rock melodies and solos.",
        text_de: "Fünf Töne ohne Halbtonschritte: kaum ein falscher Ton möglich. Melodien und Soli in Country, Pop und Rock.",
    },
    Scale {
        id: "minor_pentatonic",
        en: "Minor pentatonic",
        de: "Moll-Pentatonik",
        steps: &[0, 3, 5, 7, 10],
        letters: &[0, 2, 3, 4, 6],
        formula: "1 b3 4 5 b7",
        text_en: "The first scale most guitarists learn for solos: rock and blues. The same notes as the major pentatonic a minor third up.",
        text_de: "Die erste Solo-Tonleiter der meisten Gitarristen: Rock und Blues. Dieselben Töne wie die Dur-Pentatonik eine kleine Terz höher.",
    },
    Scale {
        id: "blues",
        en: "Blues scale",
        de: "Blues-Tonleiter",
        steps: &[0, 3, 5, 6, 7, 10],
        letters: &[0, 2, 3, 4, 4, 6],
        formula: "1 b3 4 b5 5 b7",
        text_en: "Minor pentatonic plus the \"blue note\" b5. Works over all three chords of a blues.",
        text_de: "Moll-Pentatonik plus „Blue Note“ b5. Passt über alle drei Akkorde eines Blues.",
    },
    Scale {
        id: "dorian",
        en: "Dorian",
        de: "Dorisch",
        steps: &[0, 2, 3, 5, 7, 9, 10],
        letters: &SEVEN,
        formula: "1 2 b3 4 5 6 b7",
        text_en: "Minor with a major sixth: minor but not sad. Funk, soul, Latin and jazz; second mode of the major scale (D to D on the white keys).",
        text_de: "Moll mit großer Sexte: Moll, aber nicht traurig. Funk, Soul, Latin und Jazz; zweiter Modus der Dur-Tonleiter (D bis D auf den weißen Tasten).",
    },
    Scale {
        id: "phrygian",
        en: "Phrygian",
        de: "Phrygisch",
        steps: &[0, 1, 3, 5, 7, 8, 10],
        letters: &SEVEN,
        formula: "1 b2 b3 4 5 b6 b7",
        text_en: "Minor with a flat second: Spanish and metal colour. Third mode (E to E on the white keys).",
        text_de: "Moll mit kleiner Sekunde: spanische und Metal-Farbe. Dritter Modus (E bis E auf den weißen Tasten).",
    },
    Scale {
        id: "lydian",
        en: "Lydian",
        de: "Lydisch",
        steps: &[0, 2, 4, 6, 7, 9, 11],
        letters: &SEVEN,
        formula: "1 2 3 #4 5 6 7",
        text_en: "Major with a raised fourth: floating, dreamy, film music. Fourth mode (F to F on the white keys).",
        text_de: "Dur mit übermäßiger Quarte: schwebend, verträumt, Filmmusik. Vierter Modus (F bis F auf den weißen Tasten).",
    },
    Scale {
        id: "mixolydian",
        en: "Mixolydian",
        de: "Mixolydisch",
        steps: &[0, 2, 4, 5, 7, 9, 10],
        letters: &SEVEN,
        formula: "1 2 3 4 5 6 b7",
        text_en: "Major with a flat seventh: the sound of a dominant seventh chord. Rock, blues, folk. Fifth mode (G to G on the white keys).",
        text_de: "Dur mit kleiner Septime: der Klang des Dominantseptakkords. Rock, Blues, Folk. Fünfter Modus (G bis G auf den weißen Tasten).",
    },
    Scale {
        id: "locrian",
        en: "Locrian",
        de: "Lokrisch",
        steps: &[0, 1, 3, 5, 6, 8, 10],
        letters: &SEVEN,
        formula: "1 b2 b3 4 b5 b6 b7",
        text_en: "The unstable seventh mode (B to B on the white keys), over a half-diminished chord (m7b5).",
        text_de: "Der instabile siebte Modus (H bis H auf den weißen Tasten), über einem halbverminderten Akkord (m7b5).",
    },
    Scale {
        id: "whole_tone",
        en: "Whole-tone scale",
        de: "Ganztonleiter",
        steps: &[0, 2, 4, 6, 8, 10],
        letters: &[0, 1, 2, 3, 5, 6],
        formula: "1 2 3 #4 #5 b7",
        text_en: "Only whole steps; no home note. Dream sequences; over augmented chords and 7#5.",
        text_de: "Nur Ganztonschritte, kein Ruhepunkt. Traumsequenzen; über übermäßigen Akkorden und 7#5.",
    },
];

fn scales(lang: Lang) -> RefSection {
    let mut items = Vec::new();
    for sc in SCALES {
        let tonic = if sc.formula.contains("b3") && !sc.formula.contains('#') {
            "A"
        } else {
            "C"
        };
        let mut it = item(
            sc.id,
            t(lang, sc.en, sc.de),
            t(lang, sc.text_en, sc.text_de),
        );
        it.table.push(vec![
            t(lang, "Formula", "Formel"),
            t(lang, "On C", "Auf C"),
            t(lang, "On A", "Auf A"),
            t(lang, "On G", "Auf G"),
            t(lang, "On E", "Auf E"),
        ]);
        it.table.push(vec![
            sc.formula.to_string(),
            spell("C", sc.steps, sc.letters).join(" "),
            spell("A", sc.steps, sc.letters).join(" "),
            spell("G", sc.steps, sc.letters).join(" "),
            spell("E", sc.steps, sc.letters).join(" "),
        ]);
        it.keys = scale_keys(tonic, sc.steps);
        items.push(it);
    }
    let mut modes = item(
        "modes",
        t(lang, "Modes at a glance", "Modi im Überblick"),
        t(
            lang,
            "The seven modes use the notes of one major scale, each starting on another degree. On the white keys: C Ionian, D Dorian, E Phrygian, F Lydian, G Mixolydian, A Aeolian, B Locrian. Play a mode over the chord of its degree.",
            "Die sieben Modi nutzen die Töne einer Dur-Tonleiter, jeder beginnt auf einer anderen Stufe. Auf den weißen Tasten: C Ionisch, D Dorisch, E Phrygisch, F Lydisch, G Mixolydisch, A Äolisch, H Lokrisch. Ein Modus passt über den Akkord seiner Stufe.",
        ),
    );
    modes.table.push(vec![
        t(lang, "Mode", "Modus"),
        t(lang, "Degree", "Stufe"),
        t(lang, "Chord", "Akkord"),
        t(lang, "Sound", "Klang"),
    ]);
    for (m, d, c, en, de) in [
        ("Ionian", "I", "Cmaj7", "major, bright", "Dur, hell"),
        ("Dorian", "ii", "Dm7", "minor, warm", "Moll, warm"),
        ("Phrygian", "iii", "Em7", "minor, Spanish", "Moll, spanisch"),
        ("Lydian", "IV", "Fmaj7", "major, floating", "Dur, schwebend"),
        ("Mixolydian", "V", "G7", "major, bluesy", "Dur, bluesig"),
        ("Aeolian", "vi", "Am7", "minor, sad", "Moll, traurig"),
        ("Locrian", "vii", "Bm7b5", "unstable", "instabil"),
    ] {
        let name = match (lang, m) {
            (Lang::De, "Ionian") => "Ionisch",
            (Lang::De, "Dorian") => "Dorisch",
            (Lang::De, "Phrygian") => "Phrygisch",
            (Lang::De, "Lydian") => "Lydisch",
            (Lang::De, "Mixolydian") => "Mixolydisch",
            (Lang::De, "Aeolian") => "Äolisch",
            (Lang::De, "Locrian") => "Lokrisch",
            _ => m,
        };
        modes
            .table
            .push(vec![name.into(), d.into(), c.into(), t(lang, en, de)]);
    }
    items.insert(0, modes);
    RefSection {
        id: "scales".into(),
        title: t(lang, "Scales and modes", "Tonleitern und Modi"),
        intro: t(
            lang,
            "Formulas count from the root: b lowers a degree by a semitone, # raises it.",
            "Formeln zählen vom Grundton: b erniedrigt eine Stufe um einen Halbton, # erhöht sie.",
        ),
        items,
    }
}

fn intervals(lang: Lang) -> RefSection {
    let mut table = item(
        "intervals",
        t(lang, "Intervals", "Intervalle"),
        t(
            lang,
            "The distance between two notes, counted in semitones (one fret, or the next key on a piano). Turned upside down, an interval and its inversion add up to 12 semitones: a major third (4) becomes a minor sixth (8).",
            "Der Abstand zweier Töne, gezählt in Halbtönen (ein Bund, oder die nächste Taste am Klavier). Umgekehrt ergeben ein Intervall und seine Umkehrung zusammen 12 Halbtöne: aus der großen Terz (4) wird die kleine Sexte (8).",
        ),
    );
    table.table.push(vec![
        t(lang, "Semitones", "Halbtöne"),
        t(lang, "Interval", "Intervall"),
        t(lang, "Short", "Kurz"),
        t(lang, "From C", "Von C"),
        t(lang, "Sound", "Klang"),
    ]);
    for (n, en, de, short, note, s_en, s_de) in [
        (
            "0",
            "Unison",
            "Prime",
            "1",
            "C",
            "the same note",
            "derselbe Ton",
        ),
        (
            "1",
            "Minor second",
            "Kleine Sekunde",
            "b2",
            "Db",
            "sharp, tense",
            "scharf, gespannt",
        ),
        (
            "2",
            "Major second",
            "Große Sekunde",
            "2",
            "D",
            "a step",
            "ein Schritt",
        ),
        (
            "3",
            "Minor third",
            "Kleine Terz",
            "b3",
            "Eb",
            "minor, dark",
            "Moll, dunkel",
        ),
        (
            "4",
            "Major third",
            "Große Terz",
            "3",
            "E",
            "major, bright",
            "Dur, hell",
        ),
        (
            "5",
            "Perfect fourth",
            "Reine Quarte",
            "4",
            "F",
            "open, hymn-like",
            "offen, feierlich",
        ),
        (
            "6", "Tritone", "Tritonus", "b5 / #4", "Gb / F#", "restless", "unruhig",
        ),
        (
            "7",
            "Perfect fifth",
            "Reine Quinte",
            "5",
            "G",
            "open, strong (power chord)",
            "offen, kräftig (Powerchord)",
        ),
        (
            "8",
            "Minor sixth",
            "Kleine Sexte",
            "b6 / #5",
            "Ab",
            "bittersweet",
            "bittersüß",
        ),
        (
            "9",
            "Major sixth",
            "Große Sexte",
            "6",
            "A",
            "sweet, warm",
            "süß, warm",
        ),
        (
            "10",
            "Minor seventh",
            "Kleine Septime",
            "b7",
            "Bb",
            "bluesy, wants to move",
            "bluesig, will weiter",
        ),
        (
            "11",
            "Major seventh",
            "Große Septime",
            "7",
            "B",
            "dreamy, leans to the octave",
            "verträumt, strebt zur Oktave",
        ),
        (
            "12",
            "Octave",
            "Oktave",
            "8",
            "C",
            "the same note higher",
            "derselbe Ton höher",
        ),
        (
            "14",
            "Ninth",
            "None",
            "9",
            "D",
            "colour above the octave",
            "Farbe über der Oktave",
        ),
        (
            "17",
            "Eleventh",
            "Undezime",
            "11",
            "F",
            "suspended colour",
            "schwebende Farbe",
        ),
        (
            "21",
            "Thirteenth",
            "Tredezime",
            "13",
            "A",
            "rich, jazzy",
            "voll, jazzig",
        ),
    ] {
        table.table.push(vec![
            n.into(),
            t(lang, en, de),
            short.into(),
            note.into(),
            t(lang, s_en, s_de),
        ]);
    }
    let enharmonic = item(
        "enharmonic",
        t(lang, "Enharmonic notes", "Enharmonische Verwechslung"),
        t(
            lang,
            "One key, two names: C# = Db, D# = Eb, F# = Gb, G# = Ab, A# = Bb (and E# = F, Cb = B). The key decides the name: in E major it is G#, in Eb major Ab. Each letter appears once in a scale.",
            "Eine Taste, zwei Namen: Cis = Des, Dis = Es, Fis = Ges, Gis = As, Ais = B (und Eis = F, Ces = H). Die Tonart entscheidet den Namen: in E-Dur heißt er Gis, in Es-Dur As. Jeder Buchstabe kommt in einer Tonleiter einmal vor.",
        ),
    );
    let mut names = item(
        "note_names",
        t(
            lang,
            "Note names: English and German",
            "Notennamen: Englisch und Deutsch",
        ),
        t(
            lang,
            "German calls B \"H\" and Bb \"B\"; sharps add -is, flats -es (with As, Es, B as exceptions). GigCraft reads H and Hm in charts as B and Bm.",
            "Im Deutschen heißt B „H“ und Bb „B“; Kreuz hängt -is an, b hängt -es an (Ausnahmen As, Es, B). GigCraft liest H und Hm in Charts als B und Bm.",
        ),
    );
    names.table.push(vec![
        t(lang, "English", "Englisch"),
        t(lang, "German", "Deutsch"),
    ]);
    for (en, de) in [
        ("C", "C"),
        ("C# / Db", "Cis / Des"),
        ("D", "D"),
        ("D# / Eb", "Dis / Es"),
        ("E", "E"),
        ("F", "F"),
        ("F# / Gb", "Fis / Ges"),
        ("G", "G"),
        ("G# / Ab", "Gis / As"),
        ("A", "A"),
        ("A# / Bb", "Ais / B"),
        ("B", "H"),
    ] {
        names.table.push(row(&[en, de]));
    }
    RefSection {
        id: "intervals".into(),
        title: t(lang, "Intervals and notes", "Intervalle und Töne"),
        intro: t(
            lang,
            "Distances between notes are the building blocks of chords and scales.",
            "Abstände zwischen Tönen sind die Bausteine von Akkorden und Tonleitern.",
        ),
        items: vec![table, enharmonic, names],
    }
}

fn chords(lang: Lang) -> RefSection {
    let mut items = Vec::new();
    let mut build = item(
        "building",
        t(lang, "How chords are built", "Wie Akkorde aufgebaut sind"),
        t(
            lang,
            "A chord stacks thirds on a root: root, third, fifth makes a triad, the seventh a four-note chord, the 9, 11 and 13 are colours on top. The third decides major (3) or minor (b3); sus chords replace it with the 2 or 4. A slash names the bass: C/E is C with E lowest. In a chord symbol, 7 alone means the minor seventh (b7); maj7 (or Δ) the major seventh.",
            "Ein Akkord schichtet Terzen auf einen Grundton: Grundton, Terz, Quinte ergeben einen Dreiklang, die Septime einen Vierklang, 9, 11 und 13 sind Farben darüber. Die Terz entscheidet Dur (3) oder Moll (b3); sus-Akkorde ersetzen sie durch 2 oder 4. Ein Schrägstrich nennt den Bass: C/E ist C mit E als tiefstem Ton. Im Akkordsymbol heißt 7 allein die kleine Septime (b7), maj7 (oder Δ) die große.",
        ),
    );
    build.table.push(vec![
        t(lang, "Symbol", "Symbol"),
        t(lang, "Name", "Name"),
        t(lang, "Formula", "Formel"),
        t(lang, "On C", "Auf C"),
        t(lang, "Also written", "Auch geschrieben"),
    ]);
    for (sfx, en, de, also) in [
        ("", "Major", "Dur", "M, maj"),
        ("m", "Minor", "Moll", "min, -"),
        ("dim", "Diminished", "Vermindert", "°"),
        ("aug", "Augmented", "Übermäßig", "+, #5"),
        ("sus2", "Suspended second", "Sus2", "2"),
        ("sus4", "Suspended fourth", "Sus4", "sus"),
        ("5", "Power chord", "Powerchord", "(no 3)"),
        ("6", "Sixth", "Sexte", "add6"),
        ("m6", "Minor sixth", "Moll-Sexte", "-6"),
        ("7", "Dominant seventh", "Dominantseptakkord", "dom7"),
        ("maj7", "Major seventh", "Große Septime", "Δ, Δ7, M7"),
        ("m7", "Minor seventh", "Moll-Septakkord", "-7, min7"),
        ("m7b5", "Half-diminished", "Halbvermindert", "ø, ø7"),
        (
            "dim7",
            "Diminished seventh",
            "Verminderter Septakkord",
            "°7",
        ),
        (
            "mmaj7",
            "Minor-major seventh",
            "Moll mit großer Septime",
            "m(maj7), -Δ",
        ),
        ("7sus4", "Seventh, suspended fourth", "Sept-Sus4", "7sus"),
        ("add9", "Added ninth", "Mit None", "add2"),
        ("9", "Ninth", "None", "dom9"),
        ("maj9", "Major ninth", "Große None", "Δ9"),
        ("m9", "Minor ninth", "Moll-None", "-9"),
        ("11", "Eleventh", "Undezime", ""),
        ("13", "Thirteenth", "Tredezime", ""),
        ("69", "Six-nine", "Sechs-neun", "6/9"),
        (
            "7b9",
            "Seventh, flat nine",
            "Sept mit kleiner None",
            "7(b9)",
        ),
        (
            "7#9",
            "Seventh, sharp nine",
            "Sept mit übermäßiger None",
            "7(#9)",
        ),
        (
            "7#5",
            "Seventh, sharp five",
            "Sept mit übermäßiger Quinte",
            "7+, aug7",
        ),
    ] {
        let name = format!("C{sfx}");
        let Some(d) =
            crate::diagram::chord_diagrams(&name, crate::diagram::Instrument::Piano, None, &[])
        else {
            continue;
        };
        build.table.push(vec![
            name,
            t(lang, en, de),
            d.intervals.join(" "),
            d.notes.join(" "),
            also.into(),
        ]);
    }
    items.push(build);
    let inversions = item(
        "inversions",
        t(
            lang,
            "Inversions and slash chords",
            "Umkehrungen und Slash-Akkorde",
        ),
        t(
            lang,
            "The same chord with another note lowest: C (C E G) in root position, C/E (E G C) first inversion, C/G (G C E) second inversion. A bass that is not in the chord makes a new colour: C/D, F/G, Am/G. Bassists play the note after the slash; guitarists may leave it to the bass.",
            "Derselbe Akkord mit einem anderen tiefsten Ton: C (C E G) in Grundstellung, C/E (E G C) erste Umkehrung, C/G (G C E) zweite Umkehrung. Ein Bass, der nicht zum Akkord gehört, ergibt eine neue Farbe: C/D, F/G, Am/G. Bassisten spielen den Ton nach dem Schrägstrich; Gitarristen dürfen ihn dem Bass überlassen.",
        ),
    );
    items.push(inversions);
    let diagram = item(
        "reading_diagrams",
        t(lang, "Reading a chord diagram", "Ein Griffbild lesen"),
        t(
            lang,
            "Strings run top to bottom, the lowest string on the left; the thick line on top is the nut (or a fret number shows where the picture starts). Dots are fingers (1 index, 2 middle, 3 ring, 4 little finger), a bar across several strings is a barre, × above a string means don't play it, o play it open. On a piano picture the bass key is marked separately.",
            "Die Saiten laufen von oben nach unten, die tiefste links; der dicke Strich oben ist der Sattel (oder eine Bundzahl zeigt, wo das Bild beginnt). Punkte sind Finger (1 Zeige-, 2 Mittel-, 3 Ring-, 4 kleiner Finger), ein Balken über mehrere Saiten ist ein Barré, × über einer Saite heißt nicht anschlagen, o leer anschlagen. Im Klavierbild ist die Basstaste eigens markiert.",
        ),
    );
    items.push(diagram);
    let substitutions = item(
        "simplify",
        t(lang, "Simplifying chords", "Akkorde vereinfachen"),
        t(
            lang,
            "When a chord is too hard, play its triad: Cmaj7, Cadd9 and C6 become C; Am7 and Am9 become Am; G7sus4 becomes G; the bass of a slash chord can be left out. GigCraft's \"Simple chords\" does exactly this for the whole chart.",
            "Wenn ein Akkord zu schwer ist, spiel seinen Dreiklang: aus Cmaj7, Cadd9 und C6 wird C, aus Am7 und Am9 wird Am, aus G7sus4 wird G; den Bass eines Slash-Akkords kann man weglassen. „Einfache Akkorde“ in GigCraft macht genau das fürs ganze Chart.",
        ),
    );
    items.push(substitutions);
    RefSection {
        id: "chords".into(),
        title: t(lang, "Chords", "Akkorde"),
        intro: t(
            lang,
            "From triads to extensions; tap any chord in a chart to see how to play it.",
            "Vom Dreiklang bis zu den Erweiterungen; tipp im Chart auf einen Akkord, um seinen Griff zu sehen.",
        ),
        items,
    }
}

fn notation(lang: Lang) -> RefSection {
    let mut values = item(
        "note_values",
        t(lang, "Note values and rests", "Notenwerte und Pausen"),
        t(
            lang,
            "A dot adds half the value (dotted quarter = 1½ beats); a tie joins two notes into one; a triplet fits three notes in the time of two.",
            "Ein Punkt verlängert um die Hälfte (punktierte Viertel = 1½ Schläge); ein Haltebogen verbindet zwei Noten zu einer; eine Triole bringt drei Noten in der Zeit von zweien unter.",
        ),
    );
    values.table.push(vec![
        t(lang, "Note", "Note"),
        t(lang, "Beats in 4/4", "Schläge im 4/4"),
        t(lang, "Rest", "Pause"),
    ]);
    for (en, de, beats, rest_en, rest_de) in [
        (
            "Whole note (semibreve)",
            "Ganze Note",
            "4",
            "Whole rest (hangs from a line)",
            "Ganze Pause (hängt an der Linie)",
        ),
        (
            "Half note (minim)",
            "Halbe Note",
            "2",
            "Half rest (sits on a line)",
            "Halbe Pause (liegt auf der Linie)",
        ),
        (
            "Quarter note (crotchet)",
            "Viertelnote",
            "1",
            "Quarter rest",
            "Viertelpause",
        ),
        (
            "Eighth note (quaver)",
            "Achtelnote",
            "½",
            "Eighth rest",
            "Achtelpause",
        ),
        (
            "Sixteenth note (semiquaver)",
            "Sechzehntelnote",
            "¼",
            "Sixteenth rest",
            "Sechzehntelpause",
        ),
    ] {
        values.table.push(vec![
            t(lang, en, de),
            beats.into(),
            t(lang, rest_en, rest_de),
        ]);
    }
    let mut time = item(
        "time_signatures",
        t(lang, "Time signatures", "Taktarten"),
        t(
            lang,
            "The top number counts beats per bar, the bottom one says which note gets a beat (4 = quarter, 8 = eighth).",
            "Die obere Zahl zählt die Schläge pro Takt, die untere sagt, welcher Notenwert ein Schlag ist (4 = Viertel, 8 = Achtel).",
        ),
    );
    time.table.push(vec![
        t(lang, "Time", "Takt"),
        t(lang, "Count", "Zählen"),
        t(lang, "Feel", "Gefühl"),
    ]);
    for (sig, count, en, de) in [
        (
            "4/4",
            "1 2 3 4",
            "most pop and rock",
            "das meiste in Pop und Rock",
        ),
        ("3/4", "1 2 3", "waltz", "Walzer"),
        ("2/4", "1 2", "march, polka", "Marsch, Polka"),
        (
            "2/2 (¢)",
            "1 2",
            "cut time: fast 4/4 felt in two",
            "Alla breve: schnelles 4/4 in zwei gefühlt",
        ),
        (
            "6/8",
            "1 2 3 4 5 6",
            "two swaying beats of three",
            "zwei wiegende Schläge zu je drei",
        ),
        (
            "12/8",
            "1 2 3 4 5 6 7 8 9 10 11 12",
            "slow blues, shuffle: four beats of three",
            "langsamer Blues, Shuffle: vier Schläge zu je drei",
        ),
        ("5/4", "1 2 3 4 5", "odd: 3 + 2", "ungerade: 3 + 2"),
        (
            "7/8",
            "1 2 3 4 5 6 7",
            "odd: 2 + 2 + 3",
            "ungerade: 2 + 2 + 3",
        ),
    ] {
        time.table
            .push(vec![sig.into(), count.into(), t(lang, en, de)]);
    }
    let mut tempo = item(
        "tempo",
        t(lang, "Tempo words", "Tempobezeichnungen"),
        t(
            lang,
            "Italian tempo marks and roughly how many beats per minute they mean. rit./rall. slow down, accel. speed up, a tempo back to the old speed.",
            "Italienische Tempoangaben und ungefähr ihre Schläge pro Minute. rit./rall. langsamer werden, accel. schneller werden, a tempo zurück zum alten Tempo.",
        ),
    );
    tempo.table.push(vec![
        t(lang, "Mark", "Angabe"),
        t(lang, "Meaning", "Bedeutung"),
        "BPM".into(),
    ]);
    for (m, en, de, bpm) in [
        ("Largo", "broad, very slow", "breit, sehr langsam", "40–60"),
        ("Adagio", "slow", "langsam", "66–76"),
        ("Andante", "at walking pace", "gehend", "76–108"),
        ("Moderato", "moderate", "mäßig", "108–120"),
        ("Allegro", "fast, lively", "schnell, lebhaft", "120–156"),
        (
            "Vivace",
            "lively and fast",
            "lebhaft und schnell",
            "156–176",
        ),
        ("Presto", "very fast", "sehr schnell", "168–200"),
    ] {
        tempo
            .table
            .push(vec![m.into(), t(lang, en, de), bpm.into()]);
    }
    let mut dynamics = item(
        "dynamics",
        t(lang, "Dynamics", "Dynamik"),
        t(
            lang,
            "How loud. cresc. (or <) gets louder, dim./decresc. (or >) softer; sfz is a sudden accent.",
            "Wie laut. cresc. (oder <) wird lauter, dim./decresc. (oder >) leiser; sfz ist ein plötzlicher Akzent.",
        ),
    );
    dynamics.table.push(vec![
        t(lang, "Mark", "Zeichen"),
        t(lang, "Meaning", "Bedeutung"),
    ]);
    for (m, en, de) in [
        ("pp", "pianissimo – very soft", "pianissimo – sehr leise"),
        ("p", "piano – soft", "piano – leise"),
        ("mp", "mezzo piano – fairly soft", "mezzopiano – halbleise"),
        ("mf", "mezzo forte – fairly loud", "mezzoforte – halblaut"),
        ("f", "forte – loud", "forte – laut"),
        ("ff", "fortissimo – very loud", "fortissimo – sehr laut"),
    ] {
        dynamics.table.push(vec![m.into(), t(lang, en, de)]);
    }
    let mut navigation = item(
        "repeats",
        t(lang, "Repeats and road map", "Wiederholungen und Ablauf"),
        t(
            lang,
            "The signs that tell you where to go next in a chart.",
            "Die Zeichen, die sagen, wo es im Chart weitergeht.",
        ),
    );
    navigation.table.push(vec![
        t(lang, "Sign", "Zeichen"),
        t(lang, "Meaning", "Bedeutung"),
    ]);
    for (m, en, de) in [
        (
            "|: … :|",
            "repeat the bars between the signs",
            "die Takte zwischen den Zeichen wiederholen",
        ),
        (
            "1. / 2.",
            "first and second ending: play 1. the first time, skip to 2. on the repeat",
            "erste und zweite Klammer: beim ersten Mal 1., bei der Wiederholung gleich 2.",
        ),
        (
            "%",
            "repeat the previous bar",
            "den vorigen Takt wiederholen",
        ),
        (
            "D.C.",
            "da capo: back to the beginning",
            "da capo: zurück zum Anfang",
        ),
        (
            "D.S.",
            "dal segno: back to the sign (segno, an S with a slash)",
            "dal segno: zurück zum Zeichen (Segno, ein S mit Schrägstrich)",
        ),
        ("al Fine", "… and end at Fine", "… und bei Fine enden"),
        (
            "al Coda / To Coda",
            "… and jump to the coda at the coda sign (a circle with a cross)",
            "… und am Coda-Zeichen (Kreis mit Kreuz) zur Coda springen",
        ),
        (
            "Fermata",
            "hold the note as long as it feels right",
            "den Ton nach Gefühl halten",
        ),
        (
            "N.C.",
            "no chord: the band stops, voice or melody alone",
            "kein Akkord: die Band setzt aus, Stimme oder Melodie allein",
        ),
        (
            "/ / / /",
            "slashes: one strum per beat, rhythm free",
            "Striche: ein Anschlag pro Schlag, Rhythmus frei",
        ),
        (
            "x2, x4",
            "play this part twice, four times",
            "diesen Teil zweimal, viermal spielen",
        ),
    ] {
        navigation.table.push(vec![m.into(), t(lang, en, de)]);
    }
    let articulation = item(
        "articulation",
        t(lang, "Articulation", "Artikulation"),
        t(
            lang,
            "Staccato (dot): short and detached. Legato (slur): smooth, connected. Accent (>): stronger. Tenuto (–): full length. Marcato (^): strong and short. On guitar: H hammer-on, P pull-off, / slide, b bend, ~ vibrato, PM palm mute.",
            "Staccato (Punkt): kurz und abgesetzt. Legato (Bogen): gebunden. Akzent (>): betont. Tenuto (–): volle Länge. Marcato (^): kräftig und kurz. Auf der Gitarre: H Hammer-on, P Pull-off, / Slide, b Bending, ~ Vibrato, PM Palm Mute.",
        ),
    );
    RefSection {
        id: "notation".into(),
        title: t(lang, "Notation basics", "Notation"),
        intro: t(
            lang,
            "Rhythm, tempo, dynamics and the road map of a chart.",
            "Rhythmus, Tempo, Dynamik und der Ablauf eines Charts.",
        ),
        items: vec![values, time, tempo, dynamics, navigation, articulation],
    }
}

fn tunings(lang: Lang) -> RefSection {
    let mut guitar = item(
        "guitar_tunings",
        t(lang, "Guitar tunings", "Gitarrenstimmungen"),
        t(
            lang,
            "From the lowest string to the highest. Charts for a tuned-down guitar (Eb, D standard) usually keep the standard chord shapes; GigCraft draws the diagrams for a song's tuning when it knows it.",
            "Von der tiefsten zur höchsten Saite. Charts für eine tiefer gestimmte Gitarre (Es, D-Standard) behalten meist die Standardgriffe; GigCraft zeichnet die Griffbilder für die Stimmung des Songs, wenn es sie kennt.",
        ),
    );
    guitar.table.push(vec![
        t(lang, "Tuning", "Stimmung"),
        t(lang, "Strings", "Saiten"),
        t(lang, "Used for", "Verwendet für"),
    ]);
    for (n_en, n_de, s, en, de) in [
        (
            "Standard",
            "Standard",
            "E A D G B E",
            "almost everything",
            "fast alles",
        ),
        (
            "Half step down (Eb)",
            "Halbton tiefer (Es)",
            "Eb Ab Db Gb Bb Eb",
            "rock, grunge, easier on the voice",
            "Rock, Grunge, schont die Stimme",
        ),
        (
            "Whole step down (D standard)",
            "Ganzton tiefer (D-Standard)",
            "D G C F A D",
            "heavier rock",
            "härterer Rock",
        ),
        (
            "Drop D",
            "Drop D",
            "D A D G B E",
            "power chords with one finger, low D",
            "Powerchords mit einem Finger, tiefes D",
        ),
        ("Drop C", "Drop C", "C G C F A D", "metal", "Metal"),
        (
            "DADGAD",
            "DADGAD",
            "D A D G A D",
            "Celtic, folk, fingerstyle",
            "Keltisch, Folk, Fingerstyle",
        ),
        (
            "Open G",
            "Open G",
            "D G D G B D",
            "slide, blues, classic rock rhythm",
            "Slide, Blues, Rock-Rhythmus",
        ),
        (
            "Open D",
            "Open D",
            "D A D F# A D",
            "slide, folk",
            "Slide, Folk",
        ),
        ("Open E", "Open E", "E B E G# B E", "slide", "Slide"),
        (
            "Open C",
            "Open C",
            "C G C G C E",
            "fingerstyle, drones",
            "Fingerstyle, Bordunklänge",
        ),
    ] {
        guitar
            .table
            .push(vec![t(lang, n_en, n_de), s.into(), t(lang, en, de)]);
    }
    let mut others = item(
        "other_tunings",
        t(lang, "Bass, ukulele and others", "Bass, Ukulele und andere"),
        t(
            lang,
            "Strings from the lowest-numbered (top in a diagram) to the highest. The ukulele's g string is re-entrant: it is higher than the C next to it.",
            "Saiten von der ersten (oben im Griffbild) bis zur letzten. Die g-Saite der Ukulele ist re-entrant: sie klingt höher als das C daneben.",
        ),
    );
    others.table.push(vec![
        t(lang, "Instrument", "Instrument"),
        t(lang, "Strings", "Saiten"),
    ]);
    for (en, de, s) in [
        ("Bass (4 strings)", "Bass (4 Saiten)", "E A D G"),
        ("Bass (5 strings)", "Bass (5 Saiten)", "B E A D G"),
        ("Bass (6 strings)", "Bass (6 Saiten)", "B E A D G C"),
        (
            "Ukulele (soprano, concert, tenor)",
            "Ukulele (Sopran, Konzert, Tenor)",
            "g C E A",
        ),
        ("Ukulele, low G", "Ukulele, tiefes G", "G C E A"),
        ("Baritone ukulele", "Bariton-Ukulele", "D G B E"),
        ("Mandolin", "Mandoline", "G D A E"),
        ("Violin", "Geige", "G D A E"),
        ("Viola", "Bratsche", "C G D A"),
        ("Cello", "Cello", "C G D A"),
        (
            "Banjo (5 strings, open G)",
            "Banjo (5 Saiten, Open G)",
            "g D G B D",
        ),
        (
            "12-string guitar",
            "12-saitige Gitarre",
            "E A D G B E (octave/unison pairs)",
        ),
    ] {
        others.table.push(vec![t(lang, en, de), s.into()]);
    }
    let mut capo = item(
        "capo",
        t(lang, "Capo", "Kapodaster"),
        t(
            lang,
            "A capo raises every string: you play the same shapes, they sound higher. Read across: a G shape with the capo on fret 2 sounds as A. To play in a key with easy shapes, find the key in the table and use the column's shape.",
            "Ein Kapodaster hebt alle Saiten an: Du greifst dieselben Formen, sie klingen höher. Quer lesen: ein G-Griff mit Kapo im 2. Bund klingt als A. Um in einer Tonart mit leichten Griffen zu spielen, such die Tonart in der Tabelle und nimm den Griff der Spalte.",
        ),
    );
    let shapes = ["C", "A", "G", "E", "D", "Am", "Em", "Dm"];
    let mut head = vec![t(lang, "Capo", "Kapo")];
    head.extend(shapes.iter().map(|s| (*s).to_string()));
    capo.table.push(head);
    for fret in 0..=7 {
        let mut r = vec![if fret == 0 {
            t(lang, "none", "ohne")
        } else {
            fret.to_string()
        }];
        for s in shapes {
            r.push(usual_key_name(&crate::transpose_chord_name(
                s,
                fret,
                Some(false),
            )));
        }
        capo.table.push(r);
    }
    let pitch = item(
        "pitch",
        t(lang, "Concert pitch", "Kammerton"),
        t(
            lang,
            "A4 = 440 Hz is the usual reference (some orchestras tune to 442 or 443). Middle C is C4. An octave doubles the frequency; one semitone is about 6 % higher.",
            "A4 = 440 Hz ist der übliche Bezugston (manche Orchester stimmen auf 442 oder 443). Das mittlere C ist C4. Eine Oktave verdoppelt die Frequenz, ein Halbton liegt etwa 6 % höher.",
        ),
    );
    RefSection {
        id: "tunings".into(),
        title: t(lang, "Tunings", "Stimmungen"),
        intro: t(
            lang,
            "Open strings of common instruments and tunings, and what a capo does.",
            "Leersaiten gängiger Instrumente und Stimmungen, und was ein Kapodaster bewirkt.",
        ),
        items: vec![guitar, others, capo, pitch],
    }
}

/// A key in its usual spelling: Bb rather than A#, but F# and C#m.
fn usual_key_name(name: &str) -> String {
    let flat = [
        ("C#m", "C#m"),
        ("D#m", "Ebm"),
        ("G#m", "G#m"),
        ("A#m", "Bbm"),
        ("C#", "Db"),
        ("D#", "Eb"),
        ("G#", "Ab"),
        ("A#", "Bb"),
    ];
    flat.iter()
        .find(|(from, _)| *from == name)
        .map_or_else(|| name.to_string(), |(_, to)| (*to).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scales_are_spelled_like_musicians_write_them() {
        assert_eq!(spell("F#", &MAJOR, &SEVEN).join(" "), "F# G# A# B C# D# E#");
        assert_eq!(spell("Bb", &MAJOR, &SEVEN).join(" "), "Bb C D Eb F G A");
        assert_eq!(
            spell("A", &[0, 3, 5, 6, 7, 10], &[0, 2, 3, 4, 4, 6]).join(" "),
            "A C D Eb E G"
        );
    }

    #[test]
    fn both_languages_have_every_entry_and_tables_are_square() {
        let en = reference(Lang::En);
        let de = reference(Lang::De);
        assert_eq!(en.len(), de.len());
        for (a, b) in en.iter().zip(&de) {
            assert_eq!(a.id, b.id);
            assert_eq!(a.items.len(), b.items.len());
            assert_ne!(a.title, b.title, "{}", a.id);
            for (x, y) in a.items.iter().zip(&b.items) {
                assert_eq!(x.id, y.id);
                assert!(!x.text.is_empty() && !y.text.is_empty(), "{}", x.id);
                assert_eq!(x.table.len(), y.table.len(), "{}", x.id);
                if let Some(head) = x.table.first() {
                    assert!(x.table.iter().all(|r| r.len() == head.len()), "{}", x.id);
                }
            }
        }
        // The chord table has every chord it lists.
        let chords = en.iter().find(|s| s.id == "chords").unwrap();
        assert_eq!(chords.items[0].table.len(), 27);
        assert_eq!(chords.items[0].table[13][3], "C Eb Gb Bb");
    }

    #[test]
    fn search_finds_entries_in_both_languages() {
        let hits = search(Lang::De, "dorisch");
        assert_eq!(hits.len(), 1);
        assert!(hits[0].items.iter().any(|i| i.id == "dorian"));
        let hits = search(Lang::En, "drop d");
        assert!(
            hits.iter()
                .any(|s| s.items.iter().any(|i| i.id == "guitar_tunings"))
        );
        assert_eq!(search(Lang::En, "").len(), 6);
        assert!(search(Lang::En, "xylophone quantum").is_empty());
        // A section title gives the whole section.
        let hits = search(Lang::En, "tunings");
        assert_eq!(hits[0].items.len(), 4);
    }
}
