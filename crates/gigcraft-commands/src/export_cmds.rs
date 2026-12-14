//! Text, PDF and package export, and package import.

use crate::params::Params;
use crate::{CommandError, Engine, Tx};
use gigcraft_formats as fmt;
use gigcraft_model::{Attachment, Entry, Setlist, SetlistId, Song, SongId};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn find_song(e: &Engine, id: SongId) -> Result<&Song, CommandError> {
    e.lib
        .song(id)
        .ok_or_else(|| CommandError::NotFound(format!("no song with id {id}")))
}

fn find_setlist(e: &Engine, id: SetlistId) -> Result<&Setlist, CommandError> {
    e.lib
        .setlist(id)
        .ok_or_else(|| CommandError::NotFound(format!("no setlist with id {id}")))
}

/// A song's chart, moved from the song's key to `key` when both are known,
/// else by `transpose` semitones (a song without a key, or one that cannot be read).
fn chart_in(e: &Engine, song: &Song, key: Option<&str>, transpose: i8) -> gigcraft_chordpro::Chart {
    let semis = song
        .key
        .as_deref()
        .zip(key)
        .and_then(|(from, to)| gigcraft_chordpro::semitones_between(from, to))
        .unwrap_or(transpose);
    gigcraft_chordpro::parse(e.lib.chart(song.id).unwrap_or_default(), semis).chart
}

/// The `transpose` parameter as −5…6 semitones, like `song.chart`.
fn transpose_param(p: &Params<'_>) -> Result<i8, CommandError> {
    let semis = p.opt_i64("transpose")?.unwrap_or(0);
    let semis = i8::try_from(semis.rem_euclid(12)).unwrap_or(0);
    Ok(if semis > 6 { semis - 12 } else { semis })
}

fn rejected(path: &Path) -> impl FnOnce(std::io::Error) -> CommandError + '_ {
    move |err| CommandError::Rejected(format!("{}: {err}", path.display()))
}

/// Write `bytes` to `path` through a temporary file beside it.
fn write_out(path: &Path, bytes: &[u8]) -> Result<(), CommandError> {
    let partial = partial(path);
    std::fs::write(&partial, bytes).map_err(rejected(&partial))?;
    std::fs::rename(&partial, path).map_err(rejected(path))
}

fn partial(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".partial");
    path.with_file_name(name)
}

pub(crate) fn run(
    e: &mut Engine,
    id: &str,
    p: &Params<'_>,
    tx: &mut Tx,
) -> Result<Value, CommandError> {
    match id {
        "export.song_text" => {
            let song = find_song(e, p.id("id")?)?;
            let key = p.opt_str("key")?.filter(|k| !k.trim().is_empty());
            let chart = chart_in(e, song, key, transpose_param(p)?);
            Ok(json!({ "text": fmt::export_song_text(song, &chart, key) }))
        }
        "export.song_pdf" => {
            let path = PathBuf::from(p.str("path")?);
            let song = find_song(e, p.id("id")?)?;
            let key = p.opt_str("key")?.filter(|k| !k.trim().is_empty());
            let chart = chart_in(e, song, key, transpose_param(p)?);
            let pdf = fmt::song_pdf(song, &chart, key);
            write_out(&path, &pdf)?;
            Ok(json!({ "path": path.display().to_string(), "bytes": pdf.len() }))
        }
        "export.setlist_pdf" => {
            let path = PathBuf::from(p.str("path")?);
            let list = find_setlist(e, p.id("id")?)?;
            let labels: fmt::Labels = match p.opt_object("labels")? {
                Some(m) => serde_json::from_value(Value::Object(m.clone()))
                    .map_err(|err| CommandError::InvalidParams(format!("labels: {err}")))?,
                None => fmt::Labels::default(),
            };
            let engine: &Engine = e;
            let chart_of = |sid: SongId, key: Option<&str>| {
                let song = engine.lib.song(sid)?;
                Some(chart_in(engine, song, key, 0))
            };
            let charts = p.opt_bool("charts")?.unwrap_or(false);
            let pdf = fmt::setlist_pdf(
                list,
                |sid| engine.lib.song(sid),
                charts.then_some(&chart_of as &dyn Fn(SongId, Option<&str>) -> _),
                &labels,
            );
            write_out(&path, &pdf)?;
            Ok(json!({ "path": path.display().to_string(), "bytes": pdf.len() }))
        }
        "export.package" => export_package(e, p),
        "import.package" => {
            let path = PathBuf::from(p.str("path")?);
            let bytes = read_package_file(&path)?;
            import_package(e, tx, &bytes)
        }
        _ => Err(CommandError::UnknownCommand(id.to_string())),
    }
}

