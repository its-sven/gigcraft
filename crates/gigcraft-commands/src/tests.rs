use super::*;
use serde_json::json;

fn engine() -> (tempfile::TempDir, Engine) {
    let dir = tempfile::tempdir().expect("tempdir");
    let lib = Library::create(dir.path().join("lib"), "Test").expect("create");
    (dir, Engine::new(lib))
}

fn run(e: &mut Engine, id: &str, params: Value) -> Outcome {
    e.run(id, &params)
        .unwrap_or_else(|err| panic!("{id}: {err}"))
}

fn new_song(e: &mut Engine, title: &str, duration: &str) -> String {
    let out = run(
        e,
        "song.create",
        json!({"title": title, "duration": duration, "key": "G", "chart": "[G]La [C]la"}),
    );
    out.result["id"].as_str().expect("id").to_string()
}

#[test]
fn every_dispatched_command_has_a_spec_and_vice_versa() {
    let (_d, mut e) = engine();
    for spec in specs() {
        if spec.id == "commands.list" || spec.id.starts_with("edit.") {
            continue;
        }
        let err = e.run(spec.id, &json!({})).err();
        assert!(
            !matches!(err, Some(CommandError::UnknownCommand(_))),
            "{} not dispatched",
            spec.id
        );
    }
    assert!(matches!(
        e.run("song.nope", &Value::Null),
        Err(CommandError::UnknownCommand(_))
    ));
    assert!(matches!(
        e.run("song.list", &json!([1])),
        Err(CommandError::InvalidParams(_))
    ));
}

#[test]
fn song_create_update_chart_trash_with_undo() {
    let (_d, mut e) = engine();
    let id = new_song(&mut e, "Harbour Lights", "3:30");
    let got = run(&mut e, "song.get", json!({"id": id}));
    assert_eq!(got.result["song"]["duration_secs"], 210);
    assert_eq!(got.result["chart"], "[G]La [C]la");

    let upd = run(
        &mut e,
        "song.update",
        json!({"id": id, "fields": {"artist": "Demo", "key": null}}),
    );
    assert_eq!(upd.changes[0].action, "updated");
    let got = run(&mut e, "song.get", json!({"id": id}));
    assert_eq!(got.result["song"]["artist"], "Demo");
    assert!(got.result["song"].get("key").is_none());
    assert_eq!(
        got.result["chart"], "[G]La [C]la",
        "chart kept when not given"
    );

    let chart = run(&mut e, "song.chart", json!({"id": id, "transpose": 2}));
    assert_eq!(
        chart.result["chart"]["blocks"][0]["lines"][0]["segments"][0]["chord"],
        "A"
    );

    assert!(matches!(
        e.run("song.update", &json!({"id": id, "fields": {"id": "x"}})),
        Err(CommandError::InvalidParams(_))
    ));
    assert!(matches!(
        e.run("song.update", &json!({"id": id, "fields": {"title": " "}})),
        Err(CommandError::Rejected(_))
    ));

    run(&mut e, "song.trash", json!({"id": id}));
    assert_eq!(
        run(&mut e, "song.list", Value::Null)
            .result
            .as_array()
            .map(Vec::len),
        Some(0)
    );
    run(&mut e, "edit.undo", Value::Null);
    let got = run(&mut e, "song.get", json!({"id": id}));
    assert_eq!(got.result["song"]["artist"], "Demo");
    assert_eq!(got.result["chart"], "[G]La [C]la");
    run(&mut e, "edit.undo", Value::Null); // the update
    let got = run(&mut e, "song.get", json!({"id": id}));
    assert_eq!(got.result["song"]["key"], "G");
    run(&mut e, "edit.redo", Value::Null);
    let got = run(&mut e, "song.get", json!({"id": id}));
    assert_eq!(got.result["song"]["artist"], "Demo");
}

#[test]
fn undo_of_create_trashes_and_survives_reopen() {
    let (_d, mut e) = engine();
    let id = new_song(&mut e, "Temp", "1:00");
    let undone = run(&mut e, "edit.undo", Value::Null);
    assert_eq!(undone.changes[0].action, "trashed");
    let root = e.library().root().to_path_buf();
    let lib = Library::open(&root).expect("open");
    assert!(lib.song(id.parse().expect("id")).is_none());
    assert!(root.join(gigcraft_store::TRASH_DIR).is_dir());
    assert!(matches!(
        e.run("edit.undo", &Value::Null),
        Err(CommandError::Rejected(_))
    ));
}

