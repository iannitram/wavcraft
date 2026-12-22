//! MCP `tools/call` tests executed against a headless backend.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use wavcraft_automation::headless::Headless;
use wavcraft_automation::mcp::handle;
use wavcraft_automation::{Backend, Request};

const RATE: u32 = 48_000;
const FRAMES: u32 = 20_000;

/// Create and return a clean scratch directory for a single test.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wavcraft-mcp-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    dir
}

/// A 16-bit, 48000 Hz, stereo WAV of silence, `FRAMES` long.
fn write_wav(path: &Path) {
    let data_len = FRAMES * 2 * 2;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 4).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    out.resize(out.len() + data_len as usize, 0);
    std::fs::write(path, out).expect("write the test WAV");
}

/// Send one `tools/call` through `handle` on a headless backend and parse the reply.
fn call(head: &mut Headless, id: u64, name: &str, args: Value) -> Value {
    let line = json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
        "params": {"name": name, "arguments": args}})
    .to_string();
    let out = handle(&line, head).expect("a reply");
    serde_json::from_str(&out).expect("the reply is JSON")
}

#[test]
fn a_call_returns_the_backend_reply() {
    let dir = scratch("reply");
    let wav = dir.join("tone.wav");
    write_wav(&wav);
    let mut head = Headless::new(dir.join("sessions"));

    let opened = call(&mut head, 3, "open", json!({"path": wav.to_string_lossy()}));
    assert_eq!(opened["result"]["isError"], false, "{opened}");

    let res = call(&mut head, 4, "select", json!({"start": 10, "end": 20}));
    assert_eq!(res["id"], 4);
    assert_eq!(res["result"]["isError"], false);
    assert_eq!(res["result"]["content"][0]["type"], "text");
    assert_eq!(res["result"]["content"][0]["text"], "selection=10-20");
}

#[test]
fn a_backend_error_is_an_is_error_result() {
    let dir = scratch("error");
    let mut head = Headless::new(dir.join("sessions"));

    let res = call(&mut head, 5, "action", json!({"name": "edit.nope"}));
    assert_eq!(res["result"]["isError"], true, "{res}");
    let text = res["result"]["content"][0]["text"].as_str().expect("a text");
    assert!(text.contains("no action named"), "{text}");
    assert!(res.get("error").is_none(), "a tool failure is not a protocol error: {res}");
}

#[test]
fn list_effects_names_gain() {
    let dir = scratch("effects");
    let mut head = Headless::new(dir.join("sessions"));

    let res = call(&mut head, 6, "list_effects", json!({}));
    assert_eq!(res["result"]["isError"], false, "{res}");
    let text = res["result"]["content"][0]["text"].as_str().expect("a text");
    assert!(text.contains("gain [gain_db="), "{text}");
}

#[test]
fn an_unknown_tool_is_error_minus_32602() {
    let dir = scratch("unknown");
    let mut head = Headless::new(dir.join("sessions"));

    let res = call(&mut head, 8, "nope", json!({}));
    assert_eq!(res["error"]["code"], -32602, "{res}");
    assert!(res.get("result").is_none(), "{res}");
}

/// A backend that records the requests it is sent and answers `ok`.
struct Recording(Vec<Request>);

impl Backend for Recording {
    /// Keep the request; answer with an empty reply.
    fn execute(&mut self, req: &Request) -> Result<String, String> {
        self.0.push(req.clone());
        Ok(String::new())
    }
}

#[test]
fn save_passes_the_mp3_bitrate_on() {
    let mut rec = Recording(Vec::new());
    let line = json!({"jsonrpc": "2.0", "id": 9, "method": "tools/call",
        "params": {"name": "save", "arguments": {"path": "out.mp3", "bitrate": 320}}})
    .to_string();
    let res: Value = serde_json::from_str(&handle(&line, &mut rec).expect("a reply")).expect("JSON");
    assert_eq!(res["result"]["isError"], false, "{res}");
    match rec.0.as_slice() {
        [Request::Save { args, .. }] => assert_eq!(args.bitrate, Some(320)),
        other => panic!("one save request expected, got {other:?}"),
    }
}

#[test]
fn save_rejects_a_bitrate_that_is_not_a_number() {
    let mut rec = Recording(Vec::new());
    let line = json!({"jsonrpc": "2.0", "id": 10, "method": "tools/call",
        "params": {"name": "save", "arguments": {"path": "out.mp3", "bitrate": "fast"}}})
    .to_string();
    let res: Value = serde_json::from_str(&handle(&line, &mut rec).expect("a reply")).expect("JSON");
    assert_eq!(res["result"]["isError"], true, "{res}");
    assert!(rec.0.is_empty(), "a bad bitrate must not reach the backend");
}
