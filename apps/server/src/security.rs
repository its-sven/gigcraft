//! Middleware: security headers, request log, client address, rate limit
//! and cross-site request checks.

use crate::error::ApiError;
use crate::{AppState, lock};
use axum::extract::{ConnectInfo, Request, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

pub const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data: blob:; connect-src 'self'; font-src 'self'; manifest-src 'self'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'";

/// The header every request that changes something must carry.
pub const CSRF_HEADER: &str = "x-gigcraft";

/// The client's address (the peer, or the proxy's `X-Forwarded-For`).
#[derive(Debug, Clone, Copy)]
pub struct ClientIp(pub IpAddr);

/// Who made the request, filled in once known, for the log.
#[derive(Debug, Clone, Default)]
pub struct UserSlot(Arc<Mutex<Option<String>>>);

impl UserSlot {
    pub fn set(&self, name: &str) {
        *lock(&self.0) = Some(name.to_string());
    }

    fn get(&self) -> Option<String> {
        lock(&self.0).clone()
    }
}

fn parse_ip(s: &str) -> Option<IpAddr> {
    let s = s.trim();
    s.parse::<IpAddr>()
        .ok()
        .or_else(|| s.parse::<SocketAddr>().ok().map(|a| a.ip()))
        .or_else(|| {
            s.strip_prefix('[')
                .and_then(|r| r.strip_suffix(']'))
                .and_then(|r| r.parse().ok())
        })
}

/// The socket peer; with `trust_proxy` the right-most `X-Forwarded-For`
/// entry (the one our own proxy added).
#[must_use]
pub fn client_ip(req: &Request, trust_proxy: bool) -> IpAddr {
    let peer = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED), |c| c.0.ip());
    if trust_proxy
        && let Some(ip) = req
            .headers()
            .get_all("x-forwarded-for")
            .iter()
            .next_back()
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.rsplit(',').next())
            .and_then(parse_ip)
    {
        return ip;
    }
    peer
}

/// `scheme://host[:port]` in lower case without a default port, or `None`
/// when `text` is not an http(s) origin (a path other than `/` is refused).
#[must_use]
pub fn normalize_origin(text: &str) -> Option<String> {
    let (scheme, rest) = text.trim().split_once("://")?;
    let scheme = scheme.to_ascii_lowercase();
    let default_port = match scheme.as_str() {
        "http" => 80,
        "https" => 443,
        _ => return None,
    };
    let rest = rest.strip_suffix('/').unwrap_or(rest).to_ascii_lowercase();
    if rest.is_empty() || rest.contains(['/', '?', '#', '@', ' ', '\\']) {
        return None;
    }
    let (host, port) = if let Some(r) = rest.strip_prefix('[') {
        let (h, after) = r.split_once(']')?;
        if h.is_empty()
            || !h
                .chars()
                .all(|c| c.is_ascii_hexdigit() || c == ':' || c == '.')
        {
            return None;
        }
        let port = match after {
            "" => None,
            p => Some(p.strip_prefix(':')?),
        };
        (format!("[{h}]"), port)
    } else {
        let (h, p) = match rest.rsplit_once(':') {
            Some((h, p)) => (h, Some(p)),
            None => (rest.as_str(), None),
        };
        if h.is_empty()
            || !h
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        {
            return None;
        }
        (h.to_string(), p)
    };
    let port: Option<u16> = match port {
        None => None,
        Some(p) => Some(p.parse().ok()?),
    };
    Some(match port {
        Some(p) if p != default_port => format!("{scheme}://{host}:{p}"),
        _ => format!("{scheme}://{host}"),
    })
}

/// The origin the browser should be on: the public URL, else the Host
/// header with http (https when a trusted proxy says so).
fn own_origin(headers: &HeaderMap, st: &AppState) -> Option<String> {
    if let Some(p) = &st.public {
        return Some(p.origin.clone());
    }
    let host = headers.get(header::HOST)?.to_str().ok()?;
    let https = st.trust_proxy
        && headers
            .get("x-forwarded-proto")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.rsplit(',').next())
            .is_some_and(|v| v.trim().eq_ignore_ascii_case("https"));
    normalize_origin(&format!(
        "{}://{host}",
        if https { "https" } else { "http" }
    ))
}

/// A present `Origin` header must be our own origin.
pub(crate) fn origin_ok(headers: &HeaderMap, st: &AppState) -> bool {
    let mut all = headers.get_all(header::ORIGIN).iter();
    let Some(origin) = all.next() else {
        return true;
    };
    if all.next().is_some() {
        return false;
    }
    let Some(origin) = origin.to_str().ok().and_then(normalize_origin) else {
        return false;
    };
    own_origin(headers, st).is_some_and(|own| own == origin)
}

