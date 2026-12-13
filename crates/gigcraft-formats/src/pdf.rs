//! Print-ready PDF: a song's chart, a setlist overview, or both.
//!
//! A small PDF 1.4 writer of its own: the 14 standard fonts (no embedding),
//! WinAnsi text (Western European letters; others print as "?"), A4 pages.
//! Charts are set in Courier, so chords stay above their syllables.

use crate::chart_text::{LineKind, chart_lines, song_facts, wrap_plain};
use crate::text::format_tempo;
use gigcraft_chordpro::Chart;
use gigcraft_model::{Entry, Setlist, Song, SongId, format_duration};
use serde::Deserialize;
use std::fmt::Write as _;

/// A song's chart in a key (`None`: the song's own), for [`setlist_pdf`].
pub type ChartOf<'a> = &'a dyn Fn(SongId, Option<&str>) -> Option<Chart>;

/// Words printed in a setlist, in the user's language (English by default).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Labels {
    pub total: String,
    #[serde(rename = "break")]
    pub brk: String,
    pub optional: String,
    pub missing: String,
    pub no_songs: String,
}

impl Default for Labels {
    fn default() -> Self {
        Self {
            total: "Total".into(),
            brk: "Break".into(),
            optional: "optional".into(),
            missing: "(missing song)".into(),
            no_songs: "(no songs)".into(),
        }
    }
}

const PAGE_W: f32 = 595.28;
const PAGE_H: f32 = 841.89;
const MARGIN: f32 = 50.0;
const TOP: f32 = 56.0;
const BOTTOM: f32 = 56.0;
const CHART_SIZE: f32 = 10.5;

const BLACK: Rgb = (0.1, 0.1, 0.1);
const GREY: Rgb = (0.42, 0.42, 0.45);
const CHORD: Rgb = (0.08, 0.32, 0.66);
const ACCENT: Rgb = (0.72, 0.42, 0.0);

type Rgb = (f32, f32, f32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Font {
    Sans,
    SansBold,
    SansItalic,
    Mono,
    MonoBold,
}

impl Font {
    const ALL: [Font; 5] = [
        Font::Sans,
        Font::SansBold,
        Font::SansItalic,
        Font::Mono,
        Font::MonoBold,
    ];

    fn base(self) -> &'static str {
        match self {
            Font::Sans => "Helvetica",
            Font::SansBold => "Helvetica-Bold",
            Font::SansItalic => "Helvetica-Oblique",
            Font::Mono => "Courier",
            Font::MonoBold => "Courier-Bold",
        }
    }

    fn tag(self) -> usize {
        Font::ALL.iter().position(|f| *f == self).unwrap_or(0) + 1
    }

    /// Width of `text` in points.
    fn width(self, text: &str, size: f32) -> f32 {
        let units: u32 = match self {
            Font::Mono | Font::MonoBold => 600 * text.chars().count() as u32,
            Font::SansBold => text.chars().map(helvetica_bold_width).sum(),
            _ => text.chars().map(helvetica_width).sum(),
        };
        units as f32 * size / 1000.0
    }
}

/// Helvetica's advance widths (1/1000 em) for printable ASCII.
fn helvetica_width(c: char) -> u32 {
    const W: [u16; 95] = [
        278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278,
        278, // ' '..'/'
        556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584,
        556, // '0'..'?'
        1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722,
        778, // '@'..'O'
        667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469,
        556, // 'P'..'_'
        333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556,
        556, // '`'..'o'
        556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584, // 'p'..'~'
    ];
    match c as u32 {
        n @ 32..=126 => u32::from(W[(n - 32) as usize]),
        _ => 556,
    }
}

/// Helvetica-Bold's advance widths (1/1000 em) for printable ASCII.
fn helvetica_bold_width(c: char) -> u32 {
    const W: [u16; 95] = [
        278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278,
        278, // ' '..'/'
        556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 333, 333, 584, 584, 584,
        611, // '0'..'?'
        975, 722, 722, 722, 722, 667, 611, 778, 722, 278, 556, 722, 611, 833, 722,
        778, // '@'..'O'
        667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 333, 278, 333, 584,
        556, // 'P'..'_'
        333, 556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556, 278, 889, 611,
        611, // '`'..'o'
        611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389, 280, 389, 584, // 'p'..'~'
    ];
    match c as u32 {
        n @ 32..=126 => u32::from(W[(n - 32) as usize]),
        _ => 611,
    }
}

