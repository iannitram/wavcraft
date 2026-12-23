//! MCP over newline-delimited JSON-RPC 2.0: one message per line in, at most one reply line out.
//!
//! [`handle`] answers `initialize`, `ping`, `tools/list` and `tools/call`. A notification (a message with no `id`)
//! gets no reply. A line that is not JSON gets `-32700` with a null id; an unknown method gets
//! `-32601`. Every reply echoes the request's id (number, string or null). Replies carry no
//! trailing newline: the caller writes one after each.
//!
//! `tools/call` runs the tool's [`Request`](crate::Request) on the backend and answers with the
//! reply as text; a backend error is an `isError` result, not a protocol error. An unknown tool
//! name gets `-32602`.

mod call;
mod tools;

use serde_json::{Value, json};

use self::call::call;
use self::tools::tools;
use crate::Backend;

const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
pub(super) const INVALID_PARAMS: i64 = -32602;

/// The protocol versions this server speaks, newest first. `initialize` echoes the client's
/// version when it is listed here, and otherwise answers with the newest one, as the MCP
/// lifecycle rules ask. 2025-03-26 is left out: it requires JSON-RPC batches, which this server
/// does not read.
const SUPPORTED_PROTOCOL_VERSIONS: [&str; 2] = ["2025-06-18", "2024-11-05"];

/// Answer one line of MCP traffic. `None` means there is nothing to send back (a blank line or
/// a notification).
pub fn handle(line: &str, backend: &mut impl Backend) -> Option<String> {
    let line = line.trim();
    if line.is_empty() {
        return None;
    }
    let msg: Value = match serde_json::from_str(line) {
        Ok(msg) => msg,
        Err(_) => return Some(error_reply(Value::Null, PARSE_ERROR, "Parse error")),
    };
    let Value::Object(obj) = &msg else {
        return Some(error_reply(Value::Null, INVALID_REQUEST, "Invalid Request"));
    };
    // A message without an id is a notification: it is never answered, whatever its method.
    let id = obj.get("id")?.clone();
    if !(id.is_null() || id.is_number() || id.is_string()) {
        return Some(error_reply(Value::Null, INVALID_REQUEST, "Invalid Request"));
    }
    let Some(method) = obj.get("method").and_then(Value::as_str) else {
        return Some(error_reply(id, INVALID_REQUEST, "Invalid Request"));
    };
    let params = obj.get("params").unwrap_or(&Value::Null);
    Some(match method {
        "initialize" => match params.get("protocolVersion").and_then(Value::as_str) {
            Some(requested) => result_reply(
                id,
                json!({
                    "protocolVersion": negotiate_version(requested),
                    "capabilities": { "tools": {} },
                    "serverInfo": { "name": "wavcraft", "version": env!("CARGO_PKG_VERSION") },
                }),
            ),
            None => error_reply(id, INVALID_PARAMS, "initialize needs protocolVersion"),
        },
        "ping" => result_reply(id, json!({})),
        "tools/list" => result_reply(id, json!({ "tools": tools() })),
        "tools/call" => call(id, params, backend),
        _ => error_reply(id, METHOD_NOT_FOUND, "Method not found"),
    })
}

/// The version `initialize` answers with: the client's own when this server supports it,
/// otherwise the newest version this server supports.
fn negotiate_version(requested: &str) -> &'static str {
    SUPPORTED_PROTOCOL_VERSIONS.iter().copied().find(|v| *v == requested).unwrap_or(SUPPORTED_PROTOCOL_VERSIONS[0])
}

pub(super) fn result_reply(id: Value, result: Value) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string()
}

pub(super) fn error_reply(id: Value, code: i64, message: &str) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } }).to_string()
}
