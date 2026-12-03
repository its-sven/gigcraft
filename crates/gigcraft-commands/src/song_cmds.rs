use crate::params::Params;
use crate::{CommandError, Engine, Tx};
use gigcraft_model::{ChartNote, MAX_NOTE_CHARS, NoteScope, Song, SongId, Validate};
use serde_json::{Map, Value, json};

pub(crate) fn run(
    e: &mut Engine,
    id: &str,
    p: &Params<'_>,
    tx: &mut Tx,
) -> Result<Value, CommandError> {
    match id {
        "song.list" => {
            let query = p.opt_str("query")?.unwrap_or_default();
            Ok(Value::Array(
                e.lib.search(query).into_iter().map(summary).collect(),
            ))
        }
        "song.get" => {
            let sid: SongId = p.id("id")?;
            let song = find(e, sid)?;
            Ok(json!({
                "song": to_json(song)?,
                "chart": e.lib.chart(sid).unwrap_or_default(),
                "path": e.lib.song_path(sid).map(|pa| pa.display().to_string()),
                "attachments": song.attachments.iter().map(|a| json!({
                    "file": a.file,
                    "label": a.label,
                    "kind": a.kind(),
                    "path": e.lib.attachment_path(sid, &a.file).map(|pa| pa.display().to_string()),
                })).collect::<Vec<_>>(),
                "issues": issues(song),
                "played": {
                    "count": e.lib.play_count(sid).count,
                    "last": e.lib.play_count(sid).last,
                },
            }))
        }
        "song.create" => {
            let title = p.str("title")?;
            let mut fields = p.raw_object()?;
            fields.remove("chart");
            let song = merge(&Song::new(title), &fields)?;
            check(&song)?;
            let chart = p.opt_str("chart")?;
            let out = json!({ "id": song.id.to_string(), "issues": issues(&song) });
            e.put_song(tx, song, Some(chart.unwrap_or_default()))?;
            Ok(out)
        }
        "song.update" => {
            let sid: SongId = p.id("id")?;
            let current = find(e, sid)?.clone();
            let fields = p.opt_object("fields")?.cloned().unwrap_or_default();
            let chart = p.opt_str("chart")?;
            if fields.is_empty() && chart.is_none() {
                return Err(CommandError::InvalidParams(
                    "give `fields` and/or `chart`".into(),
                ));
            }
            let song = merge(&current, &fields)?;
            check(&song)?;
            let out = json!({ "id": sid.to_string(), "issues": issues(&song) });
            e.put_song(tx, song, chart)?;
            Ok(out)
        }
        "song.note_add" => {
            // A note at a line of the chart, kept with the song (mine or the band's).
            let sid: SongId = p.id("id")?;
            let mut song = find(e, sid)?.clone();
            let block = p
                .opt_usize("block")?
                .ok_or_else(|| CommandError::InvalidParams("`block` is missing".into()))?;
            let line = p.opt_usize("line")?.unwrap_or(0);
            let chart = gigcraft_chordpro::parse(e.lib.chart(sid).unwrap_or_default(), 0).chart;
            // Set on another device's chart: find the line with these words here.
            let (block, line) = match p.opt_str("line_text")? {
                Some(words) if !words.trim().is_empty() => {
                    gigcraft_chordpro::find_line(&chart, block, line, words)
                        .unwrap_or((block, line))
                }
                _ => (block, line),
            };
            let text = note_text(p.str("text")?)?;
            let scope = scope(p.opt_str("scope")?)?;
            let mut note = ChartNote::new(block, line, text, scope);
            note.author = p
                .opt_str("author")?
                .unwrap_or_default()
                .trim()
                .chars()
                .take(40)
                .collect();
            // Remember the line's words so the note finds it after edits.
            note.line_text = chart
                .blocks
                .get(block)
                .and_then(|b| b.lines.get(line))
                .map(gigcraft_chordpro::line_words)
                .unwrap_or_default();
            let id = note.id.clone();
            song.chart_notes.push(note);
            e.put_song(tx, song, None)?;
            Ok(json!({ "id": sid.to_string(), "note": id }))
        }
        "song.note_update" => {
            let sid: SongId = p.id("id")?;
            let mut song = find(e, sid)?.clone();
            let nid = p.str("note")?;
            let new_text = p.opt_str("text")?.map(note_text).transpose()?;
            let new_scope = p.opt_str("scope")?.map(|s| scope(Some(s))).transpose()?;
            let note = song
                .chart_notes
                .iter_mut()
                .find(|n| n.id == nid)
                .ok_or_else(|| CommandError::NotFound(format!("no note {nid:?}")))?;
            if let Some(t) = new_text {
                note.text = t;
            }
            if let Some(s) = new_scope {
                note.scope = s;
            }
            e.put_song(tx, song, None)?;
            Ok(json!({ "id": sid.to_string(), "note": nid }))
        }
        "song.note_remove" => {
            let sid: SongId = p.id("id")?;
            let mut song = find(e, sid)?.clone();
            let nid = p.str("note")?;
            let before = song.chart_notes.len();
            song.chart_notes.retain(|n| n.id != nid);
            if song.chart_notes.len() == before {
                return Err(CommandError::NotFound(format!("no note {nid:?}")));
            }
            e.put_song(tx, song, None)?;
            Ok(json!({ "id": sid.to_string(), "note": nid }))
        }
        "song.trash" => {
            let sid: SongId = p.id("id")?;
            find(e, sid)?;
            e.remove_song(tx, sid)?;
            Ok(json!({ "id": sid.to_string() }))
        }
        "song.attach" => {
            let sid: SongId = p.id("id")?;
            let mut song = find(e, sid)?.clone();
            let path = std::path::PathBuf::from(p.str("path")?);
            let file = e.lib.copy_into_song(sid, &path)?;
            let label = p.opt_str("label")?.map(str::to_string);
            song.attachments.push(gigcraft_model::Attachment {
                file: file.clone(),
                label,
            });
            e.put_song(tx, song, None)?;
            Ok(json!({ "id": sid.to_string(), "file": file }))
        }
        "song.detach" => {
            let sid: SongId = p.id("id")?;
            let mut song = find(e, sid)?.clone();
            let file = p.str("file")?;
            let before = song.attachments.len();
            song.attachments.retain(|a| a.file != file);
            if song.attachments.len() == before {
                return Err(CommandError::NotFound(format!("no attachment {file:?}")));
            }
            e.put_song(tx, song, None)?;
            // The file goes to the trash too; undo restores the reference, the file stays in .trash/.
            e.lib.trash_attachment(sid, file)?;
            Ok(json!({ "id": sid.to_string(), "file": file }))
        }
        "song.chart" => {
            let sid: SongId = p.id("id")?;
            find(e, sid)?;
            let semis = p.opt_i64("transpose")?.unwrap_or(0);
            let semis = i8::try_from(semis.rem_euclid(12)).unwrap_or(0);
            let semis = if semis > 6 { semis - 12 } else { semis };
            let mut parsed = gigcraft_chordpro::parse(e.lib.chart(sid).unwrap_or_default(), semis);
            if p.opt_bool("simplify")?.unwrap_or(false) {
                gigcraft_chordpro::simplify_chart(&mut parsed.chart);
            }
            Ok(json!({
                "transpose": semis,
                "chart": serde_json::to_value(&parsed.chart).unwrap_or(Value::Null),
                "warnings": parsed.warnings,
            }))
        }
        "song.transpose" => {
            // For good: every chord and the key move; the chart's text stays
            // as written. Notes keep their lines (the words do not change).
            let sid: SongId = p.id("id")?;
            let mut song = find(e, sid)?.clone();
            let semis = p
                .opt_i64("semitones")?
                .ok_or_else(|| CommandError::InvalidParams("`semitones` is missing".into()))?;
            let semis = i8::try_from(semis.rem_euclid(12)).unwrap_or(0);
            let semis = if semis > 6 { semis - 12 } else { semis };
            if semis == 0 {
                return Ok(json!({ "id": sid.to_string(), "key": song.key }));
            }
            let (chart, chart_key) =
                gigcraft_chordpro::transpose_source(e.lib.chart(sid).unwrap_or_default(), semis);
            song.key = chart_key.or_else(|| {
                song.key
                    .as_deref()
                    .map(|k| gigcraft_chordpro::transpose_chord_name(k, semis, None))
            });
            let key = song.key.clone();
            e.put_song(tx, song, Some(&chart))?;
            Ok(json!({ "id": sid.to_string(), "key": key, "semitones": semis }))
        }
        _ => Err(CommandError::UnknownCommand(id.to_string())),
    }
}

