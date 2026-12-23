//! The one command engine of the served library, what each role may run,
//! and keeping server paths out of answers.

use crate::error::ApiError;
use crate::users::Role;
use gigcraft_commands::{CommandError, CommandSpec, Engine, Outcome};
use gigcraft_store::StoreError;
use serde::Serialize;
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

/// Parameter names that name a file or folder on the server.
pub const PATH_PARAMS: [&str; 2] = ["path", "dir"];

/// Commands a member may run on top of a viewer's.
pub const NOTE_COMMANDS: [&str; 3] = ["song.note_add", "song.note_update", "song.note_remove"];

/// Commands that read or write a file or folder given by the client.
#[must_use]
pub fn is_path_command(spec: &CommandSpec) -> bool {
    spec.params.iter().any(|p| PATH_PARAMS.contains(&p.name))
}

/// The spec of a command id.
#[must_use]
pub fn spec(id: &str) -> Option<&'static CommandSpec> {
    gigcraft_commands::specs().iter().find(|s| s.id == id)
}

/// Whether `role` may run the command (path commands aside).
#[must_use]
pub fn may_run(role: Role, spec: &CommandSpec) -> bool {
    match role {
        Role::Leader | Role::Admin => true,
        Role::Member if NOTE_COMMANDS.contains(&spec.id) => true,
        Role::Member | Role::Viewer => viewer_may(spec),
    }
}

fn viewer_may(spec: &CommandSpec) -> bool {
    if spec.mutates {
        return false;
    }
    if spec.id.starts_with("perform.") {
        // Following the show is reading; running it is the leader's.
        return matches!(spec.id, "perform.state" | "perform.snapshot");
    }
    // Reloading drops everyone's undo history.
    !matches!(spec.id, "library.reload")
}

/// Commands `role` may run through `/api/run`.
#[must_use]
pub fn commands_for(role: Role) -> Vec<&'static CommandSpec> {
    gigcraft_commands::specs()
        .iter()
        .filter(|s| !is_path_command(s) && may_run(role, s))
        .collect()
}

/// Where the library stands, for clients that poll.
#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct Status {
    pub revision: u64,
    pub undo: Option<String>,
    pub redo: Option<String>,
}

/// Replaces server folders in text and drops them from answers.
#[derive(Debug, Clone)]
pub struct Scrubber {
    /// Library root spellings (as given and canonical).
    library: Vec<String>,
    library_name: String,
    /// Server temp folder spellings.
    temp: Vec<String>,
}

fn spellings(path: &Path) -> Vec<String> {
    let mut out = vec![path.display().to_string()];
    if let Ok(c) = path.canonicalize() {
        let c = c.display().to_string();
        if !out.contains(&c) {
            out.push(c);
        }
    }
    // Longest first, so a canonical path that extends another is matched whole.
    out.sort_by_key(|s| std::cmp::Reverse(s.len()));
    out.retain(|s| s.len() > 1);
    out
}

impl Scrubber {
    #[must_use]
    pub fn new(library: &Path, library_name: &str, temp: &Path) -> Self {
        Self {
            library: spellings(library),
            library_name: library_name.to_string(),
            temp: spellings(temp),
        }
    }

    /// `text` without server folders: library paths become relative, temp
    /// paths lose their folder.
    #[must_use]
    pub fn text(&self, text: &str) -> String {
        self.text_in(text, None)
    }

    /// Like [`Scrubber::text`], also dropping a request's own temp folder.
    #[must_use]
    pub fn text_in(&self, text: &str, dir: Option<&Path>) -> String {
        let mut out = text.to_string();
        for t in dir
            .map(spellings)
            .unwrap_or_default()
            .iter()
            .chain(&self.temp)
        {
            out = strip_prefix_paths(&out, t, "");
        }
        for l in &self.library {
            out = strip_prefix_paths(&out, l, &self.library_name);
        }
        out
    }

    /// Path-like fields ("path", "root", "dir") anywhere in a result: inside
    /// the library they become relative, elsewhere only the file name stays.
    /// Messages ("message", and all text under "problems", such as files
    /// that could not be loaded) lose server folders as in [`Scrubber::text`].
    pub fn value(&self, v: &mut Value) {
        self.walk(v, false);
    }

    fn walk(&self, v: &mut Value, free_text: bool) {
        match v {
            Value::Object(map) => {
                for (k, item) in map.iter_mut() {
                    match (k.as_str(), item) {
                        ("path" | "root" | "dir", Value::String(s)) => *s = self.path(s),
                        ("message", Value::String(s)) => *s = self.text(s),
                        ("problems", item) => self.walk(item, true),
                        (_, item) => self.walk(item, free_text),
                    }
                }
            }
            Value::Array(items) => items.iter_mut().for_each(|i| self.walk(i, free_text)),
            Value::String(s) if free_text => *s = self.text(s),
            _ => {}
        }
    }

