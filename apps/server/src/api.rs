//! The JSON API under `/api`.

use crate::engine::{self, PATH_PARAMS, Status};
use crate::error::{ApiError, ApiResult, no_content, ok_json};
use crate::limits;
use crate::security::{ClientIp, UserSlot};
use crate::sessions::{self, SessionKey};
use crate::users::{self, MAX_PASSWORD_BYTES, Role, SetOutcome, UserError};
use crate::{AppState, lock};
use axum::body::Body;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Extension, FromRequestParts, Path, Query, Request, State};
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use gigcraft_chordpro::{diagram as dg, theory};
use gigcraft_commands::{CommandError, Engine};
use gigcraft_model::{SetlistId, SongId};
use http_body_util::BodyExt;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

/// Largest JSON body.
pub const JSON_LIMIT: usize = 1 << 20;
/// Largest upload.
pub const UPLOAD_LIMIT: u64 = 50 << 20;
/// A body that sends nothing for this long is dropped.
const BODY_IDLE: Duration = Duration::from_secs(30);

type St = State<Arc<AppState>>;

// ---- who is asking --------------------------------------------------------

/// A logged-in user (from the session cookie).
#[derive(Debug, Clone)]
pub struct Auth {
    pub user: String,
    pub role: Role,
    pub key: SessionKey,
}

impl FromRequestParts<Arc<AppState>> for Auth {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        st: &Arc<AppState>,
    ) -> Result<Self, Self::Rejection> {
        st.refresh_users(false).await;
        let token =
            sessions::token_from_headers(&parts.headers).ok_or_else(ApiError::unauthorized)?;
        let (user, key) = lock(&st.sessions)
            .touch(&token, Instant::now())
            .ok_or_else(ApiError::unauthorized)?;
        let found = lock(&st.users).get(&user).map(|u| (u.name.clone(), u.role));
        let Some((name, role)) = found else {
            lock(&st.sessions).remove(&token);
            return Err(ApiError::unauthorized());
        };
        if let Some(slot) = parts.extensions.get::<UserSlot>() {
            slot.set(&name);
        }
        Ok(Self {
            user: name,
            role,
            key,
        })
    }
}

impl Auth {
    fn at_least(&self, role: Role) -> Result<(), ApiError> {
        if self.role >= role {
            Ok(())
        } else {
            Err(ApiError::forbidden(format!(
                "This needs the role {} (you are {}).",
                role.as_str(),
                self.role.as_str()
            )))
        }
    }
}

// ---- bodies ----------------------------------------------------------------

async fn read_json<T: DeserializeOwned>(body: Body) -> Result<T, ApiError> {
    let limited = http_body_util::Limited::new(body, JSON_LIMIT);
    let bytes = match tokio::time::timeout(BODY_IDLE, limited.collect()).await {
        Err(_) => return Err(ApiError::bad_request("The request body took too long.")),
        Ok(Err(e)) => {
            if e.downcast_ref::<http_body_util::LengthLimitError>()
                .is_some()
            {
                return Err(ApiError::too_large(
                    "The request body is larger than 1 MiB.",
                ));
            }
            return Err(ApiError::bad_request("The request body could not be read."));
        }
        Ok(Ok(c)) => c.to_bytes(),
    };
    serde_json::from_slice(&bytes)
        .map_err(|e| ApiError::bad_request(format!("The body is not the JSON expected: {e}")))
}

fn query<T>(q: Result<Query<T>, QueryRejection>) -> Result<T, ApiError> {
    q.map(|Query(v)| v)
        .map_err(|e| ApiError::invalid_params(e.body_text()))
}

/// Command parameters: an object (null means none).
fn params_object(v: Value) -> Result<Map<String, Value>, ApiError> {
    match v {
        Value::Null => Ok(Map::new()),
        Value::Object(m) => Ok(m),
        _ => Err(ApiError::invalid_params("`params` must be a JSON object")),
    }
}

fn has_path_param(params: &Map<String, Value>) -> bool {
    PATH_PARAMS.iter().any(|k| params.contains_key(*k))
}

