import Observation
import SwiftUI

/// A note at a line of a chart (the core's `ChartNote`). Decode and encode
/// with snake-case key strategies.
struct ChartNoteItem: Codable, Equatable, Identifiable {
    var id: String
    var block: Int
    var line: Int
    var lineText: String
    var text: String
    var author: String
    var scope: String

    init(id: String = String(UUID().uuidString.replacingOccurrences(of: "-", with: "").prefix(12)).lowercased(),
         block: Int, line: Int, lineText: String, text: String, author: String = "", scope: String = "mine") {
        self.id = id
        self.block = block
        self.line = line
        self.lineText = lineText
        self.text = text
        self.author = author
        self.scope = scope
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decode(String.self, forKey: .id)
        block = try c.decode(Int.self, forKey: .block)
        line = try c.decodeIfPresent(Int.self, forKey: .line) ?? 0
        lineText = try c.decodeIfPresent(String.self, forKey: .lineText) ?? ""
        text = try c.decode(String.self, forKey: .text)
        author = try c.decodeIfPresent(String.self, forKey: .author) ?? ""
        scope = try c.decodeIfPresent(String.self, forKey: .scope) ?? "mine"
    }

    static let decoder: JSONDecoder = { let d = JSONDecoder(); d.keyDecodingStrategy = .convertFromSnakeCase; return d }()
    static let encoder: JSONEncoder = { let e = JSONEncoder(); e.keyEncodingStrategy = .convertToSnakeCase; return e }()
}

/// Who sees a note.
enum NoteKind: String, CaseIterable, Identifiable {
    /// Only this device.
    case device
    /// All my devices (kept with the song in the library).
    case mine
    /// The band (also sent to everyone in a live session).
    case band
    var id: String { rawValue }
}

/// A note placed at a line of the chart being shown.
struct ShownNote: Identifiable, Equatable {
    var id: String
    var block: Int
    var line: Int
    var text: String
    var author: String
    var kind: NoteKind
    /// This device may change or delete it.
    var editable: Bool
}

/// What the user chose on a chart.
enum NoteAction: Identifiable {
    case add(block: Int, line: Int, words: String)
    case edit(String)
    case delete(String)
    var id: String {
        switch self {
        case .add(let b, let l, _): "add-\(b)-\(l)"
        case .edit(let id): "edit-\(id)"
        case .delete(let id): "delete-\(id)"
        }
    }
}

extension ChartLine {
    /// The line's words (lyrics without chords, or a comment).
    var words: String {
        switch self {
        case .lyrics(let segments): segments.map(\.text).joined().trimmingCharacters(in: .whitespaces)
        case .comment(let text): text.trimmingCharacters(in: .whitespaces)
        case .empty: ""
        }
    }
}

extension Chart {
    /// Where a note set at `block`/`line` on a line with these words belongs
    /// now (same rules as the core's `find_line`).
    func findLine(block: Int, line: Int, words: String) -> (block: Int, line: Int)? {
        func at(_ b: Int, _ l: Int) -> ChartLine? {
            guard blocks.indices.contains(b), blocks[b].lines.indices.contains(l) else { return nil }
            return blocks[b].lines[l]
        }
        let words = words.trimmingCharacters(in: .whitespaces)
        if let l = at(block, line), words.isEmpty || l.words == words { return (block, line) }
        if !words.isEmpty {
            for (bi, b) in blocks.enumerated() {
                if let li = b.lines.firstIndex(where: { $0.words == words }) { return (bi, li) }
            }
        }
        if at(block, line) != nil { return (block, line) }
        guard !blocks.isEmpty else { return nil }
        let b = min(block, blocks.count - 1)
        return (b, max(0, blocks[b].lines.count - 1))
    }
}

/// Notes only on this device, per song (kept in the app's settings).
@Observable
final class DeviceNotes {
    private(set) var bySong: [String: [ChartNoteItem]] = [:]
    private static let key = "gc.deviceNotes"

    init() {
        if let data = UserDefaults.standard.data(forKey: Self.key),
           let map = try? ChartNoteItem.decoder.decode([String: [ChartNoteItem]].self, from: data) {
            bySong = map
        }
    }

    func notes(_ song: String) -> [ChartNoteItem] { bySong[song] ?? [] }

    func add(_ note: ChartNoteItem, song: String) {
        bySong[song, default: []].append(note)
        save()
    }

    func update(_ id: String, song: String, text: String) {
        guard let i = bySong[song]?.firstIndex(where: { $0.id == id }) else { return }
        bySong[song]?[i].text = text
        save()
    }

    @discardableResult
    func remove(_ id: String, song: String) -> Bool {
        guard let i = bySong[song]?.firstIndex(where: { $0.id == id }) else { return false }
        bySong[song]?.remove(at: i)
        if bySong[song]?.isEmpty == true { bySong[song] = nil }
        save()
        return true
    }

    private func save() {
        if let data = try? ChartNoteItem.encoder.encode(bySong) { UserDefaults.standard.set(data, forKey: Self.key) }
    }
}

extension LibraryModel {
    /// The song's notes kept in the library (mine and the band's).
    func libraryNotes(_ song: String) -> [ChartNoteItem] {
        guard let raw = songRecord(song)?.song["chart_notes"],
              let data = try? JSONSerialization.data(withJSONObject: raw) else { return [] }
        return (try? ChartNoteItem.decoder.decode([ChartNoteItem].self, from: data)) ?? []
    }

