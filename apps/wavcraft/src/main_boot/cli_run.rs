//! Early CLI and VST3 worker dispatch before opening the native window.

use std::io::Write;
use std::path::Path;

use crate::Args;
use crate::cli::{self, Command};
use crate::headless::{conversion_sessions_dir, convert, inspect, run_script_file, serve_mcp};

/// Runs any non-window CLI mode (VST3 worker, `--version`, `--help`, or a headless subcommand) and exits,
/// or returns the parsed window [`Args`] when launching the GUI.
pub(super) fn parse_window_or_run_cli() -> Args {
    // Scan worker (f128): report one VST3 bundle on standard output and exit; no window, no log.
    {
        let mut raw = std::env::args_os().skip(1);
        if raw.next().is_some_and(|a| a == wavcraft_core::vst3::WORKER_FLAG) {
            if let Some(bundle) = raw.next() {
                let text = wavcraft_core::vst3::worker_lines(Path::new(&bundle));
                write_stdout_bytes(text.as_bytes());
            }
            std::process::exit(0);
        }
    }
    let command = match cli::parse(std::env::args_os().skip(1)) {
        Ok(command) => command,
        Err(reason) => exit_error(reason),
    };
    match command {
        Command::Version => {
            write_stdout_line(&super::version_line());
            std::process::exit(0);
        }
        Command::Help(usage) => {
            write_stdout_line(usage);
            std::process::exit(0);
        }
        Command::Convert { input, output, bits, session_dir } => {
            exit_result(convert(&input, &output, bits, session_dir.unwrap_or_else(conversion_sessions_dir)));
        }
        Command::Mcp { attach } => exit_result(serve_mcp(attach)),
        Command::Inspect { file, session_dir } => match inspect(&file, session_dir.unwrap_or_else(conversion_sessions_dir)) {
            Ok(text) => {
                write_stdout_bytes(text.as_bytes());
                std::process::exit(0);
            }
            Err(reason) => exit_error(reason),
        },
        Command::Run { script, file, out, session_dir } => {
            exit_result(run_script_file(&script, file.as_deref(), out.as_deref(), session_dir.unwrap_or_else(conversion_sessions_dir)));
        }
        Command::Window(args) => args,
    }
}

/// Writes raw bytes to standard output and flushes.
fn write_stdout_bytes(bytes: &[u8]) {
    let mut out = std::io::stdout();
    let _ = out.write_all(bytes);
    let _ = out.flush();
}

/// Writes one line to standard output and flushes.
fn write_stdout_line(line: &str) {
    let mut out = std::io::stdout();
    let _ = writeln!(out, "{line}");
    let _ = out.flush();
}

/// Exits 0 on `Ok(())` or writes the error message to standard error and exits 2.
fn exit_result(result: Result<(), String>) -> ! {
    match result {
        Ok(()) => std::process::exit(0),
        Err(reason) => exit_error(reason),
    }
}

/// Prints `reason` on standard error and exits with status code 2.
fn exit_error(reason: String) -> ! {
    let _ = writeln!(std::io::stderr(), "{reason}");
    std::process::exit(2)
}
