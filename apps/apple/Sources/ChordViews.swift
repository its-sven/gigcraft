import SwiftUI

// Chord diagrams on iPhone and iPad: a fretboard or piano drawing, the sheet
// that opens when a chord in a chart is tapped, and the strip of the song's
// chords above the chart. The shapes come from the Rust core.

/// The instrument diagrams are drawn for (per device).
enum ChordInstrument: String, CaseIterable, Identifiable {
    case guitar, ukulele, piano
    var id: String { rawValue }
    var title: LocalizedStringKey {
        switch self {
        case .guitar: "Guitar"
        case .ukulele: "Ukulele"
        case .piano: "Piano"
        }
    }
}

/// A chord to show, with what it needs from its song.
struct ChordRequest: Identifiable, Equatable {
    var chord: String
    var tuning: String?
    var capo: UInt8?
    /// The chart text (for its `{define}` lines).
    var chart: String?
    var id: String { chord }
}

/// A fretboard with one fingering.
struct FretboardView: View {
    let fingering: ChordFingering
    let strings: [String]
    var width: CGFloat = 150

    private var rows: Int {
        let top = fingering.frets.map { Int($0) - Int(fingering.baseFret) + 1 }.max() ?? 4
        return max(4, top)
    }

    var body: some View {
        let n = max(2, fingering.frets.count)
        let gap = width / CGFloat(n + 1)
        let fretH = gap * 1.25
        let top = gap * 1.1
        let labelW: CGFloat = fingering.baseFret > 1 ? gap * 0.9 : 0
        let height = top + fretH * CGFloat(rows) + gap * 0.9
        Canvas { ctx, _ in
            let x0 = labelW + gap
            let x = { (s: Int) in x0 + gap * CGFloat(s) }
            let y = { (r: CGFloat) in top + fretH * r }
            var grid = Path()
            for s in 0..<n {
                grid.move(to: CGPoint(x: x(s), y: y(0)))
                grid.addLine(to: CGPoint(x: x(s), y: y(CGFloat(rows))))
            }
            for r in 0...rows {
                grid.move(to: CGPoint(x: x(0), y: y(CGFloat(r))))
                grid.addLine(to: CGPoint(x: x(n - 1), y: y(CGFloat(r))))
            }
            ctx.stroke(grid, with: .color(.secondary), lineWidth: 1)
            let small = Font.system(size: max(9, gap * 0.55))
            if fingering.baseFret <= 1 {
                var nut = Path()
                nut.move(to: CGPoint(x: x(0), y: y(0)))
                nut.addLine(to: CGPoint(x: x(n - 1), y: y(0)))
                ctx.stroke(nut, with: .color(.primary), lineWidth: max(2.5, gap * 0.18))
            } else {
                ctx.draw(Text(verbatim: "\(fingering.baseFret)").font(small).foregroundStyle(.secondary),
                         at: CGPoint(x: x(0) - gap * 0.45, y: y(0.5)), anchor: .trailing)
            }
            let dotR = gap * 0.36
            let rowOf = { (fret: Int8) in CGFloat(Int(fret) - Int(fingering.baseFret)) + 0.5 }
            if let b = fingering.barreFret {
                let yy = y(rowOf(Int8(b)))
                let rect = CGRect(x: x(Int(fingering.barreFrom)) - dotR, y: yy - dotR * 0.8,
                                  width: x(Int(fingering.barreTo)) - x(Int(fingering.barreFrom)) + dotR * 2, height: dotR * 1.6)
                ctx.fill(Path(roundedRect: rect, cornerRadius: dotR), with: .color(.chord))
            }
            for (s, fret) in fingering.frets.enumerated() {
                let above = CGPoint(x: x(s), y: top - gap * 0.5)
                if fret < 0 {
                    ctx.draw(Text(verbatim: "×").font(small).foregroundStyle(.secondary), at: above)
                } else if fret == 0 {
                    let r = gap * 0.2
                    ctx.stroke(Path(ellipseIn: CGRect(x: above.x - r, y: above.y - r, width: r * 2, height: r * 2)),
                               with: .color(.primary), lineWidth: 1.3)
                } else {
                    let c = CGPoint(x: x(s), y: y(rowOf(fret)))
                    ctx.fill(Path(ellipseIn: CGRect(x: c.x - dotR, y: c.y - dotR, width: dotR * 2, height: dotR * 2)),
                             with: .color(.chord))
                    let finger = s < fingering.fingers.count ? fingering.fingers[s] : 0
                    if finger > 0 {
                        ctx.draw(Text(verbatim: "\(finger)").font(.system(size: max(8, gap * 0.48), weight: .bold))
                            .foregroundStyle(Color(uiColor: .systemBackground)), at: c)
                    }
                }
                if s < strings.count {
                    ctx.draw(Text(verbatim: strings[s]).font(small).foregroundStyle(.secondary),
                             at: CGPoint(x: x(s), y: y(CGFloat(rows)) + gap * 0.45))
                }
            }
        }
        .frame(width: width + labelW, height: height)
        .accessibilityElement()
        .accessibilityLabel(Text(zip(strings, fingering.frets).map { s, f in
            f < 0 ? "\(s) ×" : "\(s) \(f)"
        }.joined(separator: ", ")))
    }
}