/// A character in WinAnsi encoding (Windows-1252), if it has one.
fn winansi(c: char) -> Option<u8> {
    let n = c as u32;
    match n {
        32..=126 | 160..=255 => Some(n as u8),
        _ => Some(match c {
            '€' => 0x80,
            '‚' => 0x82,
            'ƒ' => 0x83,
            '„' => 0x84,
            '…' => 0x85,
            '†' => 0x86,
            '‡' => 0x87,
            'ˆ' => 0x88,
            '‰' => 0x89,
            'Š' => 0x8A,
            '‹' => 0x8B,
            'Œ' => 0x8C,
            'Ž' => 0x8E,
            '‘' => 0x91,
            '’' => 0x92,
            '“' => 0x93,
            '”' => 0x94,
            '•' => 0x95,
            '–' => 0x96,
            '—' => 0x97,
            '˜' => 0x98,
            '™' => 0x99,
            'š' => 0x9A,
            '›' => 0x9B,
            'œ' => 0x9C,
            'ž' => 0x9E,
            'Ÿ' => 0x9F,
            '♯' => b'#',
            '♭' => b'b',
            '\t' => b' ',
            _ => return None,
        }),
    }
}

/// A PDF string literal: `(text)` in WinAnsi with `\`, `(` and `)` escaped.
fn pdf_string(text: &str) -> Vec<u8> {
    let mut out = vec![b'('];
    for c in text.chars() {
        match winansi(c).unwrap_or(b'?') {
            b @ (b'\\' | b'(' | b')') => out.extend([b'\\', b]),
            b => out.push(b),
        }
    }
    out.push(b')');
    out
}

#[derive(Debug, Clone)]
struct Run {
    font: Font,
    size: f32,
    x: f32,
    y: f32,
    color: Rgb,
    text: String,
}

/// Pages being filled from the top down.
#[derive(Debug)]
struct Doc {
    pages: Vec<Vec<Run>>,
    /// Baseline of the last line on the current page.
    y: f32,
}

impl Doc {
    fn new() -> Self {
        Self {
            pages: vec![Vec::new()],
            y: PAGE_H - TOP,
        }
    }

    fn new_page(&mut self) {
        if self.pages.last().is_some_and(Vec::is_empty) {
            self.y = PAGE_H - TOP;
            return;
        }
        self.pages.push(Vec::new());
        self.y = PAGE_H - TOP;
    }

    /// Make sure `height` more points fit on this page.
    fn keep(&mut self, height: f32) {
        if self.y - height < BOTTOM {
            self.new_page();
        }
    }

    fn space(&mut self, h: f32) {
        self.y -= h;
    }

    /// Move down one line of `size` and put `text` at `x`.
    fn line(&mut self, font: Font, size: f32, x: f32, color: Rgb, text: &str) {
        let h = size * 1.3;
        self.keep(h);
        self.y -= h;
        self.put(font, size, x, color, text);
    }

    /// Put `text` at `x` on the current baseline.
    fn put(&mut self, font: Font, size: f32, x: f32, color: Rgb, text: &str) {
        if text.trim().is_empty() {
            return;
        }
        let y = self.y;
        if let Some(page) = self.pages.last_mut() {
            page.push(Run {
                font,
                size,
                x,
                y,
                color,
                text: text.to_string(),
            });
        }
    }

    /// Put `text` so it ends at `right` on the current baseline.
    fn put_right(&mut self, font: Font, size: f32, right: f32, color: Rgb, text: &str) {
        let x = right - font.width(text, size);
        self.put(font, size, x, color, text);
    }

    /// Wrapped text, `size` points, from `x` to the right margin.
    fn paragraph(&mut self, font: Font, size: f32, x: f32, color: Rgb, text: &str) {
        let chars = ((PAGE_W - MARGIN - x) / (size * 0.5)).max(10.0) as usize;
        for para in text.lines() {
            for l in wrap_plain(para.trim(), chars) {
                self.line(font, size, x, color, &l);
            }
        }
    }

