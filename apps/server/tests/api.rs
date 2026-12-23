//! The server's API against a demo library in a temp folder.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test"
)]

use axum::Router;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{HeaderMap, Method, Request, StatusCode, header};
use gigcraft_commands::Engine;
use gigcraft_server::users::{self, Role, UserStore};
use gigcraft_server::{Config, PublicUrl, build};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::OnceLock;
use tower::ServiceExt;

const PASSWORD: &str = "a long enough password";

/// One hash for all test users (argon2 takes a moment).
fn test_hash() -> String {
    static HASH: OnceLock<String> = OnceLock::new();
    HASH.get_or_init(|| users::hash_password(PASSWORD).unwrap())
        .clone()
}

struct T {
    dir: tempfile::TempDir,
    app: Router,
    library: PathBuf,
    data: PathBuf,
}

fn library_and_users(users: &[(&str, Role)]) -> (tempfile::TempDir, PathBuf, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let library = dir.path().join("Band Library");
    let lib = gigcraft_store::Library::create(&library, "Band").unwrap();
    let mut engine = Engine::new(lib);
    gigcraft_commands::demo::populate(&mut engine).unwrap();
    drop(engine);
    let data = dir.path().join("data");
    let mut store = UserStore::open(&data).unwrap();
    for (name, role) in users {
        store.set(name, *role, Some(test_hash())).unwrap();
    }
    (dir, library, data)
}

fn setup_with(f: impl FnOnce(&mut Config)) -> T {
    let (dir, library, data) = library_and_users(&[
        ("admin", Role::Admin),
        ("leader", Role::Leader),
        ("member", Role::Member),
        ("viewer", Role::Viewer),
    ]);
    let mut config = Config::new(&library, &data);
    config.rate_per_sec = 100_000.0;
    config.rate_burst = 100_000.0;
    f(&mut config);
    let (app, _state) = build(&config).unwrap();
    T {
        dir,
        app,
        library,
        data,
    }
}

fn setup() -> T {
    setup_with(|_| {})
}

struct Reply {
    status: StatusCode,
    headers: HeaderMap,
    body: Vec<u8>,
}

impl Reply {
    fn json(&self) -> Value {
        serde_json::from_slice(&self.body)
            .unwrap_or_else(|e| panic!("not JSON ({e}): {}", String::from_utf8_lossy(&self.body)))
    }

