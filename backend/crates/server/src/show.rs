//! Shows a file of the project. Nothing in it can run: a page is shown as its text.

use axum::{
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use std::{io::SeekFrom, path::PathBuf};
use tokio::io::{AsyncReadExt, AsyncSeekExt};

/// A film comes in pieces of this size, so that it starts at once and can jump.
const PIECE: u64 = 4 * 1024 * 1024;

fn mime(name: &str) -> Option<&'static str> {
    Some(match name.rsplit('.').next()?.to_ascii_lowercase().as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "bmp" => "image/bmp",
        "ico" => "image/x-icon",
        "svg" => "image/svg+xml",
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "ogv" => "video/ogg",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "ogg" | "oga" => "audio/ogg",
        "m4a" => "audio/mp4",
        "flac" => "audio/flac",
        _ => return None,
    })
}

/// `bytes=5-` or `bytes=5-9` or `bytes=-5`, as the first and the last byte. Nothing for one that lies outside.
fn span(range: &str, size: u64) -> Option<(u64, u64)> {
    let (from, to) = range.strip_prefix("bytes=")?.split_once('-')?;
    let last = size.checked_sub(1)?;
    let (from, to) = if from.is_empty() { (size.saturating_sub(to.parse().ok()?), last) } else { (from.parse().ok()?, to.parse().unwrap_or(last).min(last)) };
    (from <= to).then_some((from, to.min(from.saturating_add(PIECE - 1))))
}

pub(crate) async fn file(place: PathBuf, range: Option<&str>) -> std::io::Result<Response> {
    let mut file = tokio::fs::File::open(&place).await?;
    let size = file.metadata().await?.len();
    let kind = mime(&place.to_string_lossy());
    let guard = [(header::X_CONTENT_TYPE_OPTIONS, "nosniff"), (header::CONTENT_SECURITY_POLICY, "sandbox; default-src 'none'; style-src 'unsafe-inline'"), (header::CACHE_CONTROL, "no-cache"), (header::ACCEPT_RANGES, "bytes")];
    if let (Some(range), Some(kind)) = (range, kind) {
        let Some((from, to)) = span(range, size) else { return Ok((StatusCode::RANGE_NOT_SATISFIABLE, [(header::CONTENT_RANGE, format!("bytes */{size}"))]).into_response()) };
        file.seek(SeekFrom::Start(from)).await?;
        let mut piece = vec![];
        file.take(to - from + 1).read_to_end(&mut piece).await?;
        return Ok((StatusCode::PARTIAL_CONTENT, guard, [(header::CONTENT_TYPE, kind.to_string()), (header::CONTENT_RANGE, format!("bytes {from}-{to}/{size}"))], piece).into_response());
    }
    let mut bytes = Vec::with_capacity(size as usize);
    file.read_to_end(&mut bytes).await?;
    let kind = kind.unwrap_or(if !bytes.contains(&0) && std::str::from_utf8(&bytes).is_ok() { "text/plain; charset=utf-8" } else { "application/octet-stream" });
    Ok((guard, [(header::CONTENT_TYPE, kind)], bytes).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pieces_stay_inside_the_file() {
        assert_eq!(span("bytes=0-", 10), Some((0, 9)));
        assert_eq!(span("bytes=2-4", 10), Some((2, 4)));
        assert_eq!(span("bytes=-3", 10), Some((7, 9)));
        assert_eq!(span("bytes=5-99", 10), Some((5, 9)));
        assert_eq!(span("bytes=0-", PIECE * 2), Some((0, PIECE - 1)));
        for wrong in ["bytes=10-", "bytes=4-2", "bytes=a-b", "lines=1-2"] {
            assert_eq!(span(wrong, 10), None, "{wrong}");
        }
        assert_eq!(span("bytes=0-", 0), None);
    }
}
