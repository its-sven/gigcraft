import SwiftUI

/// A request on stage: find a song in the library and play it now or next.
/// The setlist does not change; afterwards it goes on.
struct RequestSheet: View {
    @Environment(LibraryModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var query = ""

    private var songs: [SongSummary] {
        let all = model.allSongs()
        let q = query.trimmingCharacters(in: .whitespaces).lowercased()
        guard !q.isEmpty else { return all }
        return all.filter { $0.title.lowercased().contains(q) || $0.artist.lowercased().contains(q) }
    }

    var body: some View {
        NavigationStack {
            List(songs, id: \.id) { song in
                HStack {
                    Button {
                        model.performInsert(song: song.id, now: true)
                        dismiss()
                    } label: {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(song.title).font(.headline)
                            Text([song.artist, song.key.map { String(localized: "Key \($0)") } ?? ""]
                                .filter { !$0.isEmpty }.joined(separator: " · "))
                                .font(.caption).foregroundStyle(.secondary)
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityHint("Play it now")
                    Button {
                        model.performInsert(song: song.id, now: false)
                        dismiss()
                    } label: {
                        Label("Next", systemImage: "text.line.first.and.arrowtriangle.forward")
                            .labelStyle(.iconOnly)
                            .font(.title3)
                    }
                    .buttonStyle(.borderless)
                    .accessibilityLabel("Play it next")
                }
            }
            .overlay { if songs.isEmpty { ContentUnavailableView.search(text: query) } }
            .searchable(text: $query, placement: .navigationBarDrawer(displayMode: .always), prompt: "Search songs")
            .navigationTitle("Play another song")
            .navigationBarTitleDisplayMode(.inline)
            .safeAreaInset(edge: .top) {
                Text("Tap a song to play it now, or the arrow to play it next. The setlist stays as it is.")
                    .font(.footnote).foregroundStyle(.secondary)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal).padding(.bottom, 4)
            }
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } } }
        }
        .preferredColorScheme(.dark)
    }
}
