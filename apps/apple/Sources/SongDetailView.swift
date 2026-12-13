import SwiftUI

struct SongDetailView: View {
    @Environment(LibraryModel.self) private var model
    let songId: String
    var onEdit: () -> Void = {}
    @State private var transpose: Int8 = 0
    @State private var showingAttachment: AttachmentInfo?
    @State private var noteSheet: NoteSheet?
    @State private var showingSpeed = false
    @State private var share: ShareItem?
    @State private var chordSheet: ChordRequest?
    @AppStorage("gc.chords.strip") private var showChords = false
    @AppStorage("gc.notes.shown") private var showNotes = true
    @Environment(\.horizontalSizeClass) private var sizeClass
    @AppStorage("gc.scroll.factor") private var scrollFactor = 1.0

    var body: some View {
        @Bindable var model = model
        let song = model.song(songId)
        let chart = model.chart(songId, transpose: transpose)
        ScrollView {
            VStack(alignment: .leading, spacing: 12) {
                if let song {
                    VStack(alignment: .leading, spacing: 4) {
                        Text(song.title).font(.system(size: scaled(model.fontSize * 1.5), weight: .semibold))
                            .accessibilityAddTraits(.isHeader)
                        if !song.artist.isEmpty { Text(song.artist).font(.title3).foregroundStyle(.secondary) }
                        // Wraps on the iPhone.
                        FlowLayout(spacing: 8) {
                            if let k = chart?.key ?? song.key { Readout(label: "Key", value: k, size: 15) }
                            if transpose != 0 {
                                Readout(label: "Transpose", value: String(format: "%+d", transpose), size: 15)
                            }
                            if let c = song.capo { Readout(label: "Capo", value: "\(c)", size: 15) }
                            if let t = song.tempoBpm { Readout(label: "BPM", value: "\(Int(t))", size: 15) }
                            if let d = song.duration { Readout(label: "Length", value: d, size: 15) }
                            let played = model.playCount(songId)
                            if played.count > 0, let last = played.last {
                                Readout(label: "Played", value: "\(played.count)×", size: 15)
                                    .accessibilityHint(Text("Last on stage: \(last.formatted(date: .abbreviated, time: .omitted))"))
                            }
                            if model.autoScrolling {
                                Button { showingSpeed = true } label: {
                                    ScrollSpeedReadout(lengthSecs: AutoScrollSpeed.seconds(song.duration))
                                }
                                .buttonStyle(.plain)
                                .accessibilityHint("Change the scroll speed")
                            }
                        }
                        if let tuning = song.tuning {
                            Label(tuning, systemImage: "tuningfork").font(.callout).foregroundStyle(.secondary)
                        }
                        if let link = song.ultimateGuitar, let url = URL(string: link) {
                            Link(destination: url) {
                                Label("Open on Ultimate Guitar", systemImage: "link")
                            }
                            .buttonStyle(.bordered)
                            .tint(Color("ChordColor"))
                            .contextMenu {
                                Button { UIPasteboard.general.url = url } label: { Label("Copy link", systemImage: "doc.on.doc") }
                                ShareLink(item: url) { Label("Share link", systemImage: "square.and.arrow.up") }
                            }
                            .accessibilityHint("The chart stays on Ultimate Guitar; GigCraft keeps the link")
                        }
                    }
                }
                // Notes: the song's own and those at chart lines, shown or folded away.
                let lineNotes = chart.map { model.shownNotes(song: songId, chart: $0) } ?? []
                let songNotes = (model.songRecord(songId)?.song["notes"] as? String ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
                let noteCount = lineNotes.count + (songNotes.isEmpty ? 0 : 1)
                if noteCount > 0 {
                    Button { withAnimation { showNotes.toggle() } } label: {
                        Label("Notes (\(noteCount))", systemImage: showNotes ? "chevron.down" : "chevron.right")
                            .font(.callout.weight(.semibold))
                    }
                    .buttonStyle(.bordered)
                    .accessibilityValue(showNotes ? Text("shown") : Text("hidden"))
                    .accessibilityHint("Show or hide the notes (also those at chart lines)")
                    if showNotes && !songNotes.isEmpty {
                        Text(songNotes).italic().foregroundStyle(.secondary)
                    }
                }
                AttachmentBar(songId: songId, showing: $showingAttachment)
                // Without a chart, the first PDF is the chart.
                let shown = showingAttachment ?? ((chart?.blocks.isEmpty ?? true) ? model.attachments(songId).first { $0.kind == "pdf" } : nil)
                if let a = shown, a.kind == "pdf" {
                    PDFKitView(url: a.url).frame(minHeight: 700)
                } else if let a = shown, a.kind == "image", let img = UIImage(contentsOfFile: a.url.path(percentEncoded: false)) {
                    Image(uiImage: img).resizable().scaledToFit()
                } else if let chart, !chart.blocks.isEmpty {
                    let source = model.songRecord(songId)?.chart
                    if showChords, let source {
                        let names = chartChords(source: source, semitones: transpose, simplify: model.simpleChords)
                        if !names.isEmpty {
                            ChordStrip(chords: names, tuning: song?.tuning, chart: source) { openChord($0) }
                        }
                    }
                    ChartView(chart: chart, fontSize: model.fontSize,
                              notes: showNotes ? lineNotes : [],
                              onNote: { noteAction($0) },
                              onChord: { openChord($0) })
                } else {
                    if let link = song?.ultimateGuitar {
                        Button { model.loadUltimateGuitarChart(song: songId, url: link) } label: {
                            Label("Load chart from Ultimate Guitar", systemImage: "arrow.down.doc")
                        }
                        .buttonStyle(.borderedProminent)
                        .accessibilityHint("Chords and lyrics from the tab page, for your own use")
                    } else {
                        Text("No chart. Edit the song to add one, or attach a PDF.").foregroundStyle(.secondary)
                    }
                }
            }
            .padding()
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(AutoScrollDriver(running: $model.autoScrolling) { content, visible in
                AutoScrollSpeed.pointsPerSecond(content: content, visible: visible,
                                                lengthSecs: AutoScrollSpeed.seconds(song?.duration),
                                                fontSize: scaled(model.fontSize), factor: scrollFactor)
            })
        }
        .toolbar {
            ToolbarItemGroup(placement: .primaryAction) {
                if sizeClass == .regular {
                    // iPad: transpose right in the bar.
                    Button { step(-1) } label: { Image(systemName: "minus") }
                        .accessibilityLabel("Transpose down")
                    Text(verbatim: transpose == 0 ? "±0" : String(format: "%+d", transpose)).monospacedDigit()
                        .accessibilityLabel("Transposition")
                        .accessibilityValue(transpose == 0 ? String(localized: "original key") : String(localized: "\(Int(transpose)) semitones"))
                    Button { step(1) } label: { Image(systemName: "plus") }
                        .accessibilityLabel("Transpose up")
                }
                if model.leader.active {
                    let here = model.sharedSong == songId
                    Button { if !here { model.share(song: songId) } } label: {
                        Image(systemName: here ? "dot.radiowaves.left.and.right" : "shareplay")
                    }
                    .tint(here ? .accentColor : nil)
                    .accessibilityLabel(here ? "Band is here" : "Share with the band")
                    .accessibilityHint("Share this song in the live session: the band jumps to it at once")
                }
                Button { model.autoScrolling.toggle() } label: {
                    Image(systemName: model.autoScrolling ? "pause.circle.fill" : "arrow.down.circle")
                }
                .accessibilityLabel(model.autoScrolling ? "Stop scrolling" : "Auto-scroll")
                .accessibilityHint("The chart scrolls by itself, as fast as the song is long. Touch the chart to pause.")
                moreMenu(song)
            }
        }
        .shareSheet($share)
        .navigationBarTitleDisplayMode(.inline)
        .sheet(item: $noteSheet) { NoteEditorView(sheet: $0) }
        .sheet(item: $chordSheet) { ChordSheet(request: $0) }
        .sheet(isPresented: $showingSpeed) { ScrollSpeedSheet(lengthSecs: AutoScrollSpeed.seconds(model.song(songId)?.duration)) }
        .onChange(of: model.autoScrolling) { _, on in UIApplication.shared.isIdleTimerDisabled = on }
        .onDisappear {
            model.autoScrolling = false
            UIApplication.shared.isIdleTimerDisabled = false
        }
    }

    /// Everything else behind "…", with icons (fits the iPhone).
    private func moreMenu(_ song: SongSummary?) -> some View {
        Menu {
            Button(action: onEdit) { Label("Edit", systemImage: "pencil") }
            SongExportMenu(songId: songId, title: song?.title ?? "Song",
                           key: transpose == 0 ? nil : model.chart(songId, transpose: transpose)?.key,
                           share: $share)
            Section("Transpose") {
                Button { step(1) } label: { Label("Transpose up", systemImage: "plus") }
                Button { step(-1) } label: { Label("Transpose down", systemImage: "minus") }
                if transpose != 0 {
                    Button { transpose = 0 } label: { Label("Original key", systemImage: "arrow.uturn.backward") }
                    Button {
                        model.transposeSong(songId, semitones: transpose)
                        transpose = 0
                    } label: {
                        Label("Keep this key", systemImage: "checkmark.circle")
                    }
                    .accessibilityHint("Transpose the song for good: chords and key change, the rest of the chart stays as it is")
                }
                Toggle(isOn: Binding(get: { model.simpleChords }, set: { model.simpleChords = $0; model.bump() })) {
                    Label("Simple chords", systemImage: "wand.and.stars")
                }
                Toggle(isOn: $showChords) {
                    Label("Chord diagrams", systemImage: "guitars")
                }
                .accessibilityHint("Show how to play the song's chords above the chart. Tap any chord in the chart for a larger diagram.")
            }
            Section("Auto-scroll") {
                AutoScrollControls(running: Binding(get: { model.autoScrolling }, set: { model.autoScrolling = $0 }),
                                   showingSpeed: $showingSpeed)
            }
            if let link = song?.ultimateGuitar, let url = URL(string: link) {
                Section("Ultimate Guitar") {
                    Link(destination: url) { Label("Open on Ultimate Guitar", systemImage: "safari") }
                    Button { UIPasteboard.general.url = url } label: { Label("Copy link", systemImage: "doc.on.doc") }
                    ShareLink(item: url) { Label("Share link", systemImage: "square.and.arrow.up") }
                }
            }
            Section {
                Button(role: .destructive) { model.trashSong(songId) } label: { Label("Move to trash", systemImage: "trash") }
            }
        } label: {
            Label("More", systemImage: "ellipsis.circle")
        }
        .accessibilityLabel("More")
    }

    private func openChord(_ chord: String) {
        let song = model.song(songId)
        chordSheet = ChordRequest(chord: chord, tuning: song?.tuning, capo: song?.capo,
                                  chart: model.songRecord(songId)?.chart)
    }

    private func noteAction(_ action: NoteAction) {
        if case .delete(let id) = action { model.removeNote(song: songId, id: id) } else { noteSheet = NoteSheet(song: songId, action: action) }
    }

    private func step(_ d: Int8) {
        let n = transpose + d
        transpose = (n > 11 || n < -11) ? 0 : n
    }
}

/// Chords above lyrics; sections with headings; the chorus indented.
struct ChartView: View {
    let chart: Chart
    /// The size the user picked; larger accessibility text sizes scale it up.
    let baseSize: Double
    /// The section the backing track is in (marked with an amber bar).
    var highlight: Int?
    /// Lyrics without chords (singers, audience screens).
    var lyricsOnly = false
    /// Leave room on the left for the section marker (stage views).
    var followsTrack = false
    /// The band's mark in a live session: section, how far into it, label.
    var mark: (block: Int, fraction: Double, label: String)?
    /// Where the sections start in the scroll content (`gcScroll` space).
    var onLayout: ((ChartLayout) -> Void)?
    /// Notes to show under their lines.
    var notes: [ShownNote] = []
    /// Long-press on a line or note: add, edit, delete.
    var onNote: ((NoteAction) -> Void)?
    /// Tap on a chord: show its diagram.
    var onChord: ((String) -> Void)?
    /// Section tops in this view, for drawing the mark.
    @State private var localTops: [Int: CGFloat] = [:]
    @State private var height: CGFloat = 0

