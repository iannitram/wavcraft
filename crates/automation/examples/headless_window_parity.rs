#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! N1.7: the same steps through a running app and through `Headless`, then the two saved files
//! compared sample for sample.
//!
//! The running app is reached over its control channel with `Remote::from_env` (the environment
//! names the port and the token file; `bash tools/checks/1107-headless-window-parity.sh` starts
//! the app and runs this). Both sides do the same: OPEN a 16-bit WAV, `SELECT 1000 2000`,
//! `ACTION edit.delete`, `SELECT 0 500`, `EFFECT invert`, then a bare SAVE in place. The two
//! saved files are read back by a fresh `Headless` and compared; the in-process version of this
//! check is `apps/wavcraft/src/n1_parity_tests.rs`.
//!
//! Usage: `headless_window_parity <work-folder>` (the folder must exist). Stdout ends with
//! `same=1 frames=9000` and the exit code is 0 when the two files match.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use wavcraft_automation::headless::Headless;
use wavcraft_automation::remote::Remote;
use wavcraft_automation::{Backend, Request, SaveArgs};

#[path = "headless_window_parity/io.rs"]
mod io;

/// Frames in the source file.
const SOURCE_FRAMES: usize = 10_000;
/// Frames left after the delete of 1000 frames.
const EXPECTED_FRAMES: usize = 9_000;
/// The steps between OPEN and SAVE.
const STEPS: [&str; 4] = ["SELECT 1000 2000", "ACTION edit.delete", "SELECT 0 500", "EFFECT invert"];

/// Connect to the running app, retrying for up to 20 seconds: it may not be listening yet.
fn connect_remote() -> Result<Remote, String> {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        match Remote::from_env() {
            Ok(remote) => return Ok(remote),
            Err(why) if Instant::now() >= deadline => return Err(why.to_string()),
            Err(_) => std::thread::sleep(Duration::from_millis(200)),
        }
    }
}

/// Open `file` on `backend` and check it loaded: the remote's OPEN can answer OK for a cancelled
/// open, and a failed open can leave STATE at busy=0 before LASTERROR is set, so the reply to
/// STATE is checked too (`frames=` and `channels=`, and `path=` last).
fn open_checked(remote: &mut Remote, file: &Path) -> Result<(), String> {
    let open = Request::parse(&format!("OPEN {}", file.display()))?;
    let opened = remote.execute(&open);
    let state = remote.execute(&Request::State)?;
    let loaded = state.split_whitespace().any(|f| f == "frames=10000")
        && state.split_whitespace().any(|f| f == "channels=2")
        && state.ends_with(&file.display().to_string());
    if opened.is_err() || !loaded {
        let why = opened.err().unwrap_or_else(|| state.clone());
        return Err(format!("the open did not load window.wav: {why} (STATE: {state})"));
    }
    Ok(())
}

/// The four steps and the bare SAVE, on `backend`. Each step must answer OK.
fn edit_and_save(backend: &mut dyn Backend) -> Result<(), String> {
    for step in STEPS {
        backend.execute(&Request::parse(step)?).map_err(|why| format!("{step}: {why}"))?;
    }
    backend.execute(&Request::Save { path: None, args: SaveArgs::default() }).map_err(|why| format!("SAVE: {why}"))?;
    Ok(())
}

/// Run both sides and compare. Returns whether the files match, and the line to print.
fn run(work: &Path) -> Result<(bool, String), String> {
    if !work.is_dir() {
        return Err(format!("the work folder {} does not exist", work.display()));
    }
    let source = io::source_samples();
    let win_file: PathBuf = work.join("window.wav");
    let head_file: PathBuf = work.join("headless.wav");
    io::write_wav(&win_file, &source).map_err(|e| format!("write window.wav: {e}"))?;
    io::write_wav(&head_file, &source).map_err(|e| format!("write headless.wav: {e}"))?;

    // Through the running app.
    let mut remote = connect_remote()?;
    open_checked(&mut remote, &win_file)?;
    edit_and_save(&mut remote)?;
    let state = remote.execute(&Request::State)?;
    if !state.split_whitespace().any(|f| f == "unsaved=0") {
        return Err(format!("the window's save left the document unsaved: {state}"));
    }

    // Through Headless, with the same steps.
    let head_sessions = work.join("headless-sessions");
    std::fs::create_dir_all(&head_sessions).map_err(|e| format!("make {}: {e}", head_sessions.display()))?;
    let mut head = Headless::new(&head_sessions);
    let head_open = head.execute(&Request::parse(&format!("OPEN {}", head_file.display()))?);
    head_open.map_err(|why| format!("the open did not load headless.wav: {why}"))?;
    edit_and_save(&mut head)?;

    // Compare the two saved files, read back by a fresh Headless each.
    let read_sessions = work.join("read-sessions");
    std::fs::create_dir_all(&read_sessions).map_err(|e| format!("make {}: {e}", read_sessions.display()))?;
    let from_window = io::read_saved(&read_sessions, &win_file)?;
    let from_headless = io::read_saved(&read_sessions, &head_file)?;
    let window_frames = from_window.first().map_or(0, Vec::len);
    let headless_frames = from_headless.first().map_or(0, Vec::len);
    let same = from_window == from_headless && from_window.len() == 2 && window_frames == EXPECTED_FRAMES && headless_frames == EXPECTED_FRAMES;
    if same {
        Ok((true, format!("same=1 frames={EXPECTED_FRAMES}")))
    } else {
        Ok((false, format!("same=0 frames={window_frames}/{headless_frames}")))
    }
}

/// Entry point for the `headless_window_parity` example binary.
fn main() -> ExitCode {
    let Some(work) = std::env::args_os().nth(1).map(PathBuf::from) else {
        eprintln!("error: usage: headless_window_parity <work-folder>");
        return ExitCode::from(1);
    };
    match run(&work) {
        Ok((true, line)) => {
            println!("{line}");
            ExitCode::SUCCESS
        }
        Ok((false, line)) => {
            println!("{line}");
            ExitCode::from(1)
        }
        Err(why) => {
            eprintln!("error: {why}");
            ExitCode::from(1)
        }
    }
}