fn user_error(e: UserError) -> ApiError {
    match e {
        UserError::InvalidName
        | UserError::InvalidRole
        | UserError::WeakPassword
        | UserError::PasswordRequired => ApiError::invalid_params(e.to_string()),
        UserError::NotFound => ApiError::not_found("No such user."),
        UserError::LastAdmin => {
            ApiError::conflict("This is the last admin: make another user admin first.")
        }
        UserError::Io(_) | UserError::Format(_) | UserError::Hash => {
            eprintln!("users: {e}");
            ApiError::storage()
        }
    }
}

fn status_json(s: &Status) -> Value {
    json!({ "revision": s.revision, "undo": s.undo, "redo": s.redo })
}

// ---- session ---------------------------------------------------------------

#[derive(Deserialize)]
struct LoginBody {
    user: String,
    password: String,
}

pub async fn login(
    State(st): St,
    Extension(ip): Extension<ClientIp>,
    Extension(slot): Extension<UserSlot>,
    body: Body,
) -> ApiResult {
    let b: LoginBody = read_json(body).await?;
    st.refresh_users(false).await;
    let keys = limits::login_keys(ip.0, &b.user);
    let now = Instant::now();
    if let Err(secs) = lock(&st.login_limits).begin(&keys, now) {
        return Err(ApiError::rate_limited(secs));
    }
    if b.user.len() > 256 || b.password.len() > MAX_PASSWORD_BYTES {
        return Err(ApiError::login_failed());
    }
    let stored = lock(&st.users)
        .get(&b.user)
        .map(|u| (u.name.clone(), u.role, u.hash.clone()));
    // Unknown names check a dummy hash: same work, same time, same answer.
    let hash = stored
        .as_ref()
        .map_or_else(|| st.dummy_hash.clone(), |u| u.2.clone());
    let ok = st.verify(hash, b.password).await?;
    let Some((name, role, _)) = stored.filter(|_| ok) else {
        return Err(ApiError::login_failed());
    };
    lock(&st.login_limits).succeeded(&keys, now, &keys[0].key);
    let (token, _) = lock(&st.sessions)
        .create(&name, Instant::now())
        .ok_or_else(ApiError::storage)?;
    slot.set(&name);
    let mut res = ok_json(&json!({ "user": name, "role": role.as_str() }));
    let cookie = HeaderValue::from_str(&sessions::set_cookie(&token, st.https()))
        .map_err(|_| ApiError::storage())?;
    res.headers_mut().insert(header::SET_COOKIE, cookie);
    Ok(res)
}

pub async fn logout(
    State(st): St,
    Extension(slot): Extension<UserSlot>,
    headers: HeaderMap,
) -> ApiResult {
    if let Some(token) = sessions::token_from_headers(&headers) {
        let mut s = lock(&st.sessions);
        if let Some(user) = s.peek(&token, Instant::now()) {
            slot.set(&user);
        }
        s.remove(&token);
    }
    let mut res = no_content();
    if let Ok(v) = HeaderValue::from_str(&sessions::clear_cookie(st.https())) {
        res.headers_mut().insert(header::SET_COOKIE, v);
    }
    Ok(res)
}

pub async fn me(State(st): St, auth: Auth) -> ApiResult {
    Ok(ok_json(&json!({
        "user": auth.user,
        "role": auth.role.as_str(),
        "library": st.lib.name(),
        "version": env!("CARGO_PKG_VERSION"),
    })))
}

#[derive(Deserialize)]
struct PasswordBody {
    old: String,
    new: String,
}