#[test]
fn setlist_flow() {
    let (_d, mut e) = engine();
    let a = new_song(&mut e, "Alpha", "3:00");
    let b = new_song(&mut e, "Bravo", "4:00");
    let out = run(
        &mut e,
        "setlist.create",
        json!({"name": "Summer Fest", "date": "2026-07-04"}),
    );
    let sl = out.result["id"].as_str().expect("id").to_string();
    run(&mut e, "setlist.add_song", json!({"id": sl, "song": a}));
    run(
        &mut e,
        "setlist.add_break",
        json!({"id": sl, "minutes": 10}),
    );
    run(
        &mut e,
        "setlist.add_song",
        json!({"id": sl, "song": b, "key": "A"}),
    );
    run(
        &mut e,
        "setlist.add_set",
        json!({"id": sl, "name": "Encore"}),
    );
    run(
        &mut e,
        "setlist.add_song",
        json!({"id": sl, "song": a, "optional": true}),
    );
    run(
        &mut e,
        "setlist.move_entry",
        json!({"id": sl, "from_set": 0, "from": 2, "to": 0}),
    );

    let got = run(&mut e, "setlist.get", json!({"id": sl})).result;
    assert_eq!(got["sets"][0]["entries"][0]["title"], "Bravo");
    assert_eq!(got["sets"][0]["entries"][0]["key"], "A");
    assert_eq!(
        got["sets"][0]["entries"][1]["key"], "G",
        "song key when no override"
    );
    assert_eq!(got["sets"][0]["entries"][2]["type"], "break");
    assert_eq!(got["sets"][0]["duration"], "17:00");
    assert_eq!(got["total"], "17:00");
    assert_eq!(got["optional"], "3:00");

    // A trashed song stays in the setlist, marked missing.
    run(&mut e, "song.trash", json!({"id": b}));
    let got = run(&mut e, "setlist.get", json!({"id": sl})).result;
    assert_eq!(got["sets"][0]["entries"][0]["missing"], true);

    assert!(matches!(
        e.run("setlist.add_song", &json!({"id": sl, "song": b})),
        Err(CommandError::NotFound(_))
    ));
    assert!(matches!(
        e.run(
            "setlist.remove_entry",
            &json!({"id": sl, "set": 5, "index": 0})
        ),
        Err(CommandError::InvalidParams(_))
    ));
    let listed = run(&mut e, "setlist.list", Value::Null).result;
    assert_eq!(listed[0]["songs"], 3, "breaks are not songs");
}

#[test]
fn demo_library_is_valid() {
    let (_d, mut e) = engine();
    demo::populate(&mut e).expect("demo");
    assert_eq!(e.library().songs().len(), 5);
    assert!(e.undo_label().is_none());
    for song in e.library().songs() {
        use gigcraft_model::Validate;
        assert!(
            song.issues().is_empty(),
            "{}: {:?}",
            song.title,
            song.issues()
        );
        let parsed = gigcraft_chordpro::parse(e.library().chart(song.id).unwrap_or_default(), 0);
        assert!(
            parsed.warnings.is_empty(),
            "{}: {:?}",
            song.title,
            parsed.warnings
        );
        assert!(!parsed.chart.blocks.is_empty());
    }
    let lists = run(&mut e, "setlist.list", Value::Null).result;
    let detail = run(&mut e, "setlist.get", json!({"id": lists[0]["id"]})).result;
    assert_eq!(detail["sets"].as_array().map(Vec::len), Some(2));
    assert_eq!(detail["total"], "20:45");
}

#[test]
fn perform_flow_and_entry_updates() {
    let (_d, mut e) = engine();
    demo::populate(&mut e).expect("demo");
    let lists = run(&mut e, "setlist.list", Value::Null).result;
    let sl = lists[0]["id"].as_str().expect("id").to_string();

    run(
        &mut e,
        "setlist.update_entry",
        json!({"id": sl, "set": 0, "index": 0, "fields": {"key": "A", "notes": "capo 2"}}),
    );
    run(
        &mut e,
        "setlist.update_entry",
        json!({"id": sl, "set": 0, "index": 2, "fields": {"minutes": 5}}),
    );
    assert!(matches!(
        e.run(
            "setlist.update_entry",
            &json!({"id": sl, "set": 0, "index": 2, "fields": {"key": "A"}})
        ),
        Err(CommandError::InvalidParams(_))
    ));

    assert!(matches!(
        e.run("perform.action", &json!({"action": "next"})),
        Err(CommandError::Rejected(_))
    ));
    let st = run(&mut e, "perform.start", json!({"setlist": sl})).result;
    assert_eq!(st["current"]["title"], "Harbour Lights");
    assert_eq!(st["current"]["key"], "A");
    assert_eq!(st["current"]["gig_notes"], "capo 2");
    assert_eq!(st["effects"][1]["type"], "send_part");
    assert_eq!(st["effects"][1]["actions"][0]["device"], "Play Acoustic");
    assert_eq!(st["next"]["title"], "Northbound Train");

    let snap = run(&mut e, "perform.snapshot", Value::Null).result["snapshot"].clone();
    let snap: gigcraft_live::Snapshot = serde_json::from_value(snap).expect("snapshot");
    let song = snap.song().expect("current song");
    assert_eq!(song.title, "Harbour Lights");
    assert_eq!(song.key.as_deref(), Some("A"));
    assert_eq!(song.semitones, 2);
    assert!(
        song.chart_source
            .as_deref()
            .is_some_and(|c| c.contains("[G]"))
    );
    // The parsed chart is in the gig key (G → A).
    assert!(
        song.chart
            .as_ref()
            .is_some_and(|c| c.to_string().contains("\"A\""))
    );
    assert!(matches!(snap.next, Some(gigcraft_live::Slot::Song(ref n)) if n.chart.is_none()));
    let st = run(&mut e, "perform.action", json!({"action": "next"})).result;
    assert_eq!(st["index"], 1);
    let st = run(&mut e, "perform.action", json!({"action": "next"})).result;
    assert_eq!(st["effects"][1], json!({"type": "break", "minutes": 5}));
    assert!(matches!(
        e.run("perform.action", &json!({"action": "dance"})),
        Err(CommandError::InvalidParams(_))
    ));
    let st = run(&mut e, "perform.action", json!({"action": "exit"})).result;
    assert_eq!(st["effects"][0]["type"], "exit");
    assert_eq!(
        run(&mut e, "perform.state", Value::Null).result["running"],
        false
    );
    assert!(e.undo_label().is_some(), "entry updates are undoable");
}

