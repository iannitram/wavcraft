//! Top-level CLI argument dispatch and window-mode parsing.

use std::ffi::OsString;
use std::path::PathBuf;

use super::Command;
use super::flags::{MCP_USAGE, WINDOW_USAGE, is_flag, is_subcommand_name, subcommand_usage, window_only_flag};
use super::subcommands::{convert, inspect, mcp, run};

/// Parses the arguments after the program name. An unknown flag or a wrong number of operands is an error whose
/// message names the problem and gives the usage line.
pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Command, String> {
    let args: Vec<OsString> = args.into_iter().collect();
    // Scan leading flags before the first positional word to detect a subcommand even when
    // `--session-dir` or window-only flags appear before it (N2.6).
    let mut i = 0;
    let mut first_window_flag: Option<&'static str> = None;
    let mut first_positional: Option<(usize, String)> = None;
    while i < args.len() {
        let text = args[i].to_string_lossy().into_owned();
        if text == "--session-dir" {
            i += 2;
        } else if text.starts_with("--session-dir=") {
            i += 1;
        } else if let Some(flag) = window_only_flag(&text) {
            first_window_flag.get_or_insert(flag);
            if text == "--window-size"
                && args.get(i + 1).is_some_and(|next| {
                    let next = next.to_string_lossy();
                    !is_flag(&next) && !is_subcommand_name(&next)
                })
            {
                i += 2;
            } else {
                i += 1;
            }
        } else if is_flag(&text) {
            break;
        } else {
            first_positional = Some((i, text));
            break;
        }
    }

    if let Some((sub_idx, sub)) = first_positional
        && is_subcommand_name(&sub)
    {
        if let Some(flag) = first_window_flag {
            return Err(format!("'{flag}' cannot be used with '{sub}'\n{}", subcommand_usage(&sub)));
        }
        // Subcommand --help short-circuits before operand validation so callers always get exit 0 with the usage line.
        if args[sub_idx + 1..].iter().any(|arg| arg.to_str() == Some("--help")) {
            return Ok(Command::Help(subcommand_usage(&sub)));
        }
        if sub == "mcp" {
            if sub_idx > 0 {
                return Err(format!("unknown option '--session-dir'\n{MCP_USAGE}"));
            }
            return mcp(&args[sub_idx + 1..]);
        }
        // Strip --session-dir from anywhere in argv so subcommand parsers only see their own flags and operands.
        let mut session_dir = None;
        let mut rest = Vec::with_capacity(args.len());
        let mut iter = args.iter().enumerate();
        while let Some((j, arg)) = iter.next() {
            if j == sub_idx {
                continue;
            }
            let text = arg.to_string_lossy();
            if text == "--session-dir" {
                let Some((_, dir)) = iter.next() else {
                    return Err("--session-dir needs a directory".to_owned());
                };
                session_dir = Some(PathBuf::from(dir));
            } else if let Some(value) = text.strip_prefix("--session-dir=") {
                session_dir = Some(PathBuf::from(value));
            } else {
                rest.push(arg.clone());
            }
        }
        return match sub.as_str() {
            "run" => run(&rest, session_dir),
            "convert" => convert(&rest, session_dir),
            "inspect" => inspect(&rest, session_dir),
            _ => window(&args),
        };
    }

    window(&args)
}

/// No subcommand: the window's arguments. Only the flags the window knows are accepted; a file name is any other
/// argument, as before.
fn window(args: &[OsString]) -> Result<Command, String> {
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let text = arg.to_string_lossy();
        if text == "--version" {
            return Ok(Command::Version);
        } else if text == "--session-dir" {
            rest.next(); // its value, which may look like a flag
        } else if is_flag(&text) && text != "--reset-preferences" && !text.starts_with("--session-dir=") {
            return Err(format!("unknown option '{text}'\n{WINDOW_USAGE}"));
        }
    }
    Ok(Command::Window(crate::parse_args(args.iter().cloned())))
}