    fn path(&self, s: &str) -> String {
        for l in &self.library {
            if s == l {
                return self.library_name.clone();
            }
            if let Some(rest) = s.strip_prefix(l.as_str())
                && let Some(rel) = rest.strip_prefix(['/', '\\'])
            {
                return rel.to_string();
            }
        }
        let absolute = Path::new(s).is_absolute()
            || s.starts_with(['/', '\\'])
            || s.as_bytes().get(1..3) == Some(b":\\".as_slice());
        if absolute {
            return Path::new(s)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
        }
        s.to_string()
    }
}

/// Replace `prefix/` with nothing (or `prefix` alone with `alone`).
fn strip_prefix_paths(text: &str, prefix: &str, alone: &str) -> String {
    if !text.contains(prefix) {
        return text.to_string();
    }
    let with_sep = format!("{prefix}{}", std::path::MAIN_SEPARATOR);
    text.replace(&with_sep, "").replace(prefix, alone)
}

/// The served library: its engine (one command at a time) and status.
#[derive(Debug)]
pub struct Library {
    engine: Arc<tokio::sync::Mutex<Engine>>,
    status: Arc<RwLock<Status>>,
    /// Signals every finished command (live sessions).
    changes: tokio::sync::watch::Sender<()>,
    name: String,
    root: PathBuf,
    scrub: Scrubber,
}

/// Revision and undo/redo labels of an engine.
pub fn status_of(e: &Engine) -> Status {
    Status {
        revision: e.revision(),
        undo: e.undo_label().map(str::to_string),
        redo: e.redo_label().map(str::to_string),
    }
}

impl Library {
    #[must_use]
    pub fn new(engine: Engine, name: String, root: PathBuf, scrub: Scrubber) -> Self {
        let status = Arc::new(RwLock::new(status_of(&engine)));
        Self {
            engine: Arc::new(tokio::sync::Mutex::new(engine)),
            status,
            changes: tokio::sync::watch::Sender::new(()),
            name,
            root,
            scrub,
        }
    }

    /// The library folder's name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    #[must_use]
    pub fn scrubber(&self) -> &Scrubber {
        &self.scrub
    }

    #[must_use]
    pub fn status(&self) -> Status {
        self.status
            .read()
            .map(|s| s.clone())
            .unwrap_or_else(|p| p.into_inner().clone())
    }

    /// Told after every [`Library::with`].
    pub(crate) fn changes(&self) -> tokio::sync::watch::Receiver<()> {
        self.changes.subscribe()
    }

    /// Run `f` with the engine on a blocking thread (PDFs and packages take a
    /// while), one at a time. The status is updated even when the client
    /// has gone away meanwhile.
    pub async fn with<R, F>(&self, f: F) -> Result<R, ApiError>
    where
        R: Send + 'static,
        F: FnOnce(&mut Engine) -> R + Send + 'static,
    {
        let out = self.peek(f).await;
        self.changes.send_replace(());
        out
    }

    /// Like [`Library::with`] without telling anyone: for reading only.
    pub(crate) async fn peek<R, F>(&self, f: F) -> Result<R, ApiError>
    where
        R: Send + 'static,
        F: FnOnce(&mut Engine) -> R + Send + 'static,
    {
        let mut guard = Arc::clone(&self.engine).lock_owned().await;
        let shared = Arc::clone(&self.status);
        let joined = tokio::task::spawn_blocking(move || {
            let out = f(&mut guard);
            let status = status_of(&guard);
            match shared.write() {
                Ok(mut s) => *s = status,
                Err(p) => *p.into_inner() = status,
            }
            out
        })
        .await;
        joined.map_err(|e| {
            eprintln!("engine task failed: {e}");
            ApiError::storage()
        })
    }

    /// An engine error as the client sees it: no server paths, storage
    /// details only in the log.
    #[must_use]
    pub fn error(&self, err: &CommandError) -> ApiError {
        self.error_in(err, None)
    }

    /// Like [`Library::error`] for a command that used the request's temp folder `dir`.
    #[must_use]
    pub fn error_in(&self, err: &CommandError, dir: Option<&Path>) -> ApiError {
        let text = |m: &str| self.scrub.text_in(m, dir);
        match err {
            CommandError::UnknownCommand(id) => ApiError::unknown_command(id),
            CommandError::InvalidParams(m) => ApiError::invalid_params(text(m)),
            CommandError::NotFound(m) => ApiError::not_found(text(m)),
            CommandError::Rejected(m) => ApiError::rejected(text(m)),
            CommandError::Store(StoreError::Conflict(path)) => {
                eprintln!("conflict: {}", path.display());
                ApiError::conflict(
                    "The library was changed by another device or program. Reload it and try again.",
                )
            }
            CommandError::Store(StoreError::UnknownSong(id)) => {
                ApiError::not_found(format!("no song with id {id}"))
            }
            CommandError::Store(StoreError::UnknownSetlist(id)) => {
                ApiError::not_found(format!("no setlist with id {id}"))
            }
            CommandError::Store(other) => {
                eprintln!("storage error: {other}");
                ApiError::storage()
            }
        }
    }

