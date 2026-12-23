//! GigCraft server: one GigCraft library in the browser.
//!
//! Everything goes through the command engine (`gigcraft-commands`), as in
//! the apps. Users log in with a name and password and get a role (viewer,
//! member, leader, admin); the server checks every request against it.
//! There is no built-in TLS: put the server behind an HTTPS reverse proxy.

mod api;
pub mod engine;
mod error;
pub mod limits;
mod live;
mod net;
mod security;
pub mod sessions;
pub mod users;
mod web;

pub use net::{serve, shutdown_signal};
pub use security::normalize_origin;

use axum::Router;
use axum::middleware::from_fn_with_state;
use axum::routing::{delete, get, post};
use gigcraft_commands::Engine;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// Default general rate limit per client: requests per second and burst.
pub const DEFAULT_RATE: f64 = 30.0;
pub const DEFAULT_BURST: f64 = 90.0;
/// Most downloads, and most uploads, in progress at once (each needs room
/// in the temp folder and the engine).
pub const MAX_TRANSFERS: usize = 2;

/// The server's public address, when it sits behind a proxy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicUrl {
    /// `scheme://host[:port]`, lower case, without a default port.
    pub origin: String,
    pub https: bool,
}

impl PublicUrl {
    /// `https://band.example.org` (a trailing `/` is fine; no other path).
    pub fn parse(text: &str) -> Result<Self, String> {
        let origin = normalize_origin(text).ok_or_else(|| {
            format!("--public-url must look like https://band.example.org (no path), not {text:?}")
        })?;
        Ok(Self {
            https: origin.starts_with("https://"),
            origin,
        })
    }
}

/// How to run the server.
#[derive(Debug, Clone)]
pub struct Config {
    /// The library folder (must exist and be a GigCraft library).
    pub library: PathBuf,
    /// The data folder with `users.toml`.
    pub data: PathBuf,
    pub public_url: Option<PublicUrl>,
    /// Take the client address from `X-Forwarded-For` (behind a proxy only).
    pub trust_proxy: bool,
    /// General rate limit per client.
    pub rate_per_sec: f64,
    pub rate_burst: f64,
}

impl Config {
    #[must_use]
    pub fn new(library: impl Into<PathBuf>, data: impl Into<PathBuf>) -> Self {
        Self {
            library: library.into(),
            data: data.into(),
            public_url: None,
            trust_proxy: false,
            rate_per_sec: DEFAULT_RATE,
            rate_burst: DEFAULT_BURST,
        }
    }
}

pub use live::{MAX_LIVE, MAX_LIVE_PER_USER};

/// Everything the handlers share.
#[derive(Debug)]
pub struct AppState {
    lib: engine::Library,
    live: live::Live,
    /// Held only briefly and never during file access.
    users: Mutex<users::UserStore>,
    /// One reader or writer of `users.toml` at a time.
    users_file: tokio::sync::Mutex<()>,
    users_checked: Mutex<Instant>,
    sessions: Mutex<sessions::Sessions>,
    login_limits: Mutex<limits::LoginLimiter>,
    rate: Mutex<limits::RateLimiter>,
    /// Password hashing is slow and memory hungry: only a few at once.
    hash_slots: tokio::sync::Semaphore,
    /// Downloads and uploads in progress ([`MAX_TRANSFERS`] each).
    downloads: Arc<tokio::sync::Semaphore>,
    uploads: Arc<tokio::sync::Semaphore>,
    /// Checked when a user name is unknown, so both take the same time.
    dummy_hash: String,
    public: Option<PublicUrl>,
    trust_proxy: bool,
    /// The server's own temp folder (uploads, downloads); removed on exit.
    temp: tempfile::TempDir,
}

