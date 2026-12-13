import SwiftUI

struct RootView: View {
    @Environment(LibraryModel.self) private var model
    @State private var editingSong: String?
    @State private var showingSettings = false
    @State private var importing = false
    @State private var libraryShare: ShareItem?
    @State private var pasting = false
    @State private var pasteText = ""
    @State private var joiningLive = false
    @State private var showingHelp = false
    @State private var showingReference = UserDefaults.standard.bool(forKey: "gcShowReference")

    var body: some View {
        @Bindable var model = model
        NavigationSplitView {
            VStack(spacing: 0) {
                Picker("Section", selection: $model.section) {
                    ForEach(LibraryModel.Section.allCases) { Text($0.title).tag($0) }
                }
                .pickerStyle(.segmented)
                .padding(.horizontal)
                .padding(.bottom, 8)
                switch model.section {
                case .songs:
                    List(model.songs, id: \.id, selection: $model.selectedSong) { song in
                        HStack(alignment: .firstTextBaseline) {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(song.title).font(.headline)
                                Text([song.artist, song.key.map { String(localized: "Key \($0)") } ?? "", song.duration ?? ""]
                                    .filter { !$0.isEmpty }.joined(separator: " · "))
                                    .font(.caption).foregroundStyle(.secondary)
                            }
                            Spacer(minLength: 4)
                            if song.ultimateGuitar != nil {
                                Image(systemName: "link")
                                    .font(.caption)
                                    .foregroundStyle(Color("ChordColor"))
                                    .accessibilityLabel("Has its Ultimate Guitar link")
                            }
                        }
                        .tag(song.id)
                    }
                    .searchable(text: $model.query, prompt: "Search songs")
                    .dropDestination(for: URL.self) { urls, _ in
                        importDropped(urls)
                        return !urls.isEmpty
                    }
                case .setlists:
                    List(model.setlists, selection: $model.selectedSetlist) { row in
                        VStack(alignment: .leading, spacing: 2) {
                            Text(row.name).font(.headline)
                            Text([row.date ?? "", String(localized: "\(row.songs) songs"),
                                  row.total.isEmpty ? "" : String(localized: "\(row.total) total")]
                                .filter { !$0.isEmpty }.joined(separator: " · "))
                                .font(.caption).foregroundStyle(.secondary)
                        }
                        .tag(row.id)
                    }
                }
            }
            .navigationTitle(model.libraryName.isEmpty ? "GigCraft" : model.libraryName)
            .toolbar {
                ToolbarItem {
                    Button {
                        switch model.section {
                        case .songs:
                            if let id = model.createSong() { model.selectedSong = id; editingSong = id }
                        case .setlists:
                            if let id = model.createSetlist() { model.selectedSetlist = id }
                        }
                    } label: { Label("New", systemImage: "plus") }
                }
                ToolbarItem(placement: .bottomBar) {
                    Button { model.undo() } label: { Label("Undo", systemImage: "arrow.uturn.backward") }
                }
                ToolbarItem(placement: .bottomBar) {
                    Button { showingSettings = true } label: { Label("Library", systemImage: "folder") }
                }
                ToolbarItem(placement: .bottomBar) {
                    Button { joiningLive = true } label: {
                        Label("Live", systemImage: model.leader.suggestions.isEmpty ? "antenna.radiowaves.left.and.right" : "square.and.pencil.circle.fill")
                    }
                    .accessibilityHint("Lead the band or follow a band leader on the same Wi-Fi")
                    .accessibilityValue(model.leader.suggestions.isEmpty ? Text(verbatim: "") : Text("Suggested changes"))
                }
                ToolbarItem(placement: .bottomBar) {
                    Button { showingReference = true } label: { Label("Music reference", systemImage: "book") }
                        .accessibilityHint("Keys, circle of fifths, scales, intervals, chords, notation, tunings")
                }
                ToolbarItem(placement: .bottomBar) {
                    Button { showingHelp = true } label: { Label("Help", systemImage: "questionmark.circle") }
                }
                ToolbarItem(placement: .bottomBar) {
                    Menu {
                        Button { importClipboard() } label: {
                            Label("Import from clipboard", systemImage: "doc.on.clipboard")
                        }
                        Button { importing = true } label: { Label("Import file…", systemImage: "doc") }
                        Button { pasteText = UIPasteboard.general.string ?? ""; pasting = true } label: {
                            Label("Paste song or links…", systemImage: "text.badge.plus")
                        }
                        Divider()
                        Button { libraryShare = model.libraryPackage() } label: {
                            Label("Export library as package", systemImage: "shippingbox")
                        }
                    } label: { Label("Import", systemImage: "square.and.arrow.down") }
                    .accessibilityHint("Songs, Ultimate Guitar links and playlists, files")
                }
            }
        } detail: {
            NavigationStack {
                switch model.section {
                case .songs:
                    if let id = model.selectedSong {
                        SongDetailView(songId: id, onEdit: { editingSong = id }).id("\(id)-\(model.revision)")
                    } else {
                        ContentUnavailableView("Pick a song", systemImage: "music.note.list")
                    }
                case .setlists:
                    if let id = model.selectedSetlist {
                        SetlistDetailView(setlistId: id).id(id)
                    } else {
                        ContentUnavailableView("Pick a setlist", systemImage: "list.number")
                    }
                }
            }
        }
        .sheet(item: Binding(get: { editingSong.map(EditTarget.init) }, set: { editingSong = $0?.id })) { target in
            NavigationStack { SongEditorView(songId: target.id) }
                .onDisappear { model.refreshSongs() }
        }
        .sheet(isPresented: $showingSettings) { LibrarySettingsView() }
        .sheet(isPresented: $joiningLive) { JoinLiveView() }
        // Leading off stage: cues and suggested changes from the band show here
        // (tap: the Live sheet with the suggestions).
        .overlay(alignment: .top) {
            TimelineView(.periodic(from: .now, by: 1)) { ctx in
                if model.performState == nil, let cue = model.leader.cue, ctx.date.timeIntervalSince(cue.at) < 8 {
                    Button { joiningLive = true } label: {
                        Text(verbatim: "\(cue.from): \(cue.text)")
                            .font(.headline)
                            .foregroundStyle(.black)
                            .padding()
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .background(Color.accentColor, in: .rect(cornerRadius: 12))
                            .padding(.horizontal)
                    }
                    .buttonStyle(.plain)
                    .accessibilityHint("Opens Live")
                }
            }
        }
        .onAppear { if UserDefaults.standard.bool(forKey: "gcShowJoin") { joiningLive = true } }
        .onAppear {
            // `-gcLead YES`: start leading a live session (tests, screenshots).
            if UserDefaults.standard.bool(forKey: "gcLead"), let core = model.core {
                model.leader.start(name: UserDefaults.standard.string(forKey: "gcName") ?? "", library: core)
            }
        }
        .sheet(isPresented: $showingHelp) { HelpView() }
        .sheet(isPresented: $showingReference) { ReferenceView() }
        .shareSheet($libraryShare)
        // A .gigcraft package (or another file) opened from Files, Mail or AirDrop.
        .onOpenURL { url in
            if url.isFileURL { Task { await model.importFile(url) } }
        }
        .fullScreenCover(isPresented: Binding(get: { model.live.active }, set: { if !$0 { model.live.leave() } })) {
            FollowView().environment(model)
        }
        // Any file: GigCraft says what it cannot read.
        .fileImporter(isPresented: $importing, allowedContentTypes: [.item]) { result in
            if case .success(let url) = result { Task { await model.importFile(url) } }
        }
        .sheet(isPresented: $pasting) {
            NavigationStack {
                TextEditor(text: $pasteText)
                    .font(.system(.body, design: .monospaced))
                    .padding()
                    .navigationTitle("Paste a song or links")
                    .toolbar {
                        ToolbarItem(placement: .cancellationAction) { Button("Cancel") { pasting = false } }
                        ToolbarItem(placement: .confirmationAction) {
                            Button("Import") {
                                let text = pasteText
                                pasting = false
                                Task { await model.importText(text) }
                            }.bold()
                        }
                    }
            }
        }
        .fullScreenCover(isPresented: Binding(get: { model.performState != nil }, set: { if !$0 { model.leaveStage() } })) {
            PerformView().environment(model)
        }
        .onChange(of: model.editRequest) { _, id in
            if let id { editingSong = id; model.editRequest = nil }
        }
        .overlay(alignment: .bottom) {
            if let notice = model.notice, model.errorMessage == nil, !notice.isEmpty {
                Button { model.notice = nil } label: {
                    HStack(alignment: .top, spacing: 8) {
                        Image(systemName: "checkmark.circle.fill").foregroundStyle(.tint)
                        Text(notice).multilineTextAlignment(.leading)
                        Spacer(minLength: 0)
                    }
                    .font(.footnote)
                    .padding(10)
                    .frame(maxWidth: 520)
                    .background(.regularMaterial, in: .rect(cornerRadius: 10))
                }
                .buttonStyle(.plain)
                .padding()
                .accessibilityHint("Tap to close")
                .task(id: notice) {
                    try? await Task.sleep(for: .seconds(5))
                    if model.notice == notice { model.notice = nil }
                }
            }
            if let message = model.errorMessage {
                Button { model.clearError() } label: {
                    HStack(alignment: .top, spacing: 8) {
                        Image(systemName: "exclamationmark.triangle.fill")
                        Text(message).multilineTextAlignment(.leading)
                        Spacer(minLength: 0)
                        Image(systemName: "xmark").font(.caption.bold()).padding(.top, 2)
                    }
                    .font(.footnote)
                    .padding(10)
                    .frame(maxWidth: 520)
                    .background(.red.opacity(0.9), in: .rect(cornerRadius: 10))
                    .foregroundStyle(.white)
                }
                .buttonStyle(.plain)
                .padding()
                .accessibilityHint("Tap to close")
                // Gone by itself after a few seconds.
                .task(id: message) {
                    try? await Task.sleep(for: .seconds(6))
                    if model.errorMessage == message { model.clearError() }
                }
            }
        }
    }
}

