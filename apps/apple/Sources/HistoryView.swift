import SwiftUI

/// A song played on stage (from `history.list`).
struct PlayedEntry: Identifiable {
    var id: String { "\(at.timeIntervalSince1970)-\(song)" }
    let at: Date
    let song: String
    let title: String
    let setlist: String
    let inLibrary: Bool
}

/// What was played when, by day; a tap opens the song.
struct HistoryView: View {
    @Environment(LibraryModel.self) private var model
    var onOpen: () -> Void = {}
    @State private var entries: [PlayedEntry] = []

    var body: some View {
        let days = Dictionary(grouping: entries) { Calendar.current.startOfDay(for: $0.at) }
            .sorted { $0.key > $1.key }
        List {
            ForEach(days, id: \.key) { day, rows in
                Section(day.formatted(date: .complete, time: .omitted)) {
                    ForEach(rows) { e in
                        Button {
                            model.selectedSong = e.song
                            model.section = .songs
                            onOpen()
                        } label: {
                            HStack {
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(e.title).foregroundStyle(e.inLibrary ? .primary : .secondary)
                                    if !e.setlist.isEmpty { Text(e.setlist).font(.caption).foregroundStyle(.secondary) }
                                }
                                Spacer()
                                Text(e.at.formatted(date: .omitted, time: .shortened)).font(.caption).foregroundStyle(.secondary)
                            }
                        }
                        .tint(.primary)
                        .disabled(!e.inLibrary)
                    }
                }
            }
        }
        .overlay {
            if entries.isEmpty {
                ContentUnavailableView("Nothing played yet", systemImage: "clock",
                                       description: Text("A song counts after 30 seconds on stage in perform mode."))
            }
        }
        .navigationTitle("History")
        .onAppear { entries = model.history() }
    }
}