/// Lock a mutex; a panic elsewhere does not lock everyone out.
pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl AppState {
    /// Secure cookies and HSTS when the public address is https.
    fn https(&self) -> bool {
        self.public.as_ref().is_some_and(|p| p.https)
    }

    /// Pick up changes the command line tool made to `users.toml` (at most
    /// once a second unless `force`); sessions of changed users end. The file
    /// is read on a blocking thread. Without `force` this is skipped while a
    /// change is being saved (the change reads the file itself).
    async fn refresh_users(&self, force: bool) {
        {
            let mut last = lock(&self.users_checked);
            if !force && last.elapsed() < Duration::from_secs(1) {
                return;
            }
            *last = Instant::now();
        }
        let _file = if force {
            self.users_file.lock().await
        } else {
            match self.users_file.try_lock() {
                Ok(g) => g,
                Err(_) => return,
            }
        };
        let mut copy = lock(&self.users).clone();
        let joined = tokio::task::spawn_blocking(move || {
            let changed = copy.reload_if_changed();
            (copy, changed)
        })
        .await;
        match joined {
            Ok((copy, Ok(changed))) => {
                *lock(&self.users) = copy;
                self.end_sessions(changed);
            }
            Ok((_, Err(e))) => eprintln!("users file not reloaded: {e}"),
            Err(e) => eprintln!("users file not reloaded: {e}"),
        }
    }

    fn end_sessions(&self, users: Vec<String>) {
        if !users.is_empty() {
            let mut s = lock(&self.sessions);
            for name in users {
                s.remove_user(&name, None);
            }
        }
    }

    /// Change the users with `f` on a blocking thread, one change at a time:
    /// `users.toml` is read again first if it changed, `f` changes and saves
    /// a copy, and the copy replaces the users once `f` is done. Requests
    /// that only look users up never wait for the disk.
    async fn change_users<R, F>(&self, f: F) -> Result<R, error::ApiError>
    where
        R: Send + 'static,
        F: FnOnce(&mut users::UserStore) -> Result<R, error::ApiError> + Send + 'static,
    {
        let _file = self.users_file.lock().await;
        let mut copy = lock(&self.users).clone();
        let joined = tokio::task::spawn_blocking(move || {
            let changed = copy.reload_if_changed();
            let out = f(&mut copy);
            (copy, changed, out)
        })
        .await;
        let (copy, changed, out) = joined.map_err(|e| {
            eprintln!("users task failed: {e}");
            error::ApiError::storage()
        })?;
        // A failed change has put the copy back as it was.
        *lock(&self.users) = copy;
        *lock(&self.users_checked) = Instant::now();
        match changed {
            Ok(changed) => self.end_sessions(changed),
            Err(e) => eprintln!("users file not reloaded: {e}"),
        }
        out
    }

    async fn verify(&self, hash: String, password: String) -> Result<bool, error::ApiError> {
        let _slot = self
            .hash_slots
            .acquire()
            .await
            .map_err(|_| error::ApiError::storage())?;
        tokio::task::spawn_blocking(move || users::verify_password(&hash, &password))
            .await
            .map_err(|_| error::ApiError::storage())
    }

    async fn hash(&self, password: String) -> Result<String, error::ApiError> {
        let _slot = self
            .hash_slots
            .acquire()
            .await
            .map_err(|_| error::ApiError::storage())?;
        tokio::task::spawn_blocking(move || users::hash_password(&password))
            .await
            .map_err(|_| error::ApiError::storage())?
            .map_err(|e| {
                eprintln!("password hashing failed: {e}");
                error::ApiError::storage()
            })
    }
}

/// The command that creates the first admin, for messages.
#[must_use]
pub fn add_admin_hint(data: &Path) -> String {
    format!(
        "gigcraft-server user add <name> --role admin --data {}",
        shell_quote(&data.display().to_string())
    )
}