    /// The PDF file: each page with "n / N" at the bottom, `footer` left of it.
    fn finish(mut self, title: &str, footer: &str) -> Vec<u8> {
        if self.pages.len() > 1 && self.pages.last().is_some_and(Vec::is_empty) {
            self.pages.pop();
        }
        let n = self.pages.len();
        for (i, page) in self.pages.iter_mut().enumerate() {
            let num = format!("{} / {n}", i + 1);
            let size = 8.0;
            page.push(Run {
                font: Font::Sans,
                size,
                x: PAGE_W - MARGIN - Font::Sans.width(&num, size),
                y: BOTTOM - 26.0,
                color: GREY,
                text: num,
            });
            if !footer.is_empty() {
                page.push(Run {
                    font: Font::Sans,
                    size,
                    x: MARGIN,
                    y: BOTTOM - 26.0,
                    color: GREY,
                    text: footer.to_string(),
                });
            }
        }
        write_pdf(&self.pages, title)
    }
}

/// The bytes of a PDF with these pages.
fn write_pdf(pages: &[Vec<Run>], title: &str) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut offsets: Vec<usize> = Vec::new();
    out.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");
    let fonts = Font::ALL.len();
    // Objects: 1 catalog, 2 pages, 3 info, fonts, then a page and its content each.
    let first_page = 4 + fonts;
    let obj = |out: &mut Vec<u8>, offsets: &mut Vec<usize>, body: &[u8]| {
        offsets.push(out.len());
        let _ = writeln!(Sink(out), "{} 0 obj", offsets.len());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    };
    obj(&mut out, &mut offsets, b"<< /Type /Catalog /Pages 2 0 R >>");
    let kids: String = (0..pages.len())
        .map(|i| format!("{} 0 R", first_page + 2 * i))
        .collect::<Vec<_>>()
        .join(" ");
    obj(
        &mut out,
        &mut offsets,
        format!("<< /Type /Pages /Kids [{kids}] /Count {} >>", pages.len()).as_bytes(),
    );
    let mut info = b"<< /Producer (GigCraft) /Title ".to_vec();
    info.extend(pdf_string(title));
    info.extend_from_slice(b" >>");
    obj(&mut out, &mut offsets, &info);
    for f in Font::ALL {
        obj(
            &mut out,
            &mut offsets,
            format!(
                "<< /Type /Font /Subtype /Type1 /BaseFont /{} /Encoding /WinAnsiEncoding >>",
                f.base()
            )
            .as_bytes(),
        );
    }
    let font_res: String = Font::ALL
        .iter()
        .map(|f| format!("/F{} {} 0 R", f.tag(), 3 + f.tag()))
        .collect::<Vec<_>>()
        .join(" ");
    for (i, page) in pages.iter().enumerate() {
        let content_id = first_page + 2 * i + 1;
        obj(
            &mut out,
            &mut offsets,
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PAGE_W} {PAGE_H}] \
                 /Resources << /Font << {font_res} >> >> /Contents {content_id} 0 R >>"
            )
            .as_bytes(),
        );
        let mut stream: Vec<u8> = Vec::new();
        for r in page {
            let _ = write!(
                Sink(&mut stream),
                "BT /F{} {:.2} Tf {:.3} {:.3} {:.3} rg {:.2} {:.2} Td ",
                r.font.tag(),
                r.size,
                r.color.0,
                r.color.1,
                r.color.2,
                r.x,
                r.y
            );
            stream.extend(pdf_string(&r.text));
            stream.extend_from_slice(b" Tj ET\n");
        }
        let mut body = format!("<< /Length {} >>\nstream\n", stream.len()).into_bytes();
        body.extend(stream);
        body.extend_from_slice(b"\nendstream");
        obj(&mut out, &mut offsets, &body);
    }
    let xref = out.len();
    let _ = write!(
        Sink(&mut out),
        "xref\n0 {}\n0000000000 65535 f \n",
        offsets.len() + 1
    );
    for o in &offsets {
        let _ = writeln!(Sink(&mut out), "{o:010} 00000 n ");
    }
    let _ = write!(
        Sink(&mut out),
        "trailer\n<< /Size {} /Root 1 0 R /Info 3 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        offsets.len() + 1
    );
    out
}

/// `write!` into a byte vector.
struct Sink<'a>(&'a mut Vec<u8>);

