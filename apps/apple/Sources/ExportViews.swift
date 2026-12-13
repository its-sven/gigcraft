import SwiftUI
import UIKit

/// Something to hand to the share sheet (a file, a text).
struct ShareItem: Identifiable {
    let id = UUID()
    let items: [Any]
}

/// The system share sheet: AirDrop, Mail, Messages, Save to Files, Print.
struct ShareSheet: UIViewControllerRepresentable {
    let items: [Any]

    func makeUIViewController(context: Context) -> UIActivityViewController {
        UIActivityViewController(activityItems: items, applicationActivities: nil)
    }

    func updateUIViewController(_ controller: UIActivityViewController, context: Context) {}
}

extension View {
    /// Show the share sheet for `item` while it is set.
    func shareSheet(_ item: Binding<ShareItem?>) -> some View {
        sheet(item: item) { share in
            ShareSheet(items: share.items)
                .presentationDetents([.medium, .large])
                .ignoresSafeArea()
        }
    }
}

extension LibraryModel {
    /// A file name from a title ("Harbour Lights.pdf").
    static func fileName(_ title: String, _ ext: String) -> String {
        let bad = CharacterSet(charactersIn: "/\\:*?\"<>|").union(.controlCharacters)
        let clean = title.components(separatedBy: bad).joined(separator: " ")
            .split(whereSeparator: \.isWhitespace).joined(separator: " ")
        return "\(clean.isEmpty ? "GigCraft" : clean).\(ext)"
    }

    /// A fresh place for an exported file, in the app's temporary folder.
    private static func exportURL(_ name: String) -> URL? {
        let dir = FileManager.default.temporaryDirectory
            .appendingPathComponent("Export", isDirectory: true)
            .appendingPathComponent(UUID().uuidString, isDirectory: true)
        do {
            try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        } catch {
            return nil
        }
        return dir.appendingPathComponent(name)
    }

    /// Remove files of earlier exports (called at start).
    static func clearExports() {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("Export", isDirectory: true)
        try? FileManager.default.removeItem(at: dir)
    }

    private func exportFile(_ command: String, _ name: String, _ params: [String: Any]) -> ShareItem? {
        guard let url = Self.exportURL(name) else { return nil }
        var p = params
        p["path"] = url.path(percentEncoded: false)
        guard let out = run(command, p) else { return nil }
        if let r = out["result"] as? [String: Any], let missing = r["missing_files"] as? [Any], !missing.isEmpty {
            notice = String(localized: "\(missing.count) attached files were not found and are missing.")
        }
        return ShareItem(items: [url])
    }

    /// A song as text, chords above the lyrics (in `key`, if given).
    func songText(_ id: String, key: String?) -> ShareItem? {
        var p: [String: Any] = ["id": id]
        if let key { p["key"] = key }
        guard let r = run("export.song_text", p)?["result"] as? [String: Any],
              let text = r["text"] as? String else { return nil }
        return ShareItem(items: [text])
    }

    func songPDF(_ id: String, title: String, key: String?) -> ShareItem? {
        var p: [String: Any] = ["id": id]
        if let key { p["key"] = key }
        return exportFile("export.song_pdf", Self.fileName(title, "pdf"), p)
    }

    func songChordPro(_ id: String, title: String) -> ShareItem? {
        guard let r = run("export.chordpro", ["id": id])?["result"] as? [String: Any],
              let text = r["text"] as? String,
              let url = Self.exportURL(Self.fileName(title, "cho")) else { return nil }
        do {
            try text.write(to: url, atomically: true, encoding: .utf8)
        } catch {
            notice = error.localizedDescription
            return nil
        }
        return ShareItem(items: [url])
    }

    func songPackage(_ id: String, title: String) -> ShareItem? {
        exportFile("export.package", Self.fileName(title, "gigcraft"), ["songs": [id]])
    }

    func setlistText(_ id: String) -> ShareItem? {
        guard let r = run("export.setlist_text", ["id": id])?["result"] as? [String: Any],
              let text = r["text"] as? String else { return nil }
        return ShareItem(items: [text])
    }

    func setlistPDF(_ id: String, name: String, charts: Bool) -> ShareItem? {
        let labels: [String: String] = [
            "total": String(localized: "Total"),
            "break": String(localized: "Break"),
            "optional": String(localized: "optional"),
            "missing": String(localized: "(missing song)"),
            "no_songs": String(localized: "(no songs)"),
        ]
        return exportFile("export.setlist_pdf", Self.fileName(name, "pdf"),
                          ["id": id, "charts": charts, "labels": labels])
    }

    func setlistPackage(_ id: String, name: String) -> ShareItem? {
        exportFile("export.package", Self.fileName(name, "gigcraft"), ["setlist": id])
    }

    func libraryPackage() -> ShareItem? {
        exportFile("export.package", Self.fileName(libraryName, "gigcraft"), ["all": true])
    }
}

/// Export menu items of a song.
struct SongExportMenu: View {
    @Environment(LibraryModel.self) private var model
    let songId: String
    let title: String
    /// The key shown, when transposed.
    let key: String?
    @Binding var share: ShareItem?

    var body: some View {
        Menu {
            Button { share = model.songText(songId, key: key) } label: {
                Label("Text", systemImage: "text.alignleft")
            }
            Button { share = model.songPDF(songId, title: title, key: key) } label: {
                Label("PDF", systemImage: "doc.richtext")
            }
            Button { share = model.songChordPro(songId, title: title) } label: {
                Label("ChordPro file", systemImage: "music.note.list")
            }
            Button { share = model.songPackage(songId, title: title) } label: {
                Label("GigCraft package", systemImage: "shippingbox")
            }
        } label: {
            Label("Share or export", systemImage: "square.and.arrow.up")
        }
    }
}

/// Export menu of a setlist (toolbar).
struct SetlistExportMenu: View {
    @Environment(LibraryModel.self) private var model
    let setlistId: String
    let name: String
    @Binding var share: ShareItem?

    var body: some View {
        Menu {
            Button { share = model.setlistText(setlistId) } label: {
                Label("Text", systemImage: "text.alignleft")
            }
            Button { share = model.setlistPDF(setlistId, name: name, charts: false) } label: {
                Label("PDF overview", systemImage: "list.number")
            }
            Button { share = model.setlistPDF(setlistId, name: name, charts: true) } label: {
                Label("PDF with all charts", systemImage: "doc.richtext")
            }
            Button { share = model.setlistPackage(setlistId, name: name) } label: {
                Label("GigCraft package", systemImage: "shippingbox")
            }
        } label: {
            Label("Share", systemImage: "square.and.arrow.up")
        }
        .accessibilityHint("Text, PDF or a GigCraft package with all songs")
    }
}