/// The bytes of a package file, within the size limit.
pub(crate) fn read_package_file(path: &Path) -> Result<Vec<u8>, CommandError> {
    let meta = std::fs::metadata(path).map_err(rejected(path))?;
    if !meta.is_file() || meta.len() > fmt::MAX_PACKAGE_BYTES {
        return Err(CommandError::Rejected(format!(
            "{} is not a file of at most {} MB",
            path.display(),
            fmt::MAX_PACKAGE_BYTES >> 20
        )));
    }
    std::fs::read(path).map_err(rejected(path))
}

/// Songs, setlists (and every song in them) or the whole library as one `.gigcraft` file.
fn export_package(e: &Engine, p: &Params<'_>) -> Result<Value, CommandError> {
    let path = PathBuf::from(p.str("path")?);
    let mut lists: Vec<&Setlist> = Vec::new();
    let mut songs: Vec<SongId> = Vec::new();
    let mut seen = BTreeSet::new();
    let mut add = |id: SongId, songs: &mut Vec<SongId>| {
        if seen.insert(id) {
            songs.push(id);
        }
    };
    if p.opt_bool("all")?.unwrap_or(false) {
        lists = e.lib.setlists();
        for s in e.lib.songs() {
            add(s.id, &mut songs);
        }
    }
    if let Some(id) = p.opt_str("setlist")? {
        let id: SetlistId = id
            .parse()
            .map_err(|_| CommandError::InvalidParams("`setlist` must be an id".into()))?;
        let list = find_setlist(e, id)?;
        if !lists.iter().any(|l| l.id == id) {
            lists.push(list);
        }
    }
    for list in &lists {
        for entry in list.sets.iter().flat_map(|s| &s.entries) {
            if let Entry::Song(en) = entry
                && e.lib.song(en.song).is_some()
            {
                add(en.song, &mut songs);
            }
        }
    }
    match p.raw("songs") {
        None | Some(Value::Null) => {}
        Some(Value::Array(ids)) => {
            for v in ids {
                let id: SongId = v.as_str().and_then(|s| s.parse().ok()).ok_or_else(|| {
                    CommandError::InvalidParams("`songs` must be a list of song ids".into())
                })?;
                find_song(e, id)?;
                add(id, &mut songs);
            }
        }
        Some(_) => {
            return Err(CommandError::InvalidParams(
                "`songs` must be a list of song ids".into(),
            ));
        }
    }
    if songs.is_empty() && lists.is_empty() {
        return Err(CommandError::InvalidParams(
            "nothing to export: give songs, a setlist or all".into(),
        ));
    }
    let name = p
        .opt_str("name")?
        .map(str::to_string)
        .or_else(|| (lists.len() == 1).then(|| lists[0].name.clone()))
        .or_else(|| {
            (songs.len() == 1)
                .then(|| e.lib.song(songs[0]).map(|s| s.title.clone()))
                .flatten()
        })
        .unwrap_or_else(|| e.lib.info().name.clone());
    let partial = partial(&path);
    let file = std::fs::File::create(&partial).map_err(rejected(&partial))?;
    let mut w = fmt::PackageWriter::new(std::io::BufWriter::new(file), &name);
    let mut files = 0usize;
    let mut missing = Vec::new();
    let result = (|| -> std::io::Result<()> {
        for id in &songs {
            let Some(song) = e.lib.song(*id) else {
                continue;
            };
            w.add_song(song, e.lib.chart(*id).unwrap_or_default())?;
            for a in &song.attachments {
                match e.lib.attachment_path(*id, &a.file).map(std::fs::File::open) {
                    Some(Ok(mut f)) => {
                        w.add_file(*id, &a.file, &mut f)?;
                        files += 1;
                    }
                    _ => missing.push(format!("{}: {}", song.title, a.file)),
                }
            }
        }
        for list in &lists {
            w.add_setlist(list)?;
        }
        Ok(())
    })();
    let finished = result.and_then(|()| w.finish()).and_then(|mut out| {
        use std::io::Write;
        out.flush()
    });
    if let Err(err) = finished {
        let _ = std::fs::remove_file(&partial);
        return Err(CommandError::Rejected(format!("{}: {err}", path.display())));
    }
    std::fs::rename(&partial, &path).map_err(rejected(&path))?;
    let bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    Ok(json!({
        "path": path.display().to_string(),
        "name": name,
        "songs": songs.len(),
        "setlists": lists.len(),
        "files": files,
        "missing_files": missing,
        "bytes": bytes,
    }))
}