#[test]
fn attach_and_detach() {
    let (d, mut e) = engine();
    let id = new_song(&mut e, "Sheet", "1:00");
    let src = d.path().join("lead sheet.pdf");
    std::fs::write(&src, b"%PDF-1.4").expect("write");
    let out = run(
        &mut e,
        "song.attach",
        json!({"id": id, "path": src.display().to_string()}),
    );
    assert_eq!(out.result["file"], "lead-sheet.pdf");
    let got = run(&mut e, "song.get", json!({"id": id})).result;
    assert_eq!(got["attachments"][0]["kind"], "pdf");
    assert!(
        got["attachments"][0]["path"]
            .as_str()
            .is_some_and(|p| std::path::Path::new(p).is_file())
    );
    run(
        &mut e,
        "song.detach",
        json!({"id": id, "file": "lead-sheet.pdf"}),
    );
    let got = run(&mut e, "song.get", json!({"id": id})).result;
    assert_eq!(got["attachments"].as_array().map(Vec::len), Some(0));
    assert!(matches!(
        e.run("song.detach", &json!({"id": id, "file": "x.pdf"})),
        Err(CommandError::NotFound(_))
    ));
    assert!(
        e.run(
            "song.attach",
            &json!({"id": id, "path": "/does/not/exist.pdf"})
        )
        .is_err()
    );
}

#[test]
fn import_and_export() {
    let (d, mut e) = engine();
    let file = d.path().join("Morning Tide.onsong");
    std::fs::write(
        &file,
        "Morning Tide\nThe Demo Band\nKey: D\n\nVerse 1:\nD        G\nWaves on the stones\n",
    )
    .expect("write");
    let out = run(
        &mut e,
        "import.file",
        json!({"path": file.display().to_string()}),
    )
    .result;
    assert_eq!(out["songs_created"], 1);
    let id = out["first_song"].as_str().expect("id").to_string();
    let chart = run(&mut e, "song.chart", json!({"id": id})).result;
    assert_eq!(
        chart["chart"]["blocks"][0]["lines"][0]["segments"][0]["chord"],
        "D"
    );
    let cho = run(&mut e, "export.chordpro", json!({"id": id})).result;
    assert!(
        cho["text"]
            .as_str()
            .is_some_and(|t| t.contains("{title: Morning Tide}"))
    );
    // One undo step removes the whole import.
    run(&mut e, "edit.undo", Value::Null);
    assert_eq!(e.library().songs().len(), 0);

    let ug = run(&mut e, "import.ultimate_guitar", json!({"links": "see https://tabs.ultimate-guitar.com/tab/the-demo-band/harbour-lights-chords-123 and again https://tabs.ultimate-guitar.com/tab/the-demo-band/harbour-lights-chords-123?x=1"})).result;
    assert_eq!(ug["created"].as_array().map(Vec::len), Some(1));
    let tsv = run(&mut e, "export.bandhelper_tsv", Value::Null).result;
    assert_eq!(tsv["songs"], 1);
    assert!(matches!(
        e.run(
            "import.file",
            &json!({"path": d.path().display().to_string()})
        ),
        Err(CommandError::Rejected(_))
    ));
}

#[test]
fn song_update_sets_audio_settings_with_undo() {
    let (_d, mut e) = engine();
    let id = run(
        &mut e,
        "song.create",
        json!({"title": "Backing", "tempo_bpm": 120, "time_signature": "4/4",
               "click": {"count_in_bars": 1, "bus": 1}}),
    )
    .result["id"]
        .as_str()
        .expect("id")
        .to_string();
    let got = run(&mut e, "song.get", json!({"id": id}));
    assert_eq!(got.result["song"]["click"]["bus"], 1);
    assert_eq!(got.result["song"]["click"]["enabled"], true);

    let upd = run(
        &mut e,
        "song.update",
        json!({"id": id, "fields": {
            "tracks": [{"file": "band.wav", "role": "stem", "gain_db": -3.0, "pan": 0.5, "bus": 0}],
            "markers": [{"name": "Chorus", "at_secs": 30.5, "end_secs": 45.0}],
        }}),
    );
    // The file is not attached yet: saved, but reported.
    assert_eq!(upd.result["issues"][0]["field"], "tracks[0].file");
    let got = run(&mut e, "song.get", json!({"id": id}));
    assert_eq!(got.result["song"]["tracks"][0]["role"], "stem");
    assert_eq!(got.result["song"]["markers"][0]["end_secs"], 45.0);
    assert!(got.result["song"].get("extra").is_none());

    assert!(matches!(
        e.run(
            "song.update",
            &json!({"id": id, "fields": {"tracks": [{"role": "stem"}]}})
        ),
        Err(CommandError::InvalidParams(_))
    ));

    run(
        &mut e,
        "song.update",
        json!({"id": id, "fields": {"click": null}}),
    );
    let got = run(&mut e, "song.get", json!({"id": id}));
    assert!(got.result["song"].get("click").is_none());

    run(&mut e, "edit.undo", Value::Null);
    let got = run(&mut e, "song.get", json!({"id": id}));
    assert_eq!(got.result["song"]["click"]["count_in_bars"], 1);
    run(&mut e, "edit.undo", Value::Null);
    let got = run(&mut e, "song.get", json!({"id": id}));
    assert!(got.result["song"].get("tracks").is_none());
    assert!(got.result["song"].get("markers").is_none());
}