/// Rate limit, then for anything but GET/HEAD: the `X-GigCraft: 1` header
/// and a same-origin `Origin` (if sent).
pub async fn guard(State(st): State<Arc<AppState>>, req: Request, next: Next) -> Response {
    let ip = req
        .extensions()
        .get::<ClientIp>()
        .map_or_else(|| client_ip(&req, st.trust_proxy), |c| c.0);
    if let Err(secs) = lock(&st.rate).allow(ip, Instant::now()) {
        let mut e = ApiError::rate_limited(secs);
        e.message = format!("Too many requests. Try again in {secs} seconds.");
        return e.into_response();
    }
    if !matches!(*req.method(), Method::GET | Method::HEAD) {
        let marked = req
            .headers()
            .get(CSRF_HEADER)
            .is_some_and(|v| v.as_bytes() == b"1");
        if !marked {
            return ApiError::forbidden("This request needs the header X-GigCraft: 1.")
                .into_response();
        }
        if !origin_ok(req.headers(), &st) {
            return ApiError::forbidden("Requests from other sites are refused.").into_response();
        }
    }
    next.run(req).await
}

fn timestamp() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let rem = secs % 86_400;
    format!(
        "{}T{:02}:{:02}:{:02}Z",
        gigcraft_store::format_date(secs),
        rem / 3600,
        rem / 60 % 60,
        rem % 60
    )
}

/// One line per request on stderr: time, client, method, path (no query),
/// status, user, duration. Never bodies, cookies or passwords.
pub async fn log(State(st): State<Arc<AppState>>, mut req: Request, next: Next) -> Response {
    let start = Instant::now();
    let ip = client_ip(&req, st.trust_proxy);
    req.extensions_mut().insert(ClientIp(ip));
    let slot = UserSlot::default();
    req.extensions_mut().insert(slot.clone());
    let method = req.method().clone();
    let path: String = req.uri().path().chars().take(200).collect();
    let res = next.run(req).await;
    let user = slot.get().unwrap_or_else(|| "-".into());
    eprintln!(
        "{} {ip} {method} {path} {} {user} {}ms",
        timestamp(),
        res.status().as_u16(),
        start.elapsed().as_millis()
    );
    res
}

fn set(res: &mut Response, name: HeaderName, value: &'static str) {
    res.headers_mut()
        .insert(name, HeaderValue::from_static(value));
}

/// Security headers on every response; `no-store` for the API.
pub async fn headers(State(st): State<Arc<AppState>>, req: Request, next: Next) -> Response {
    let path = req.uri().path();
    let api = path == "/api" || path.starts_with("/api/");
    let mut res = next.run(req).await;
    set(&mut res, header::CONTENT_SECURITY_POLICY, CSP);
    set(&mut res, header::X_CONTENT_TYPE_OPTIONS, "nosniff");
    set(&mut res, header::REFERRER_POLICY, "no-referrer");
    set(&mut res, header::X_FRAME_OPTIONS, "DENY");
    set(
        &mut res,
        HeaderName::from_static("cross-origin-opener-policy"),
        "same-origin",
    );
    set(
        &mut res,
        HeaderName::from_static("cross-origin-resource-policy"),
        "same-origin",
    );
    set(
        &mut res,
        HeaderName::from_static("permissions-policy"),
        "camera=(), microphone=(), geolocation=()",
    );
    if api {
        set(&mut res, header::CACHE_CONTROL, "no-store");
    } else if !res.headers().contains_key(header::CACHE_CONTROL) {
        set(&mut res, header::CACHE_CONTROL, "no-cache");
    }
    if st.https() {
        set(
            &mut res,
            header::STRICT_TRANSPORT_SECURITY,
            "max-age=31536000",
        );
    }
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origins() {
        assert_eq!(
            normalize_origin("HTTPS://Band.Example.org:443/").as_deref(),
            Some("https://band.example.org")
        );
        assert_eq!(
            normalize_origin("http://localhost:8099").as_deref(),
            Some("http://localhost:8099")
        );
        assert_eq!(
            normalize_origin("http://[::1]:80").as_deref(),
            Some("http://[::1]")
        );
        assert_eq!(normalize_origin("https://x.org/path"), None);
        assert_eq!(normalize_origin("null"), None);
        assert_eq!(normalize_origin("ftp://x.org"), None);
        assert_eq!(normalize_origin("http://a@b.org"), None);
        assert_eq!(normalize_origin("http://b.org:99999"), None);
    }

    #[test]
    fn forwarded_for() {
        let mut req = Request::new(axum::body::Body::empty());
        req.extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([10, 0, 0, 2], 5000))));
        req.headers_mut().insert(
            "x-forwarded-for",
            HeaderValue::from_static("1.1.1.1, 203.0.113.9"),
        );
        assert_eq!(client_ip(&req, false), IpAddr::from([10, 0, 0, 2]));
        assert_eq!(client_ip(&req, true), IpAddr::from([203, 0, 113, 9]));
    }
}
