//! Times in words.

/// `now`, `5 min ago`, `3 h ago`.
pub fn ago(at: i64, now: i64) -> String {
    let past = (now - at + 30_000) / 60_000;
    match past {
        ..1 => "now".into(),
        1..60 => format!("{past} min ago"),
        60..1440 => format!("{} h ago", (past + 30) / 60),
        1440..2880 => "yesterday".into(),
        _ => format!("{} days ago", (past + 720) / 1440),
    }
}
/// How long something took.
pub fn long(from: i64, to: i64) -> String {
    let time = ((to - from + 30_000) / 60_000).max(1);
    if time < 60 { format!("{time} min") } else { format!("{} h {} min", time / 60, time % 60) }
}