#[test]
fn the_backing_track_switches_parts() {
    let (_d, mut e) = engine();
    let id = new_song(&mut e, "Tracked", "3:00");
    run(
        &mut e,
        "song.update",
        json!({"id": id, "fields": {
            "parts": [{"name": "Verse"}, {"name": "Chorus"}],
            "markers": [{"name": "Verse: 1", "at_secs": 0.0}, {"name": "Chorus", "at_secs": 30.0}, {"name": "Verse: 2", "at_secs": 60.0}],
        }}),
    );
    let sl = run(&mut e, "setlist.create", json!({"name": "T"})).result["id"].clone();
    run(&mut e, "setlist.add_song", json!({"id": sl, "song": id}));
    run(&mut e, "perform.start", json!({"setlist": sl}));
    // At 10 s still the verse: nothing to do.
    let r = run(&mut e, "perform.track_position", json!({"secs": 10.0})).result;
    assert_eq!(r["part"], 0);
    assert_eq!(r["effects"].as_array().map(Vec::len), Some(0));
    // At 31 s the chorus: its presets go out.
    let r = run(&mut e, "perform.track_position", json!({"secs": 31.0})).result;
    assert_eq!(r["part"], 1);
    assert!(
        r["effects"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["type"] == "send_part")
    );
    // Again at 32 s: already there.
    let r = run(&mut e, "perform.track_position", json!({"secs": 32.0})).result;
    assert_eq!(r["effects"].as_array().map(Vec::len), Some(0));
    // "Verse: 2" belongs to the part "Verse".
    let r = run(&mut e, "perform.track_position", json!({"secs": 61.0})).result;
    assert_eq!(r["part"], 0);
    assert!(matches!(
        e.run("perform.track_position", &json!({})),
        Err(CommandError::InvalidParams(_))
    ));
}

#[test]
fn an_ultimate_guitar_playlist_becomes_a_setlist() {
    let (_d, mut e) = engine();
    // One song is already in the library with its link (keeps its id).
    run(
        &mut e,
        "import.ultimate_guitar",
        json!({"links": "https://tabs.ultimate-guitar.com/tab/the-demo-band/harbour-lights-chords-10"}),
    );
    let data = r#"{"store":{"page":{"data":{"playlist":{"name":"Friday Gig","items":[
        {"id":1,"tab":{"song_name":"Harbour Lights","artist_name":"The Demo Band","tab_url":"https://tabs.ultimate-guitar.com/tab/the-demo-band/harbour-lights-chords-10"}},
        {"id":2,"tab":{"song_name":"Night Ferry","artist_name":"Anna Beispiel","tab_url":"https://tabs.ultimate-guitar.com/tab/anna-beispiel/night-ferry-chords-11"}}
    ]}}}}}"#;
    let html = format!(
        "<html><head><title>x</title></head><body><div class=\"js-store\" data-content=\"{}\"></div></body></html>",
        data.replace('&', "&amp;").replace('"', "&quot;")
    );
    let r = run(
        &mut e,
        "import.ultimate_guitar_playlist",
        json!({"html": html, "url": "https://www.ultimate-guitar.com/user/playlist/shared?h=abc"}),
    )
    .result;
    assert_eq!(r["name"], "Friday Gig");
    assert_eq!(r["songs"], 2);
    assert_eq!(r["created"], 1);
    assert_eq!(r["existing"], 1);
    let sl = run(&mut e, "setlist.get", json!({"id": r["setlist"]})).result;
    let titles: Vec<&str> = sl["sets"][0]["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles, ["Harbour Lights", "Night Ferry"]);
    assert!(sl["notes"].as_str().unwrap().contains("playlist/shared"));
    // One undo removes the whole import.
    run(&mut e, "edit.undo", Value::Null);
    assert!(e.run("setlist.get", &json!({"id": r["setlist"]})).is_err());
    // An empty page is an error, not an empty setlist.
    assert!(matches!(
        e.run(
            "import.ultimate_guitar_playlist",
            &json!({"html": "<html></html>"})
        ),
        Err(CommandError::InvalidParams(_))
    ));
}

fn ug_page(data: &str) -> String {
    format!(
        "<!DOCTYPE html><html><head><title>x</title></head><body><div class=\"js-store\" data-content=\"{}\"></div></body></html>",
        data.replace('&', "&amp;").replace('"', "&quot;")
    )
}

