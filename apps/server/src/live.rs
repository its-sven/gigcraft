//! Live sessions in the browser. The server is the leader of
//! `gigcraft-live`, every signed-in browser a follower on `/api/live/ws`.
//! The show is run through `/api/run` as before; this only pushes it.
//! For now followers can only join: they see the show and who is there.

use crate::error::ApiError;
use crate::users::Role;
use crate::{AppState, lock, security, sessions};
use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::http::{HeaderMap, header};
use axum::response::Response;
use gigcraft_live::{ConnId, Leader, LeaderOut, Snapshot, ToLeader};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::time::{Instant, MissedTickBehavior};

/// Most live connections at once, and per account.
pub const MAX_LIVE: usize = 64;
pub const MAX_LIVE_PER_USER: usize = 6;
/// Largest message a browser may send.
const MAX_INCOMING: usize = 4 * 1024;
/// Most messages a browser may send within [`RATE_WINDOW`].
const MAX_PER_WINDOW: u32 = 30;
const RATE_WINDOW: Duration = Duration::from_secs(10);
/// Messages waiting for a follower; one that falls further behind is dropped.
const QUEUE: usize = 32;
/// How often a connection is checked (session, role) and pinged.
const CHECK: Duration = Duration::from_secs(2);
const PING: Duration = Duration::from_secs(20);
/// Without anything from the browser (it answers pings) for this long: gone.
const IDLE: Duration = Duration::from_secs(70);
const SEND_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug)]
struct Conn {
    user: String,
    tx: mpsc::Sender<String>,
}

#[derive(Debug)]
struct Hub {
    leader: Leader,
    conns: HashMap<ConnId, Conn>,
    next: ConnId,
}

impl Hub {
    fn dispatch(&mut self, mut out: Vec<LeaderOut>) {
        while !out.is_empty() {
            let mut lost = Vec::new();
            for o in out {
                match o {
                    LeaderOut::Send { conn, text } => {
                        if let Some(c) = self.conns.get(&conn)
                            && c.tx.try_send(text).is_err()
                        {
                            lost.push(conn);
                        }
                    }
                    // Dropping the sender ends the connection's task.
                    LeaderOut::Close { conn } => lost.push(conn),
                    LeaderOut::Event(_) => {}
                }
            }
            out = Vec::new();
            for conn in lost {
                if self.conns.remove(&conn).is_some() {
                    out.extend(self.leader.disconnected(conn));
                }
            }
        }
    }
}

/// The one live session of this server.
#[derive(Debug)]
pub(crate) struct Live {
    hub: Mutex<Hub>,
    pumping: AtomicBool,
}

impl Live {
    pub(crate) fn new(session: String, name: &str) -> Self {
        Self {
            hub: Mutex::new(Hub {
                leader: Leader::new(session, name),
                conns: HashMap::new(),
                next: 1,
            }),
            pumping: AtomicBool::new(false),
        }
    }

    fn register(&self, user: &str) -> Result<(ConnId, mpsc::Receiver<String>), ApiError> {
        let mut hub = lock(&self.hub);
        let mine = hub
            .conns
            .values()
            .filter(|c| c.user.eq_ignore_ascii_case(user))
            .count();
        if mine >= MAX_LIVE_PER_USER || hub.conns.len() >= MAX_LIVE {
            let mut e = ApiError::rate_limited(10);
            e.message = "Too many live connections.".into();
            return Err(e);
        }
        let id = hub.next;
        hub.next += 1;
        let (tx, rx) = mpsc::channel(QUEUE);
        hub.conns.insert(
            id,
            Conn {
                user: user.to_string(),
                tx,
            },
        );
        Ok((id, rx))
    }

    fn remove(&self, conn: ConnId) {
        let mut hub = lock(&self.hub);
        hub.conns.remove(&conn);
        let out = hub.leader.disconnected(conn);
        hub.dispatch(out);
    }

    fn idle(&self) -> bool {
        lock(&self.hub).conns.is_empty()
    }
}

/// Frees the connection's place, also when the upgrade never happens.
struct Place {
    st: Arc<AppState>,
    conn: ConnId,
}

impl Drop for Place {
    fn drop(&mut self) {
        self.st.live.remove(self.conn);
    }
}

/// Send the followers the show as it is now. Runs under the engine's lock,
/// so an older state can never overtake a newer one.
async fn publish(st: &Arc<AppState>) {
    let shared = Arc::clone(st);
    // A failure is logged by `peek`; the followers keep the last state.
    let _ = st
        .lib
        .peek(move |e| {
            let snapshot = e
                .run("perform.snapshot", &Value::Object(Default::default()))
                .ok()
                .and_then(|o| {
                    serde_json::from_value::<Option<Snapshot>>(o.result["snapshot"].clone()).ok()
                });
            if let Some(snapshot) = snapshot {
                let mut hub = lock(&shared.live.hub);
                let out = hub.leader.set_snapshot(snapshot);
                hub.dispatch(out);
            }
        })
        .await;
}