extension RootView {
    /// One tap after copying a link (in the Ultimate Guitar app: Share → Copy link).
    private func importClipboard() {
        let text = UIPasteboard.general.url?.absoluteString ?? UIPasteboard.general.string ?? ""
        if text.contains("://") {
            Task { await model.importText(text) }
        } else {
            pasteText = text
            pasting = true
        }
    }

    /// Links dragged from Safari, files from the Files app.
    private func importDropped(_ urls: [URL]) {
        Task {
            for url in urls {
                if url.isFileURL { await model.importFile(url) } else { await model.importText(url.absoluteString) }
            }
        }
    }
}

struct EditTarget: Identifiable { let id: String }

/// Where the library lives; sync between devices = the same folder in iCloud Drive or Nextcloud.
struct LibrarySettingsView: View {
    @Environment(LibraryModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var picking = false
    @State private var backupMessage: String?
    @AppStorage("gc.ug.charts") private var ugCharts = true

    var body: some View {
        NavigationStack {
            Form {
                Section("Library") {
                    LabeledContent("Name", value: model.libraryName)
                    Text(model.libraryLocation).font(.caption).foregroundStyle(.secondary).textSelection(.enabled)
                }
                Section {
                    Button("Choose a folder…") { picking = true }
                    Button("Use the app's own folder") { model.useAppFolder(); dismiss() }
                } footer: {
                    Text("To use the same songs on iPhone, iPad and computer, pick the same folder in iCloud Drive, Nextcloud or another Files provider on each device. An empty folder becomes a new library. Changes from other devices appear within a few seconds; if both change the same song, the second save asks first.")
                }
                Section {
                    Toggle("Also load chords and lyrics", isOn: $ugCharts)
                } header: {
                    Text("Ultimate Guitar")
                } footer: {
                    Text("Imported tab links bring their chart from the tab page, for your own use. Off: only title, artist, key, capo and the link.")
                }
                Section {
                    NavigationLink {
                        HistoryView(onOpen: { dismiss() })
                    } label: {
                        Label("History", systemImage: "clock.arrow.circlepath")
                    }
                } footer: {
                    Text("What was played when. A song counts after 30 seconds on stage.")
                }
                Section {
                    Button("Back up now") {
                        model.backUp(auto: false) { path in
                            backupMessage = path.map { _ in String(localized: "Backup saved in Files → GigCraft → Backups.") }
                                ?? String(localized: "Backup failed.")
                        }
                    }
                    if let backupMessage { Text(backupMessage).font(.callout).foregroundStyle(.secondary) }
                } header: {
                    Text("Backups")
                } footer: {
                    Text("GigCraft saves the library once a day as a ZIP file in Files → GigCraft → Backups and keeps the last 14. To restore, unzip a backup and choose its folder.")
                }
                Section { RigSection() }
            }
            .navigationTitle("Library")
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Done") { dismiss() } } }
            .fileImporter(isPresented: $picking, allowedContentTypes: [.folder]) { result in
                if case .success(let url) = result { model.useFolder(url); dismiss() }
            }
        }
    }
}

/// MIDI devices and footswitches (simulated pedal, status, MIDI Learn).
struct RigSection: View {
    @Environment(LibraryModel.self) private var model

