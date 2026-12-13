import SwiftUI

/// This device's cue buttons, kept in the app settings. Without a saved list
/// the built-in ones are shown, in the device's language.
enum CueTemplates {
    static let builtIn: [LocalizedStringResource] = [
        "Last chorus", "Chorus again", "Extend solo", "Slower", "Faster", "Stop after this bar",
    ]
    /// Leading: give the band these buttons too.
    static let shareKey = "gc.cues.share"
    private static let key = "gc.cues"

    static var defaults: [String] { builtIn.map { String(localized: $0) } }

    static var list: [String] {
        get { UserDefaults.standard.stringArray(forKey: key).map(clean) ?? defaults }
        set { UserDefaults.standard.set(clean(newValue), forKey: key) }
    }

    static func reset() { UserDefaults.standard.removeObject(forKey: key) }

    /// Trimmed, no empty entries or duplicates, at most 24 of 200 characters
    /// (the same rules as the core).
    static func clean(_ list: [String]) -> [String] {
        var out: [String] = []
        for c in list {
            let t = String(c.filter { !$0.isNewline }.trimmingCharacters(in: .whitespaces).prefix(200))
            if !t.isEmpty && !out.contains(t) { out.append(t) }
            if out.count == 24 { break }
        }
        return out
    }
}

/// Add, change, sort and remove this device's cue buttons.
struct CueEditor: View {
    @Environment(\.dismiss) private var dismiss
    /// Called with the saved list.
    var onSave: ([String]) -> Void = { _ in }

    private struct Item: Identifiable {
        let id = UUID()
        var text: String
    }

    @State private var items: [Item] = CueTemplates.list.map { Item(text: $0) }

    var body: some View {
        NavigationStack {
            List {
                Section {
                    ForEach($items) { $item in
                        TextField("Cue", text: $item.text)
                    }
                    .onMove { items.move(fromOffsets: $0, toOffset: $1) }
                    .onDelete { items.remove(atOffsets: $0) }
                } footer: {
                    Text("Tap a button on stage to show it on every band member's screen.")
                }
                Section {
                    Button {
                        if items.count < 24 { items.append(Item(text: String(localized: "New cue"))) }
                    } label: {
                        Label("Add cue", systemImage: "plus")
                    }
                    .disabled(items.count >= 24)
                    Button {
                        items = CueTemplates.defaults.map { Item(text: $0) }
                    } label: {
                        Label("Built-in cues", systemImage: "arrow.counterclockwise")
                    }
                }
            }
            .environment(\.editMode, .constant(.active))
            .navigationTitle("Cue buttons")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") {
                        let list = CueTemplates.clean(items.map(\.text))
                        if list == CueTemplates.defaults { CueTemplates.reset() } else { CueTemplates.list = list }
                        onSave(CueTemplates.list)
                        dismiss()
                    }
                    .bold()
                }
            }
        }
    }
}