    /// The JSON answer of `/api/run` for an outcome.
    #[must_use]
    pub fn answer(&self, outcome: Outcome, status: &Status) -> Value {
        let mut result = outcome.result;
        self.scrub.value(&mut result);
        let mut map = Map::new();
        map.insert("result".into(), result);
        map.insert(
            "changes".into(),
            serde_json::to_value(&outcome.changes).unwrap_or(Value::Array(Vec::new())),
        );
        map.insert("revision".into(), Value::from(status.revision));
        map.insert(
            "undo".into(),
            status.undo.clone().map_or(Value::Null, Value::String),
        );
        map.insert(
            "redo".into(),
            status.redo.clone().map_or(Value::Null, Value::String),
        );
        Value::Object(map)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn path_commands_come_from_specs() {
        let ids: Vec<&str> = gigcraft_commands::specs()
            .iter()
            .filter(|s| is_path_command(s))
            .map(|s| s.id)
            .collect();
        for id in [
            "library.backup",
            "library.auto_backup",
            "song.attach",
            "import.file",
            "import.package",
            "export.song_pdf",
            "export.setlist_pdf",
            "export.package",
        ] {
            assert!(ids.contains(&id), "{id}");
        }
        assert!(!ids.contains(&"song.list"));
    }

    #[test]
    fn roles() {
        let s = |id| spec(id).unwrap();
        assert!(may_run(Role::Viewer, s("song.list")));
        assert!(may_run(Role::Viewer, s("perform.snapshot")));
        assert!(!may_run(Role::Viewer, s("perform.start")));
        assert!(!may_run(Role::Viewer, s("song.update")));
        assert!(!may_run(Role::Viewer, s("song.note_add")));
        assert!(!may_run(Role::Viewer, s("library.reload")));
        assert!(may_run(Role::Member, s("song.note_add")));
        assert!(!may_run(Role::Member, s("song.update")));
        assert!(may_run(Role::Leader, s("song.update")));
        assert!(may_run(Role::Leader, s("perform.start")));
        assert!(may_run(Role::Admin, s("edit.undo")));
        assert!(
            commands_for(Role::Admin)
                .iter()
                .all(|c| !is_path_command(c))
        );
    }

    #[test]
    fn scrubbing() {
        let lib = Path::new("/srv/band/Gigs");
        let tmp = Path::new("/tmp/gc-x");
        let s = Scrubber::new(lib, "Gigs", tmp);
        let mut v = json!({
            "root": "/srv/band/Gigs",
            "path": "/srv/band/Gigs/songs/a/song.toml",
            "attachments": [{"path": "/other/place/file.pdf", "file": "file.pdf"}],
            "title": "Path of /srv/band/Gigs stays in titles",
            "songs": [{"path": "songs/a"}],
        });
        s.value(&mut v);
        assert_eq!(v["root"], "Gigs");
        assert_eq!(v["path"], "songs/a/song.toml");
        assert_eq!(v["attachments"][0]["path"], "file.pdf");
        assert_eq!(v["title"], "Path of /srv/band/Gigs stays in titles");
        assert_eq!(v["songs"][0]["path"], "songs/a");
        let sep = std::path::MAIN_SEPARATOR;
        let mut v = json!({
            "problems": [{
                "path": format!("/srv/band/Gigs{sep}songs{sep}a{sep}chart.cho"),
                "message": format!("/srv/band/Gigs{sep}songs{sep}a{sep}chart.cho: not UTF-8"),
                "detail": ["/tmp/gc-x is gone"],
            }],
            "message": "/srv/band/Gigs is busy",
        });
        s.value(&mut v);
        assert_eq!(
            v["problems"][0]["message"],
            format!("songs{sep}a{sep}chart.cho: not UTF-8")
        );
        assert_eq!(v["problems"][0]["detail"][0], " is gone");
        assert_eq!(v["message"], "Gigs is busy");
        assert_eq!(
            s.text(&format!("/tmp/gc-x{sep}up{sep}a.cho: bad")),
            format!("up{sep}a.cho: bad")
        );
        assert_eq!(
            s.text("/srv/band/Gigs is not a library"),
            "Gigs is not a library"
        );
    }
}
