//! N3.4: the ten editing tasks of N3.3 as MCP `tools/call` lines through `mcp::handle`, on a test
//! Backend (`WindowBackend`) that drives the real window's `control_request` on eframe's headless
//! context. The edit crossfades are set to none with PREF. The backend waits after OPEN and SAVE
//! the way `Remote` does: frames until the window settles, then LASTERROR. Each task has its own
//! check, read from the window's document or from the file it saves.

pub(super) use super::*;
use std::path::Path;
use std::time::Instant;

use serde_json::{Value, json};
use wavcraft_automation::mcp::handle;
use wavcraft_automation::{Backend, Request};
use wavcraft_core::DocState;

#[path = "n3_mcp_window_tests/tasks.rs"]
mod tasks;

const RATE: u32 = 48_000;
const FRAMES: u32 = 20_000;
/// One 16-bit step: the save rounds each sample to the nearest 1/32768.
pub(super) const LSB: f32 = 1.0 / 32768.0;

/// The window as a Backend: each request is one control line on the window, and OPEN and SAVE
/// wait for the window to settle before the answer is given.
pub(super) struct WindowBackend<'a> {
    pub(super) app: &'a mut WaveApp,
}

impl WindowBackend<'_> {
    /// The open document's state, if one is open.
    pub(super) fn document(&self) -> Option<&DocState> {
        self.app.editor.as_ref().map(|e| e.history.current().as_ref())
    }
}

/// Run frames until nothing is opening, saving or queued.
fn settle(app: &mut WaveApp) {
    let ctx = app.ctx.clone();
    let deadline = Instant::now() + std::time::Duration::from_secs(60);
    loop {
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            app.finish_opening();
            app.finish_saving(ui.ctx());
            app.pump_open_queue(ui.ctx());
        });
        output.textures_delta.clear();
        if app.opening.is_none() && app.saving.is_none() && app.open_queue.is_empty() && !app.open_after_save {
            return;
        }
        assert!(Instant::now() < deadline, "the window did not settle");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

impl Backend for WindowBackend<'_> {
    /// Run one automation request on the headless window.
    fn execute(&mut self, req: &Request) -> Result<String, String> {
        let ctx = self.app.ctx.clone();
        let answer = self.app.control_request(&req.line(), &ctx);
        if matches!(req, Request::Open(_) | Request::Save { .. }) && answer.starts_with("OK") {
            settle(self.app);
            let last = self.app.control_request("LASTERROR", &ctx);
            if last.trim() != "OK -" {
                return Err(last.strip_prefix("ERR ").unwrap_or(&last).to_string());
            }
        }
        match answer.strip_prefix("OK") {
            Some(text) => Ok(text.trim_start().to_string()),
            None => Err(answer.strip_prefix("ERR ").unwrap_or(&answer).to_string()),
        }
    }
}

/// A 16-bit, 48000 Hz, stereo WAV, `FRAMES` long. Channel 0 at frame i is `100 * ((i % 100) + 1)`
/// (100 to 10000, never 0); channel 1 is its negative.
pub(super) fn write_wav(path: &Path) {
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

/// Send one `tools/call` through `handle` on the window backend and parse the reply.
pub(super) fn call(head: &mut WindowBackend<'_>, id: u64, name: &str, args: Value) -> Value {
    let line = json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
        "params": {"name": name, "arguments": args}})
    .to_string();
    let out = handle(&line, head).expect("a reply");
    serde_json::from_str(&out).expect("the reply is JSON")
}

/// The reply text of a call that must succeed.
pub(super) fn text(res: &Value) -> String {
    assert_eq!(res["result"]["isError"], false, "a tool failed: {res}");
    res["result"]["content"][0]["text"].as_str().expect("a text reply").to_string()
}

/// Frames `start..start + n` of channel `ch` of the open document.
pub(super) fn read(head: &WindowBackend<'_>, ch: usize, start: u64, n: usize) -> Vec<f32> {
    let doc: &DocState = head.document().expect("a document is open");
    let mut out = vec![0.0f32; n];
    let got = doc.read(ch, start, &mut out).expect("read the document");
    assert_eq!(got, n, "the document ends before frame {}", start + n as u64);
    out
}

/// Select the frame range `start..end` via MCP.
pub(super) fn select(head: &mut WindowBackend<'_>, id: u64, start: u64, end: u64) {
    let res = call(head, id, "select", json!({"start": start, "end": end}));
    assert_eq!(text(&res), format!("selection={start}-{end}"));
}

/// One control line on the window, as the channel's reader would run it.
pub(super) fn ask(app: &mut WaveApp, line: &str) -> String {
    let ctx = app.ctx.clone();
    app.control_request(line, &ctx)
}