impl std::fmt::Write for Sink<'_> {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.0.extend_from_slice(s.as_bytes());
        Ok(())
    }
}

/// Title, artist, facts and the chart of one song, from the top of a page.
fn add_song(doc: &mut Doc, song: &Song, chart: &Chart, key: Option<&str>, gig_notes: &str) {
    doc.line(Font::SansBold, 20.0, MARGIN, BLACK, song.title.trim());
    if !song.artist.trim().is_empty() {
        doc.line(Font::Sans, 12.0, MARGIN, GREY, song.artist.trim());
    }
    let facts = song_facts(song, key);
    if !facts.is_empty() {
        doc.space(2.0);
        doc.line(Font::Sans, 10.0, MARGIN, BLACK, &facts);
    }
    if !gig_notes.trim().is_empty() {
        doc.paragraph(Font::SansItalic, 10.0, MARGIN, ACCENT, gig_notes.trim());
    }
    doc.space(10.0);
    let width = ((PAGE_W - 2.0 * MARGIN) / (CHART_SIZE * 0.6)) as usize;
    let lines = chart_lines(chart, width);
    let h = CHART_SIZE * 1.3;
    for l in &lines {
        match l.kind {
            LineKind::Empty => {
                doc.space(h * 0.6);
                continue;
            }
            LineKind::Heading => {
                // A heading never ends a page.
                doc.keep(h * 3.2);
                doc.line(Font::SansBold, CHART_SIZE, MARGIN, BLACK, &l.text);
            }
            LineKind::Chords => {
                if l.keep_with_next {
                    doc.keep(h * 2.0);
                }
                doc.line(Font::MonoBold, CHART_SIZE, MARGIN, CHORD, &l.text);
            }
            LineKind::Lyrics => doc.line(Font::Mono, CHART_SIZE, MARGIN, BLACK, &l.text),
            LineKind::Comment => {
                doc.line(Font::SansItalic, CHART_SIZE - 0.5, MARGIN, GREY, &l.text);
            }
        }
    }
}

/// A song's chart as a PDF (`key`: the key it is printed in, if not its own).
#[must_use]
pub fn song_pdf(song: &Song, chart: &Chart, key: Option<&str>) -> Vec<u8> {
    let mut doc = Doc::new();
    add_song(&mut doc, song, chart, key, "");
    doc.finish(&song.title, &song.display_name())
}