#[test]
fn one_import_takes_links_shortcuts_and_pages() {
    let (d, mut e) = engine();
    let tab = "https://tabs.ultimate-guitar.com/tab/the-demo-band/harbour-lights-chords-10";
    // A share message pasted as text: one song, the link kept, its page to load.
    let r = run(
        &mut e,
        "import.text",
        json!({"text": format!("Harbour Lights chords by The Demo Band on Ultimate Guitar\n{tab}")}),
    )
    .result;
    assert_eq!(r["kind"], "links");
    let id = r["first_song"].as_str().unwrap().to_string();
    assert_eq!(r["fetch"][0]["url"], tab);
    let song = run(&mut e, "song.get", json!({"id": id})).result["song"].clone();
    assert_eq!(song["links"][0]["url"], tab);

    // The page fills in what the link cannot say.
    let data = r#"{"store":{"page":{"data":{
        "tab":{"song_name":"Harbour Lights (Live)","artist_name":"The Demo Band","type":"Chords","tonality_name":"Em"},
        "tab_view":{"meta":{"capo":3,"tuning":{"name":"Half Step Down"}}}}}}}"#;
    let r = run(
        &mut e,
        "import.ultimate_guitar_details",
        json!({"id": id, "html": ug_page(data)}),
    )
    .result;
    assert_eq!(r["changed"], true);
    let song = run(&mut e, "song.get", json!({"id": id})).result["song"].clone();
    assert_eq!(song["title"], "Harbour Lights (Live)");
    assert_eq!(song["key"], "Em");
    assert_eq!(song["capo"], 3);
    assert_eq!(song["custom"]["Tuning"], "Half Step Down");
    assert_eq!(song["links"][0]["label"], "Ultimate Guitar (Chords)");

    // With chart: the chart comes too, into the empty song only.
    let with_chart = r#"{"store":{"page":{"data":{
        "tab":{"song_name":"Harbour Lights","artist_name":"The Demo Band","type":"Chords"},
        "tab_view":{"meta":{},"wiki_tab":{"content":"[Verse 1]\r\n[tab][ch]G[/ch]        [ch]D[/ch]\r\nLanterns on the water[/tab]"}}}}}}"#;
    let r = run(
        &mut e,
        "import.ultimate_guitar_details",
        json!({"id": id, "html": ug_page(with_chart), "chart": true}),
    )
    .result;
    assert_eq!(r["chart"], true);
    let chart = run(&mut e, "song.get", json!({"id": id})).result["chart"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(chart.contains("[G]Lanterns [D]on the water"), "{chart}");
    assert!(chart.contains("{title: Harbour Lights (Live)}"), "{chart}");
    let r = run(
        &mut e,
        "import.ultimate_guitar_details",
        json!({"id": id, "html": ug_page(with_chart), "chart": true}),
    )
    .result;
    assert_eq!(r["chart"], false);
    // A title the user typed stays.
    run(
        &mut e,
        "song.update",
        json!({"id": id, "fields": {"title": "Harbour"}}),
    );
    run(
        &mut e,
        "import.ultimate_guitar_details",
        json!({"id": id, "html": ug_page(data)}),
    );
    assert_eq!(
        run(&mut e, "song.get", json!({"id": id})).result["song"]["title"],
        "Harbour"
    );

    // A .webloc for the same tab finds the song instead of adding it again.
    let webloc = d.path().join("Harbour Lights.webloc");
    std::fs::write(
        &webloc,
        format!("<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>URL</key><string>{tab}</string></dict></plist>"),
    )
    .unwrap();
    let r = run(
        &mut e,
        "import.file",
        json!({"path": webloc.display().to_string()}),
    )
    .result;
    assert_eq!(r["existing"][0], id.as_str());
    assert_eq!(e.library().songs().len(), 1);

    // A playlist link: the app loads the page, nothing changes yet.
    let r = run(
        &mut e,
        "import.text",
        json!({"text": "https://www.ultimate-guitar.com/user/playlist/shared?h=abc"}),
    )
    .result;
    assert_eq!(r["kind"], "fetch_playlist");

    // A saved playlist page becomes a setlist.
    let list = r#"{"store":{"page":{"data":{"playlist":{"name":"Friday","items":[
        {"id":2,"tab":{"song_name":"Night Ferry","artist_name":"Anna Beispiel","tab_url":"https://tabs.ultimate-guitar.com/tab/anna-beispiel/night-ferry-chords-11"}}]}}}}}"#;
    let html = d.path().join("Friday.html");
    std::fs::write(&html, ug_page(list)).unwrap();
    let r = run(
        &mut e,
        "import.file",
        json!({"path": html.display().to_string()}),
    )
    .result;
    assert_eq!(r["kind"], "playlist");
    assert_eq!(r["created"], 1);

    // A file nobody can read says what can be read.
    let pdf = d.path().join("x.bin");
    std::fs::write(&pdf, [0u8, 159, 146, 150, 1, 2, 3]).unwrap();
    let err = e
        .run("import.file", &json!({"path": pdf.display().to_string()}))
        .unwrap_err();
    assert!(err.to_string().contains("ChordPro"), "{err}");
}

#[test]
fn links_can_be_edited() {
    let (_d, mut e) = engine();
    let id = run(&mut e, "song.create", json!({"title": "Night Ferry"})).result["id"].clone();
    run(
        &mut e,
        "song.update",
        json!({"id": id, "fields": {"links": [
            {"url": "https://example.org/video", "label": "Video"},
            {"url": "https://example.org/x", "label": null}
        ]}}),
    );
    let song = run(&mut e, "song.get", json!({"id": id})).result["song"].clone();
    assert_eq!(song["links"][0]["label"], "Video");
    assert_eq!(song["links"][1]["url"], "https://example.org/x");
    assert!(song["links"][1].get("label").is_none());
}