/// A piano keyboard with `keys` (MIDI) pressed; the first one, the bass, in amber.
struct KeyboardView: View {
    let keys: [UInt8]
    var width: CGFloat = 260
    private static let black: Set<Int> = [1, 3, 6, 8, 10]

    var body: some View {
        let lo = Int(keys.min() ?? 60), hi = Int(keys.max() ?? 71)
        let start = lo - lo % 12
        let end = max(hi - hi % 12 + 11, start + 23)
        let whites = (start...end).filter { !Self.black.contains($0 % 12) }
        let ww = width / CGFloat(whites.count)
        let h = ww * 4.2
        let bass = keys.first.map(Int.init)
        Canvas { ctx, _ in
            func fill(_ k: Int, _ base: Color) -> Color {
                if k == bass { return .accentColor }
                return keys.contains(UInt8(k)) ? .chord : base
            }
            for (i, k) in whites.enumerated() {
                let r = CGRect(x: ww * CGFloat(i) + 0.5, y: 0, width: ww - 1, height: h)
                ctx.fill(Path(roundedRect: r, cornerRadius: 2), with: .color(fill(k, Color(white: 0.96))))
                ctx.stroke(Path(roundedRect: r, cornerRadius: 2), with: .color(Color(white: 0.4)), lineWidth: 1)
            }
            for k in start...end where Self.black.contains(k % 12) {
                let left = CGFloat(whites.filter { $0 < k }.count)
                let r = CGRect(x: ww * left - ww * 0.3, y: 0, width: ww * 0.6, height: h * 0.62)
                ctx.fill(Path(roundedRect: r, cornerRadius: 2), with: .color(fill(k, Color(white: 0.1))))
            }
        }
        .frame(width: width, height: h)
        .accessibilityElement()
        .accessibilityLabel(Text(keys.map { Self.name($0) }.joined(separator: " ")))
    }

    static func name(_ key: UInt8) -> String {
        ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"][Int(key % 12)]
    }
}

/// The chord sheet: instrument, diagram, other shapes, notes.
struct ChordSheet: View {
    let request: ChordRequest
    @AppStorage("gc.chords.instrument") private var instrumentRaw = ChordInstrument.guitar.rawValue
    @State private var variant = 0
    @Environment(\.dismiss) private var dismiss

    private var instrument: ChordInstrument { ChordInstrument(rawValue: instrumentRaw) ?? .guitar }