    init(chart: Chart, fontSize: Double, highlight: Int? = nil, lyricsOnly: Bool = false, followsTrack: Bool = false,
         mark: (block: Int, fraction: Double, label: String)? = nil, onLayout: ((ChartLayout) -> Void)? = nil,
         notes: [ShownNote] = [], onNote: ((NoteAction) -> Void)? = nil, onChord: ((String) -> Void)? = nil) {
        self.notes = notes
        self.onChord = onChord
        self.onNote = onNote
        self.chart = chart
        self.baseSize = fontSize
        self.highlight = highlight
        self.lyricsOnly = lyricsOnly
        self.followsTrack = followsTrack
        self.mark = mark
        self.onLayout = onLayout
    }

    /// Where the mark goes in this view.
    private var markY: CGFloat? {
        guard let mark, let top = localTops[mark.block] else { return nil }
        let next = localTops[mark.block + 1] ?? height
        return top + max(0, next - top) * CGFloat(min(1, max(0, mark.fraction)))
    }

    private var fontSize: Double { scaled(baseSize) }

    var body: some View {
        VStack(alignment: .leading, spacing: fontSize * 0.3) {
            ForEach(Array(chart.blocks.enumerated()), id: \.offset) { index, block in
                VStack(alignment: .leading, spacing: fontSize * 0.3) {
                    if let label = block.label {
                        Text(label)
                            .font(.system(size: fontSize * 0.8, weight: .bold))
                            .italic(block.kind == "chorus_recall")
                            .padding(.top, fontSize * 0.4)
                            .accessibilityAddTraits(.isHeader)
                    }
                    VStack(alignment: .leading, spacing: fontSize * 0.25) {
                        ForEach(Array(block.lines.enumerated()), id: \.offset) { li, line in
                            lineView(line)
                                .contextMenu {
                                    if let onNote {
                                        Button { onNote(.add(block: index, line: li, words: line.words)) } label: {
                                            Label("Add note…", systemImage: "note.text.badge.plus")
                                        }
                                    }
                                }
                            ForEach(notes.filter { $0.block == index && $0.line == li }) { note in
                                noteView(note)
                            }
                        }
                    }
                    .padding(.leading, block.kind == "chorus" ? fontSize : 0)
                }
                .padding(.leading, followsTrack ? 14 : 0)
                .overlay(alignment: .leading) {
                    if highlight == index {
                        RoundedRectangle(cornerRadius: 2).fill(Color.accentColor).frame(width: 4)
                            .accessibilityHidden(true)
                    }
                }
                .id(index)
                .background {
                    if mark != nil || onLayout != nil {
                        GeometryReader { g in
                            Color.clear
                                .preference(key: ChartLayoutKey.self, value: [index: g.frame(in: .named("gcChart")).minY])
                                .preference(key: ScrollTopsKey.self, value: [index: g.frame(in: .named("gcScroll")).minY])
                        }
                    }
                }
            }
        }
        .coordinateSpace(name: "gcChart")
        .background {
            if mark != nil || onLayout != nil {
                GeometryReader { g in
                    Color.clear
                        .preference(key: ScrollTopsKey.self, value: [-1: g.frame(in: .named("gcScroll")).maxY])
                        .onAppear { height = g.size.height }
                        .onChange(of: g.size.height) { _, h in height = h }
                }
            }
        }
        .onPreferenceChange(ChartLayoutKey.self) { localTops = $0 }
        .onPreferenceChange(ScrollTopsKey.self) { value in
            guard let onLayout else { return }
            let tops = value.filter { $0.key >= 0 }.sorted { $0.key < $1.key }.map(\.value)
            onLayout(ChartLayout(tops: tops, end: value[-1] ?? tops.last ?? 0))
        }
        .overlay(alignment: .topLeading) {
            if let mark, let y = markY {
                ZStack(alignment: .bottomTrailing) {
                    Rectangle().fill(Color.accentColor).frame(height: 2)
                    Text(verbatim: mark.label)
                        .font(.caption.bold())
                        .foregroundStyle(.black)
                        .padding(.horizontal, 8).padding(.vertical, 2)
                        .background(Color.accentColor, in: .rect(cornerRadius: 6))
                        .offset(y: -4)
                }
                .offset(y: y)
                .accessibilityElement(children: .combine)
                .accessibilityLabel(Text("Band mark: \(mark.label)"))
            }
        }
    }