pub async fn password(
    State(st): St,
    auth: Auth,
    Extension(ip): Extension<ClientIp>,
    body: Body,
) -> ApiResult {
    let b: PasswordBody = read_json(body).await?;
    users::check_new_password(&b.new).map_err(user_error)?;
    let keys = limits::login_keys(ip.0, &auth.user);
    let now = Instant::now();
    if let Err(secs) = lock(&st.login_limits).begin(&keys, now) {
        return Err(ApiError::rate_limited(secs));
    }
    let hash = lock(&st.users)
        .get(&auth.user)
        .map(|u| u.hash.clone())
        .ok_or_else(ApiError::unauthorized)?;
    if b.old.len() > MAX_PASSWORD_BYTES || !st.verify(hash, b.old).await? {
        return Err(ApiError::forbidden("The current password is wrong."));
    }
    lock(&st.login_limits).succeeded(&keys, now, &keys[0].key);
    let new_hash = st.hash(b.new).await?;
    let user = auth.user.clone();
    st.change_users(move |s| s.set_password(&user, new_hash).map_err(user_error))
        .await?;
    // Other devices log in again; this one stays.
    lock(&st.sessions).remove_user(&auth.user, Some(auth.key));
    Ok(no_content())
}

// ---- commands --------------------------------------------------------------

pub async fn commands(auth: Auth) -> ApiResult {
    let list =
        serde_json::to_value(engine::commands_for(auth.role)).map_err(|_| ApiError::storage())?;
    Ok(ok_json(&list))
}

#[derive(Deserialize)]
struct RunBody {
    id: String,
    #[serde(default)]
    params: Value,
}

enum RunFail {
    Command(CommandError),
    NotYourNote,
}

/// Author of the note a `song.note_update` / `song.note_remove` names.
fn note_author(e: &Engine, params: &Map<String, Value>) -> Option<String> {
    let sid: SongId = params.get("id")?.as_str()?.parse().ok()?;
    let nid = params.get("note")?.as_str()?;
    e.library()
        .song(sid)?
        .chart_notes
        .iter()
        .find(|n| n.id == nid)
        .map(|n| n.author.clone())
}

pub async fn run(State(st): St, auth: Auth, body: Body) -> ApiResult {
    let b: RunBody = read_json(body).await?;
    let mut params = params_object(b.params)?;
    if b.id == "commands.list" {
        // Answered here, as by the apps' automation layer.
        let list = serde_json::to_value(engine::commands_for(auth.role))
            .map_err(|_| ApiError::storage())?;
        let mut answer = status_json(&st.lib.status());
        answer["result"] = list;
        answer["changes"] = json!([]);
        return Ok(ok_json(&answer));
    }
    let spec = engine::spec(&b.id).ok_or_else(|| ApiError::unknown_command(&b.id))?;
    if engine::is_path_command(spec) || has_path_param(&params) {
        return Err(ApiError::not_allowed_here(
            "Commands with server paths cannot run here: use /api/upload or /api/download.",
        ));
    }
    if !engine::may_run(auth.role, spec) {
        return Err(ApiError::forbidden(format!(
            "Your role ({}) cannot run {}.",
            auth.role.as_str(),
            spec.id
        )));
    }
    if spec.id == "song.note_add" {
        // Notes carry who wrote them: a member's always their own name.
        let given = params
            .get("author")
            .and_then(Value::as_str)
            .is_some_and(|a| !a.trim().is_empty());
        if auth.role == Role::Member || !given {
            params.insert("author".into(), Value::String(auth.user.clone()));
        }
    }
    let own_notes_only =
        auth.role == Role::Member && matches!(spec.id, "song.note_update" | "song.note_remove");
    let user = auth.user.clone();
    let id = spec.id;
    let (out, status) = st
        .lib
        .with(move |e| {
            let out = if own_notes_only
                && note_author(e, &params).is_some_and(|a| !a.eq_ignore_ascii_case(&user))
            {
                Err(RunFail::NotYourNote)
            } else {
                e.run(id, &Value::Object(params)).map_err(RunFail::Command)
            };
            (out, engine::status_of(e))
        })
        .await?;
    match out {
        Ok(outcome) => Ok(ok_json(&st.lib.answer(outcome, &status))),
        Err(RunFail::Command(e)) => Err(st.lib.error(&e)),
        Err(RunFail::NotYourNote) => Err(ApiError::forbidden(
            "Members can change and remove only their own notes.",
        )),
    }
}