    var body: some View {
        let diagram = chordDiagram(chord: request.chord, instrument: instrument.rawValue,
                                   tuning: request.tuning, chart: request.chart)
        NavigationStack {
            ScrollView {
                VStack(spacing: 16) {
                    Picker("Instrument", selection: $instrumentRaw) {
                        ForEach(ChordInstrument.allCases) { Text($0.title).tag($0.rawValue) }
                    }
                    .pickerStyle(.segmented)
                    if let d = diagram {
                        let count = instrument == .piano ? d.voicings.count : d.fingerings.count
                        let v = min(variant, max(0, count - 1))
                        HStack(spacing: 12) {
                            if instrument != .piano {
                                if let c = request.capo, c > 0 { Readout(label: "Capo", value: "\(c)", size: 15) }
                                if instrument == .guitar, let t = request.tuning {
                                    Label(t, systemImage: "tuningfork").font(.callout).foregroundStyle(.secondary)
                                }
                            }
                        }
                        Group {
                            if instrument == .piano, v < d.voicings.count {
                                KeyboardView(keys: Array(d.voicings[v]), width: 300)
                            } else if v < d.fingerings.count {
                                FretboardView(fingering: d.fingerings[v], strings: d.strings, width: 200)
                            }
                        }
                        .gesture(DragGesture(minimumDistance: 30).onEnded { g in
                            guard count > 1 else { return }
                            variant = g.translation.width < 0 ? (v + 1) % count : (v + count - 1) % count
                        })
                        if count > 1 {
                            HStack {
                                Button { variant = (v + count - 1) % count } label: { Image(systemName: "chevron.left") }
                                    .accessibilityLabel("Previous")
                                Group {
                                    if instrument == .piano {
                                        v == 0 ? Text("Root position") : Text("Inversion \(v)")
                                    } else {
                                        Text("Shape \(v + 1) of \(count)")
                                    }
                                }
                                .monospacedDigit()
                                .frame(minWidth: 140)
                                Button { variant = (v + 1) % count } label: { Image(systemName: "chevron.right") }
                                    .accessibilityLabel("Next")
                            }
                            .buttonStyle(.bordered)
                        }
                        Grid(alignment: .leading, horizontalSpacing: 16, verticalSpacing: 6) {
                            GridRow {
                                Text("Chord tones").foregroundStyle(.secondary)
                                Text(verbatim: d.notes.joined(separator: "  "))
                            }
                            GridRow {
                                Text("Intervals").foregroundStyle(.secondary)
                                Text(verbatim: d.intervals.joined(separator: "  "))
                            }
                        }
                    } else {
                        Text("GigCraft does not know this chord.").foregroundStyle(.secondary)
                    }
                }
                .padding()
                .frame(maxWidth: .infinity)
            }
            .navigationTitle(Text(verbatim: request.chord))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) { Button("Done") { dismiss() } }
            }
            .onChange(of: instrumentRaw) { _, _ in variant = 0 }
        }
        .presentationDetents([.medium, .large])
    }
}

/// The song's chords in a row, each a small diagram; tap one for the sheet.
struct ChordStrip: View {
    let chords: [String]
    var tuning: String?
    var chart: String?
    let onChord: (String) -> Void
    @AppStorage("gc.chords.instrument") private var instrumentRaw = ChordInstrument.guitar.rawValue

    var body: some View {
        let instrument = ChordInstrument(rawValue: instrumentRaw) ?? .guitar
        VStack(alignment: .leading, spacing: 8) {
            Picker("Instrument", selection: $instrumentRaw) {
                ForEach(ChordInstrument.allCases) { Text($0.title).tag($0.rawValue) }
            }
            .pickerStyle(.segmented)
            .frame(maxWidth: 320)
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(alignment: .top, spacing: 16) {
                    ForEach(chords, id: \.self) { chord in
                        if let d = chordDiagram(chord: chord, instrument: instrument.rawValue, tuning: tuning, chart: chart) {
                            Button { onChord(chord) } label: {
                                VStack(spacing: 2) {
                                    Text(verbatim: chord).font(.headline).foregroundStyle(Color.chord)
                                    if instrument == .piano, let v = d.voicings.first {
                                        KeyboardView(keys: Array(v), width: 130)
                                    } else if let f = d.fingerings.first {
                                        FretboardView(fingering: f, strings: d.strings, width: 76)
                                    }
                                }
                            }
                            .buttonStyle(.plain)
                            .accessibilityLabel(Text(verbatim: chord))
                            .accessibilityHint("Show this chord larger, with other ways to play it")
                        }
                    }
                }
            }
        }
    }
}
