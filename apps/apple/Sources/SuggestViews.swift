import SwiftUI

/// A band member's suggested chart change, compared with the leader's chart.
struct LiveSuggestion: Decodable, Identifiable, Equatable {
    struct Line: Decodable, Equatable {
        var kind: String
        var text: String
    }

    var id: Int
    var from: String
    var song: String
    var title: String
    var chart: String
    var added: Int
    var removed: Int
    var stale: Bool
    var diff: [Line]
}

/// Following: change the leader's chart of the current song and send it.
struct SuggestEditor: View {
    let title: String
    let base: String
    let send: (String) -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var text = ""

    var body: some View {
        NavigationStack {
            VStack(alignment: .leading, spacing: 8) {
                Text("This is the leader's chart (ChordPro: chords in [brackets] before the syllable). The leader sees what you changed.")
                    .font(.footnote).foregroundStyle(.secondary)
                TextEditor(text: $text)
                    .font(.body.monospaced())
                    .autocorrectionDisabled()
                    .textInputAutocapitalization(.never)
                    .scrollContentBackground(.hidden)
                    .padding(6)
                    .background(Color.secondary.opacity(0.1), in: .rect(cornerRadius: 8))
            }
            .padding()
            .navigationTitle(title)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Send to the leader") { send(text); dismiss() }
                        .bold()
                        .disabled(text == base || text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                }
            }
            .onAppear { text = base }
        }
    }
}

/// Leading: what a member's suggestion changes, to take or decline.
struct SuggestionView: View {
    let suggestion: LiveSuggestion
    let answer: (Bool) -> Void
    @Environment(\.dismiss) private var dismiss

    /// Lines of unchanged text shown around a change.
    private static let context = 2

    private var shown: [(Int, LiveSuggestion.Line?)] {
        let d = suggestion.diff
        var out: [(Int, LiveSuggestion.Line?)] = []
        var skipped = false
        for (i, line) in d.enumerated() {
            let lo = max(0, i - Self.context), hi = min(d.count, i + Self.context + 1)
            if line.kind == "same" && !d[lo..<hi].contains(where: { $0.kind != "same" }) {
                if !skipped { out.append((i, nil)); skipped = true }
                continue
            }
            skipped = false
            out.append((i, line))
        }
        return out
    }

    var body: some View {
        List {
            Section {
                if suggestion.stale {
                    Text("You changed this chart after \(suggestion.from) started; taking it replaces your newer lines (shown in red).")
                        .foregroundStyle(.orange)
                }
                ForEach(shown, id: \.0) { _, line in
                    if let line {
                        let (sign, color): (String, Color) = switch line.kind {
                        case "added": ("+", .ledGreen)
                        case "removed": ("−", .red)
                        default: (" ", .secondary)
                        }
                        Text(verbatim: "\(sign) \(line.text)")
                            .font(.callout.monospaced())
                            .foregroundStyle(color)
                            .listRowInsets(EdgeInsets(top: 1, leading: 12, bottom: 1, trailing: 12))
                            .listRowSeparator(.hidden)
                    } else {
                        Text(verbatim: "…").foregroundStyle(.secondary).listRowSeparator(.hidden)
                    }
                }
            } header: {
                Text(verbatim: "\(suggestion.from): +\(suggestion.added) −\(suggestion.removed)")
            } footer: {
                Text("Take a change and it is in your library and on every screen (undo works as usual).")
            }
        }
        .navigationTitle(suggestion.title)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .bottomBar) {
                Button("Decline", role: .destructive) { answer(false); dismiss() }
            }
            ToolbarItem(placement: .bottomBar) {
                Button { answer(true); dismiss() } label: { Text("Take it").bold() }
                    .buttonStyle(.borderedProminent)
            }
        }
    }
}

extension LiveSlot: Identifiable {
    var id: String { song ?? type }
}