/// Take a package into the library: songs (same id: updated to the
/// package's version, files of the library's own kept), their files, setlists.
pub(crate) fn import_package(
    e: &mut Engine,
    tx: &mut Tx,
    bytes: &[u8],
) -> Result<Value, CommandError> {
    let mut pkg =
        fmt::PackageReader::open(bytes).map_err(|err| CommandError::Rejected(err.to_string()))?;
    let mut warnings = pkg.warnings.clone();
    let (mut created, mut updated, mut files) = (0, 0, 0);
    let mut first = None;
    let songs = std::mem::take(&mut pkg.songs);
    for ps in songs {
        let mut song = ps.song;
        let exists = e.lib.song(song.id).is_some();
        // Files the package lacks: keep only those the library has.
        let id = song.id;
        let known: BTreeSet<&str> = ps.files.iter().map(String::as_str).collect();
        let old: Vec<Attachment> = e
            .lib
            .song(id)
            .map(|s| s.attachments.clone())
            .unwrap_or_default();
        song.attachments
            .retain(|a| known.contains(a.file.as_str()) || old.iter().any(|o| o.file == a.file));
        for o in old {
            if !song.attachments.iter().any(|a| a.file == o.file) {
                song.attachments.push(o);
            }
        }
        for name in &ps.files {
            if !song.attachments.iter().any(|a| &a.file == name) {
                song.attachments.push(Attachment {
                    file: name.clone(),
                    label: None,
                });
            }
        }
        first.get_or_insert(id);
        let title = song.title.clone();
        e.put_song(tx, song, Some(&ps.chart))?;
        if exists {
            updated += 1
        } else {
            created += 1
        }
        for name in &ps.files {
            match pkg.file(id, name) {
                Ok(data) => match e.lib.write_attachment(id, name, &data) {
                    Ok(_) => files += 1,
                    Err(err) => warnings.push(format!("{title}: {name}: {err}")),
                },
                Err(err) => warnings.push(format!("{title}: {err}")),
            }
        }
    }
    let lists = std::mem::take(&mut pkg.setlists);
    let setlists = lists.len();
    let first_setlist = lists.first().map(|l| l.id.to_string());
    for list in lists {
        e.put_setlist(tx, list)?;
    }
    Ok(json!({
        "format": "GigCraftPackage",
        "name": pkg.name,
        "songs_created": created,
        "songs_updated": updated,
        "setlists": setlists,
        "files": files,
        "first_song": first.map(|id| id.to_string()),
        "first_setlist": first_setlist,
        "warnings": warnings,
    }))
}