    /// A note under its line: a coloured bar, the text, who wrote it.
    private func noteView(_ note: ShownNote) -> some View {
        let color: Color = switch note.kind {
        case .device: .secondary
        case .mine: Color("ChordColor")
        case .band: .accentColor
        }
        return HStack(alignment: .top, spacing: 8) {
            RoundedRectangle(cornerRadius: 1.5).fill(color).frame(width: 3)
            Text(verbatim: note.author.isEmpty ? note.text : "\(note.text)  – \(note.author)")
                .font(.system(size: max(13, fontSize * 0.7)))
                .foregroundStyle(color)
                .fixedSize(horizontal: false, vertical: true)
        }
        .padding(.vertical, 2)
        .accessibilityElement(children: .combine)
        .accessibilityLabel(Text(note.kind == .band ? "Band note: \(note.text)" : "Note: \(note.text)"))
        .contextMenu {
            if note.editable, let onNote {
                Button { onNote(.edit(note.id)) } label: { Label("Edit note…", systemImage: "pencil") }
                Button(role: .destructive) { onNote(.delete(note.id)) } label: { Label("Delete note", systemImage: "trash") }
            }
        }
    }

    @ViewBuilder
    private func lineView(_ line: ChartLine) -> some View {
        switch line {
        case .empty:
            Spacer().frame(height: fontSize * 0.4).accessibilityHidden(true)
        case .comment(let text):
            Text(text).font(.system(size: fontSize * 0.85)).italic().foregroundStyle(.secondary)
        case .lyrics(let segments) where lyricsOnly:
            Text(segments.map(\.text).joined().trimmingCharacters(in: .whitespaces)).font(.system(size: fontSize))
        case .lyrics(let segments):
            let hasChords = segments.contains { $0.chord != nil }
            // Wraps between words; a word with a chord inside stays whole.
            FlowLayout {
                ForEach(Array(ChordWords.split(segments).enumerated()), id: \.offset) { _, word in
                    HStack(alignment: .top, spacing: 0) {
                        ForEach(Array(word.enumerated()), id: \.offset) { _, part in
                            VStack(alignment: .leading, spacing: 0) {
                                if hasChords {
                                    Text(part.chord.map { $0 + " " } ?? " ")
                                        .font(.system(size: fontSize, weight: .bold))
                                        .foregroundStyle(Color.chord)
                                        .contentShape(Rectangle())
                                        .onTapGesture {
                                            if let c = part.chord, let onChord { onChord(c.trimmingCharacters(in: .whitespaces)) }
                                        }
                                }
                                Text(part.text.isEmpty ? " " : part.text).font(.system(size: fontSize))
                            }
                        }
                    }
                }
            }
            // VoiceOver reads the line as one sentence, the chords after it.
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(segments.map(\.text).joined())
            .accessibilityValue(hasChords ? String(localized: "Chords: \(segments.compactMap(\.chord).joined(separator: ", "))") : "")
            .accessibilityActions {
                if let onChord {
                    ForEach(Array(Set(segments.compactMap(\.chord))).sorted(), id: \.self) { c in
                        Button(String(localized: "Show chord \(c)")) { onChord(c) }
                    }
                }
            }
        }
    }
}

/// A lyric line cut into words for wrapping: each word keeps the space after
/// it and the chords above its parts.
enum ChordWords {
    typealias Part = (chord: String?, text: String)

