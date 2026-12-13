use super::*;

fn snap(setlist: SetlistId, index: usize, part: usize) -> Snapshot {
    Snapshot {
        setlist,
        setlist_name: "Demo Gig".into(),
        rehearsal: false,
        index,
        count: 5,
        part,
        current: Some(Slot::Song(SongSlot {
            song: format!("00000000-0000-0000-0000-{index:012}")
                .parse()
                .unwrap(),
            title: format!("Song {index}"),
            part_names: vec!["Verse".into(), "Chorus".into()],
            number: index + 1,
            ..Default::default()
        })),
        next: Some(Slot::Break {
            label: "Break".into(),
            minutes: 15,
        }),
    }
}

/// Texts sent to `conn`.
fn sent(out: &[LeaderOut], conn: ConnId) -> Vec<ToFollower> {
    out.iter()
        .filter_map(|o| match o {
            LeaderOut::Send { conn: c, text } if *c == conn => {
                Some(serde_json::from_str(text).unwrap())
            }
            _ => None,
        })
        .collect()
}

fn join(leader: &mut Leader, conn: ConnId, name: &str) -> Vec<LeaderOut> {
    leader.on_text(conn, &Follower::new(name, "Bass").join(), 0)
}

#[test]
fn join_gets_welcome_state_and_roster() {
    let mut l = Leader::new("s1", "Sven");
    let list = SetlistId::default();
    l.set_snapshot(Some(snap(list, 0, 0)));
    let out = join(&mut l, 7, "Anna");
    let msgs = sent(&out, 7);
    assert!(matches!(&msgs[0], ToFollower::Welcome { member: 1, leader, .. } if leader == "Sven"));
    assert!(matches!(&msgs[1], ToFollower::State { snapshot: Some(s), .. } if s.index == 0));
    assert!(matches!(&msgs[2], ToFollower::Roster { members } if members.len() == 1));
    // Once the leader has scrolled, a late joiner gets that too.
    let song = l.snapshot().unwrap().song().unwrap().song;
    l.scroll(
        song,
        Spot {
            block: 1,
            fraction: 0.5,
        },
    );
    let msgs = sent(&join(&mut l, 9, "Ben"), 9);
    assert!(matches!(&msgs[2], ToFollower::Scroll { spot, .. } if spot.block == 1));
    assert!(out.contains(&LeaderOut::Event(LeaderEvent::Joined(Member {
        id: 1,
        name: "Anna".into(),
        instrument: "Bass".into(),
        ready: false
    }))));
}

