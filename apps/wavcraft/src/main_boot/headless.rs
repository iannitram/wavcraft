//! Headless subcommand executors: `convert`, `inspect`, `run`, and `mcp`.

use std::path::{Path, PathBuf};

/// Default session store folder for headless CLI subcommands when `--session-dir` is omitted.
pub(super) fn conversion_sessions_dir() -> PathBuf {
    std::env::var_os("WAVCRAFT_SESSION_DIR").map(PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join("wavcraft-sessions"))
}

/// `wavcraft convert <in> <out> [--bits 16|24|32]`: open `input` headless and save it to `output`.
pub(super) fn convert(input: &Path, output: &Path, bits: Option<u16>, sessions: PathBuf) -> Result<(), String> {
    use wavcraft_automation::{Backend, Request, SaveArgs, headless::Headless};
    use wavcraft_core::save::SampleType;
    let ty = bits.map(|b| match b {
        16 => SampleType::Int16,
        24 => SampleType::Int24,
        _ => SampleType::Int32,
    });
    let mut backend = Headless::new(sessions);
    backend.execute(&Request::Open(input.to_path_buf()))?;
    backend.execute(&Request::Save { path: Some(output.to_path_buf()), args: SaveArgs { ty, ..SaveArgs::default() } })?;
    Ok(())
}

/// `wavcraft inspect <file>`: the file's Properties rows, one `Key: value` line each. The document is
/// dropped when this returns, which removes its session folder.
pub(super) fn inspect(file: &Path, sessions: PathBuf) -> Result<String, String> {
    use std::fmt::Write as _;
    use wavcraft_core::{Document, io::OpenOptions};
    let opts = OpenOptions { sessions_root: Some(sessions), ..Default::default() };
    let doc =
        Document::open_in(file, &opts, &mut |_| {}, &std::sync::atomic::AtomicBool::new(false)).map_err(|e| format!("{}: {e}", file.display()))?;
    let mut text = String::new();
    for (key, value) in doc.properties() {
        let _ = writeln!(text, "{key}: {value}");
    }
    Ok(text)
}

/// `wavcraft run <script> <file> [-o <out>]`: open `file` headless, run the script text on it, and save to
/// `out` only when every line passed. With no `out` the script is only checked and nothing is written.
/// The document is dropped when this returns, which removes its session folder.
pub(super) fn run_script_file(script: &Path, file: Option<&Path>, out: Option<&Path>, sessions: PathBuf) -> Result<(), String> {
    use wavcraft_automation::{Backend, Request, SaveArgs, headless::Headless};
    let Some(file) = file else {
        return Err("usage: wavcraft run <script> <file> [-o <out>]".to_owned());
    };
    let text = std::fs::read_to_string(script).map_err(|e| format!("{}: {e}", script.display()))?;
    let mut backend = Headless::new(sessions);
    backend.execute(&Request::Open(file.to_path_buf()))?;
    backend.run_script(&text)?;
    if let Some(out) = out {
        backend.execute(&Request::Save { path: Some(out.to_path_buf()), args: SaveArgs::default() })?;
    }
    Ok(())
}

/// `wavcraft mcp`: answer MCP lines on standard input over a headless engine; `mcp --attach`: over the
/// running app's control port (`WAVCRAFT_CONTROL_PORT`). The connection is made before any line is read,
/// so a missing port fails at once.
pub(super) fn serve_mcp(attach: bool) -> Result<(), String> {
    if attach {
        let mut backend = wavcraft_automation::remote::Remote::from_env().map_err(|e| e.to_string())?;
        serve(&mut backend)
    } else {
        let mut backend = wavcraft_automation::headless::Headless::new(conversion_sessions_dir());
        serve(&mut backend)
    }
}

/// One MCP reply per input line, flushed as it is written; the end of standard input ends the loop.
fn serve(backend: &mut impl wavcraft_automation::Backend) -> Result<(), String> {
    use std::io::{BufRead, Write};
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    for line in stdin.lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        if let Some(reply) = wavcraft_automation::mcp::handle(&line, backend) {
            writeln!(out, "{reply}").map_err(|e| e.to_string())?;
            out.flush().map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}