pub async fn revision(State(st): St, _auth: Auth) -> ApiResult {
    Ok(ok_json(&status_json(&st.lib.status())))
}

// ---- files -----------------------------------------------------------------

/// A downloaded file, deleted (with its folder) once sent; then the
/// download's slot is free again.
struct TempFileStream {
    inner: tokio_util::io::ReaderStream<tokio::fs::File>,
    _dir: tempfile::TempDir,
    _slot: OwnedSemaphorePermit,
}

impl futures_core::Stream for TempFileStream {
    type Item = std::io::Result<axum::body::Bytes>;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        Pin::new(&mut self.get_mut().inner).poll_next(cx)
    }
}

/// A file name safe for `Content-Disposition` (ASCII) and the same in UTF-8.
fn download_names(name: &str, ext: &str) -> (String, String) {
    let clean: String = name
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '/' | '\\' | '"'))
        .take(100)
        .collect();
    let mut ascii: String = clean
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_' | '(' | ')' | ',' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect();
    ascii = ascii
        .trim_matches(|c: char| c == '.' || c == ' ')
        .to_string();
    if ascii.trim_matches('_').is_empty() {
        ascii = "export".into();
    }
    let mut utf8 = clean
        .trim_matches(|c: char| c == '.' || c.is_whitespace())
        .to_string();
    if utf8.is_empty() {
        utf8 = "export".into();
    }
    (format!("{ascii}.{ext}"), format!("{utf8}.{ext}"))
}

fn content_disposition(name: &str, ext: &str) -> Option<HeaderValue> {
    let (ascii, utf8) = download_names(name, ext);
    let encoded = percent_encoding::utf8_percent_encode(&utf8, percent_encoding::NON_ALPHANUMERIC);
    HeaderValue::from_str(&format!(
        "attachment; filename=\"{ascii}\"; filename*=UTF-8''{encoded}"
    ))
    .ok()
}

/// A free download or upload slot, else "busy" (429).
fn transfer_slot(slots: &Arc<Semaphore>, what: &str) -> Result<OwnedSemaphorePermit, ApiError> {
    Arc::clone(slots).try_acquire_owned().map_err(|_| {
        ApiError::busy(format!(
            "The server is busy with other {what}. Try again in a few seconds."
        ))
    })
}

/// What to call a downloaded export.
fn download_name(e: &Engine, id: &str, params: &Map<String, Value>, result: &Value) -> String {
    let lib = e.library();
    let named = match id {
        "export.song_pdf" => params
            .get("id")
            .and_then(Value::as_str)
            .and_then(|s| s.parse::<SongId>().ok())
            .and_then(|sid| lib.song(sid))
            .map(|s| s.title.clone()),
        "export.setlist_pdf" => params
            .get("id")
            .and_then(Value::as_str)
            .and_then(|s| s.parse::<SetlistId>().ok())
            .and_then(|sid| lib.setlist(sid))
            .map(|s| s.name.clone()),
        _ => result
            .get("name")
            .and_then(Value::as_str)
            .map(str::to_string),
    };
    named.unwrap_or_else(|| "export".into())
}