    /// The notes to show on `chart`: this device's, the library's and the
    /// band's from a live leader (`live`), each at its line.
    func shownNotes(song: String, chart: Chart, live: [ChartNoteItem] = []) -> [ShownNote] {
        func place(_ n: ChartNoteItem, _ kind: NoteKind, _ editable: Bool) -> ShownNote? {
            guard let at = chart.findLine(block: n.block, line: n.line, words: n.lineText) else { return nil }
            return ShownNote(id: n.id, block: at.block, line: at.line, text: n.text, author: n.author, kind: kind, editable: editable)
        }
        var out = deviceNotes.notes(song).compactMap { place($0, .device, true) }
        let stored = self.song(song) != nil ? libraryNotes(song) : []
        out += stored.compactMap { place($0, $0.scope == "band" ? .band : .mine, true) }
        out += live.filter { n in !stored.contains { $0.id == n.id } }.compactMap { place($0, .band, false) }
        return out
    }

    /// Keep a new note where `kind` says. Following a leader, band notes go to
    /// the leader, who keeps them and sends them to everyone.
    func addNote(song: String, block: Int, line: Int, words: String, text: String, kind: NoteKind) {
        let text = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else { return }
        switch kind {
        case .device:
            deviceNotes.add(ChartNoteItem(block: block, line: line, lineText: words, text: text), song: song)
        case .band where live.active:
            live.sendNote(song: song, block: block, line: line, words: words, text: text)
        case .mine, .band:
            let author = kind == .band ? (UserDefaults.standard.string(forKey: "gc.live.name") ?? "") : ""
            if run("song.note_add", ["id": song, "block": block, "line": line, "text": text,
                                     "scope": kind == .band ? "band" : "mine", "author": author]) != nil {
                bump()
            }
        }
    }

    /// Change a note's text and who sees it.
    func updateNote(song: String, id: String, text: String, kind: NoteKind) {
        let text = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else { return }
        let device = deviceNotes.notes(song).first { $0.id == id }
        switch (device, kind) {
        case (.some, .device):
            deviceNotes.update(id, song: song, text: text)
        case (.none, .mine), (.none, .band):
            if run("song.note_update", ["id": song, "note": id, "text": text, "scope": kind == .band ? "band" : "mine"]) != nil { bump() }
        default:
            // Moved between this device and the library.
            let old = device ?? libraryNotes(song).first { $0.id == id }
            guard let old else { return }
            removeNote(song: song, id: id)
            addNote(song: song, block: old.block, line: old.line, words: old.lineText, text: text, kind: kind)
        }
    }

    func removeNote(song: String, id: String) {
        if deviceNotes.remove(id, song: song) { return }
        if run("song.note_remove", ["id": song, "note": id]) != nil { bump() }
    }

    /// A note of `song` this device may change, and who sees it.
    func note(song: String, id: String) -> (ChartNoteItem, NoteKind)? {
        if let n = deviceNotes.notes(song).first(where: { $0.id == id }) { return (n, .device) }
        if let n = libraryNotes(song).first(where: { $0.id == id }) { return (n, n.scope == "band" ? .band : .mine) }
        return nil
    }
}

/// What a sheet for a note needs.
struct NoteSheet: Identifiable {
    let song: String
    let action: NoteAction
    var id: String { song + action.id }
}

/// Add or change a note, and choose who sees it.
struct NoteEditorView: View {
    @Environment(LibraryModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    let sheet: NoteSheet
    @State private var text = ""
    @State private var kind: NoteKind = .mine
    @State private var words = ""
    @FocusState private var focused: Bool

    private var inLibrary: Bool { model.song(sheet.song) != nil }
    private var live: Bool { model.live.active || model.leader.active }

    var body: some View {
        NavigationStack {
            Form {
                if !words.isEmpty {
                    Section { Text(verbatim: "“\(words)”").italic().foregroundStyle(.secondary) }
                }
                Section {
                    TextField("e.g. watch the break, capo off", text: $text, axis: .vertical)
                        .lineLimit(2...6)
                        .focused($focused)
                }
                Section {
                    Picker("Who sees it", selection: $kind) {
                        Label("Only this device", systemImage: "iphone").tag(NoteKind.device)
                        if inLibrary { Label("All my devices", systemImage: "person").tag(NoteKind.mine) }
                        if inLibrary || live { Label("The band", systemImage: "person.3").tag(NoteKind.band) }
                    }
                    .pickerStyle(.inline)
                    .labelsHidden()
                } header: {
                    Text("Who sees it")
                } footer: {
                    Text("Band notes are kept with the song and shown to everyone in a live session.")
                }
            }
            .navigationTitle(isEdit ? "Edit note" : "Add note")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Save") { save(); dismiss() }
                        .bold()
                        .disabled(text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                }
            }
            .onAppear(perform: load)
        }
        .presentationDetents([.medium, .large])
    }

    private var isEdit: Bool { if case .edit = sheet.action { true } else { false } }

    private func load() {
        switch sheet.action {
        case .add(_, _, let w):
            words = w
            kind = inLibrary ? .mine : .device
            focused = true
        case .edit(let id):
            if let (n, k) = model.note(song: sheet.song, id: id) {
                text = n.text; kind = k; words = n.lineText
            }
        case .delete:
            break
        }
    }

    private func save() {
        switch sheet.action {
        case .add(let b, let l, let w):
            model.addNote(song: sheet.song, block: b, line: l, words: w, text: text, kind: kind)
        case .edit(let id):
            model.updateNote(song: sheet.song, id: id, text: text, kind: kind)
        case .delete:
            break
        }
    }
}
