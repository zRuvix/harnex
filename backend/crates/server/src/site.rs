//! The app itself. It is built into the program, so there is nothing to install beside it.

use axum::{
    body::Body,
    http::{StatusCode, Uri, header},
    response::{IntoResponse, Response},
};
use rust_embed::RustEmbed;

#[derive(RustEmbed)]
#[folder = "../../../frontend/dist"]
#[allow_missing = true]
struct Site;

const POLICY: &str = "default-src 'self'; img-src 'self' blob: data:; style-src 'self' 'unsafe-inline'; font-src 'self' data:; connect-src 'self'; object-src 'none'; frame-ancestors 'none'; base-uri 'none'";

pub(crate) async fn serve(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };
    let Some(file) = Site::get(path) else {
        let hint = if Site::get("index.html").is_none() { "The app is not built yet. Run `npm run build` in the Harnex folder, and build the backend again." } else { "There is nothing here" };
        return (StatusCode::NOT_FOUND, hint).into_response();
    };
    // Built files carry a fingerprint in their name, so they never change. The page itself does.
    let keep = if path.starts_with("assets/") { "public, max-age=31536000, immutable" } else { "no-cache" };
    // What the page asks for first is on its way before the page can ask.
    let soon = (path == "index.html").then_some([(header::LINK, "</api/hello>; rel=preload; as=fetch; crossorigin")]);
    (soon, [(header::CONTENT_TYPE, mime(path)), (header::CACHE_CONTROL, keep), (header::CONTENT_SECURITY_POLICY, POLICY), (header::X_CONTENT_TYPE_OPTIONS, "nosniff"), (header::REFERRER_POLICY, "no-referrer")], Body::from(file.data.into_owned())).into_response()
}

fn mime(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or_default() {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "woff2" => "font/woff2",
        "json" => "application/json",
        _ => "application/octet-stream",
    }
}