fn shell_quote(s: &str) -> String {
    if !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-~:@+,".contains(c))
    {
        s.to_string()
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

/// Open the library and users and build the app. Fails without an admin
/// (the message says how to add one) or when the library is missing.
pub fn build(config: &Config) -> Result<(Router, Arc<AppState>), String> {
    if !config.library.is_dir() {
        return Err(format!(
            "the library folder {} does not exist",
            config.library.display()
        ));
    }
    let library = gigcraft_store::Library::open(&config.library)
        .map_err(|e| format!("cannot open the library: {e}"))?;
    let store = users::UserStore::open(&config.data).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = std::fs::metadata(store.path())
            && meta.permissions().mode() & 0o077 != 0
        {
            eprintln!(
                "warning: {} can be read by other users of this machine (chmod 600 it)",
                store.path().display()
            );
        }
    }
    if store.admins() == 0 {
        return Err(format!(
            "no open admin: there is no admin user yet. Create one first:\n  {}",
            add_admin_hint(&config.data)
        ));
    }
    let root = config
        .library
        .canonicalize()
        .unwrap_or_else(|_| config.library.clone());
    let name = root
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Library".into());
    // TMPDIR may name a folder in the data volume (docker-compose.yml does).
    let temp_root = std::env::temp_dir();
    users::create_private_dir(&temp_root).map_err(|e| e.to_string())?;
    let temp = tempfile::Builder::new()
        .prefix("gigcraft-server-")
        .tempdir_in(&temp_root)
        .map_err(|e| format!("cannot create a temp folder: {e}"))?;
    let scrub = engine::Scrubber::new(&config.library, &name, temp.path());
    let mut dummy = [0u8; 24];
    getrandom::fill(&mut dummy).map_err(|e| format!("no random numbers: {e}"))?;
    let dummy_hash =
        users::hash_password(&format!("{dummy:?}")).map_err(|e| format!("startup: {e}"))?;
    let slots = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(2)
        .clamp(1, 4);
    let mut session = [0u8; 8];
    getrandom::fill(&mut session).map_err(|e| format!("no random numbers: {e}"))?;
    let session = u64::from_le_bytes(session).to_string();
    let state = Arc::new(AppState {
        live: live::Live::new(session, &name),
        lib: engine::Library::new(Engine::new(library), name, root, scrub),
        users: Mutex::new(store),
        users_file: tokio::sync::Mutex::new(()),
        users_checked: Mutex::new(Instant::now()),
        sessions: Mutex::new(sessions::Sessions::default()),
        login_limits: Mutex::new(limits::LoginLimiter::default()),
        rate: Mutex::new(limits::RateLimiter::new(
            config.rate_per_sec,
            config.rate_burst,
        )),
        hash_slots: tokio::sync::Semaphore::new(slots),
        downloads: Arc::new(tokio::sync::Semaphore::new(MAX_TRANSFERS)),
        uploads: Arc::new(tokio::sync::Semaphore::new(MAX_TRANSFERS)),
        dummy_hash,
        public: config.public_url.clone(),
        trust_proxy: config.trust_proxy,
        temp,
    });
    Ok((router(Arc::clone(&state)), state))
}

fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/", get(web::index))
        .route("/index.html", get(web::index))
        .route("/app.css", get(web::app_css))
        .route("/app.js", get(web::app_js))
        .route("/chords.js", get(web::chords_js))
        .route("/reference.js", get(web::reference_js))
        .route("/icon.png", get(web::icon))
        .route("/api/login", post(api::login))
        .route("/api/logout", post(api::logout))
        .route("/api/me", get(api::me))
        .route("/api/password", post(api::password))
        .route("/api/commands", get(api::commands))
        .route("/api/run", post(api::run))
        .route("/api/revision", get(api::revision))
        .route("/api/live/ws", get(live::socket))
        .route("/api/download", post(api::download))
        .route("/api/upload", post(api::upload))
        .route("/api/chord", get(api::chord))
        .route("/api/chart_chords", get(api::chart_chords))
        .route("/api/reference", get(api::reference))
        .route("/api/users", get(api::users_list).post(api::users_set))
        .route("/api/users/{name}", delete(api::users_remove))
        .fallback(api::fallback)
        .method_not_allowed_fallback(api::method_not_allowed)
        .layer(from_fn_with_state(Arc::clone(&state), security::guard))
        .layer(from_fn_with_state(Arc::clone(&state), security::log))
        .layer(from_fn_with_state(Arc::clone(&state), security::headers))
        .with_state(state)
}