#[test]
fn chart_notes_mine_and_the_bands() {
    let (_d, mut e) = engine();
    let chart = "{title: Night Ferry}\n{start_of_verse}\n[G]Water [C]rising\n[D]Ferry [G]leaving\n{end_of_verse}\n";
    let id = run(
        &mut e,
        "song.create",
        json!({"title": "Night Ferry", "chart": chart}),
    )
    .result["id"]
        .clone();
    let rev = e.revision();
    let mine = run(
        &mut e,
        "song.note_add",
        json!({"id": id, "block": 0, "line": 1, "text": "slow down"}),
    )
    .result["note"]
        .clone();
    assert!(e.revision() > rev);
    // A band note set on another device's chart: found by its words.
    run(
        &mut e,
        "song.note_add",
        json!({"id": id, "block": 3, "line": 9, "line_text": "Water rising", "text": "all in", "scope": "band", "author": "Anna"}),
    );
    let song = run(&mut e, "song.get", json!({"id": id})).result["song"].clone();
    let notes = song["chart_notes"].as_array().unwrap();
    assert_eq!(notes[0]["line_text"], "Ferry leaving");
    assert_eq!(notes[0]["scope"], "mine");
    assert_eq!(
        (notes[1]["block"].as_u64(), notes[1]["line"].as_u64()),
        (Some(0), Some(0))
    );
    assert_eq!(notes[1]["author"], "Anna");
    // Change, then remove; undo brings it back.
    run(
        &mut e,
        "song.note_update",
        json!({"id": id, "note": mine, "text": "slower", "scope": "band"}),
    );
    run(&mut e, "song.note_remove", json!({"id": id, "note": mine}));
    let n = |e: &mut Engine| {
        run(e, "song.get", json!({"id": id})).result["song"]["chart_notes"]
            .as_array()
            .map_or(0, Vec::len)
    };
    assert_eq!(n(&mut e), 1);
    run(&mut e, "edit.undo", Value::Null);
    assert_eq!(n(&mut e), 2);
    assert!(
        e.run(
            "song.note_add",
            &json!({"id": id, "block": 0, "text": "  "})
        )
        .is_err()
    );
    assert!(
        e.run(
            "song.note_add",
            &json!({"id": id, "block": 0, "text": "x", "scope": "all"})
        )
        .is_err()
    );
    // Only band notes go to the band.
    run(
        &mut e,
        "song.note_update",
        json!({"id": id, "note": mine, "scope": "mine"}),
    );
    let list = run(&mut e, "setlist.create", json!({"name": "Rehearsal"})).result["id"].clone();
    run(&mut e, "setlist.add_song", json!({"id": list, "song": id}));
    run(&mut e, "perform.start", json!({"setlist": list}));
    let snap = run(&mut e, "perform.snapshot", Value::Null).result;
    let notes = snap["snapshot"]["current"]["notes"].as_array().unwrap();
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0]["text"], "all in");
}

#[test]
fn a_request_is_played_without_changing_the_setlist() {
    let (_d, mut e) = engine();
    let a = run(&mut e, "song.create", json!({"title": "Opener"})).result["id"].clone();
    let b = run(&mut e, "song.create", json!({"title": "Closer"})).result["id"].clone();
    let req = run(&mut e, "song.create", json!({"title": "Request"})).result["id"].clone();
    let list = run(&mut e, "setlist.create", json!({"name": "Gig"})).result["id"].clone();
    run(&mut e, "setlist.add_song", json!({"id": list, "song": a}));
    run(&mut e, "setlist.add_song", json!({"id": list, "song": b}));
    run(&mut e, "perform.start", json!({"setlist": list}));
    // Next: stays on the opener, the request comes up next.
    let r = run(&mut e, "perform.insert", json!({"song": req, "now": false})).result;
    assert_eq!(r["current"]["title"], "Opener");
    assert_eq!(r["next"]["title"], "Request");
    assert_eq!(r["count"], 3);
    // Now: jumps there; Next goes on with the setlist.
    let r = run(&mut e, "perform.insert", json!({"song": req})).result;
    assert_eq!(r["current"]["title"], "Request");
    assert_eq!(r["current"]["extra"], true);
    run(&mut e, "perform.action", json!({"action": "next"}));
    let r = run(&mut e, "perform.action", json!({"action": "next"})).result;
    assert_eq!(r["current"]["title"], "Closer");
    // The setlist is unchanged.
    let sl = run(&mut e, "setlist.get", json!({"id": list})).result;
    assert_eq!(sl["sets"][0]["entries"].as_array().map(Vec::len), Some(2));
    assert!(
        e.run(
            "perform.insert",
            &json!({"song": "00000000-0000-0000-0000-000000000000"})
        )
        .is_err()
    );
}

static FAKE_NOW: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1_795_000_000);
fn fake_now() -> u64 {
    FAKE_NOW.load(std::sync::atomic::Ordering::SeqCst)
}
fn wait(secs: u64) {
    FAKE_NOW.fetch_add(secs, std::sync::atomic::Ordering::SeqCst);
}

#[test]
fn songs_on_stage_long_enough_count_as_played() {
    let (d, mut e) = engine();
    e.set_clock(fake_now);
    let a = run(&mut e, "song.create", json!({"title": "Opener"})).result["id"].clone();
    let b = run(&mut e, "song.create", json!({"title": "Second"})).result["id"].clone();
    let c = run(&mut e, "song.create", json!({"title": "Third"})).result["id"].clone();
    let list = run(&mut e, "setlist.create", json!({"name": "Friday"})).result["id"].clone();
    for s in [&a, &b, &c] {
        run(&mut e, "setlist.add_song", json!({"id": list, "song": s}));
    }
    run(&mut e, "perform.start", json!({"setlist": list}));
    wait(200);
    run(&mut e, "perform.action", json!({"action": "next"})); // Opener played
    wait(5);
    run(&mut e, "perform.action", json!({"action": "next"})); // Second skipped
    wait(40);
    run(&mut e, "perform.stop", Value::Null); // Third played
    let h = run(&mut e, "history.list", Value::Null).result;
    let titles: Vec<&str> = h
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles, ["Third", "Opener"]);
    assert_eq!(h[0]["setlist_name"], "Friday");
    let got = run(&mut e, "song.get", json!({"id": a})).result;
    assert_eq!(got["played"]["count"], 1);
    assert!(got["played"]["last"].as_u64().is_some());
    // The log lives in the library and is read again on open.
    drop(e);
    let lib = gigcraft_store::Library::open(d.path().join("lib")).unwrap();
    assert_eq!(lib.history().len(), 2);
    let only = {
        let mut e = Engine::new(lib);
        run(&mut e, "history.list", json!({"song": a})).result
    };
    assert_eq!(only.as_array().map(Vec::len), Some(1));
}