fn note_text(text: &str) -> Result<String, CommandError> {
    let t: String = text
        .chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .collect::<String>()
        .trim()
        .chars()
        .take(MAX_NOTE_CHARS)
        .collect();
    if t.is_empty() {
        return Err(CommandError::InvalidParams("the note is empty".into()));
    }
    Ok(t)
}

fn scope(s: Option<&str>) -> Result<NoteScope, CommandError> {
    match s.unwrap_or("mine") {
        "mine" => Ok(NoteScope::Mine),
        "band" => Ok(NoteScope::Band),
        other => Err(CommandError::InvalidParams(format!(
            "scope {other:?}: use \"mine\" or \"band\""
        ))),
    }
}

fn find(e: &Engine, id: SongId) -> Result<&Song, CommandError> {
    e.lib
        .song(id)
        .ok_or_else(|| CommandError::NotFound(format!("no song with id {id}")))
}

pub(crate) fn summary(s: &Song) -> Value {
    json!({
        "id": s.id.to_string(),
        "title": s.title,
        "artist": s.artist,
        "key": s.key,
        "tempo_bpm": s.tempo_bpm,
        "duration_secs": s.duration_secs,
        "tags": s.tags,
    })
}

fn to_json(song: &Song) -> Result<Value, CommandError> {
    serde_json::to_value(song).map_err(|e| CommandError::Rejected(e.to_string()))
}