    var body: some View {
        let rig = model.rig
        VStack(alignment: .leading, spacing: 8) {
            Text("Rig").font(.headline).accessibilityAddTraits(.isHeader)
                .padding(.top, 4)
            ForEach(rig.status, id: \.self) { Text($0).font(.callout) }
            Toggle("Simulated Play Acoustic (no hardware)", isOn: Binding(get: { rig.usesSimulatedPedal }, set: { rig.setSimulated($0) }))
            LabeledContent("MIDI clock") {
                Picker("MIDI clock", selection: Binding(get: { rig.clockMode }, set: { rig.setClockMode($0) })) {
                    Text("Off").tag("off")
                    Text("Always, song tempo").tag("always")
                    Text("While tracks play").tag("while_playing")
                }
                .labelsHidden()
            }
            .accessibilityHint("Tempo sync for delays and loopers")
            // Wraps on narrow screens (iPhone).
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 150), alignment: .leading)], alignment: .leading) {
                ForEach(["next", "previous", "next_song", "previous_song", "auto_scroll"], id: \.self) { action in
                    Button {
                        rig.learn(rig.learningFor == action ? nil : action)
                    } label: {
                        if rig.learningFor == action {
                            Text("Press the switch…")
                        } else {
                            Text("Learn: \(RigBridge.actionName(action))")
                        }
                    }
                    .buttonStyle(.bordered)
                    .font(.caption)
                }
            }
            if let last = rig.log.last { Text(last).font(.caption).foregroundStyle(.secondary) }
            if model.audio.channels > 2 {
                Text("Audio interface: \(model.audio.channels) outputs").font(.caption).foregroundStyle(.secondary)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.vertical, 4)
    }
}