pub async fn download(State(st): St, auth: Auth, body: Body) -> ApiResult {
    let b: RunBody = read_json(body).await?;
    let (content_type, ext) = match b.id.as_str() {
        "export.song_pdf" | "export.setlist_pdf" => ("application/pdf", "pdf"),
        "export.package" => ("application/octet-stream", "gigcraft"),
        _ => {
            return Err(ApiError::invalid_params(
                "Downloads are export.song_pdf, export.setlist_pdf and export.package.",
            ));
        }
    };
    let spec = engine::spec(&b.id).ok_or_else(|| ApiError::unknown_command(&b.id))?;
    if !engine::may_run(auth.role, spec) {
        return Err(ApiError::forbidden("Your role cannot download this."));
    }
    let mut params = params_object(b.params)?;
    if has_path_param(&params) {
        return Err(ApiError::not_allowed_here(
            "Do not send a path: the server picks where the file goes.",
        ));
    }
    let slot = transfer_slot(&st.downloads, "downloads")?;
    let dir = tempfile::Builder::new()
        .prefix("dl-")
        .tempdir_in(st.temp.path())
        .map_err(|e| {
            eprintln!("download temp folder: {e}");
            ApiError::storage()
        })?;
    let file = dir.path().join(format!("export.{ext}"));
    params.insert("path".into(), Value::String(file.display().to_string()));
    let id = spec.id;
    let (out, name) = st
        .lib
        .with(move |e| {
            let out = e.run(id, &Value::Object(params.clone()));
            let name = out
                .as_ref()
                .map(|o| download_name(e, id, &params, &o.result))
                .unwrap_or_default();
            (out, name)
        })
        .await?;
    out.map_err(|e| st.lib.error_in(&e, Some(dir.path())))?;
    let f = tokio::fs::File::open(&file).await.map_err(|e| {
        eprintln!("download: {e}");
        ApiError::storage()
    })?;
    let len = f.metadata().await.map(|m| m.len()).ok();
    let stream = TempFileStream {
        inner: tokio_util::io::ReaderStream::new(f),
        _dir: dir,
        _slot: slot,
    };
    let mut res = Response::new(Body::from_stream(stream));
    let h = res.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    if let Some(cd) = content_disposition(&name, ext) {
        h.insert(header::CONTENT_DISPOSITION, cd);
    }
    if let Some(len) = len {
        h.insert(header::CONTENT_LENGTH, HeaderValue::from(len));
    }
    Ok(res)
}

/// The base name of an uploaded file, safe to create in our own folder:
/// ASCII letters, digits, `-`, `_` and spaces, with its extension.
#[must_use]
pub fn sanitize_upload_name(raw: Option<&str>) -> String {
    let raw = raw.unwrap_or_default();
    let base = raw.rsplit(['/', '\\']).next().unwrap_or_default();
    let (stem, ext) = match base.rsplit_once('.') {
        Some((s, e)) => (s, e),
        None => (base, ""),
    };
    let ext: String = ext
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(10)
        .collect::<String>()
        .to_ascii_lowercase();
    let mut clean = String::new();
    for c in stem.chars() {
        let c = if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ' ') {
            c
        } else {
            '_'
        };
        if !(c == '_' && clean.ends_with('_')) {
            clean.push(c);
        }
        if clean.len() >= 80 {
            break;
        }
    }
    let mut stem = clean
        .trim_matches(|c: char| c == '_' || c == ' ')
        .to_string();
    if stem.is_empty() {
        stem = "upload".into();
    }
    if ext.is_empty() {
        stem
    } else {
        format!("{stem}.{ext}")
    }
}

/// Write the request body to `path`, at most `limit` bytes.
async fn save_body(body: Body, path: &std::path::Path, limit: u64) -> Result<(), ApiError> {
    let storage = |e: std::io::Error| {
        eprintln!("upload: {e}");
        ApiError::storage()
    };
    let mut file = tokio::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .await
        .map_err(storage)?;
    let mut body = body;
    let mut total: u64 = 0;
    loop {
        let frame = match tokio::time::timeout(BODY_IDLE, body.frame()).await {
            Err(_) => return Err(ApiError::bad_request("The upload stalled.")),
            Ok(None) => break,
            Ok(Some(Err(_))) => return Err(ApiError::bad_request("The upload broke off.")),
            Ok(Some(Ok(f))) => f,
        };
        if let Ok(data) = frame.into_data() {
            total = total.saturating_add(data.len() as u64);
            if total > limit {
                return Err(ApiError::too_large("The file is larger than 50 MiB."));
            }
            file.write_all(&data).await.map_err(storage)?;
        }
    }
    file.flush().await.map_err(storage)?;
    Ok(())
}

#[derive(Deserialize)]
pub struct UploadQuery {
    kind: String,
    song: Option<String>,
    label: Option<String>,
}