    fn code(&self) -> String {
        self.json()["error"]["code"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    }

    fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

struct Req {
    method: Method,
    uri: String,
    cookie: Option<String>,
    body: Body,
    headers: Vec<(String, String)>,
    marked: bool,
    ip: [u8; 4],
}

fn req(method: Method, uri: &str) -> Req {
    Req {
        method,
        uri: uri.to_string(),
        cookie: None,
        body: Body::empty(),
        headers: Vec::new(),
        marked: true,
        ip: [127, 0, 0, 1],
    }
}

impl Req {
    fn cookie(mut self, c: &str) -> Self {
        self.cookie = Some(c.to_string());
        self
    }
    fn json(mut self, v: Value) -> Self {
        self.body = Body::from(serde_json::to_vec(&v).unwrap());
        self.headers
            .push(("content-type".into(), "application/json".into()));
        self
    }
    fn bytes(mut self, b: Vec<u8>) -> Self {
        self.body = Body::from(b);
        self
    }
    fn header(mut self, k: &str, v: &str) -> Self {
        self.headers.push((k.to_string(), v.to_string()));
        self
    }
    fn unmarked(mut self) -> Self {
        self.marked = false;
        self
    }
    fn client(mut self, ip: [u8; 4]) -> Self {
        self.ip = ip;
        self
    }

    async fn send(self, app: &Router) -> Reply {
        let res = self.open(app).await;
        let status = res.status();
        let headers = res.headers().clone();
        let body = res.into_body().collect().await.unwrap().to_bytes().to_vec();
        Reply {
            status,
            headers,
            body,
        }
    }

    /// The response with its body not read yet.
    async fn open(self, app: &Router) -> axum::response::Response {
        let mut b = Request::builder()
            .method(self.method.clone())
            .uri(&self.uri)
            .header(header::HOST, "localhost:8099");
        if self.method != Method::GET && self.marked {
            b = b.header("x-gigcraft", "1");
        }
        if let Some(c) = &self.cookie {
            b = b.header(header::COOKIE, c);
        }
        for (k, v) in &self.headers {
            b = b.header(k.as_str(), v.as_str());
        }
        let mut r = b.body(self.body).unwrap();
        r.extensions_mut()
            .insert(ConnectInfo(SocketAddr::from((self.ip, 40000))));
        app.clone().oneshot(r).await.unwrap()
    }
}

async fn login_as(app: &Router, user: &str) -> String {
    let r = req(Method::POST, "/api/login")
        .json(json!({"user": user, "password": PASSWORD}))
        .send(app)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let set = r.headers[header::SET_COOKIE].to_str().unwrap().to_string();
    set.split(';').next().unwrap().to_string()
}

async fn run(app: &Router, cookie: &str, id: &str, params: Value) -> Reply {
    req(Method::POST, "/api/run")
        .cookie(cookie)
        .json(json!({"id": id, "params": params}))
        .send(app)
        .await
}

async fn song_id(app: &Router, cookie: &str, title: &str) -> String {
    let r = run(app, cookie, "song.list", json!({})).await;
    r.json()["result"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["title"] == title)
        .unwrap_or_else(|| panic!("no song {title}"))["id"]
        .as_str()
        .unwrap()
        .to_string()
}

// ---- start -----------------------------------------------------------------

#[test]
fn refuses_to_start_without_an_admin() {
    let (_dir, library, data) = library_and_users(&[("viewer", Role::Viewer)]);
    let err = build(&Config::new(&library, &data)).unwrap_err();
    assert!(err.contains("no open admin"), "{err}");
    assert!(err.contains("gigcraft-server user add"), "{err}");
    // No users file at all.
    let err = build(&Config::new(&library, library.join("nowhere"))).unwrap_err();
    assert!(err.contains("no open admin"), "{err}");
}

#[test]
fn refuses_a_missing_library_and_never_creates_one() {
    let (dir, _library, data) = library_and_users(&[("admin", Role::Admin)]);
    let missing = dir.path().join("missing");
    let err = build(&Config::new(&missing, &data)).unwrap_err();
    assert!(err.contains("does not exist"), "{err}");
    assert!(!missing.exists());
    // A folder that is not a library.
    let plain = dir.path().join("plain");
    std::fs::create_dir(&plain).unwrap();
    assert!(build(&Config::new(&plain, &data)).is_err());
    assert!(!plain.join("gigcraft-library.toml").exists());
}

#[test]
fn public_url_must_be_an_origin() {
    assert!(PublicUrl::parse("https://band.example.org").unwrap().https);
    assert!(PublicUrl::parse("https://band.example.org/sub").is_err());
    assert!(PublicUrl::parse("band.example.org").is_err());
}

// ---- login -----------------------------------------------------------------

#[tokio::test]
async fn login_logout_and_me() {
    let t = setup();
    let r = req(Method::POST, "/api/login")
        .json(json!({"user": "leader", "password": PASSWORD}))
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json(), json!({"user": "leader", "role": "leader"}));
    let set = r.headers[header::SET_COOKIE].to_str().unwrap();
    assert!(set.starts_with("gc_session="), "{set}");
    for flag in ["HttpOnly", "SameSite=Strict", "Path=/"] {
        assert!(set.contains(flag), "{set}");
    }
    assert!(
        !set.contains("Secure"),
        "plain http without public url: {set}"
    );
    let cookie = set.split(';').next().unwrap().to_string();

    let me = req(Method::GET, "/api/me")
        .cookie(&cookie)
        .send(&t.app)
        .await;
    assert_eq!(me.status, StatusCode::OK);
    let me = me.json();
    assert_eq!(me["user"], "leader");
    assert_eq!(me["role"], "leader");
    assert_eq!(me["library"], "Band Library");
    assert!(me["version"].is_string());

    let out = req(Method::POST, "/api/logout")
        .cookie(&cookie)
        .send(&t.app)
        .await;
    assert_eq!(out.status, StatusCode::NO_CONTENT);
    let me = req(Method::GET, "/api/me")
        .cookie(&cookie)
        .send(&t.app)
        .await;
    assert_eq!(me.status, StatusCode::UNAUTHORIZED);
    assert_eq!(me.code(), "unauthorized");
}

#[tokio::test]
async fn wrong_password_and_unknown_user_look_the_same() {
    let t = setup();
    let wrong = req(Method::POST, "/api/login")
        .json(json!({"user": "leader", "password": "not the password"}))
        .send(&t.app)
        .await;
    let unknown = req(Method::POST, "/api/login")
        .json(json!({"user": "nobody", "password": "not the password"}))
        .send(&t.app)
        .await;
    assert_eq!(wrong.status, StatusCode::UNAUTHORIZED);
    assert_eq!(wrong.code(), "login_failed");
    assert_eq!(wrong.body, unknown.body);
    assert_eq!(wrong.status, unknown.status);
    assert!(!wrong.headers.contains_key(header::SET_COOKIE));
    let me = req(Method::GET, "/api/me")
        .cookie(&format!("gc_session={}", "0".repeat(64)))
        .send(&t.app)
        .await;
    assert_eq!(me.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn secure_cookie_and_hsts_behind_https() {
    let t =
        setup_with(|c| c.public_url = Some(PublicUrl::parse("https://band.example.org").unwrap()));
    let r = req(Method::POST, "/api/login")
        .json(json!({"user": "viewer", "password": PASSWORD}))
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert!(
        r.headers[header::SET_COOKIE]
            .to_str()
            .unwrap()
            .contains("; Secure")
    );
    assert_eq!(
        r.headers[header::STRICT_TRANSPORT_SECURITY],
        "max-age=31536000"
    );
    // Without https: no HSTS.
    let t = setup();
    let r = req(Method::GET, "/").send(&t.app).await;
    assert!(!r.headers.contains_key(header::STRICT_TRANSPORT_SECURITY));
}

#[tokio::test]
async fn failed_logins_are_rate_limited() {
    let t = setup();
    for _ in 0..5 {
        let r = req(Method::POST, "/api/login")
            .json(json!({"user": "member", "password": "wrong password!"}))
            .send(&t.app)
            .await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    }
    // Even the right password waits now.
    let r = req(Method::POST, "/api/login")
        .json(json!({"user": "member", "password": PASSWORD}))
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(r.code(), "rate_limited");
    let wait: u64 = r.headers[header::RETRY_AFTER]
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    assert!(wait > 0 && wait <= 15 * 60);
    // The member can still log in from another address: wrong passwords
    // from one address do not lock a user out.
    let r = req(Method::POST, "/api/login")
        .client([10, 1, 1, 1])
        .json(json!({"user": "MEMBER", "password": PASSWORD}))
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    // Another user from the first address is fine too.
    let r = req(Method::POST, "/api/login")
        .json(json!({"user": "viewer", "password": PASSWORD}))
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    // Still blocked: the member from the first address.
    let r = req(Method::POST, "/api/login")
        .json(json!({"user": "member", "password": PASSWORD}))
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn general_rate_limit() {
    let t = setup_with(|c| {
        c.rate_per_sec = 0.5;
        c.rate_burst = 3.0;
    });
    for _ in 0..3 {
        let r = req(Method::GET, "/app.css").send(&t.app).await;
        assert_eq!(r.status, StatusCode::OK);
    }
    let r = req(Method::GET, "/app.css").send(&t.app).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(r.code(), "rate_limited");
    assert!(r.headers.contains_key(header::RETRY_AFTER));
    // Other clients are not affected.
    let r = req(Method::GET, "/app.css")
        .client([10, 9, 9, 9])
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::OK);
}

// ---- cross-site requests ---------------------------------------------------

#[tokio::test]
async fn changes_need_the_gigcraft_header() {
    let t = setup();
    let r = req(Method::POST, "/api/login")
        .unmarked()
        .json(json!({"user": "admin", "password": PASSWORD}))
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert_eq!(r.code(), "forbidden");
    let cookie = login_as(&t.app, "leader").await;
    let r = req(Method::POST, "/api/run")
        .unmarked()
        .cookie(&cookie)
        .json(json!({"id": "song.list"}))
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = req(Method::POST, "/api/run")
        .unmarked()
        .header("x-gigcraft", "0")
        .cookie(&cookie)
        .json(json!({"id": "song.list"}))
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn foreign_origins_are_refused() {
    let t = setup();
    let cookie = login_as(&t.app, "leader").await;
    let r = req(Method::POST, "/api/run")
        .cookie(&cookie)
        .header("origin", "https://evil.example")
        .json(json!({"id": "song.list"}))
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert_eq!(r.code(), "forbidden");
    let r = req(Method::POST, "/api/run")
        .cookie(&cookie)
        .header("origin", "null")
        .json(json!({"id": "song.list"}))
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    // Our own origin (from the Host header) is fine.
    let r = req(Method::POST, "/api/run")
        .cookie(&cookie)
        .header("origin", "http://localhost:8099")
        .json(json!({"id": "song.list"}))
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::OK);

    // With a public URL only that origin counts.
    let t =
        setup_with(|c| c.public_url = Some(PublicUrl::parse("https://band.example.org").unwrap()));
    let r = req(Method::POST, "/api/login")
        .header("origin", "http://localhost:8099")
        .json(json!({"user": "leader", "password": PASSWORD}))
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = req(Method::POST, "/api/login")
        .header("origin", "https://band.example.org")
        .json(json!({"user": "leader", "password": PASSWORD}))
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::OK);
}

// ---- commands and roles ----------------------------------------------------

#[tokio::test]
async fn song_list_runs() {
    let t = setup();
    let cookie = login_as(&t.app, "viewer").await;
    let r = run(&t.app, &cookie, "song.list", json!({})).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let v = r.json();
    assert_eq!(v["result"].as_array().unwrap().len(), 5);
    assert!(v["changes"].as_array().unwrap().is_empty());
    assert!(v["revision"].is_u64());
    assert!(v.get("undo").is_some() && v.get("redo").is_some());
    // Params may be left out.
    let r = req(Method::POST, "/api/run")
        .cookie(&cookie)
        .json(json!({"id": "setlist.list"}))
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let r = run(&t.app, &cookie, "no.such", json!({})).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.code(), "unknown_command");
    let r = run(&t.app, &cookie, "song.list", json!([1])).await;
    assert_eq!(r.code(), "invalid_params");
    // Not logged in.
    let r = run(&t.app, "gc_session=x", "song.list", json!({})).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn viewer_cannot_change_songs() {
    let t = setup();
    let cookie = login_as(&t.app, "viewer").await;
    let id = song_id(&t.app, &cookie, "Copper Sky").await;
    let r = run(
        &t.app,
        &cookie,
        "song.update",
        json!({"id": id, "fields": {"title": "Mine now"}}),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert_eq!(r.code(), "forbidden");
    for (cmd, params) in [
        ("song.note_add", json!({"id": id, "block": 0, "text": "x"})),
        ("perform.start", json!({"setlist": "x"})),
        ("edit.undo", json!({})),
        ("library.reload", json!({})),
    ] {
        let r = run(&t.app, &cookie, cmd, params).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{cmd}");
    }
    let r = run(&t.app, &cookie, "perform.state", json!({})).await;
    assert_eq!(r.status, StatusCode::OK);
    // The command list shows only what a viewer may run.
    let r = req(Method::GET, "/api/commands")
        .cookie(&cookie)
        .send(&t.app)
        .await;
    let ids: Vec<String> = r
        .json()
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["id"].as_str().unwrap().to_string())
        .collect();
    assert!(ids.contains(&"song.list".to_string()));
    assert!(!ids.contains(&"song.update".to_string()));
    assert!(!ids.contains(&"export.song_pdf".to_string()));
    let first = &r.json()[0];
    for k in ["id", "summary", "mutates", "params"] {
        assert!(first.get(k).is_some(), "{k}");
    }
    // Leaders may change songs.
    let leader = login_as(&t.app, "leader").await;
    let r = run(
        &t.app,
        &leader,
        "song.update",
        json!({"id": id, "fields": {"title": "Copper Sky II"}}),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.json()["undo"], "song.update");
    let rev = req(Method::GET, "/api/revision")
        .cookie(&cookie)
        .send(&t.app)
        .await;
    assert_eq!(rev.json()["undo"], "song.update");
    assert!(rev.json()["revision"].as_u64().unwrap() >= 1);
}

#[tokio::test]
async fn member_adds_notes_and_changes_only_their_own() {
    let t = setup();
    let cookie = login_as(&t.app, "member").await;
    let id = song_id(&t.app, &cookie, "Harbour Lights").await;
    let r = run(
        &t.app,
        &cookie,
        "song.note_add",
        json!({"id": id, "block": 0, "line": 0, "text": "Watch the drummer", "scope": "band", "author": "Somebody Else"}),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let note = r.json()["result"]["note"].as_str().unwrap().to_string();
    let song = run(&t.app, &cookie, "song.get", json!({"id": id}))
        .await
        .json();
    let notes = song["result"]["song"]["chart_notes"]
        .as_array()
        .unwrap()
        .clone();
    let mine = notes.iter().find(|n| n["id"] == note.as_str()).unwrap();
    assert_eq!(mine["author"], "member");
    let r = run(
        &t.app,
        &cookie,
        "song.note_update",
        json!({"id": id, "note": note, "text": "Watch the bass"}),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    // A note by someone else (from the demo).
    let other = notes.iter().find(|n| n["id"] != note.as_str()).unwrap();
    let r = run(
        &t.app,
        &cookie,
        "song.note_remove",
        json!({"id": id, "note": other["id"]}),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = run(
        &t.app,
        &cookie,
        "song.note_remove",
        json!({"id": id, "note": note}),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    // Members still cannot edit songs.
    let r = run(&t.app, &cookie, "song.trash", json!({"id": id})).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn path_commands_are_refused() {
    let t = setup();
    let cookie = login_as(&t.app, "admin").await;
    let id = song_id(&t.app, &cookie, "Copper Sky").await;
    let target = t.dir.path().join("out.pdf");
    for (cmd, params) in [
        ("export.song_pdf", json!({"id": id, "path": target})),
        ("library.backup", json!({"dir": t.dir.path()})),
        ("import.file", json!({"path": "/etc/passwd"})),
        ("song.attach", json!({"id": id, "path": "/etc/hosts"})),
        ("import.package", json!({"path": "/tmp/x.gigcraft"})),
        // Path keys are refused on any command.
        ("song.list", json!({"path": "/"})),
    ] {
        let r = run(&t.app, &cookie, cmd, params).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{cmd}");
        assert_eq!(r.code(), "not_allowed_here", "{cmd}");
    }
    assert!(!target.exists());
    let r = req(Method::GET, "/api/commands")
        .cookie(&cookie)
        .send(&t.app)
        .await;
    let text = r.text();
    assert!(!text.contains("\"import.file\""));
    assert!(!text.contains("\"library.backup\""));
}

#[tokio::test]
async fn answers_carry_no_server_paths() {
    let t = setup();
    let cookie = login_as(&t.app, "leader").await;
    let id = song_id(&t.app, &cookie, "Copper Sky").await;
    let root = t.library.display().to_string();
    let canon = t.library.canonicalize().unwrap().display().to_string();
    for (cmd, params) in [
        ("library.info", json!({})),
        ("song.get", json!({"id": id})),
        ("library.reload", json!({})),
    ] {
        let r = run(&t.app, &cookie, cmd, params).await;
        assert_eq!(r.status, StatusCode::OK, "{cmd}");
        let text = r.text();
        assert!(
            !text.contains(&root) && !text.contains(&canon),
            "{cmd}: {text}"
        );
    }
    let info = run(&t.app, &cookie, "library.info", json!({})).await.json();
    assert_eq!(info["result"]["root"], "Band Library");
    let song = run(&t.app, &cookie, "song.get", json!({"id": id}))
        .await
        .json();
    let path = song["result"]["path"].as_str().unwrap();
    assert!(path.starts_with("songs"), "{path}");
}

#[tokio::test]
async fn load_problems_carry_no_server_paths() {
    // A chart that is not UTF-8: the store reports it with its full path.
    let t = setup_with(|c| {
        let songs = c.library.join("songs");
        let song = std::fs::read_dir(&songs)
            .unwrap()
            .map(|e| e.unwrap().path())
            .find(|p| p.join("chart.cho").is_file())
            .unwrap();
        std::fs::write(song.join("chart.cho"), b"{title: X}\n\xff\xfe broken\n").unwrap();
    });
    let paths = [
        t.library.display().to_string(),
        t.library.canonicalize().unwrap().display().to_string(),
        t.dir.path().display().to_string(),
    ];
    let viewer = login_as(&t.app, "viewer").await;
    let leader = login_as(&t.app, "leader").await;
    for (cookie, cmd) in [(&viewer, "library.info"), (&leader, "library.reload")] {
        let r = run(&t.app, cookie, cmd, json!({})).await;
        assert_eq!(r.status, StatusCode::OK, "{cmd}: {}", r.text());
        let text = r.text();
        for p in &paths {
            assert!(!text.contains(p.as_str()), "{cmd}: {text}");
        }
        let problems = r.json()["result"]["problems"].as_array().unwrap().clone();
        assert_eq!(problems.len(), 1, "{cmd}: {text}");
        let message = problems[0]["message"].as_str().unwrap();
        assert!(message.starts_with("songs"), "{cmd}: {message}");
        assert!(message.contains("chart.cho"), "{cmd}: {message}");
        assert!(problems[0]["path"].as_str().unwrap().starts_with("songs"));
    }
}

#[tokio::test]
async fn commands_list_and_import_text() {
    let t = setup();
    let cookie = login_as(&t.app, "leader").await;
    let r = run(&t.app, &cookie, "commands.list", json!({})).await;
    assert_eq!(r.status, StatusCode::OK);
    assert!(r.json()["result"].as_array().unwrap().len() > 20);
    let r = run(
        &t.app,
        &cookie,
        "import.text",
        json!({"text": "{title: Pasted Song}\n[G]Hello [C]there"}),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert!(!r.json()["changes"].as_array().unwrap().is_empty());
}

// ---- chords and reference --------------------------------------------------

#[tokio::test]
async fn chord_diagrams() {
    let t = setup();
    let cookie = login_as(&t.app, "viewer").await;
    let r = req(Method::GET, "/api/chord?name=F&instrument=guitar")
        .cookie(&cookie)
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let v = r.json();
    assert_eq!(v["name"], "F");
    assert_eq!(v["instrument"], "guitar");
    assert_eq!(v["notes"], json!(["F", "A", "C"]));
    assert_eq!(v["strings"].as_array().unwrap().len(), 6);
    assert!(v["capo"].is_null());
    let f = &v["fingerings"][0];
    assert_eq!(f["frets"].as_array().unwrap().len(), 6);
    assert!(f["base_fret"].is_u64());
    assert!(f.get("barre").is_some() && f.get("fingers").is_some());

    // With a song: its capo.
    let id = song_id(&t.app, &cookie, "Copper Sky").await;
    let r = req(Method::GET, &format!("/api/chord?name=Am&song={id}"))
        .cookie(&cookie)
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.json()["capo"], 2);

    let r = req(Method::GET, "/api/chord?name=C&instrument=piano")
        .cookie(&cookie)
        .send(&t.app)
        .await;
    assert!(!r.json()["voicings"].as_array().unwrap().is_empty());
    let r = req(Method::GET, "/api/chord?name=Zz%2399")
        .cookie(&cookie)
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = req(Method::GET, "/api/chord?name=F&instrument=banjo")
        .cookie(&cookie)
        .send(&t.app)
        .await;
    assert_eq!(r.code(), "invalid_params");
    let r = req(Method::GET, "/api/chord?name=F").send(&t.app).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);

    let r = req(
        Method::GET,
        &format!("/api/chart_chords?song={id}&transpose=2"),
    )
    .cookie(&cookie)
    .send(&t.app)
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert!(!r.json()["chords"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn reference_in_german_with_search() {
    let t = setup();
    let cookie = login_as(&t.app, "viewer").await;
    let r = req(Method::GET, "/api/reference?lang=de&q=Quintenzirkel")
        .cookie(&cookie)
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let v = r.json();
    let sections = v.as_array().unwrap();
    assert!(!sections.is_empty());
    let item = &sections[0]["items"][0];
    assert_eq!(item["title"], "Quintenzirkel");
    assert_eq!(item["visual"], "circle_of_fifths");
    assert!(item["table"].is_array());
    for k in ["id", "title", "intro", "items"] {
        assert!(sections[0].get(k).is_some(), "{k}");
    }
    let all = req(Method::GET, "/api/reference?lang=en")
        .cookie(&cookie)
        .send(&t.app)
        .await
        .json();
    assert!(all.as_array().unwrap().len() >= 5);
}

// ---- files -----------------------------------------------------------------

#[tokio::test]
async fn upload_imports_a_chordpro_file() {
    let t = setup();
    let cookie = login_as(&t.app, "leader").await;
    let chart = "{title: Uploaded Tune}\n{artist: The Testers}\n{key: D}\n[D]One [G]two [A]three\n";
    let r = req(Method::POST, "/api/upload?kind=import")
        .cookie(&cookie)
        .header("content-type", "application/octet-stream")
        .header("x-file-name", "..%2F..%2Fuploaded%20tune.cho")
        .bytes(chart.as_bytes().to_vec())
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let v = r.json();
    assert!(!v["changes"].as_array().unwrap().is_empty());
    assert!(v["revision"].is_u64());
    let id = song_id(&t.app, &cookie, "Uploaded Tune").await;
    assert!(!id.is_empty());

    // Attach a file to a song.
    let r = req(
        Method::POST,
        &format!("/api/upload?kind=attach&song={id}&label=Lead%20sheet"),
    )
    .cookie(&cookie)
    .header("x-file-name", "lead sheet.pdf")
    .bytes(b"%PDF-1.4 tiny".to_vec())
    .send(&t.app)
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert!(
        r.json()["result"]["file"]
            .as_str()
            .unwrap()
            .ends_with(".pdf")
    );

    // Viewers and members cannot upload.
    let viewer = login_as(&t.app, "viewer").await;
    let r = req(Method::POST, "/api/upload?kind=import")
        .cookie(&viewer)
        .bytes(chart.as_bytes().to_vec())
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);

    // Too large.
    let r = req(Method::POST, "/api/upload?kind=import")
        .cookie(&cookie)
        .header("content-length", &(51u64 << 20).to_string())
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(r.code(), "too_large");

    // Bad kind.
    let r = req(Method::POST, "/api/upload?kind=shell")
        .cookie(&cookie)
        .bytes(b"x".to_vec())
        .send(&t.app)
        .await;
    assert_eq!(r.code(), "invalid_params");

    // A file it cannot read: the error names no server folder.
    let r = req(Method::POST, "/api/upload?kind=package")
        .cookie(&cookie)
        .header("x-file-name", "broken.gigcraft")
        .bytes(b"not a zip".to_vec())
        .send(&t.app)
        .await;
    assert!(r.status.is_client_error(), "{}", r.text());
    let text = r.text();
    assert!(
        !text.contains(&std::env::temp_dir().display().to_string()),
        "{text}"
    );
    assert!(!text.contains("gigcraft-server-"), "{text}");
}

#[tokio::test]
async fn download_song_pdf_and_package() {
    let t = setup();
    let cookie = login_as(&t.app, "viewer").await;
    let id = song_id(&t.app, &cookie, "Copper Sky").await;
    let r = req(Method::POST, "/api/download")
        .cookie(&cookie)
        .json(json!({"id": "export.song_pdf", "params": {"id": id}}))
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert!(r.body.starts_with(b"%PDF"));
    assert_eq!(r.headers[header::CONTENT_TYPE], "application/pdf");
    let cd = r.headers[header::CONTENT_DISPOSITION].to_str().unwrap();
    assert!(
        cd.starts_with("attachment; filename=\"Copper Sky.pdf\""),
        "{cd}"
    );
    assert_eq!(r.headers[header::CACHE_CONTROL], "no-store");

    let r = req(Method::POST, "/api/download")
        .cookie(&cookie)
        .json(json!({"id": "export.package", "params": {"all": true}}))
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert!(r.body.starts_with(b"PK"));
    assert_eq!(r.headers[header::CONTENT_TYPE], "application/octet-stream");

    // No path from the client, and only exports.
    let r = req(Method::POST, "/api/download")
        .cookie(&cookie)
        .json(json!({"id": "export.song_pdf", "params": {"id": id, "path": "/tmp/x.pdf"}}))
        .send(&t.app)
        .await;
    assert_eq!(r.code(), "not_allowed_here");
    let r = req(Method::POST, "/api/download")
        .cookie(&cookie)
        .json(json!({"id": "library.backup", "params": {}}))
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    let r = req(Method::POST, "/api/download")
        .cookie(&cookie)
        .json(json!({"id": "export.song_pdf", "params": {"id": "00000000-0000-4000-8000-000000000000"}}))
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn only_two_downloads_at_once() {
    let t = setup();
    let cookie = login_as(&t.app, "viewer").await;
    let id = song_id(&t.app, &cookie, "Copper Sky").await;
    let download = || {
        req(Method::POST, "/api/download")
            .cookie(&cookie)
            .json(json!({"id": "export.song_pdf", "params": {"id": id}}))
    };
    // Two downloads that have not been read yet hold both slots.
    let first = download().open(&t.app).await;
    let second = download().open(&t.app).await;
    assert_eq!(first.status(), StatusCode::OK);
    assert_eq!(second.status(), StatusCode::OK);
    let r = download().send(&t.app).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(r.code(), "rate_limited");
    assert!(r.headers.contains_key(header::RETRY_AFTER));
    // Once one is sent, the next may start.
    let body = first.into_body().collect().await.unwrap().to_bytes();
    assert!(body.starts_with(b"%PDF"));
    let r = download().send(&t.app).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    drop(second);
    let r = download().send(&t.app).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
}

// ---- users -----------------------------------------------------------------

#[tokio::test]
async fn users_are_for_admins_only() {
    let t = setup();
    let leader = login_as(&t.app, "leader").await;
    let r = req(Method::GET, "/api/users")
        .cookie(&leader)
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = req(Method::POST, "/api/users")
        .cookie(&leader)
        .json(json!({"name": "eve", "password": PASSWORD, "role": "admin"}))
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = req(Method::DELETE, "/api/users/viewer")
        .cookie(&leader)
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);

    let admin = login_as(&t.app, "admin").await;
    let r = req(Method::GET, "/api/users")
        .cookie(&admin)
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json().as_array().unwrap().len(), 4);
    assert!(r.json()[0].get("hash").is_none());

    let r = req(Method::POST, "/api/users")
        .cookie(&admin)
        .json(json!({"name": "dora", "password": PASSWORD, "role": "member"}))
        .send(&t.app)
        .await;
    assert!(r.status.is_success(), "{}", r.text());
    let dora = login_as(&t.app, "dora").await;
    let me = req(Method::GET, "/api/me").cookie(&dora).send(&t.app).await;
    assert_eq!(me.json()["role"], "member");

    // Bad input.
    for body in [
        json!({"name": "x y", "password": PASSWORD, "role": "member"}),
        json!({"name": "fred", "password": "short", "role": "member"}),
        json!({"name": "fred", "password": PASSWORD, "role": "root"}),
        json!({"name": "fred", "role": "member"}),
    ] {
        let r = req(Method::POST, "/api/users")
            .cookie(&admin)
            .json(body.clone())
            .send(&t.app)
            .await;
        assert_eq!(r.code(), "invalid_params", "{body}");
    }

    // A role change ends the user's sessions.
    let r = req(Method::POST, "/api/users")
        .cookie(&admin)
        .json(json!({"name": "dora", "role": "viewer"}))
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let me = req(Method::GET, "/api/me").cookie(&dora).send(&t.app).await;
    assert_eq!(me.status, StatusCode::UNAUTHORIZED);

    // Removing a user ends their sessions.
    let dora = login_as(&t.app, "dora").await;
    let r = req(Method::DELETE, "/api/users/dora")
        .cookie(&admin)
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let me = req(Method::GET, "/api/me").cookie(&dora).send(&t.app).await;
    assert_eq!(me.status, StatusCode::UNAUTHORIZED);
    let r = req(Method::DELETE, "/api/users/dora")
        .cookie(&admin)
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    // Written to disk.
    let store = UserStore::open(&t.data).unwrap();
    assert!(store.get("dora").is_none());
}

#[tokio::test]
async fn the_last_admin_stays() {
    let t = setup();
    let admin = login_as(&t.app, "admin").await;
    let r = req(Method::DELETE, "/api/users/admin")
        .cookie(&admin)
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(r.code(), "conflict");
    let r = req(Method::POST, "/api/users")
        .cookie(&admin)
        .json(json!({"name": "admin", "role": "leader"}))
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    // With a second admin the first may go.
    let r = req(Method::POST, "/api/users")
        .cookie(&admin)
        .json(json!({"name": "leader", "role": "admin"}))
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let r = req(Method::DELETE, "/api/users/admin")
        .cookie(&admin)
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn own_role_change_keeps_this_session() {
    let t = setup();
    let admin = login_as(&t.app, "admin").await;
    let elsewhere = login_as(&t.app, "admin").await;
    let r = req(Method::POST, "/api/users")
        .cookie(&admin)
        .json(json!({"name": "leader", "role": "admin"}))
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let r = req(Method::POST, "/api/users")
        .cookie(&admin)
        .json(json!({"name": "Admin", "role": "leader"}))
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    // This session stays, with the new role; other devices log in again.
    let me = req(Method::GET, "/api/me")
        .cookie(&admin)
        .send(&t.app)
        .await;
    assert_eq!(me.status, StatusCode::OK);
    assert_eq!(me.json()["role"], "leader");
    let r = req(Method::GET, "/api/users")
        .cookie(&admin)
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let me = req(Method::GET, "/api/me")
        .cookie(&elsewhere)
        .send(&t.app)
        .await;
    assert_eq!(me.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn bad_user_names_in_the_path_get_json() {
    let t = setup();
    let admin = login_as(&t.app, "admin").await;
    let r = req(Method::DELETE, "/api/users/%FF%FE")
        .cookie(&admin)
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert_eq!(r.code(), "invalid_params");
    assert_eq!(r.headers[header::CONTENT_TYPE], "application/json");
}

#[tokio::test]
async fn changes_by_the_command_line_are_picked_up() {
    let t = setup();
    let admin = login_as(&t.app, "admin").await;
    let viewer = login_as(&t.app, "viewer").await;
    // As `gigcraft-server user remove viewer` and `user add` would.
    let mut store = UserStore::open(&t.data).unwrap();
    store.remove("viewer").unwrap();
    store.set("sam", Role::Member, Some(test_hash())).unwrap();
    let r = req(Method::GET, "/api/users")
        .cookie(&admin)
        .send(&t.app)
        .await;
    let names: Vec<String> = r
        .json()
        .as_array()
        .unwrap()
        .iter()
        .map(|u| u["name"].as_str().unwrap().to_string())
        .collect();
    assert!(names.contains(&"sam".to_string()), "{names:?}");
    assert!(!names.contains(&"viewer".to_string()), "{names:?}");
    let me = req(Method::GET, "/api/me")
        .cookie(&viewer)
        .send(&t.app)
        .await;
    assert_eq!(me.status, StatusCode::UNAUTHORIZED);
    login_as(&t.app, "sam").await;
    // A change through the API keeps the command line's users.
    let r = req(Method::POST, "/api/users")
        .cookie(&admin)
        .json(json!({"name": "dora", "password": PASSWORD, "role": "viewer"}))
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.text());
    let store = UserStore::open(&t.data).unwrap();
    assert!(store.get("sam").is_some() && store.get("dora").is_some());
    assert!(store.get("viewer").is_none());
}

#[tokio::test]
async fn own_password_change_keeps_this_session_only() {
    let t = setup();
    let here = login_as(&t.app, "member").await;
    let there = login_as(&t.app, "member").await;
    let r = req(Method::POST, "/api/password")
        .cookie(&here)
        .json(json!({"old": "wrong password!", "new": "another long password"}))
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = req(Method::POST, "/api/password")
        .cookie(&here)
        .json(json!({"old": PASSWORD, "new": "short"}))
        .send(&t.app)
        .await;
    assert_eq!(r.code(), "invalid_params");
    let r = req(Method::POST, "/api/password")
        .cookie(&here)
        .json(json!({"old": PASSWORD, "new": "another long password"}))
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.text());
    let me = req(Method::GET, "/api/me").cookie(&here).send(&t.app).await;
    assert_eq!(me.status, StatusCode::OK);
    let me = req(Method::GET, "/api/me")
        .cookie(&there)
        .send(&t.app)
        .await;
    assert_eq!(me.status, StatusCode::UNAUTHORIZED);
    let r = req(Method::POST, "/api/login")
        .json(json!({"user": "member", "password": "another long password"}))
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::OK);
}

// ---- headers and static files ---------------------------------------------

#[tokio::test]
async fn security_headers_everywhere() {
    let t = setup();
    let cookie = login_as(&t.app, "viewer").await;
    let replies = [
        req(Method::GET, "/").send(&t.app).await,
        req(Method::GET, "/app.js").send(&t.app).await,
        req(Method::GET, "/api/me").send(&t.app).await,
        req(Method::GET, "/api/me")
            .cookie(&cookie)
            .send(&t.app)
            .await,
        req(Method::GET, "/api/nothing").send(&t.app).await,
        req(Method::GET, "/nothing").send(&t.app).await,
        req(Method::POST, "/api/run").unmarked().send(&t.app).await,
    ];
    for r in &replies {
        let h = &r.headers;
        assert_eq!(
            h[header::CONTENT_SECURITY_POLICY],
            "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data: blob:; connect-src 'self'; font-src 'self'; manifest-src 'self'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'"
        );
        assert_eq!(h[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
        assert_eq!(h[header::REFERRER_POLICY], "no-referrer");
        assert_eq!(h[header::X_FRAME_OPTIONS], "DENY");
        assert_eq!(h["cross-origin-opener-policy"], "same-origin");
        assert_eq!(
            h["permissions-policy"],
            "camera=(), microphone=(), geolocation=()"
        );
    }
    assert_eq!(replies[2].headers[header::CACHE_CONTROL], "no-store");
    assert_eq!(replies[3].headers[header::CACHE_CONTROL], "no-store");
    assert_eq!(
        replies[0].headers[header::CONTENT_TYPE],
        "text/html; charset=utf-8"
    );
    assert_eq!(
        replies[1].headers[header::CONTENT_TYPE],
        "text/javascript; charset=utf-8"
    );
    assert_eq!(replies[4].status, StatusCode::NOT_FOUND);
    assert_eq!(replies[4].code(), "not_found");
    assert_eq!(replies[5].status, StatusCode::NOT_FOUND);

    let icon = req(Method::GET, "/icon.png").send(&t.app).await;
    assert_eq!(icon.headers[header::CONTENT_TYPE], "image/png");
    assert!(icon.body.starts_with(b"\x89PNG"));

    // Wrong method on an API path: JSON error.
    let r = req(Method::GET, "/api/run")
        .cookie(&cookie)
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.code(), "bad_request");
}

#[tokio::test]
async fn bodies_are_limited_and_checked() {
    let t = setup();
    let cookie = login_as(&t.app, "leader").await;
    let big = vec![b' '; (1 << 20) + 10];
    let r = req(Method::POST, "/api/run")
        .cookie(&cookie)
        .bytes(big)
        .send(&t.app)
        .await;
    assert_eq!(r.status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(r.code(), "too_large");
    let r = req(Method::POST, "/api/run")
        .cookie(&cookie)
        .bytes(b"{not json".to_vec())
        .send(&t.app)
        .await;
    assert_eq!(r.code(), "bad_request");
}

/// A server on a real port: WebSockets need a connection to take over.
struct Served {
    t: T,
    port: u16,
}

async fn served() -> Served {
    let t = setup();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(gigcraft_server::serve(
        listener,
        t.app.clone(),
        std::future::pending(),
    ));
    Served { t, port }
}

type Socket = tungstenite::WebSocket<std::net::TcpStream>;

impl Served {
    fn connect(&self, cookie: Option<&str>, origin: Option<&str>) -> Result<Socket, u16> {
        use tungstenite::client::IntoClientRequest;
        let mut r = format!("ws://127.0.0.1:{}/api/live/ws", self.port)
            .into_client_request()
            .unwrap();
        if let Some(c) = cookie {
            r.headers_mut().insert(header::COOKIE, c.parse().unwrap());
        }
        if let Some(o) = origin {
            let o = o.replace("PORT", &self.port.to_string());
            r.headers_mut().insert(header::ORIGIN, o.parse().unwrap());
        }
        let stream = std::net::TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        stream
            .set_read_timeout(Some(std::time::Duration::from_secs(8)))
            .unwrap();
        match tungstenite::client(r, stream) {
            Ok((ws, _)) => Ok(ws),
            Err(tungstenite::HandshakeError::Failure(tungstenite::Error::Http(res))) => {
                Err(res.status().as_u16())
            }
            Err(e) => panic!("handshake: {e}"),
        }
    }

    fn join(&self, cookie: &str) -> Socket {
        let mut ws = self.connect(Some(cookie), Some(OWN)).unwrap();
        say(
            &mut ws,
            json!({"type": "join", "protocol": 1, "name": "somebody else"}),
        );
        ws
    }
}

const OWN: &str = "http://127.0.0.1:PORT";

fn say(ws: &mut Socket, v: Value) {
    ws.send(tungstenite::Message::Text(v.to_string().into()))
        .unwrap();
}

/// The next message of `kind`, or `None` when the server closed.
fn next_of(ws: &mut Socket, kind: &str) -> Option<Value> {
    loop {
        match ws.read() {
            Ok(tungstenite::Message::Text(s)) => {
                let v: Value = serde_json::from_str(&s).unwrap();
                if v["type"] == kind {
                    return Some(v);
                }
            }
            Ok(tungstenite::Message::Close(_)) => return None,
            Ok(_) => {}
            Err(tungstenite::Error::Io(e))
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                panic!("no {kind} message")
            }
            Err(_) => return None,
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn live_socket_needs_session_and_own_origin() {
    let s = served().await;
    let cookie = login_as(&s.t.app, "leader").await;
    assert_eq!(s.connect(None, Some(OWN)).unwrap_err(), 401);
    assert_eq!(s.connect(Some(&cookie), None).unwrap_err(), 403);
    let foreign = Some("https://evil.example");
    assert_eq!(s.connect(Some(&cookie), foreign).unwrap_err(), 403);
    assert!(s.connect(Some(&cookie), Some(OWN)).is_ok());
}

#[tokio::test(flavor = "multi_thread")]
async fn live_socket_pushes_the_show() {
    let s = served().await;
    let leader = login_as(&s.t.app, "leader").await;
    let member = login_as(&s.t.app, "member").await;
    let viewer = login_as(&s.t.app, "viewer").await;
    let mut guest = s.join(&viewer);
    assert!(next_of(&mut guest, "state").unwrap()["snapshot"].is_null());
    let mut band = s.join(&member);
    assert!(next_of(&mut band, "welcome").is_some());
    let roster = next_of(&mut band, "roster").unwrap();
    let names: Vec<&str> = roster["members"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["viewer", "member"], "names come from the accounts");

    let list = run(&s.t.app, &leader, "setlist.list", json!({})).await;
    let setlist = list.json()["result"][0]["id"].clone();
    let r = run(
        &s.t.app,
        &leader,
        "perform.start",
        json!({"setlist": setlist}),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    // The empty state from joining first, then the pushed show.
    let shown = |ws: &mut Socket| loop {
        let m = next_of(ws, "state").unwrap();
        if !m["snapshot"].is_null() {
            break m["snapshot"]["index"].as_u64().unwrap();
        }
    };
    assert_eq!(shown(&mut band), 0);
    // The guest gets the show, and no band list on the way.
    loop {
        if let tungstenite::Message::Text(t) = guest.read().unwrap() {
            let v: Value = serde_json::from_str(&t).unwrap();
            assert_ne!(v["type"], "roster");
            if v["type"] == "state" && !v["snapshot"].is_null() {
                break;
            }
        }
    }
    run(
        &s.t.app,
        &leader,
        "perform.action",
        json!({"action": "next"}),
    )
    .await;
    assert_eq!(shown(&mut band), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn live_socket_is_bounded_and_ends_with_the_session() {
    let s = served().await;
    let cookie = login_as(&s.t.app, "member").await;
    let mut open: Vec<Socket> = (0..gigcraft_server::MAX_LIVE_PER_USER)
        .map(|_| s.join(&cookie))
        .collect();
    assert_eq!(s.connect(Some(&cookie), Some(OWN)).unwrap_err(), 429);
    // Too large a message, and anything but joining, close the socket.
    let mut big = open.pop().unwrap();
    next_of(&mut big, "welcome").unwrap();
    say(&mut big, json!({"type": "cue", "text": "x".repeat(10_000)}));
    assert!(next_of(&mut big, "never").is_none());
    let mut cue = open.pop().unwrap();
    say(&mut cue, json!({"type": "cue", "text": "not yet"}));
    assert!(next_of(&mut cue, "never").is_none());
    // Signing out ends the other sockets.
    let out = req(Method::POST, "/api/logout")
        .cookie(&cookie)
        .send(&s.t.app)
        .await;
    assert!(out.status.is_success(), "{}", out.text());
    for mut ws in open {
        assert!(next_of(&mut ws, "never").is_none());
    }
}