    static func split(_ segments: [ChartSegment]) -> [[Part]] {
        var words: [[Part]] = []
        var current: [Part] = []
        for seg in segments {
            for (i, piece) in pieces(seg.text).enumerated() {
                current.append((i == 0 ? seg.chord : nil, piece))
                if piece.last?.isWhitespace == true {
                    words.append(current)
                    current = []
                }
            }
        }
        if !current.isEmpty { words.append(current) }
        return words
    }

    /// "at the C" → ["at ", "the ", "C"]; "" → [""]; leading spaces stay a piece.
    private static func pieces(_ text: String) -> [String] {
        var out: [String] = []
        var piece = ""
        for ch in text {
            if !ch.isWhitespace, piece.last?.isWhitespace == true {
                out.append(piece)
                piece = ""
            }
            piece.append(ch)
        }
        out.append(piece)
        return out
    }
}

/// `size` scaled for the user's text size setting (unchanged at the default size).
func scaled(_ size: Double) -> Double {
    Double(UIFontMetrics(forTextStyle: .body).scaledValue(for: CGFloat(size)))
}

/// Lays out children left to right and wraps to the next row when full.
struct FlowLayout: Layout {
    /// Room between children and between rows.
    var spacing: CGFloat = 0
    /// The bounds can come back a fraction of a point narrower than the size
    /// measured; without this the last word wraps onto the next line's text.
    private static let slack: CGFloat = 1

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let width = proposal.width ?? .infinity
        var x: CGFloat = 0, y: CGFloat = 0, row: CGFloat = 0, maxX: CGFloat = 0
        for s in subviews {
            let size = s.sizeThatFits(.unspecified)
            if x + size.width > width + Self.slack, x > 0 { x = 0; y += row + spacing; row = 0 }
            x += size.width; row = max(row, size.height); maxX = max(maxX, x)
            x += spacing
        }
        return CGSize(width: min(maxX, width), height: y + row)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        var x = bounds.minX, y = bounds.minY, row: CGFloat = 0
        for s in subviews {
            let size = s.sizeThatFits(.unspecified)
            if x + size.width > bounds.maxX + Self.slack, x > bounds.minX { x = bounds.minX; y += row + spacing; row = 0 }
            s.place(at: CGPoint(x: x, y: y), proposal: ProposedViewSize(size))
            x += size.width + spacing; row = max(row, size.height)
        }
    }
}