pub async fn upload(
    State(st): St,
    auth: Auth,
    q: Result<Query<UploadQuery>, QueryRejection>,
    headers: HeaderMap,
    body: Body,
) -> ApiResult {
    auth.at_least(Role::Leader)?;
    let q = query(q)?;
    let id = match q.kind.as_str() {
        "import" => "import.file",
        "package" => "import.package",
        "attach" => "song.attach",
        _ => {
            return Err(ApiError::invalid_params(
                "`kind` must be import, package or attach",
            ));
        }
    };
    let song = match (id, q.song) {
        ("song.attach", None) => {
            return Err(ApiError::invalid_params("attach needs `song`"));
        }
        (_, s) => s,
    };
    let declared = headers
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok());
    if declared.is_some_and(|n| n > UPLOAD_LIMIT) {
        return Err(ApiError::too_large("The file is larger than 50 MiB."));
    }
    let raw_name = headers
        .get("x-file-name")
        .and_then(|v| v.to_str().ok())
        .map(|v| {
            percent_encoding::percent_decode_str(v)
                .decode_utf8_lossy()
                .into_owned()
        });
    let name = sanitize_upload_name(raw_name.as_deref());
    let _slot = transfer_slot(&st.uploads, "uploads")?;
    let dir = tempfile::Builder::new()
        .prefix("up-")
        .tempdir_in(st.temp.path())
        .map_err(|e| {
            eprintln!("upload temp folder: {e}");
            ApiError::storage()
        })?;
    let path: PathBuf = dir.path().join(&name);
    save_body(body, &path, UPLOAD_LIMIT).await?;
    let mut params = Map::new();
    params.insert("path".into(), Value::String(path.display().to_string()));
    if let Some(s) = song {
        params.insert("id".into(), Value::String(s));
    }
    if id == "song.attach"
        && let Some(l) = q.label.filter(|l| !l.trim().is_empty())
    {
        params.insert("label".into(), Value::String(l.chars().take(200).collect()));
    }
    let (out, status) = st
        .lib
        .with(move |e| (e.run(id, &Value::Object(params)), engine::status_of(e)))
        .await?;
    let answer = match out {
        Ok(outcome) => ok_json(&st.lib.answer(outcome, &status)),
        Err(e) => return Err(st.lib.error_in(&e, Some(dir.path()))),
    };
    drop(dir);
    Ok(answer)
}

// ---- chords and reference --------------------------------------------------

#[derive(Deserialize)]
pub struct ChordQuery {
    name: String,
    instrument: Option<String>,
    song: Option<String>,
    tuning: Option<String>,
}

fn song_id(text: &str) -> Result<SongId, ApiError> {
    text.parse()
        .map_err(|_| ApiError::invalid_params("`song` must be a song id (UUID)"))
}

type SongChordInfo = (Option<String>, Option<u8>, Vec<(String, String)>);

pub async fn chord(
    State(st): St,
    _auth: Auth,
    q: Result<Query<ChordQuery>, QueryRejection>,
) -> ApiResult {
    let q = query(q)?;
    let name = q.name.trim().to_string();
    if name.is_empty() || name.chars().count() > 32 {
        return Err(ApiError::invalid_params("`name` must be a chord name"));
    }
    let instrument = match q.instrument.as_deref().map(str::trim) {
        None | Some("") => dg::Instrument::Guitar,
        Some(s) => dg::Instrument::parse(s).ok_or_else(|| {
            ApiError::invalid_params("`instrument` must be guitar, ukulele or piano")
        })?,
    };
    let (song_tuning, capo, defines): SongChordInfo = match q.song.as_deref() {
        Some(s) if !s.is_empty() => {
            let sid = song_id(s)?;
            st.lib
                .with(move |e| {
                    let lib = e.library();
                    lib.song(sid).map(|song| {
                        (
                            song.custom.get("Tuning").cloned(),
                            song.capo,
                            lib.chart(sid).map(dg::chart_defines).unwrap_or_default(),
                        )
                    })
                })
                .await?
                .ok_or_else(|| ApiError::not_found(format!("no song with id {sid}")))?
        }
        _ => (None, None, Vec::new()),
    };
    let tuning = q
        .tuning
        .filter(|t| !t.trim().is_empty())
        .map(|t| t.chars().take(64).collect::<String>())
        .or(song_tuning);
    let asked = name.clone();
    let diagrams = tokio::task::spawn_blocking(move || {
        let t = tuning.as_deref().and_then(dg::guitar_tuning);
        dg::chord_diagrams(&asked, instrument, t.as_deref(), &defines)
    })
    .await
    .map_err(|_| ApiError::storage())?
    .ok_or_else(|| ApiError::not_found(format!("unknown chord {name:?}")))?;
    let mut v = serde_json::to_value(&diagrams).map_err(|_| ApiError::storage())?;
    if let Value::Object(m) = &mut v {
        m.insert("capo".into(), capo.map_or(Value::Null, Value::from));
    }
    Ok(ok_json(&v))
}

