//! Headless subcommand parsers (`run`, `convert`, `inspect`, `mcp`) and shared argument scanning.

use std::ffi::OsString;
use std::path::PathBuf;

use super::Command;
use super::flags::{CONVERT_USAGE, INSPECT_USAGE, MCP_USAGE, RUN_USAGE, is_flag, window_only_flag};

/// Parses arguments for `wavcraft run <script> [FILE] [-o OUT]`, returning a usage-annotated error on invalid flags or arity.
pub(super) fn run(args: &[OsString], session_dir: Option<PathBuf>) -> Result<Command, String> {
    let parsed = scan(args, "run", RUN_USAGE, true, false)?;
    match parsed.operands.as_slice() {
        [script] => Ok(Command::Run { script: script.clone(), file: None, out: parsed.out, session_dir }),
        [script, file] => Ok(Command::Run { script: script.clone(), file: Some(file.clone()), out: parsed.out, session_dir }),
        _ => Err(operand_error(&parsed.operands, 2, RUN_USAGE)),
    }
}

/// Parses arguments for `wavcraft convert <in> <out> [--bits 16|24|32]`, rejecting missing or extra operands.
pub(super) fn convert(args: &[OsString], session_dir: Option<PathBuf>) -> Result<Command, String> {
    let parsed = scan(args, "convert", CONVERT_USAGE, false, true)?;
    match parsed.operands.as_slice() {
        [input, output] => Ok(Command::Convert { input: input.clone(), output: output.clone(), bits: parsed.bits, session_dir }),
        _ => Err(operand_error(&parsed.operands, 2, CONVERT_USAGE)),
    }
}

/// Parses arguments for `wavcraft inspect <file>`, requiring exactly one file operand.
pub(super) fn inspect(args: &[OsString], session_dir: Option<PathBuf>) -> Result<Command, String> {
    let parsed = scan(args, "inspect", INSPECT_USAGE, false, false)?;
    match parsed.operands.as_slice() {
        [file] => Ok(Command::Inspect { file: file.clone(), session_dir }),
        _ => Err(operand_error(&parsed.operands, 1, INSPECT_USAGE)),
    }
}

/// `mcp [--attach]`: no operands; `--attach` is the only flag.
pub(super) fn mcp(args: &[OsString]) -> Result<Command, String> {
    let mut attach = false;
    for arg in args {
        let text = arg.to_string_lossy();
        if text == "--attach" {
            attach = true;
        } else if let Some(flag) = window_only_flag(&text) {
            return Err(format!("'{flag}' cannot be used with 'mcp'\n{MCP_USAGE}"));
        } else if is_flag(&text) {
            return Err(format!("unknown option '{text}'\n{MCP_USAGE}"));
        } else {
            return Err(format!("unexpected argument '{text}'\n{MCP_USAGE}"));
        }
    }
    Ok(Command::Mcp { attach })
}

/// A subcommand's arguments split into operands, the `-o` value (when the subcommand takes one) and the
/// `--bits` value (when the subcommand takes one).
struct Scanned {
    operands: Vec<PathBuf>,
    out: Option<PathBuf>,
    bits: Option<u16>,
}

/// Splits a subcommand's arguments. Any flag other than `-o` (when `takes_out`) or `--bits` (when `takes_bits`)
/// is an error naming it.
fn scan(args: &[OsString], subcommand: &str, usage: &str, takes_out: bool, takes_bits: bool) -> Result<Scanned, String> {
    let mut out = Scanned { operands: Vec::new(), out: None, bits: None };
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let text = arg.to_string_lossy();
        if takes_out && text == "-o" {
            let value = rest.next().ok_or_else(|| format!("-o needs a file name\n{usage}"))?;
            out.out = Some(PathBuf::from(value));
        } else if takes_bits && text == "--bits" {
            let value = rest.next().ok_or_else(|| format!("--bits needs a number\n{usage}"))?;
            let bits = value
                .to_string_lossy()
                .parse::<u16>()
                .ok()
                .filter(|b| matches!(b, 16 | 24 | 32))
                .ok_or_else(|| format!("--bits must be 16, 24 or 32\n{usage}"))?;
            out.bits = Some(bits);
        } else if let Some(flag) = window_only_flag(&text) {
            return Err(format!("'{flag}' cannot be used with '{subcommand}'\n{usage}"));
        } else if is_flag(&text) {
            return Err(format!("unknown option '{text}'\n{usage}"));
        } else {
            out.operands.push(PathBuf::from(arg));
        }
    }
    Ok(out)
}

/// The error for the wrong number of operands: a missing one, or the first extra one.
fn operand_error(operands: &[PathBuf], wanted: usize, usage: &str) -> String {
    match operands.get(wanted) {
        Some(extra) => format!("unexpected argument '{}'\n{usage}", extra.display()),
        None => format!("missing operand\n{usage}"),
    }
}
