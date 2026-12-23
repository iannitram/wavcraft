//! Ten editing tasks through the MCP handler on the headless backend, with no window. Each task
//! is one `tools/call` line through `handle`, and each has its own check, read from the document
//! or from the file it saves.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;

use serde_json::{Value, json};
use wavcraft_automation::headless::Headless;
use wavcraft_automation::mcp::handle;
use wavcraft_core::DocState;

#[path = "mcp_tasks/checker.rs"]
mod checker;
#[path = "mcp_tasks/tasks.rs"]
mod tasks;
#[allow(dead_code)]
#[path = "../examples/ten_tasks.rs"]
mod ten_tasks;

const RATE: u32 = 48_000;
const FRAMES: u32 = 20_000;
/// One 16-bit step: the save rounds each sample to the nearest 1/32768.
pub(crate) const LSB: f32 = 1.0 / 32768.0;

/// A 16-bit, 48000 Hz, stereo WAV, `FRAMES` long. Channel 0 at frame i is `100 * ((i % 100) + 1)`
/// (100 to 10000, never 0); channel 1 is its negative.
pub(crate) fn write_wav(path: &Path) {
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
    for i in 0..FRAMES {
        let v = (100 * ((i % 100) + 1)) as i16;
        out.extend_from_slice(&v.to_le_bytes());
        out.extend_from_slice(&(-v).to_le_bytes());
    }
    std::fs::write(path, out).expect("write the test WAV");
}

/// Send one `tools/call` through `handle` on a headless backend and parse the reply.
pub(crate) fn call(head: &mut Headless, id: u64, name: &str, args: Value) -> Value {
    let line = json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
        "params": {"name": name, "arguments": args}})
    .to_string();
    let out = handle(&line, head).expect("a reply");
    serde_json::from_str(&out).expect("the reply is JSON")
}

/// The reply text of a call that must succeed.
pub(crate) fn text(res: &Value) -> String {
    assert_eq!(res["result"]["isError"], false, "a tool failed: {res}");
    res["result"]["content"][0]["text"].as_str().expect("a text reply").to_string()
}

/// Frames `start..start + n` of channel `ch` of the open document.
pub(crate) fn read(head: &Headless, ch: usize, start: u64, n: usize) -> Vec<f32> {
    let doc: &DocState = head.document().expect("a document is open");
    let mut out = vec![0.0f32; n];
    let got = doc.read(ch, start, &mut out).expect("read the document");
    assert_eq!(got, n, "the document ends before frame {}", start + n as u64);
    out
}

/// Select the frame range `[start, end)` through the MCP `select` tool.
pub(crate) fn select(head: &mut Headless, id: u64, start: u64, end: u64) {
    let res = call(head, id, "select", json!({"start": start, "end": end}));
    assert_eq!(text(&res), format!("selection={start}-{end}"));
}