#[derive(Deserialize)]
pub struct ChartChordsQuery {
    song: String,
    transpose: Option<i64>,
    simplify: Option<bool>,
}

pub async fn chart_chords(
    State(st): St,
    _auth: Auth,
    q: Result<Query<ChartChordsQuery>, QueryRejection>,
) -> ApiResult {
    let q = query(q)?;
    let sid = song_id(&q.song)?;
    // The same transposition as song.chart: −5…6 semitones.
    let semis = i8::try_from(q.transpose.unwrap_or(0).rem_euclid(12)).unwrap_or(0);
    let semis = if semis > 6 { semis - 12 } else { semis };
    let simplify = q.simplify.unwrap_or(false);
    let chords = st
        .lib
        .with(move |e| {
            let lib = e.library();
            lib.song(sid)?;
            let mut parsed = gigcraft_chordpro::parse(lib.chart(sid).unwrap_or_default(), semis);
            if simplify {
                gigcraft_chordpro::simplify_chart(&mut parsed.chart);
            }
            Some(dg::chart_chords(&parsed.chart))
        })
        .await?
        .ok_or_else(|| ApiError::not_found(format!("no song with id {sid}")))?;
    Ok(ok_json(&json!({ "chords": chords })))
}

#[derive(Deserialize)]
pub struct ReferenceQuery {
    lang: Option<String>,
    q: Option<String>,
}

pub async fn reference(_auth: Auth, q: Result<Query<ReferenceQuery>, QueryRejection>) -> ApiResult {
    let q = query(q)?;
    let lang = theory::Lang::from_code(q.lang.as_deref().unwrap_or("en"));
    let words: String = q.q.unwrap_or_default().chars().take(200).collect();
    let sections = tokio::task::spawn_blocking(move || theory::search(lang, &words))
        .await
        .map_err(|_| ApiError::storage())?;
    let out: Vec<Value> = sections
        .into_iter()
        .map(|s| {
            json!({
                "id": s.id,
                "title": s.title,
                "intro": s.intro,
                "items": s.items.into_iter().map(|it| json!({
                    "id": it.id,
                    "title": it.title,
                    "text": it.text,
                    "table": if it.table.is_empty() { Value::Null } else { json!(it.table) },
                    "keys": if it.keys.is_empty() { Value::Null } else { json!(it.keys) },
                    "visual": it.visual,
                })).collect::<Vec<_>>(),
            })
        })
        .collect();
    Ok(ok_json(&Value::Array(out)))
}

// ---- users -----------------------------------------------------------------

pub async fn users_list(State(st): St, auth: Auth) -> ApiResult {
    auth.at_least(Role::Admin)?;
    st.refresh_users(true).await;
    let list: Vec<Value> = lock(&st.users)
        .list()
        .iter()
        .map(|u| json!({ "name": u.name, "role": u.role.as_str() }))
        .collect();
    Ok(ok_json(&Value::Array(list)))
}

#[derive(Deserialize)]
struct UserBody {
    name: String,
    password: Option<String>,
    role: Option<String>,
}

