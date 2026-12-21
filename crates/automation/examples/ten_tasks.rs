#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! N3.7: the checker for the ten MCP tasks.
//!
//! `ten_tasks write <dir>` writes `source.wav` and the ten reference files `01-open.wav` to
//! `10-save.wav` into `<dir>`. The ten tasks are the ones `ten_tasks_headless` runs in
//! `crates/automation/tests/mcp_tasks.rs`: each is one `tools/call` line through
//! `wavcraft_automation::mcp::handle` on `Headless` with `Crossfades::NONE`, and each task
//! saves its file after its edit.
//!
//! `ten_tasks check <dir>` writes the same ten files into a scratch folder and compares each
//! of the ten names in `<dir>` with its reference, sample for sample. It prints `same=10` and
//! exits 0 when all ten match. Otherwise it prints `same=N differs=<names>` and exits 1.
//! A wrong argument or an error exits 2 and prints `error: ...` on standard error.
//!
//! The reference files are built here, not checked against the N3.3 assertions: this program
//! only builds files.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[path = "ten_tasks/checker.rs"]
mod checker;
#[path = "ten_tasks/runner.rs"]
mod runner;

/// The ten saved files, in task order.
pub const NAMES: [&str; 10] = [
    "01-open.wav",
    "02-select.wav",
    "03-delete.wav",
    "04-silence.wav",
    "05-gain.wav",
    "06-normalize.wav",
    "07-fade-in.wav",
    "08-invert.wav",
    "09-marker.wav",
    "10-save.wav",
];

const USAGE: &str = "usage: ten_tasks write <dir> | ten_tasks check <dir>";

/// Write `source.wav` and the ten reference files into `dir`, which must be an existing folder.
pub fn write_all(dir: &Path) -> Result<(), String> {
    if !dir.is_dir() {
        return Err(format!("{} is not a folder", dir.display()));
    }
    runner::write_wav(&dir.join("source.wav"))?;
    let sessions = std::env::temp_dir().join(format!("wavcraft-ten-tasks-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&sessions);
    std::fs::create_dir_all(&sessions).map_err(|e| format!("make {}: {e}", sessions.display()))?;
    let result = runner::run_tasks(dir, &sessions);
    let _ = std::fs::remove_dir_all(&sessions);
    result
}

/// Check the ten files in `dir`. Err only when `dir` is not a folder.
pub fn check(dir: &Path) -> Result<(usize, Vec<String>), String> {
    if !dir.is_dir() {
        return Err(format!("{} is not a folder", dir.display()));
    }
    let scratch = std::env::temp_dir().join(format!("wavcraft-ten-check-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    let result = checker::check_in(dir, &scratch);
    let _ = std::fs::remove_dir_all(&scratch);
    result
}

/// The line `check` prints, and whether every file matched.
pub fn report(dir: &Path) -> Result<(bool, String), String> {
    let (same, differs) = check(dir)?;
    if differs.is_empty() {
        return Ok((true, format!("same={same}")));
    }
    Ok((false, format!("same={same} differs={}", differs.join(","))))
}

/// Entry point for the `ten_tasks` example binary.
fn main() -> ExitCode {
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let (command, dir) = match args.as_slice() {
        [command, dir] => (command.to_str(), PathBuf::from(dir)),
        _ => {
            eprintln!("error: wrong arguments");
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match command {
        Some("write") => match write_all(&dir) {
            Ok(()) => {
                println!("wrote={}", NAMES.len());
                ExitCode::SUCCESS
            }
            Err(why) => {
                eprintln!("error: {why}");
                ExitCode::from(2)
            }
        },
        Some("check") => match report(&dir) {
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
                ExitCode::from(2)
            }
        },
        _ => {
            eprintln!("error: unknown command");
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}
