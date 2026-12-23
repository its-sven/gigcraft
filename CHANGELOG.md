# Changelog

Versions follow the roadmap phases (`docs/plan/roadmap.md`). Downloads: the GitHub release of each version – desktop app for macOS, Windows and Linux, and an unsigned iOS IPA for SideStore/AltStore.

## Unreleased

- GigCraft Server, stage: the band follows start, next and previous at once, and members and leaders see who is there.
- GigCraft Server on a phone: the Previous and Next buttons on stage no longer run into each other.
- GigCraft Server with Docker: on a machine with little memory you can limit the build with `CARGO_BUILD_JOBS=2` in `.env`.
- Git now ignores the server's library, users, `.env` and backups in `apps/server`, so they cannot be committed by accident.

## 0.2.16

- **GigCraft Server – GigCraft in the browser, no app needed** (first version). `gigcraft-server` holds one library and serves it to phones, tablets and laptops: log in and use your songs, charts and setlists from any browser. See [docs/server.md](docs/server.md).
  - Songs: search, charts with transpose, simple chords and chord diagrams (guitar, ukulele, piano – with the song's capo and tuning), editing, notes on chart lines, attachments, trash.
  - Setlists: view and edit (sets, breaks, gig key and notes, optional songs), start the stage.
  - Stage: big chart in the gig key, previous/next with the keyboard, up next; everyone logged in follows the show.
  - Import (upload a file or paste text) and export (text, ChordPro, PDF, gig book, `.gigcraft` package); the music reference; undo and redo; English and German.
  - **Secured:** HTTPS through Caddy (Docker Compose setup included), logins with roles (viewer, member, leader, admin – checked by the server on every request), no open admin (the first admin is created on the command line), Argon2id passwords, `HttpOnly`/`SameSite=Strict`/`Secure` session cookies, CSRF protection, login and request rate limits, a strict Content-Security-Policy, no file paths from browsers, no server paths in answers.
  - Not yet in the browser: MIDI, rig and audio (they need the hardware of an app), leading a live session (next).
- `export.song_text` and `export.song_pdf` take `transpose` for songs without a key.

## 0.2.15

- **Chord diagrams:** click (desktop) or tap (iPhone/iPad) any chord in a chart to see how to play it – on guitar, ukulele or piano, with up to six shapes from the open position up the neck (or the inversions on piano), the fingers, barre, muted and open strings, and the chord's notes and intervals.
  - **Chord diagrams** above the chart: all of the song's chords at a glance (desktop: button next to Simple chords; iPhone/iPad: … menu). The instrument is kept per device.
  - The shapes are worked out from the chord's notes, so every chord gets diagrams – sus, add9, slash chords, 7#9, 13 and more. Common chords get their usual shapes; a chart's own `{define}` lines come first.
  - The song's capo is shown; a song's tuning is used (Drop D, DADGAD, Open G… – charts for a tuned-down guitar keep the standard shapes); transposed and simple chords show the chord as displayed.
  - Also in the stage view and when following a live leader on the desktop.
- **Music reference** (desktop: book button at the top; iPhone/iPad: book icon at the bottom), searchable, in English and German:
  - Keys: circle of fifths, key signatures and scales, the chords of every key, Nashville numbers, common progressions, transposing.
  - Scales and modes (major, minors, pentatonics, blues, the seven modes, whole-tone) with formulas, the notes on C, A, G and E, and a keyboard.
  - Intervals, enharmonic notes, English and German note names (B/H).
  - How chords are built (26 chord types with formula, notes and other ways to write them), inversions and slash chords, reading a chord diagram, simplifying chords.
  - Notation: note values and rests, time signatures, tempo words, dynamics, repeats and road map signs, articulation.
  - Tunings: guitar, bass, ukulele and other instruments; a capo table; concert pitch.
- Desktop: new start options `--show-reference`, `--chord NAME`, `--instrument guitar|ukulele|piano` and `--chord-strip`.

## 0.2.14

- **Export and share:** every song and setlist has an Export menu (desktop) or a Share menu (iPhone/iPad).
  - **Text**: a song with its chords above the lyrics, ready for mail or chat; a setlist with keys, tempos, notes, breaks and set times.
  - **PDF**: a print-ready chart (in the key shown, when transposed); a setlist overview with keys, tempos, notes, breaks and set times – or the overview followed by every chart in the gig's key, as a gig book.
  - **GigCraft package** (`.gigcraft`): one file with songs, charts, notes, parts, attachments and the setlist. Another GigCraft takes it in one step – Import file…, drop it on the window, or on iPhone/iPad open it from Files, Mail or AirDrop. Songs already in the library are updated, not added twice; a replaced file goes to the trash.
- The whole library as one package: Import > Export library as package….
- Desktop: ChordPro and text files to save; iPhone/iPad: Print and Save to Files from the share sheet.
- Command line and automation: `export.song_text`, `export.song_pdf`, `export.setlist_pdf`, `export.package`, `import.package`.

## 0.2.13

- **Edit together, live:** while a song is shared, the leader's edits (chart, key, title, tempo) reach every screen at once – in a rehearsal the band always sees the song as it is now.
- **Band members suggest changes:** "Suggest a change" (desktop: next to the song title; iPhone/iPad: … menu; browser: under the song's facts) opens the leader's chart to edit. The leader gets it under "Suggested changes" in the Live panel/sheet with who changed what – added lines green, removed lines red – and takes it or declines. Taken changes are saved in the leader's library like any edit (undo works) and reach everyone; the member is told either way.
- A warning shows when the leader changed the chart after the member started, so newer lines are not replaced by mistake.
- iPhone/iPad leader: cues and suggestions from the band show as a banner on every screen (tap it for the Live sheet); the Live button changes while suggestions wait.
- Desktop: a live session and pedals keep working while the GigCraft window is covered or minimized – before, band members could not join until the window was visible again.

## 0.2.12

- **Play single songs together, no setlist needed:** while leading a live session, "Share" on any song (desktop: next to Edit; iPhone/iPad: the button in the top bar) and the band jumps to it at once – in GigCraft and in the browser.
- **Songs in this session:** every shared song joins a rehearsal list in the Live panel (desktop) or Live sheet (iPhone/iPad). Tap a song to send the band there, take songs off, go on stage with it, or save it as a setlist afterwards. Leaving the stage keeps the rehearsal running.
- During a setlist, "Share" plays the song now as a request; in a rehearsal, "Play another song" adds it to the list.
- Band members see "Rehearsal" and "the leader picks the next song" instead of "Last song".
- Desktop: the docked Live panel takes at most half the window and floats when the window is narrow.
- iPhone/iPad: fixed a word at the end of a chart line that could wrap onto the next line's text.

## 0.2.11

- **Ultimate Guitar bar lines:** a chord line above a bar line (`|     |     |`) becomes one line with the chords inside the bars (`| Bm C#m D E | F#m E D C#m |`) instead of chords floating over empty bars. Charts imported before keep their old layout; remove the chart and load it again to get the new one.
- **Your own cue buttons:** add, rename, sort and delete cue templates – on the desktop, on iPhone/iPad and in the browser viewer (each device keeps its own; "Built-in cues" brings the standard set back).
- **The leader's cue buttons for the whole band:** with "Give the band my cue buttons" every member sees the leader's set ("From the leader") next to their own ("Mine").
- **Live panel your way (desktop):** show it as a floating window, docked as a side panel next to the song, or as its own window to put on another screen. The choice is kept.
- Song view on narrow windows: the title is cut short with "…" instead of covering the buttons, the readouts wrap, and chart lines break between words with the chords above their words.
- iPhone/iPad: the leader's addresses fit on one line each.

## 0.2.10

- **Web viewer made for phones** (band members without the app): a clear top bar (connection, setlist, song number, Follow, display settings) and a bottom bar with four big buttons – Note, Mark, Cue, Ready – with icons; cues, notes, display settings and the band list open as sheets instead of browser pop-ups; "Band 2/4 ready" at a glance; a band mark can be cleared right on its label.
- **Simple chords in the browser too:** Display > Simple chords, with the same rules as the apps (Cmaj7 → C, D/F# → D); text size moved there as well.
- **Smooth following:** the viewer glides along at the leader's pace instead of jumping from step to step; touching the screen pauses following for a moment.
- Chart lines in the browser break between words, never inside one.

## 0.2.9

- **Fix: Exit on the desktop stage view works again** (button and Escape key); backing tracks stop when you leave.
- **Calmer stage bar on the desktop:** setlist, song and time on the left; play and auto-scroll in the middle (the scroll speed shows only while it runs); a request, a "…" menu (simple chords, scroll speed, screen 2, band mark), panic and exit on the right. The artist stands next to the title.
- **Ultimate Guitar charts without the repeated title:** a first line like "Title by Artist" is dropped on import.
- The scroll speed readout is labelled "Scroll" in German, so it is not mistaken for the song's tempo.

## 0.2.8

- **Keep a transposed key:** after transposing a song, "Keep this key" changes it for good – every chord and the key move, the rest of the chart stays as written, sharps or flats follow the new key, the Ultimate Guitar link stays. Undo brings the old key back. While only viewing, the key readout now shows the transposed key.
- **Simple chords** (like "simplify" on tab sites): every chord shown as plain major or minor – Cadd9 → C, Am7 → Am, D/F# → D, Gsus4 → G – in the song view, on stage and when following a leader. The chart itself does not change.
- **Desktop with icons:** a modern icon set throughout (top bar, sidebar, song and setlist views, stage, editor, rig, live), full-width list rows, a structured setlist view with key readouts.
- **iPhone and desktop look alike:** setlists show date · songs · total time on both; the iOS setlist uses the same number column, key readouts and icons.

## 0.2.7

- **Complete Ultimate Guitar import:** a pasted tab or playlist link now brings the chart too – chords and lyrics turned into a clean, transposable chart with its sections – along with title, artist, key, capo, tuning and the link. For your own use; switch it off in the paste window (desktop) or under Library > Ultimate Guitar (iOS). Songs imported before get "Load chart from Ultimate Guitar" in the song and stage views. A chart you already have is never replaced.
- **Fold notes away:** the song view has "Notes (3)" to show or hide the song's notes and those at chart lines; the choice is kept.
- iPhone/iPad: chart lines wrap between words, and a word with a chord inside stays whole.

## 0.2.6

- **Scroll speed you can read:** instead of a percentage the stage and song views show the scroll time – how long the chart takes to go by ("Scroll time 3:40") – with a slider: on the desktop next to it, on iPad/iPhone in a small sheet (tap the readout or … > Scroll speed…).
- **Requests on stage:** play a song that is not in the setlist, now or next ("Song…" on the desktop, … > Play another song… on iOS). The setlist stays as it is and goes on afterwards; the band in a live session gets it at once; requests are marked.
- **History:** a song counts as played after 30 seconds on stage. Library > History shows what was played when (by day, with the setlist), the song view how often. Each device writes its own small log in the library folder, so synced devices never clash.
- iPhone: the stage title gets its own line; the library sheet no longer hides History and Backups behind the rig section; the MIDI clock picker has its label again.

## 0.2.5

- **Notes at chart lines:** right-click a line (long-press on iPad/iPhone) > "Add note…" and choose who sees it: only this device, all my devices (kept with the song, synced with the library) or the band. Notes stay at their line when the chart is edited (found again by its words) and in any key.
- **Band notes in live sessions:** the leader sends the song's band notes to everyone – apps and the browser viewer; band members add notes from their device ("Note…" in the browser), the leader keeps them with the song and they appear on every screen at once.
- **Commands:** `song.note_add`, `song.note_update`, `song.note_remove`; every command is now listed in the command catalog (CLI `commands`, MCP tools), with a test that keeps it complete.
- Desktop song view: auto-scroll controls moved next to Transpose (they covered the title).
- The demo library shows two notes.

## 0.2.4

- **Scroll together:** in a live session every chart follows the leader's scrolling – on desktop, iPad/iPhone and in the browser viewer – measured by section, so it matches on any screen size and text size. Each band member can switch it off.
- **Band mark for rehearsals:** "Mark here" draws a line with your name at that place on every screen ("from here"); everyone jumps there once, "Clear mark" removes it. Late joiners get it too.
- **Links in the editor:** add, change and remove a song's links (videos, tabs, recordings) on desktop and iOS.
- **Auto-scroll in the desktop song view** for practising, with the same speed setting as the stage view.
- **Songs without a chart** that came from Ultimate Guitar show "Open on Ultimate Guitar" right where the chart would be, on stage too.
- iPhone: wrapping preset rows in the editor, two-row footer when following a leader.

## 0.2.3

- **One import for everything:** paste or drop a song, Ultimate Guitar tab links, a share message or a playlist link – or pick any file, including web links saved as `.webloc`/`.url` and pages saved from the browser. GigCraft works out what it is; "Import from clipboard" on iPad/iPhone takes a copied link in one tap. Files it cannot read get a clear message.
- **Title, artist, key, capo and tuning from Ultimate Guitar:** after a link or playlist import the app loads each new song's tab page once and fills these in (never the chart). Titles you typed stay.
- **The link stays with the song:** "Open on Ultimate Guitar" in the song view (copy and share in its menu); the song list marks songs with their link (UG on the desktop, a link icon on iOS).
- **Auto-scroll:** the chart scrolls by itself, as fast as the song is long; slower/faster in steps; key S or a learnable footswitch; touch or scroll by hand and it goes on from there. In the stage view on all devices and in the song view on iPad/iPhone.
- **iPhone layout:** the song view keeps transpose, edit, auto-scroll speed, link and trash behind one "…" menu with icons; the stage view uses two rows on narrow screens.
- **Messages:** errors read as sentences (in German, too), close with a tap and go away after a few seconds; import results show as a short note instead of a dialog.

## 0.2.2

- **Ultimate Guitar playlists as setlists:** paste the share link of a playlist (desktop and iPad/iPhone) – GigCraft loads the page once and creates a setlist in that order; songs get title, artist and the tab link (chords, tabs…), songs already in the library are reused. A playlist page saved in the browser can be imported as a file. Charts are not copied.

## 0.2.1

- **Backups:** once a day each library is saved as a ZIP outside the library (desktop: the app's data folder, iOS: Files → GigCraft → Backups), the last 14 are kept; "Back up now" anywhere. Restore = unzip and open the folder.
- **Settings to another computer:** the rig window exports rig devices, footswitches, keys, language and text size as one file and imports them.
- **iPad/iPhone with an audio interface:** every output is used (up to 8), so the click can go to the in-ears only; output pairs per track and for the click in the iOS editor.

## 0.2.0 – band on stage (Phase 2, part 1)

- **Live sessions:** a computer, iPad or iPhone leads the setlist; the band follows on the same Wi-Fi in any browser (QR code, no app) or in GigCraft with its own chart and its own pedal presets. Leaders are found by name on the network (Bonjour). Ready status and cues ("last chorus") for everyone.
- **Backing tracks and click** on desktop and iPad/iPhone: audio files per song with volume, pan, mute and output pair, click with count-in, Play/Stop (key P or a footswitch). The next song loads in the background.
- **The chart follows the track:** section start times scroll the stage view and mark the current section; parts named like a section switch – with their presets – at the right moment.
- **MIDI clock** per device: always at the song's tempo, or only while tracks play with Start and Stop.
- **Screen 2:** a large stage view for a monitor or projector (desktop window, iPad external display), chart or lyrics only.
- **Design:** own look with an amber LED accent, display readouts, status lights and an app icon; help window (F1) and tooltips on the desktop, help sheet on iOS.
- **Downloads:** CI builds the desktop app for macOS (universal), Windows and Linux and an IPA for sideloading.

## 0.1.0 – solo on stage (Phase 1)

Library, song and setlist editors, perform mode with page turners and MIDI footswitches, pedal presets (TC-Helicon Play Acoustic, any MIDI device), PDF charts, import/export (ChordPro, OnSong, OpenSong, BandHelper, CSV, Cuebook, Ultimate Guitar), folder sync with conflict detection, English and German, screen readers.
