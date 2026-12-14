//! The web app's static files, built into the binary.

use axum::body::Body;
use axum::http::{HeaderValue, header};
use axum::response::Response;

const INDEX_HTML: &str = include_str!("../web/index.html");
const APP_CSS: &str = include_str!("../web/app.css");
const APP_JS: &str = include_str!("../web/app.js");
const CHORDS_JS: &str = include_str!("../web/chords.js");
const REFERENCE_JS: &str = include_str!("../web/reference.js");
const ICON_PNG: &[u8] = include_bytes!("../../../docs/img/icon.png");

fn file(body: &'static [u8], content_type: &'static str) -> Response {
    let mut res = Response::new(Body::from(body));
    res.headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    res
}

const JS: &str = "text/javascript; charset=utf-8";

pub async fn index() -> Response {
    file(INDEX_HTML.as_bytes(), "text/html; charset=utf-8")
}

pub async fn app_css() -> Response {
    file(APP_CSS.as_bytes(), "text/css; charset=utf-8")
}

pub async fn app_js() -> Response {
    file(APP_JS.as_bytes(), JS)
}

pub async fn chords_js() -> Response {
    file(CHORDS_JS.as_bytes(), JS)
}

pub async fn reference_js() -> Response {
    file(REFERENCE_JS.as_bytes(), JS)
}

pub async fn icon() -> Response {
    file(ICON_PNG, "image/png")
}