/// A setlist as a PDF: the overview (sets, songs with key, tempo and length,
/// notes, breaks, set times) and, with `chart_of`, every song's chart on its
/// own pages in the gig's key.
pub fn setlist_pdf<'a>(
    setlist: &Setlist,
    lookup: impl Fn(SongId) -> Option<&'a Song>,
    chart_of: Option<ChartOf<'_>>,
    labels: &Labels,
) -> Vec<u8> {
    let mut doc = Doc::new();
    let right = PAGE_W - MARGIN;
    doc.line(Font::SansBold, 22.0, MARGIN, BLACK, setlist.name.trim());
    if let Some(d) = setlist.date.as_deref().filter(|d| !d.trim().is_empty()) {
        doc.line(Font::Sans, 12.0, MARGIN, GREY, d.trim());
    }
    if !setlist.notes.trim().is_empty() {
        doc.space(4.0);
        doc.paragraph(Font::Sans, 10.0, MARGIN, BLACK, setlist.notes.trim());
    }
    let timing = setlist.timing(|id| lookup(id).and_then(|s| s.duration_secs));
    let mut number = 0usize;
    for (si, set) in setlist.sets.iter().enumerate() {
        doc.space(12.0);
        doc.keep(14.0 * 1.3 + 11.0 * 1.3 * 2.0);
        doc.line(Font::SansBold, 14.0, MARGIN, BLACK, set.name.trim());
        if let Some(secs) = timing.per_set.get(si).filter(|s| **s > 0) {
            doc.put_right(Font::Sans, 11.0, right, GREY, &format_duration(*secs));
        }
        doc.space(2.0);
        if set.entries.is_empty() {
            doc.line(
                Font::SansItalic,
                11.0,
                MARGIN + 26.0,
                GREY,
                &labels.no_songs,
            );
        }
        for entry in &set.entries {
            match entry {
                Entry::Song(e) => {
                    number += 1;
                    let song = lookup(e.song);
                    doc.line(Font::Sans, 11.0, MARGIN, GREY, "");
                    doc.put_right(Font::Sans, 11.0, MARGIN + 20.0, GREY, &format!("{number}."));
                    let key = e.key.as_ref().or(song.and_then(|s| s.key.as_ref()));
                    let tempo = e.tempo_bpm.or(song.and_then(|s| s.tempo_bpm));
                    if let Some(k) = key {
                        doc.put(Font::SansBold, 11.0, right - 150.0, BLACK, k.trim());
                    }
                    if let Some(t) = tempo {
                        doc.put(
                            Font::Sans,
                            11.0,
                            right - 105.0,
                            GREY,
                            &format!("{} BPM", format_tempo(t)),
                        );
                    }
                    if let Some(d) = song.and_then(|s| s.duration_secs) {
                        doc.put_right(Font::Sans, 11.0, right, GREY, &format_duration(d));
                    }
                    let left = MARGIN + 26.0;
                    let mut room = right - 160.0 - left;
                    // "optional" right of the title, the artist in what is left.
                    if e.optional {
                        let w = Font::SansItalic.width(&labels.optional, 11.0);
                        doc.put(
                            Font::SansItalic,
                            11.0,
                            right - 160.0 - w,
                            ACCENT,
                            &labels.optional,
                        );
                        room -= w + 8.0;
                    }
                    match song {
                        Some(s) => {
                            let title = fit(Font::SansBold, 11.0, s.title.trim(), room);
                            doc.put(Font::SansBold, 11.0, left, BLACK, &title);
                            let used = Font::SansBold.width(&title, 11.0) + 4.0;
                            if !s.artist.trim().is_empty() && used + 30.0 < room {
                                let artist = fit(
                                    Font::Sans,
                                    11.0,
                                    &format!("– {}", s.artist.trim()),
                                    room - used,
                                );
                                doc.put(Font::Sans, 11.0, left + used, GREY, &artist);
                            }
                        }
                        None => doc.put(Font::SansItalic, 11.0, left, GREY, &labels.missing),
                    }
                    if !e.notes.trim().is_empty() {
                        doc.paragraph(Font::SansItalic, 9.5, MARGIN + 26.0, ACCENT, e.notes.trim());
                    }
                }
                Entry::Break { label, minutes } => {
                    let text = if label.trim().is_empty() {
                        format!("— {} ({minutes} min) —", labels.brk)
                    } else {
                        format!("— {}: {} ({minutes} min) —", labels.brk, label.trim())
                    };
                    doc.space(3.0);
                    doc.line(Font::SansItalic, 11.0, MARGIN + 26.0, GREY, &text);
                    doc.space(3.0);
                }
            }
        }
    }
    doc.space(14.0);
    let mut total = format!("{}: {}", labels.total, format_duration(timing.total));
    if timing.optional > 0 {
        let _ = write!(
            total,
            "  (+{} {})",
            format_duration(timing.optional),
            labels.optional
        );
    }
    doc.line(Font::SansBold, 12.0, MARGIN, BLACK, &total);
    if let Some(chart_of) = chart_of {
        for entry in setlist.sets.iter().flat_map(|s| &s.entries) {
            let Entry::Song(e) = entry else { continue };
            let Some(song) = lookup(e.song) else { continue };
            let key = e.key.as_deref().or(song.key.as_deref());
            let Some(chart) = chart_of(e.song, e.key.as_deref()) else {
                continue;
            };
            doc.new_page();
            add_song(&mut doc, song, &chart, key, &e.notes);
        }
    }
    let footer = match setlist.date.as_deref() {
        Some(d) if !d.trim().is_empty() => format!("{} – {}", setlist.name.trim(), d.trim()),
        _ => setlist.name.trim().to_string(),
    };
    doc.finish(&setlist.name, &footer)
}

/// `text` shortened with "…" to fit `width` points.
fn fit(font: Font, size: f32, text: &str, width: f32) -> String {
    if font.width(text, size) <= width {
        return text.to_string();
    }
    let mut s: String = text.to_string();
    while !s.is_empty() && font.width(&format!("{s}…"), size) > width {
        s.pop();
    }
    format!("{}…", s.trim_end())
}
