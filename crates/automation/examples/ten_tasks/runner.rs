//! Fixture generation and MCP task runner for `ten_tasks`.

use std::path::Path;

use serde_json::{Value, json};
use wavcraft_automation::headless::Headless;
use wavcraft_automation::mcp::handle;
use wavcraft_core::doc::edit::Crossfades;

const RATE: u32 = 48_000;
const FRAMES: u32 = 20_000;

/// A 16-bit, 48000 Hz, stereo WAV, `FRAMES` long. Channel 0 at frame i is `100 * ((i % 100) + 1)`
/// (100 to 10000, never 0); channel 1 is its negative.
pub(super) fn write_wav(path: &Path) -> Result<(), String> {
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
    std::fs::write(path, out).map_err(|e| format!("write {}: {e}", path.display()))
}

/// One headless backend, and the id of the last `tools/call` sent through it.
struct Run {
    head: Headless,
    id: u64,
}

impl Run {
    /// Send one `tools/call`. `label` names the task in an error message.
    fn tool(&mut self, label: &str, name: &str, args: Value) -> Result<(), String> {
        self.id += 1;
        let line = json!({"jsonrpc": "2.0", "id": self.id, "method": "tools/call",
            "params": {"name": name, "arguments": args}})
        .to_string();
        let out = handle(&line, &mut self.head).ok_or_else(|| format!("task {label}: {name} gave no reply"))?;
        let res: Value = serde_json::from_str(&out).map_err(|e| format!("task {label}: the reply to {name} is not JSON: {e}"))?;
        if res["result"]["isError"] != false {
            return Err(format!("task {label}: {name} failed: {res}"));
        }
        Ok(())
    }

    /// Send a `select` tool call covering `[start, end)`.
    fn select(&mut self, label: &str, start: u64, end: u64) -> Result<(), String> {
        self.tool(label, "select", json!({"start": start, "end": end}))
    }

    /// Save the open document as `dir/name`.
    fn save(&mut self, dir: &Path, name: &str) -> Result<(), String> {
        let path = dir.join(name);
        self.tool(name, "save", json!({"path": path.to_string_lossy()}))
    }
}

/// Run the ten tasks into `dir`, with `sessions` as the scratch sessions folder.
pub(super) fn run_tasks(dir: &Path, sessions: &Path) -> Result<(), String> {
    let mut run = Run { head: Headless::with_crossfades(sessions, Crossfades::NONE), id: 0 };
    let source = dir.join("source.wav");
    let names = &super::NAMES;

    // 1. open
    run.tool(names[0], "open", json!({"path": source.to_string_lossy()}))?;
    run.save(dir, names[0])?;

    // 2. select
    run.select(names[1], 1000, 2000)?;
    run.save(dir, names[1])?;

    // 3. delete
    run.tool(names[2], "action", json!({"name": "edit.delete"}))?;
    run.save(dir, names[2])?;

    // 4. silence
    run.select(names[3], 0, 500)?;
    run.tool(names[3], "action", json!({"name": "edit.silence"}))?;
    run.save(dir, names[3])?;

    // 5. gain
    run.select(names[4], 500, 1000)?;
    run.tool(names[4], "effect", json!({"name": "gain", "args": "gain_db=-6.0206"}))?;
    run.save(dir, names[4])?;

    // 6. normalize: an empty selection runs on the whole file
    run.select(names[5], 0, 0)?;
    run.tool(names[5], "effect", json!({"name": "normalize", "args": "unit=dB db=-2"}))?;
    run.save(dir, names[5])?;

    // 7. fade in
    run.select(names[6], 0, 1000)?;
    run.tool(names[6], "action", json!({"name": "effect.fadeIn.linear"}))?;
    run.save(dir, names[6])?;

    // 8. invert
    run.select(names[7], 2000, 3000)?;
    run.tool(names[7], "effect", json!({"name": "invert"}))?;
    run.save(dir, names[7])?;

    // 9. add marker
    run.select(names[8], 5000, 5000)?;
    run.tool(names[8], "action", json!({"name": "marker.add"}))?;
    run.save(dir, names[8])?;

    // 10. save, with no edit
    run.save(dir, names[9])
}