/// One task per server, started with the first connection: publish after
/// every command while somebody is listening.
fn start_pump(st: &Arc<AppState>) {
    if st.live.pumping.swap(true, Ordering::SeqCst) {
        return;
    }
    let mut changes = st.lib.changes();
    let weak: Weak<AppState> = Arc::downgrade(st);
    tokio::spawn(async move {
        while changes.changed().await.is_ok() {
            let Some(st) = weak.upgrade() else { break };
            if !st.live.idle() {
                publish(&st).await;
            }
        }
    });
}

/// `GET /api/live/ws`. A browser sends the cookie with WebSockets to any
/// site's page, and they are not bound by CORS: the Origin must be ours.
pub(crate) async fn socket(
    State(st): State<Arc<AppState>>,
    auth: crate::api::Auth,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Result<Response, ApiError> {
    if !headers.contains_key(header::ORIGIN) || !security::origin_ok(&headers, &st) {
        return Err(ApiError::forbidden(
            "Requests from other sites are refused.",
        ));
    }
    let token = sessions::token_from_headers(&headers).ok_or_else(ApiError::unauthorized)?;
    let (conn, rx) = st.live.register(&auth.user)?;
    let place = Place {
        st: Arc::clone(&st),
        conn,
    };
    start_pump(&st);
    let (user, role) = (auth.user, auth.role);
    Ok(ws
        .max_message_size(MAX_INCOMING)
        .max_frame_size(MAX_INCOMING)
        .on_upgrade(move |socket| async move {
            serve(&place, socket, rx, &token, &user, role).await;
        }))
}

/// Is the session still this user with this role?
async fn still_allowed(st: &Arc<AppState>, token: &str, user: &str, role: Role) -> bool {
    st.refresh_users(false).await;
    // `peek`: an open socket alone does not keep a session alive.
    let alive = lock(&st.sessions)
        .peek(token, std::time::Instant::now())
        .is_some();
    alive && lock(&st.users).get(user).is_some_and(|u| u.role == role)
}

async fn send(socket: &mut WebSocket, msg: Message) -> bool {
    matches!(
        tokio::time::timeout(SEND_TIMEOUT, socket.send(msg)).await,
        Ok(Ok(()))
    )
}

async fn serve(
    place: &Place,
    mut socket: WebSocket,
    mut rx: mpsc::Receiver<String>,
    token: &str,
    user: &str,
    role: Role,
) {
    let st = &place.st;
    let mut check = tokio::time::interval(CHECK);
    check.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut heard = Instant::now();
    let mut pinged = Instant::now();
    let (mut window, mut count) = (Instant::now(), 0u32);
    let mut joined = false;
    loop {
        tokio::select! {
            queued = rx.recv() => {
                let Some(text) = queued else { break };
                // Guests follow the show but do not get the band list.
                if role == Role::Viewer && text.starts_with(r#"{"type":"roster""#) {
                    continue;
                }
                if !send(&mut socket, Message::Text(text.into())).await {
                    break;
                }
            }
            incoming = socket.recv() => {
                let Some(Ok(msg)) = incoming else { break };
                heard = Instant::now();
                if matches!(msg, Message::Pong(_) | Message::Ping(_)) {
                    continue;
                }
                if window.elapsed() >= RATE_WINDOW {
                    (window, count) = (Instant::now(), 0);
                }
                count += 1;
                let Message::Text(text) = msg else { break };
                if count > MAX_PER_WINDOW {
                    break;
                }
                match serde_json::from_str::<ToLeader>(&text) {
                    Ok(ToLeader::Join { protocol, instrument, .. }) if !joined => {
                        joined = true;
                        // The show may have changed while nobody listened.
                        publish(st).await;
                        let mut hub = lock(&st.live.hub);
                        // The name is the account's, whatever the message says.
                        let join = ToLeader::Join { protocol, name: user.to_string(), instrument };
                        let out = hub.leader.on_message(place.conn, join, 0);
                        hub.dispatch(out);
                    }
                    Ok(ToLeader::Ping | ToLeader::Join { .. }) => {}
                    _ => break,
                }
            }
            _ = check.tick() => {
                if heard.elapsed() >= IDLE || !still_allowed(st, token, user, role).await {
                    break;
                }
                if pinged.elapsed() >= PING {
                    pinged = Instant::now();
                    if !send(&mut socket, Message::Ping(Default::default())).await {
                        break;
                    }
                }
            }
        }
    }
    let _ = tokio::time::timeout(SEND_TIMEOUT, socket.send(Message::Close(None))).await;
}