fn issues(song: &Song) -> Value {
    Value::Array(
        song.issues()
            .into_iter()
            .map(|i| json!({"field": i.field, "message": i.message}))
            .collect(),
    )
}

fn check(song: &Song) -> Result<(), CommandError> {
    if song.title.trim().is_empty() {
        return Err(CommandError::Rejected("a song needs a title".into()));
    }
    Ok(())
}

/// Apply partial fields to a song. `null` clears a field; `duration` accepts "m:ss".
fn merge(base: &Song, fields: &Map<String, Value>) -> Result<Song, CommandError> {
    let Value::Object(mut obj) = to_json(base)? else {
        return Err(CommandError::Rejected("song is not an object".into()));
    };
    for (k, v) in fields {
        match k.as_str() {
            "id" | "schema" => {
                return Err(CommandError::InvalidParams(format!(
                    "`{k}` cannot be changed"
                )));
            }
            "duration" => {
                let secs = match v {
                    Value::Null => None,
                    Value::String(s) => {
                        Some(gigcraft_model::parse_duration(s).ok_or_else(|| {
                            CommandError::InvalidParams("`duration` must be seconds or m:ss".into())
                        })?)
                    }
                    other => Some(
                        other
                            .as_u64()
                            .and_then(|n| u32::try_from(n).ok())
                            .ok_or_else(|| {
                                CommandError::InvalidParams(
                                    "`duration` must be seconds or m:ss".into(),
                                )
                            })?,
                    ),
                };
                match secs {
                    Some(s) => obj.insert("duration_secs".into(), json!(s)),
                    None => obj.remove("duration_secs"),
                };
            }
            _ if v.is_null() => {
                obj.remove(k);
            }
            _ => {
                obj.insert(k.clone(), v.clone());
            }
        }
    }
    let mut song: Song = serde_json::from_value(Value::Object(obj))
        .map_err(|err| CommandError::InvalidParams(format!("song fields: {err}")))?;
    song.id = base.id;
    song.schema = base.schema;
    Ok(song)
}

impl Params<'_> {
    /// All parameters as an object (for commands that take fields at top level).
    pub(crate) fn raw_object(&self) -> Result<Map<String, Value>, CommandError> {
        let mut m = Map::new();
        for key in [
            "title",
            "artist",
            "key",
            "tempo_bpm",
            "time_signature",
            "duration",
            "capo",
            "tags",
            "notes",
            "parts",
            "links",
            "custom",
            "tracks",
            "click",
            "markers",
            "chart",
        ] {
            if let Some(v) = self.raw(key) {
                m.insert(key.to_string(), v.clone());
            }
        }
        Ok(m)
    }
}
