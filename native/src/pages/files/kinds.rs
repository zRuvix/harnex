//! What a file is, by its name or by what it says of itself.

fn ends(path: &str, with: &[&str]) -> bool {
    path.rsplit_once('.').is_some_and(|(_, end)| with.contains(&end.to_lowercase().as_str()))
}
pub fn is_picture(path: &str) -> bool {
    ends(path, &["png", "jpg", "jpeg", "gif", "webp", "bmp", "ico", "svg"])
}
/// A film or a sound. Another program plays those.
pub fn plays(path: &str) -> bool {
    ends(path, &["mp4", "m4v", "webm", "mov", "ogv", "mp3", "wav", "ogg", "oga", "m4a", "flac"])
}
pub fn icon_of(path: &str) -> &'static str {
    if is_picture(path) { "picture" } else if plays(path) { "play" } else if ends(path, &["ts", "tsx", "js", "jsx", "mjs", "cjs", "rs", "py", "go", "java", "kt", "swift", "c", "h", "cpp", "cs", "rb", "php", "htm", "html", "css", "scss", "vue", "svelte", "json", "yml", "yaml", "toml", "sh", "ps1", "sql", "glsl"]) { "code" } else { "file" }
}
pub fn kind_of(mime: &str) -> &'static str {
    if mime.starts_with("image/") { "picture" } else if ["json", "javascript", "html", "xml", "x-"].iter().any(|part| mime.contains(part)) { "code" } else { "file" }
}
pub fn is_text(mime: &str) -> bool {
    mime.starts_with("text/") || ["json", "xml", "javascript"].iter().any(|part| mime.contains(part))
}
pub fn size_of(bytes: u64) -> String {
    match bytes { 0..1000 => format!("{bytes} bytes"), 1000..1_000_000 => format!("{} KB", (bytes as f64 / 1000.0).round()), _ => format!("{:.1} MB", bytes as f64 / 1e6) }
}
pub fn name_in(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}