pub async fn users_set(State(st): St, auth: Auth, body: Body) -> ApiResult {
    auth.at_least(Role::Admin)?;
    let b: UserBody = read_json(body).await?;
    if !users::valid_name(&b.name) {
        return Err(user_error(UserError::InvalidName));
    }
    let role = match b.role.as_deref() {
        Some(r) => Some(Role::parse(r).ok_or_else(|| user_error(UserError::InvalidRole))?),
        None => None,
    };
    let hash = match b.password {
        Some(p) => {
            users::check_new_password(&p).map_err(user_error)?;
            Some(st.hash(p).await?)
        }
        None => None,
    };
    let (outcome, name, role) = st
        .change_users(move |store| {
            let current = store.get(&b.name).map(|u| (u.name.clone(), u.role));
            let role = match (role, &current) {
                (Some(r), _) => r,
                (None, Some((_, r))) => *r,
                (None, None) => {
                    return Err(ApiError::invalid_params("a new user needs a `role`"));
                }
            };
            let name = current.map_or(b.name, |(n, _)| n);
            let outcome = store.set(&name, role, hash).map_err(user_error)?;
            Ok((outcome, name, role))
        })
        .await?;
    let mut status = StatusCode::OK;
    match outcome {
        SetOutcome::Created => status = StatusCode::CREATED,
        SetOutcome::Updated {
            role_changed,
            password_changed,
        } => {
            if role_changed || password_changed {
                // Every request looks the role up again, so the admin's own
                // session can stay; other devices log in again.
                let own = name.eq_ignore_ascii_case(&auth.user);
                let keep = own.then_some(auth.key);
                lock(&st.sessions).remove_user(&name, keep);
            }
        }
    }
    let mut res = ok_json(&json!({ "name": name, "role": role.as_str() }));
    *res.status_mut() = status;
    Ok(res)
}

pub async fn users_remove(
    State(st): St,
    auth: Auth,
    name: Result<Path<String>, PathRejection>,
) -> ApiResult {
    auth.at_least(Role::Admin)?;
    let Path(name) = name.map_err(|e| ApiError::invalid_params(e.body_text()))?;
    let removed = st
        .change_users(move |s| s.remove(&name).map_err(user_error))
        .await?;
    lock(&st.sessions).remove_user(&removed.name, None);
    Ok(no_content())
}

// ---- fallbacks -------------------------------------------------------------

pub async fn fallback(req: Request) -> Response {
    let path = req.uri().path();
    if path == "/api" || path.starts_with("/api/") {
        return ApiError::not_found("No such API endpoint.").into_response();
    }
    let mut res = Response::new(Body::from("Not found\n"));
    *res.status_mut() = StatusCode::NOT_FOUND;
    res.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    res
}

pub async fn method_not_allowed() -> Response {
    ApiError::bad_request("This method is not allowed here.").into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upload_names() {
        assert_eq!(sanitize_upload_name(Some("song.cho")), "song.cho");
        assert_eq!(sanitize_upload_name(Some("../../etc/passwd")), "passwd");
        assert_eq!(
            sanitize_upload_name(Some("C:\\Users\\x\\My Song!.PRO")),
            "My Song.pro"
        );
        assert_eq!(sanitize_upload_name(Some(".htaccess")), "upload.htaccess");
        assert_eq!(sanitize_upload_name(Some("..")), "upload");
        assert_eq!(sanitize_upload_name(None), "upload");
        assert_eq!(sanitize_upload_name(Some("a.tar.gz")), "a_tar.gz");
        let long = format!("{}.txt", "x".repeat(500));
        assert!(sanitize_upload_name(Some(&long)).len() <= 84);
    }

    #[test]
    fn download_file_names() {
        let (a, u) = download_names("Über \"Song\"/\r\n", "pdf");
        assert_eq!(a, "_ber Song.pdf");
        assert_eq!(u, "Über Song.pdf");
        let (a, _) = download_names("", "gigcraft");
        assert_eq!(a, "export.gigcraft");
        assert!(content_disposition("Copper Sky", "pdf").is_some());
    }
}
