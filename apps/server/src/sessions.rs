//! Login sessions: random 256-bit tokens in a cookie; the server keeps only a
//! hash of each token, with idle and absolute expiry.

use blake2::{Blake2s256, Digest};
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// The cookie that carries the session token.
pub const COOKIE: &str = "gc_session";
/// A session ends after this long without a request…
pub const IDLE: Duration = Duration::from_secs(12 * 60 * 60);
/// …and in any case this long after login.
pub const ABSOLUTE: Duration = Duration::from_secs(7 * 24 * 60 * 60);
/// Most sessions kept at once, and per user.
const MAX_SESSIONS: usize = 10_000;
const MAX_PER_USER: usize = 20;

/// The hash a session is stored under.
pub type SessionKey = [u8; 32];

#[derive(Debug, Clone)]
struct Session {
    user: String,
    created: Instant,
    last: Instant,
}

impl Session {
    fn alive(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.last) < IDLE
            && now.saturating_duration_since(self.created) < ABSOLUTE
    }
}

#[derive(Debug, Default)]
pub struct Sessions {
    map: HashMap<SessionKey, Session>,
}

/// A token is 64 lowercase hex digits; anything else is not looked up.
fn key(token: &str) -> Option<SessionKey> {
    if token.len() != 64
        || !token
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return None;
    }
    Some(Blake2s256::digest(token.as_bytes()).into())
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push(char::from(DIGITS[usize::from(b >> 4)]));
        s.push(char::from(DIGITS[usize::from(b & 15)]));
    }
    s
}

impl Sessions {
    /// Start a session for `user`; returns the token for the cookie.
    pub fn create(&mut self, user: &str, now: Instant) -> Option<(String, SessionKey)> {
        let mut raw = [0u8; 32];
        getrandom::fill(&mut raw).ok()?;
        let token = hex(&raw);
        let k = key(&token)?;
        self.map.retain(|_, s| s.alive(now));
        // Bounded: the user's oldest sessions go first, then anyone's.
        let mut mine: Vec<(SessionKey, Instant)> = self
            .map
            .iter()
            .filter(|(_, s)| s.user.eq_ignore_ascii_case(user))
            .map(|(k, s)| (*k, s.last))
            .collect();
        if mine.len() >= MAX_PER_USER {
            mine.sort_by_key(|(_, last)| *last);
            for (old, _) in mine.iter().take(mine.len() + 1 - MAX_PER_USER) {
                self.map.remove(old);
            }
        }
        while self.map.len() >= MAX_SESSIONS {
            let oldest = self.map.iter().min_by_key(|(_, s)| s.last).map(|(k, _)| *k);
            match oldest {
                Some(o) => {
                    self.map.remove(&o);
                }
                None => break,
            }
        }
        self.map.insert(
            k,
            Session {
                user: user.to_string(),
                created: now,
                last: now,
            },
        );
        Some((token, k))
    }

    /// The user of a live session; counts as activity.
    pub fn touch(&mut self, token: &str, now: Instant) -> Option<(String, SessionKey)> {
        let k = key(token)?;
        let alive = self.map.get(&k).is_some_and(|s| s.alive(now));
        if !alive {
            self.map.remove(&k);
            return None;
        }
        let s = self.map.get_mut(&k)?;
        s.last = now;
        Some((s.user.clone(), k))
    }

    /// The user of a live session, without counting as activity.
    #[must_use]
    pub fn peek(&self, token: &str, now: Instant) -> Option<String> {
        let k = key(token)?;
        self.map
            .get(&k)
            .filter(|s| s.alive(now))
            .map(|s| s.user.clone())
    }

    /// End one session.
    pub fn remove(&mut self, token: &str) {
        if let Some(k) = key(token) {
            self.map.remove(&k);
        }
    }

    /// End every session of `user`, except `keep`.
    pub fn remove_user(&mut self, user: &str, keep: Option<SessionKey>) {
        self.map
            .retain(|k, s| !s.user.eq_ignore_ascii_case(user) || Some(*k) == keep);
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.map.len()
    }
}

/// The session token from the request's cookies, if any.
#[must_use]
pub fn token_from_headers(headers: &axum::http::HeaderMap) -> Option<String> {
    for value in headers.get_all(axum::http::header::COOKIE) {
        let Ok(text) = value.to_str() else {
            continue;
        };
        for pair in text.split(';') {
            if let Some((name, v)) = pair.trim().split_once('=')
                && name.trim() == COOKIE
            {
                let v = v.trim().trim_matches('"');
                if key(v).is_some() {
                    return Some(v.to_string());
                }
            }
        }
    }
    None
}

/// `Set-Cookie` for a new session.
#[must_use]
pub fn set_cookie(token: &str, secure: bool) -> String {
    format!(
        "{COOKIE}={token}; HttpOnly; SameSite=Strict; Path=/; Max-Age={}{}",
        ABSOLUTE.as_secs(),
        if secure { "; Secure" } else { "" }
    )
}

/// `Set-Cookie` that removes the session cookie.
#[must_use]
pub fn clear_cookie(secure: bool) -> String {
    format!(
        "{COOKIE}=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0{}",
        if secure { "; Secure" } else { "" }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_touch_expire() {
        let mut s = Sessions::default();
        let t0 = Instant::now();
        let (tok, _) = s.create("anna", t0).unwrap();
        assert_eq!(tok.len(), 64);
        assert_eq!(s.touch(&tok, t0).map(|x| x.0).as_deref(), Some("anna"));
        assert!(s.touch("deadbeef", t0).is_none());
        // Idle expiry.
        assert!(s.peek(&tok, t0 + IDLE + Duration::from_secs(1)).is_none());
        // Absolute expiry even when active.
        let (tok2, _) = s.create("ben", t0).unwrap();
        let mut t = t0;
        while t + Duration::from_secs(6 * 3600) < t0 + ABSOLUTE {
            t += Duration::from_secs(6 * 3600);
            assert!(s.touch(&tok2, t).is_some());
        }
        assert!(
            s.touch(&tok2, t0 + ABSOLUTE + Duration::from_secs(1))
                .is_none()
        );
    }

    #[test]
    fn per_user_bound_and_remove_user() {
        let mut s = Sessions::default();
        let t0 = Instant::now();
        let mut keep = None;
        for i in 0..(MAX_PER_USER + 5) {
            let (_, k) = s
                .create("anna", t0 + Duration::from_secs(i as u64))
                .unwrap();
            keep = Some(k);
        }
        assert_eq!(s.len(), MAX_PER_USER);
        s.create("ben", t0).unwrap();
        s.remove_user("ANNA", keep);
        assert_eq!(s.len(), 2);
    }

    #[test]
    fn cookie_parsing() {
        let mut h = axum::http::HeaderMap::new();
        let tok = "a".repeat(64);
        h.insert(
            axum::http::header::COOKIE,
            format!("x=1; {COOKIE}={tok}; y=2").parse().unwrap(),
        );
        assert_eq!(token_from_headers(&h), Some(tok));
        let mut h = axum::http::HeaderMap::new();
        h.insert(
            axum::http::header::COOKIE,
            format!("{COOKIE}=../../etc").parse().unwrap(),
        );
        assert_eq!(token_from_headers(&h), None);
    }
}