#[test]
fn a_song_can_be_transposed_for_good_and_shown_simple() {
    let (_d, mut e) = engine();
    let chart = "{title: Night Ferry}\n{key: G}\n{start_of_verse}\n[G]Water [Cadd9]rising, [D/F#]ferry\n{end_of_verse}\n";
    let id = run(
        &mut e,
        "song.create",
        json!({"title": "Night Ferry", "key": "G", "capo": 2, "chart": chart}),
    )
    .result["id"]
        .clone();
    let r = run(&mut e, "song.transpose", json!({"id": id, "semitones": 2})).result;
    assert_eq!(r["key"], "A");
    let got = run(&mut e, "song.get", json!({"id": id})).result;
    assert_eq!(got["song"]["key"], "A");
    assert_eq!(got["song"]["capo"], 2);
    let text = got["chart"].as_str().unwrap();
    assert!(
        text.contains("{key: A}") && text.contains("[A]Water [Dadd9]rising, [E/G#]ferry"),
        "{text}"
    );
    // Simplified for display; the chart itself is unchanged.
    let shown = run(&mut e, "song.chart", json!({"id": id, "simplify": true})).result;
    let seg = &shown["chart"]["blocks"][0]["lines"][0]["segments"];
    assert_eq!(
        (seg[1]["chord"].as_str(), seg[2]["chord"].as_str()),
        (Some("D"), Some("E"))
    );
    // One undo brings the old key back.
    run(&mut e, "edit.undo", Value::Null);
    assert_eq!(
        run(&mut e, "song.get", json!({"id": id})).result["song"]["key"],
        "G"
    );
}

#[test]
fn exit_ends_the_show() {
    let (_d, mut e) = engine();
    let a = run(&mut e, "song.create", json!({"title": "Only"})).result["id"].clone();
    let list = run(&mut e, "setlist.create", json!({"name": "Gig"})).result["id"].clone();
    run(&mut e, "setlist.add_song", json!({"id": list, "song": a}));
    run(&mut e, "perform.start", json!({"setlist": list}));
    let r = run(&mut e, "perform.action", json!({"action": "exit"})).result;
    assert_eq!(r["running"], false);
    assert_eq!(r["effects"][0]["type"], "exit");
    assert!(e.run("perform.action", &json!({"action": "next"})).is_err());
}

#[test]
fn live_songs_carry_their_simple_chords() {
    let chart = gigcraft_chordpro::parse("[Gmaj7]Lan[D/F#]terns [Am7]on [C]the water", 0).chart;
    let simple = crate::perform_cmds::simple_chords(&chart);
    assert_eq!(simple.get("Gmaj7").map(String::as_str), Some("G"));
    assert_eq!(simple.get("D/F#").map(String::as_str), Some("D"));
    assert_eq!(simple.get("Am7").map(String::as_str), Some("Am"));
    // Chords that are already simple are left out.
    assert!(!simple.contains_key("C"));
}

#[test]
fn sharing_songs_without_a_setlist_makes_a_rehearsal() {
    let (_d, mut e) = engine();
    let a = run(&mut e, "song.create", json!({"title": "First"})).result["id"].clone();
    let b = run(&mut e, "song.create", json!({"title": "Second"})).result["id"].clone();
    let r = run(&mut e, "perform.share", json!({"song": a, "name": "Probe"})).result;
    assert_eq!(r["rehearsal"], true);
    assert_eq!(r["name"], "Probe");
    assert_eq!(r["current"]["title"], "First");
    let r = run(&mut e, "perform.share", json!({"song": b})).result;
    assert_eq!(r["current"]["title"], "Second");
    assert_eq!(r["items"].as_array().map(Vec::len), Some(2));
    // The band sees it as a rehearsal.
    let snap = run(&mut e, "perform.snapshot", json!({})).result;
    assert_eq!(snap["snapshot"]["rehearsal"], true);
    assert_eq!(snap["snapshot"]["count"], 2);
    // The leader's edits reach the band at once: chart, key and title.
    run(
        &mut e,
        "song.update",
        json!({"id": b, "fields": {"key": "D", "title": "Second Take"}, "chart": "[D]New line"}),
    );
    let snap = run(&mut e, "perform.snapshot", json!({})).result;
    let cur = &snap["snapshot"]["current"];
    assert_eq!(cur["title"], "Second Take");
    assert_eq!(cur["key"], "D");
    assert_eq!(cur["semitones"], 0);
    assert_eq!(cur["chart_source"], "[D]New line");
    // Kept as a setlist, in the order played.
    let sl = run(&mut e, "setlist.from_show", json!({"name": "Probe 13.12."})).result["id"].clone();
    let got = run(&mut e, "setlist.get", json!({"id": sl})).result;
    let entries = got["sets"][0]["entries"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0]["song"], a);
    // Taking a song out.
    let r = run(&mut e, "perform.remove", json!({"index": 0})).result;
    assert_eq!(r["items"].as_array().map(Vec::len), Some(1));
    assert_eq!(r["current"]["title"], "Second");
}

