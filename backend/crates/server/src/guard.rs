//! Who may come in.

use crate::App;
use axum::{
    extract::{Request, State},
    http::{HeaderMap, Method, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Redirect, Response},
};

/// A page elsewhere can point its own name at this computer. Its name is then in the request, and not ours.
pub(crate) async fn host(State(app): State<App>, request: Request, next: Next) -> Response {
    let host = request.headers().get(header::HOST).and_then(|host| host.to_str().ok()).unwrap_or_default();
    if [format!("127.0.0.1:{}", app.port), format!("localhost:{}", app.port)].iter().any(|own| own == host) || is_dev(&format!("http://{host}")) {
        next.run(request).await
    } else {
        StatusCode::MISDIRECTED_REQUEST.into_response()
    }
}

/// While the app is being built it comes from Vite, which passes its calls on to here.
fn is_dev(origin: &str) -> bool {
    std::env::var("HARNEX_DEV_ORIGIN").is_ok_and(|dev| dev == origin)
}

pub(crate) async fn person(State(app): State<App>, request: Request, next: Next) -> Response {
    let headers = request.headers();
    let origin = headers.get(header::ORIGIN).and_then(|origin| origin.to_str().ok());
    let asks = request.method() != Method::GET || headers.contains_key(header::UPGRADE);
    let ours = |origin: &str| origin == format!("http://127.0.0.1:{}", app.port) || origin == format!("http://localhost:{}", app.port) || is_dev(origin);
    if asks && origin.is_some_and(|origin| !ours(origin)) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if let Some(key) = request.uri().query().and_then(|query| query.split('&').find_map(|pair| pair.strip_prefix("key=")))
        && same(key, &app.key) {
            // From here on the key is a cookie that no script can read, and it is out of the address.
            let cookie = format!("harnex_{}={}; Path=/; HttpOnly; SameSite=Strict", app.port, app.key);
            return ([(header::SET_COOKIE, cookie)], Redirect::to("/")).into_response();
        }
    if key_of(headers, app.port).is_some_and(|key| same(key, &app.key)) {
        return next.run(request).await;
    }
    (StatusCode::UNAUTHORIZED, "Open Harnex from its own window, or with the address it showed when it started.").into_response()
}

fn key_of(headers: &HeaderMap, port: u16) -> Option<&str> {
    let name = format!("harnex_{port}");
    let cookie = headers.get(header::COOKIE).and_then(|cookie| cookie.to_str().ok()).and_then(|all| all.split("; ").find_map(|pair| pair.split_once('=').filter(|(key, _)| *key == name).map(|(_, value)| value)));
    cookie.or_else(|| bearer(headers))
}

pub(crate) fn bearer(headers: &HeaderMap) -> Option<&str> {
    headers.get(header::AUTHORIZATION)?.to_str().ok()?.strip_prefix("Bearer ")
}

/// Takes the same time for every wrong key.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |all, (a, b)| all | (a ^ b)) == 0
}
