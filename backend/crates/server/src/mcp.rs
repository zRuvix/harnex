//! The Model Context Protocol, as far as a server with nothing but tools needs it: one POST, one
//! answer in JSON. Which agent is asking follows from its key.

use crate::{App, guard::bearer};
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use harnex_engine::{call_tool, tool_list};
use serde_json::{Value, json};

/// Those whose tool calls look the same as ours. The agent's own choice is taken when it is one of them.
const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

pub(crate) async fn serve(State(app): State<App>, headers: HeaderMap, Json(message): Json<Value>) -> Response {
    let Some((room, agent)) = bearer(&headers).and_then(|key| app.engine.who(key)) else { return StatusCode::UNAUTHORIZED.into_response() };
    let id = message["id"].clone();
    if id.is_null() {
        // It only lets us know something.
        return StatusCode::ACCEPTED.into_response();
    }
    let params = &message["params"];
    let result = match message["method"].as_str().unwrap_or_default() {
        "initialize" => {
            let wanted = params["protocolVersion"].as_str().unwrap_or_default();
            json!({
                "protocolVersion": VERSIONS.iter().find(|version| **version == wanted).unwrap_or(&VERSIONS[0]),
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "harnex", "title": "Harnex", "version": env!("CARGO_PKG_VERSION") },
                "instructions": "Talk to the other agents and to the person, share files and pictures, and use the browser.",
            })
        }
        "ping" => json!({}),
        "tools/list" => json!({ "tools": tool_list(&room, &agent) }),
        "tools/call" => call_tool(&room, &agent, params["name"].as_str().unwrap_or_default(), &params["arguments"]).await,
        method => return Json(json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": format!("There is no {method} here") } })).into_response(),
    };
    Json(json!({ "jsonrpc": "2.0", "id": id, "result": result })).into_response()
}