#[test]
fn text_pdf_and_a_package_another_library_imports() {
    let (d, mut e) = engine();
    let id = new_song(&mut e, "Harbour Lights", "4:05");
    run(
        &mut e,
        "song.update",
        json!({"id": id, "fields": {"notes": "Watch the ending"}, "chart": "{start_of_chorus}\n[G]La [C]la\n{end_of_chorus}"}),
    );
    let src = d.path().join("take.mp3");
    std::fs::write(&src, vec![9u8; 3000]).expect("write");
    run(
        &mut e,
        "song.attach",
        json!({"id": id, "path": src.display().to_string()}),
    );
    let list = run(&mut e, "setlist.create", json!({"name": "Summer Fest"})).result["id"]
        .as_str()
        .expect("id")
        .to_string();
    run(
        &mut e,
        "setlist.add_song",
        json!({"id": list, "song": id, "key": "A"}),
    );

    let text = run(&mut e, "export.song_text", json!({"id": id, "key": "A"})).result;
    assert_eq!(
        text["text"],
        "Harbour Lights\nA · 4:05\n\nChorus\nA  D\nLa la\n"
    );

    let pdf = d.path().join("chart.pdf");
    run(
        &mut e,
        "export.song_pdf",
        json!({"id": id, "path": pdf.display().to_string()}),
    );
    assert!(std::fs::read(&pdf).expect("pdf").starts_with(b"%PDF-1.4"));
    let book = d.path().join("gig.pdf");
    let out = run(
        &mut e,
        "export.setlist_pdf",
        json!({"id": list, "path": book.display().to_string(), "charts": true, "labels": {"total": "Gesamt"}}),
    )
    .result;
    let bytes = std::fs::read(&book).expect("pdf");
    assert_eq!(out["bytes"], bytes.len());
    let s = String::from_utf8_lossy(&bytes);
    assert!(s.contains("(Gesamt: 4:05)"));
    assert_eq!(s.matches("/Type /Page ").count(), 2);

    let pkg = d.path().join("Summer Fest.gigcraft");
    let out = run(
        &mut e,
        "export.package",
        json!({"setlist": list, "path": pkg.display().to_string()}),
    )
    .result;
    assert_eq!(out["songs"], 1);
    assert_eq!(out["setlists"], 1);
    assert_eq!(out["files"], 1);
    assert_eq!(out["name"], "Summer Fest");
    assert!(!d.path().join("Summer Fest.gigcraft.partial").exists());
    assert!(matches!(
        e.run(
            "export.package",
            &json!({"path": pkg.display().to_string()})
        ),
        Err(CommandError::InvalidParams(_))
    ));

    // Another library takes it in one step.
    let (_d2, mut other) = engine();
    let got = run(
        &mut other,
        "import.file",
        json!({"path": pkg.display().to_string()}),
    )
    .result;
    assert_eq!(got["format"], "GigCraftPackage");
    assert_eq!(got["songs_created"], 1);
    assert_eq!(got["setlists"], 1);
    assert_eq!(got["files"], 1);
    let song = run(&mut other, "song.get", json!({"id": id})).result;
    assert_eq!(song["song"]["notes"], "Watch the ending");
    let path = song["attachments"][0]["path"].as_str().expect("path");
    assert_eq!(std::fs::read(path).expect("file"), vec![9u8; 3000]);
    assert_eq!(
        song["chart"],
        "{start_of_chorus}\n[G]La [C]la\n{end_of_chorus}"
    );
    assert_eq!(other.library().setlists()[0].name, "Summer Fest");
    // Again: the same song is updated, not added twice; the same file is kept.
    let again = run(
        &mut other,
        "import.package",
        json!({"path": pkg.display().to_string()}),
    )
    .result;
    assert_eq!(again["songs_created"], 0);
    assert_eq!(again["songs_updated"], 1);
    assert_eq!(other.library().songs().len(), 1);
    // One undo step takes the import back.
    run(&mut other, "edit.undo", Value::Null);
    run(&mut other, "edit.undo", Value::Null);
    assert_eq!(other.library().songs().len(), 0);
}

#[test]
fn transposed_export_of_a_song_without_a_key() {
    let (d, mut e) = engine();
    let id = run(
        &mut e,
        "song.create",
        json!({"title": "No Key", "chart": "[G]La [C]la"}),
    )
    .result["id"]
        .as_str()
        .expect("id")
        .to_string();
    let text = |e: &mut Engine, params: Value| {
        run(e, "export.song_text", params).result["text"]
            .as_str()
            .expect("text")
            .to_string()
    };

    // Up a whole tone: G → A, C → D.
    let up = text(&mut e, json!({"id": id, "transpose": 2}));
    assert!(up.contains("A  D\nLa la\n"), "{up}");
    // Normalised like song.chart: 14 is 2.
    assert_eq!(text(&mut e, json!({"id": id, "transpose": 14})), up);
    // Without it the chart stays as written.
    let plain = text(&mut e, json!({"id": id}));
    assert!(plain.contains("G  C\nLa la\n"), "{plain}");
    assert!(matches!(
        e.run("export.song_text", &json!({"id": id, "transpose": "up"})),
        Err(CommandError::InvalidParams(_))
    ));

    // The PDF takes it too.
    let pdf = d.path().join("no-key.pdf");
    run(
        &mut e,
        "export.song_pdf",
        json!({"id": id, "path": pdf.display().to_string(), "transpose": 2}),
    );
    assert!(std::fs::read(&pdf).expect("pdf").starts_with(b"%PDF-1.4"));

    // A song with a key: `key` wins over `transpose`.
    let keyed = new_song(&mut e, "Keyed", "3:00");
    let in_a = text(&mut e, json!({"id": keyed, "key": "A", "transpose": 5}));
    assert!(in_a.contains("A  D\nLa la\n"), "{in_a}");
}
