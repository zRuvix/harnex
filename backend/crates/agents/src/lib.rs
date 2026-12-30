//! Coding agents, whatever they are called.
//!
//! Harnex speaks one language with all of them: the Agent Client Protocol, JSON-RPC over the
//! program's own input and output. Grok Build, OpenCode, Gemini CLI, Copilot and
//! many more are spoken to in it. Claude Code, Codex and Pi have languages of their own, which
//! `claude.rs`, `codex.rs` and `pi.rs` translate, with the program itself behind them and nothing in
//! between. Nothing else in Harnex knows which one it talks to.

pub mod bridge;
mod catalog;
mod claude;
mod codex;
pub mod demo;
mod direct;
mod launch;
mod look;
mod old;
mod path;
pub mod local_http;
mod peer;
mod pi;
mod pipes;
mod provider;
mod session;

pub use catalog::{App, HARNESSES, Harness, Helpers, Kind, Knob, OWN, apps, draws, harness, is_demo, name_of};
pub use launch::{Launch, Setup, launch, split};
pub use look::{Account, Limit, account, latest, limits, update, version};
pub use old::{OldChat, OldWords, old_chats, old_words};
pub use path::{Look, find};
pub use peer::{Call, Peer};
pub use provider::{Door, Format, PRESETS, Preset, Provider};
pub use session::{Block, Helper, Incoming, Link, McpAccess, Opened, Opt, Pick, Picture, Tool, ToolState, Turn};

/// What the programs run on that Harnex starts of itself. There can be many, and they mostly wait.
pub fn small_runtime() -> std::io::Result<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build()
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0} is not on this computer")]
    Missing(String),
    #[error("It did not start: {0}")]
    Start(#[from] std::io::Error),
    #[error("Sign in to it first, in a terminal of your own")]
    SignIn,
    #[error("{0}")]
    Said(String),
    #[error("It stopped. {0}")]
    Gone(String),
    #[error("It did not answer in time")]
    Slow,
}
pub type Result<T> = std::result::Result<T, Error>;
