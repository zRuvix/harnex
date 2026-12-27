//! Commands of the person's own that run before or after something is done. They come only from the
//! person's folder: a project cannot bring any along.

use crate::shell;
use serde::Deserialize;
use serde_json::Value;
use std::{path::Path, process::Stdio, time::Duration};
use tokio::io::AsyncWriteExt;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Hooks {
    /// Before a tool. One that ends with 2 stops it, and what it wrote is the reason.
    pub before: Vec<Hook>,
    pub after: Vec<Hook>,
    /// When the work is done. One that ends with 2 sends the agent back to it.
    pub end: Vec<Hook>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Hook {
    /// Names of tools with `|` between them. Empty for all.
    pub tool: String,
    pub run: String,
    pub seconds: Option<u64>,
}

impl Hooks {
    pub fn read(home: &Path) -> Self {
        let file = home.join("hooks.json");
        let Ok(text) = std::fs::read_to_string(&file) else { return Self::default() };
        serde_json::from_str(&text).unwrap_or_else(|why| { eprintln!("{} cannot be read: {why}", file.display()); Self::default() })
    }
}

/// Runs those that fit. Gives back what one of them has against it.
pub async fn run(hooks: &[Hook], tool: &str, about: &Value, cwd: &Path) -> Result<(), String> {
    for hook in hooks.iter().filter(|hook| hook.tool.is_empty() || hook.tool.split('|').any(|name| name.trim() == tool)) {
        let Ok(mut child) = shell::in_shell(&hook.run, cwd).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn() else { continue };
        if let Some(mut input) = child.stdin.take() {
            let _ = input.write_all(about.to_string().as_bytes()).await;
        }
        let group = shell::Group::of(&child);
        match tokio::time::timeout(Duration::from_secs(hook.seconds.unwrap_or(60)), child.wait_with_output()).await {
            Ok(Ok(out)) if out.status.code() == Some(2) => {
                let why = String::from_utf8_lossy(&out.stderr).trim().to_string();
                return Err(if why.is_empty() { "A hook of the person stopped it.".into() } else { shell::middle(&why, 8000) });
            }
            Err(_) => group.kill(),
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn one_can_say_no() {
        let hooks: Hooks = serde_json::from_str(r#"{"before":[{"tool":"write|edit","run":"echo not here >&2; exit 2"},{"run":"exit 1"}]}"#).unwrap();
        let cwd = std::env::temp_dir();
        assert_eq!(run(&hooks.before, "edit", &Value::Null, &cwd).await, Err("not here".into()));
        assert_eq!(run(&hooks.before, "read", &Value::Null, &cwd).await, Ok(()));
    }
}