#[test]
fn other_protocol_is_turned_away() {
    let mut l = Leader::new("s1", "Sven");
    let out = l.on_text(3, r#"{"type":"join","protocol":99,"name":"Future"}"#, 0);
    assert!(matches!(&sent(&out, 3)[0], ToFollower::Bye { .. }));
    assert!(out.contains(&LeaderOut::Close { conn: 3 }));
    assert!(l.members().is_empty());
}

#[test]
fn garbage_is_rejected_not_fatal() {
    let mut l = Leader::new("s1", "Sven");
    let out = l.on_text(3, "not json", 0);
    assert!(matches!(
        &out[0],
        LeaderOut::Event(LeaderEvent::Rejected { conn: 3, .. })
    ));
    // Messages before join are ignored.
    assert!(l.on_text(3, r#"{"type":"cue","text":"hi"}"#, 0).is_empty());
}

#[test]
fn names_are_cleaned() {
    let mut l = Leader::new("s1", "Sven");
    l.on_text(
        1,
        r#"{"type":"join","protocol":1,"name":"  \u0007\n  ","instrument":"Drums"}"#,
        0,
    );
    let long = "x".repeat(100);
    l.on_text(2, &Follower::new(&long, "").join(), 0);
    let m = l.members();
    assert_eq!(m[0].name, "Guest");
    assert_eq!(m[1].name.chars().count(), MAX_NAME_CHARS);
}

#[test]
fn ready_resets_when_the_song_changes_but_not_the_part() {
    let mut l = Leader::new("s1", "Sven");
    let list = SetlistId::default();
    l.set_snapshot(Some(snap(list, 0, 0)));
    join(&mut l, 1, "Anna");
    join(&mut l, 2, "Ben");
    let out = l.on_text(1, r#"{"type":"ready","ready":true}"#, 0);
    assert_eq!(l.ready_count(), 1);
    assert!(matches!(&sent(&out, 2)[0], ToFollower::Roster { members } if members[0].ready));

    // Next part: still ready.
    l.set_snapshot(Some(snap(list, 0, 1)));
    assert_eq!(l.ready_count(), 1);
    // Next song: everyone not ready, roster goes out.
    let out = l.set_snapshot(Some(snap(list, 1, 0)));
    assert_eq!(l.ready_count(), 0);
    let to_ben = sent(&out, 2);
    assert!(matches!(&to_ben[0], ToFollower::State { seq: 3, .. }));
    assert!(matches!(&to_ben[1], ToFollower::Roster { .. }));
    // The same snapshot again sends nothing.
    assert!(l.set_snapshot(Some(snap(list, 1, 0))).is_empty());
}

#[test]
fn cues_reach_everyone_and_history_is_bounded() {
    let mut l = Leader::new("s1", "Sven");
    join(&mut l, 1, "Anna");
    join(&mut l, 2, "Ben");
    let out = l.on_text(1, r#"{"type":"cue","text":"  last chorus  "}"#, 42);
    let cue = Cue {
        from: "Anna".into(),
        text: "last chorus".into(),
        at_ms: 42,
    };
    assert_eq!(sent(&out, 2), vec![ToFollower::Cue(cue.clone())]);
    assert_eq!(sent(&out, 1), vec![ToFollower::Cue(cue)]);
    assert!(l.on_text(1, r#"{"type":"cue","text":"   "}"#, 0).is_empty());
    for i in 0..30 {
        l.cue(&format!("cue {i}"), i);
    }
    assert_eq!(l.cues().len(), CUE_HISTORY);
    assert_eq!(l.cues()[CUE_HISTORY - 1].text, "cue 29");
    // A late joiner gets the history.
    let out = join(&mut l, 3, "Cem");
    assert!(
        matches!(&sent(&out, 3)[0], ToFollower::Welcome { cues, .. } if cues.len() == CUE_HISTORY)
    );
}

#[test]
fn leaving_updates_the_roster() {
    let mut l = Leader::new("s1", "Sven");
    join(&mut l, 1, "Anna");
    join(&mut l, 2, "Ben");
    let out = l.disconnected(1);
    assert!(matches!(&sent(&out, 2)[0], ToFollower::Roster { members } if members.len() == 1));
    assert!(l.disconnected(1).is_empty());
    let out = l.stop("gig over");
    assert!(matches!(&sent(&out, 2)[0], ToFollower::Bye { reason } if reason == "gig over"));
    assert!(out.contains(&LeaderOut::Close { conn: 2 }));
}

#[test]
fn follower_tracks_the_leader() {
    let mut l = Leader::new("s1", "Sven");
    let list = SetlistId::default();
    l.set_snapshot(Some(snap(list, 0, 0)));
    let mut f = Follower::new("Anna", "Bass");
    let mut events = Vec::new();
    for msg in sent(&l.on_text(1, &f.join(), 0), 1) {
        events.extend(f.on_message(msg));
    }
    assert!(f.joined());
    assert_eq!(f.leader(), "Sven");
    assert_eq!(
        events[1],
        FollowerEvent::Moved {
            song_changed: true,
            part_changed: true
        }
    );
    // Ready round trip.
    let text = f.set_ready(true);
    for msg in sent(&l.on_text(1, &text, 0), 1) {
        f.on_message(msg);
    }
    assert!(f.ready());
    assert!(f.roster()[0].ready);
    // Part change only.
    let mut ev = Vec::new();
    for msg in sent(&l.set_snapshot(Some(snap(list, 0, 1))), 1) {
        ev.extend(f.on_message(msg));
    }
    assert_eq!(
        ev,
        vec![FollowerEvent::Moved {
            song_changed: false,
            part_changed: true
        }]
    );
    assert!(f.ready());
    // Song change: not ready any more.
    for msg in sent(&l.set_snapshot(Some(snap(list, 1, 0))), 1) {
        f.on_message(msg);
    }
    assert!(!f.ready());
    assert_eq!(
        f.snapshot()
            .and_then(|s| s.song())
            .map(|s| s.title.as_str()),
        Some("Song 1")
    );
    // Stale state is ignored.
    assert!(
        f.on_message(ToFollower::State {
            seq: 1,
            snapshot: None
        })
        .is_empty()
    );
    // Bye ends it.
    let ev = f.on_message(ToFollower::Bye {
        reason: "gig over".into(),
    });
    assert_eq!(
        ev,
        vec![FollowerEvent::Ended {
            reason: "gig over".into()
        }]
    );
    assert!(!f.joined());
}

#[test]
fn wire_format_is_stable() {
    let text = encode(&ToLeader::Ready { ready: true });
    assert_eq!(text, r#"{"type":"ready","ready":true}"#);
    let msg: ToFollower = serde_json::from_str(
        r#"{"type":"state","seq":3,"snapshot":{"setlist":"00000000-0000-0000-0000-000000000001","setlist_name":"Gig","index":2,"count":9,"part":0,
            "current":{"type":"break","label":"Pause","minutes":10,"future_field":1},"next":null,"also_new":true}}"#,
    )
    .unwrap();
    assert!(matches!(
        msg,
        ToFollower::State {
            seq: 3,
            snapshot: Some(Snapshot {
                current: Some(Slot::Break { minutes: 10, .. }),
                ..
            })
        }
    ));
    let cue: ToFollower =
        serde_json::from_str(r#"{"type":"cue","from":"Ben","text":"stop"}"#).unwrap();
    assert!(matches!(cue, ToFollower::Cue(Cue { at_ms: 0, .. })));
}

#[test]
fn a_spot_is_the_same_place_on_any_screen() {
    // Small screen: blocks at 0, 100, 300; chart 400 high.
    let small = [0.0, 100.0, 300.0];
    let spot = Spot::at(200.0, &small, 400.0);
    assert_eq!(spot.block, 1);
    assert!((spot.fraction - 0.5).abs() < 1e-6);
    // Larger type: the same place is further down.
    let big = [0.0, 150.0, 450.0];
    assert_eq!(spot.offset(&big, 600.0), Some(300.0));
    assert_eq!(Spot::at(-5.0, &small, 400.0), Spot::default());
    assert_eq!(
        Spot {
            block: 9,
            fraction: 0.0
        }
        .offset(&small, 400.0),
        None
    );
}

#[test]
fn followers_see_the_leaders_scrolling_and_the_band_mark() {
    let mut l = Leader::new("s1", "Sven");
    let list = SetlistId::default();
    l.set_snapshot(Some(snap(list, 0, 0)));
    let mut f = Follower::new("Anna", "Bass");
    for o in join(&mut l, 7, "Anna") {
        if let LeaderOut::Send { text, .. } = o {
            f.on_text(&text).unwrap();
        }
    }
    let song = l.snapshot().unwrap().song().unwrap().song;
    // Scrolling: sent once, not again for a tiny move.
    let out = l.scroll(
        song,
        Spot {
            block: 2,
            fraction: 0.3,
        },
    );
    assert_eq!(sent(&out, 7).len(), 1);
    assert!(
        l.scroll(
            song,
            Spot {
                block: 2,
                fraction: 0.31
            }
        )
        .is_empty()
    );
    for o in out {
        if let LeaderOut::Send { text, .. } = o {
            assert_eq!(f.on_text(&text).unwrap(), vec![FollowerEvent::Scrolled]);
        }
    }
    assert_eq!(f.leader_scroll().unwrap().1.block, 2);
    // A follower marks a place: everyone gets it, with who set it.
    let text = f.mark_spot(
        song,
        Spot {
            block: 1,
            fraction: 0.0,
        },
        "from the bridge",
    );
    let out = l.on_text(7, &text, 0);
    let mark = l.mark().unwrap().clone();
    assert_eq!(mark.from, "Anna");
    assert_eq!(mark.text, "from the bridge");
    assert!(out.contains(&LeaderOut::Event(LeaderEvent::Mark(Some(mark.clone())))));
    // A late joiner gets it with the welcome.
    let msgs = sent(&join(&mut l, 8, "Ben"), 8);
    assert!(
        matches!(&msgs[0], ToFollower::Welcome { mark: Some(m), .. } if m.text == "from the bridge")
    );
    // The leader clears it.
    let out = l.set_mark(None);
    assert!(matches!(&sent(&out, 7)[0], ToFollower::Mark { mark: None }));
    assert!(l.mark().is_none());
    // A member's note goes to the leader's app (which keeps it with the song).
    let out = l.on_text(
        7,
        &f.note(song, 1, 2, "guide us through the night", "Bass: stop here"),
        0,
    );
    assert!(out.iter().any(|o| matches!(o, LeaderOut::Event(LeaderEvent::Note { from, text, line: 2, .. }) if from == "Anna" && text == "Bass: stop here")));
    assert!(l.on_text(7, &f.note(song, 1, 2, "", "   "), 0).is_empty());
    // Nonsense is ignored.
    assert!(
        l.scroll(
            song,
            Spot {
                block: 1,
                fraction: f32::NAN
            }
        )
        .is_empty()
    );
}

#[test]
fn the_leader_gives_the_band_cue_buttons() {
    let mut l = Leader::new("s1", "Sven");
    join(&mut l, 7, "Anna");
    let list: Vec<String> = vec![
        " Bridge! ".into(),
        String::new(),
        "Bridge!".into(),
        "Outro".into(),
    ];
    let out = l.set_band_cues(&list);
    let msgs = sent(&out, 7);
    assert!(
        matches!(&msgs[0], ToFollower::BandCues { cues } if cues == &["Bridge!", "Outro"]),
        "cleaned and without duplicates: {msgs:?}"
    );
    // The same list again sends nothing.
    assert!(l.set_band_cues(&list).is_empty());
    // A late joiner gets them in the welcome; the follower keeps them.
    let out = join(&mut l, 8, "Ben");
    let mut f = Follower::new("Ben", "");
    for m in sent(&out, 8) {
        f.on_message(m);
    }
    assert_eq!(f.band_cues(), ["Bridge!", "Outro"]);
    let events = f.on_message(ToFollower::BandCues { cues: Vec::new() });
    assert_eq!(events, vec![FollowerEvent::BandCues]);
    assert!(f.band_cues().is_empty());
    assert_eq!(cue_templates(&vec!["x"; 40]).len(), 1);
    let many: Vec<String> = (0..40).map(|i| format!("Cue {i}")).collect();
    assert_eq!(cue_templates(&many).len(), MAX_CUE_TEMPLATES);
}

#[test]
fn a_member_suggests_a_change_and_the_leader_decides() {
    let mut l = Leader::new("s1", "Sven");
    join(&mut l, 7, "Anna");
    let mut f = Follower::new("Anna", "Bass");
    let song: SongId = "00000000-0000-0000-0000-000000000001".parse().unwrap();
    let base = "{title: Song}\n[G]One\n[C]Two\n";
    let chart = "{title: Song}\n[G]One\n[D]Two, better\n[C]Three\n";
    let out = l.on_text(7, &f.suggest(song, chart, base), 5);
    // Anna hears it arrived; the leader's app gets it.
    let msgs = sent(&out, 7);
    assert!(matches!(
        &msgs[0],
        ToFollower::Suggestion {
            state: SuggestionState::Received,
            ..
        }
    ));
    assert_eq!(f.suggestion(song), Some(None));
    f.on_message(msgs[0].clone());
    assert_eq!(f.suggestion(song), Some(Some(SuggestionState::Received)));
    let s = match out.last() {
        Some(LeaderOut::Event(LeaderEvent::Suggested(s))) => s.clone(),
        other => panic!("{other:?}"),
    };
    assert_eq!((s.from.as_str(), s.chart.as_str()), ("Anna", chart));
    assert_eq!(l.suggestions().len(), 1);
    // A newer one for the same song replaces it.
    let chart2 = chart.replace("Three", "Four");
    let out = l.on_text(7, &f.suggest(song, &chart2, base), 6);
    assert_eq!(l.suggestions().len(), 1);
    assert!(
        matches!(out.last(), Some(LeaderOut::Event(LeaderEvent::Suggested(s))) if s.chart == chart2)
    );
    // Unchanged or empty charts are not suggestions.
    assert!(l.on_text(7, &f.suggest(song, base, base), 0).is_empty());
    assert!(l.on_text(7, &f.suggest(song, "  \n", base), 0).is_empty());
    // The leader takes it; Anna hears so.
    let id = l.suggestions()[0].id;
    let out = l.answer(id, true);
    let msgs = sent(&out, 7);
    let events = f.on_message(msgs[0].clone());
    assert_eq!(
        events,
        vec![FollowerEvent::Suggestion {
            song,
            state: SuggestionState::Accepted
        }]
    );
    assert!(l.suggestions().is_empty());
    assert!(l.answer(id, false).is_empty());
    // Strangers cannot suggest.
    assert!(l.on_text(9, &f.suggest(song, chart, base), 0).is_empty());
}

#[test]
fn diffs_show_what_changed_line_by_line() {
    let old = "a\nb\nc\nd";
    let new = "a\nB\nc\nd\ne";
    let diff = line_diff(old, new);
    let kinds: Vec<(DiffKind, &str)> = diff.iter().map(|d| (d.kind, d.text.as_str())).collect();
    assert_eq!(
        kinds,
        vec![
            (DiffKind::Same, "a"),
            (DiffKind::Removed, "b"),
            (DiffKind::Added, "B"),
            (DiffKind::Same, "c"),
            (DiffKind::Same, "d"),
            (DiffKind::Added, "e"),
        ]
    );
    assert_eq!(diff_counts(&diff), (2, 1));
    assert!(
        line_diff("x\ny", "x\ny")
            .iter()
            .all(|d| d.kind == DiffKind::Same)
    );
    assert_eq!(diff_counts(&line_diff("", "one\ntwo")), (2, 0));
}
