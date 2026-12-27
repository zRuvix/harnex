//! HarneX Agent: a coding agent of Harnex's own.
//!
//! It talks to models directly, at whatever endpoints the person added, in the language each of
//! them speaks. To Harnex it is an agent like any other: a program of its own that speaks the Agent
//! Client Protocol. So it asks before it does something, works in a copy, and can be reviewed the
//! same way.
//!
//! What makes it quick: it is part of Harnex and starts at once, it looks through files by itself
//! instead of starting programs for that, it begins to read while the model is still writing, and
//! what was sent once stays the same, so that providers can take it from their cache.

mod acp;
mod compact;
mod config;
mod edit;
mod fetch;
mod hooks;
mod know;
mod mcp;
mod search;
mod shell;
mod store;
mod tools;
mod turn;
mod wire;

pub use acp::run;
pub use config::{ Endpoint, META, Model, Setup};
pub use wire::models;

/// The id it has in the list of programs.
pub const ID: &str = "hx";
/// What people call it.
pub const NAME: &str = "HarneX Agent";
