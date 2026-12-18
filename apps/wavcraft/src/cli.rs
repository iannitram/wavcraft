//! The command line: `wavcraft [--session-dir DIR] [--reset-preferences] [FILE]` opens the window,
//! `--version` prints the version and the commit, and the subcommands `run`, `convert`, `inspect` and `mcp` work
//! without one. A pure parser: it opens no file and prints nothing.

use std::ffi::OsString;
use std::path::PathBuf;

use crate::Args;

/// What the command line asks for.
#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    /// No subcommand: the window, with today's arguments.
    Window(Args),
    /// `--version`: print the version and the commit, then exit.
    Version,
    /// `run <script> [FILE] [-o OUT]`.
    Run { script: PathBuf, file: Option<PathBuf>, out: Option<PathBuf>, session_dir: Option<PathBuf> },
    /// `convert <in> <out> [--bits 16|24|32]`.
    Convert { input: PathBuf, output: PathBuf, bits: Option<u16>, session_dir: Option<PathBuf> },
    /// `inspect <file>`.
    Inspect { file: PathBuf, session_dir: Option<PathBuf> },
    /// `mcp [--attach]`.
    Mcp { attach: bool },
    /// `<subcommand> --help`: print this usage line on standard output, then exit 0.
    Help(&'static str),
}

const WINDOW_USAGE: &str = "usage: wavcraft [--session-dir DIR] [--reset-preferences] [--version] [FILE]";
const RUN_USAGE: &str = "usage: wavcraft run <script> [FILE] [-o OUT]";
const CONVERT_USAGE: &str = "usage: wavcraft convert <in> <out> [--bits 16|24|32]";
const INSPECT_USAGE: &str = "usage: wavcraft inspect <file>";
const MCP_USAGE: &str = "usage: wavcraft mcp [--attach]";

/// Returns `true` if `text` matches one of the headless CLI subcommands (`run`, `convert`, `inspect`, `mcp`).
fn is_subcommand_name(text: &str) -> bool {
    matches!(text, "run" | "convert" | "inspect" | "mcp")
}

/// Returns the static usage line printed on `--help` (exit 0) or argument parse errors (non-zero exit).
fn subcommand_usage(sub: &str) -> &'static str {
    match sub {
        "run" => RUN_USAGE,
        "convert" => CONVERT_USAGE,
        "inspect" => INSPECT_USAGE,
        "mcp" => MCP_USAGE,
        _ => WINDOW_USAGE,
    }
}

/// If `text` is one of the window-only flags (`--reset-preferences`, `--record-now`,
/// `--test-hang`, `--window-size`), returns its canonical flag name.
fn window_only_flag(text: &str) -> Option<&'static str> {
    if text == "--reset-preferences" {
        Some("--reset-preferences")
    } else if text == "--record-now" {
        Some("--record-now")
    } else if text == "--test-hang" {
        Some("--test-hang")
    } else if text == "--window-size" || text.starts_with("--window-size=") {
        Some("--window-size")
    } else {
        None
    }
}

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

/// Parses arguments for `wavcraft run <script> [FILE] [-o OUT]`, returning a usage-annotated error on invalid flags or arity.
fn run(args: &[OsString], session_dir: Option<PathBuf>) -> Result<Command, String> {
    let parsed = scan(args, "run", RUN_USAGE, true, false)?;
    match parsed.operands.as_slice() {
        [script] => Ok(Command::Run { script: script.clone(), file: None, out: parsed.out, session_dir }),
        [script, file] => Ok(Command::Run { script: script.clone(), file: Some(file.clone()), out: parsed.out, session_dir }),
        _ => Err(operand_error(&parsed.operands, 2, RUN_USAGE)),
    }
}

/// Parses arguments for `wavcraft convert <in> <out> [--bits 16|24|32]`, rejecting missing or extra operands.
fn convert(args: &[OsString], session_dir: Option<PathBuf>) -> Result<Command, String> {
    let parsed = scan(args, "convert", CONVERT_USAGE, false, true)?;
    match parsed.operands.as_slice() {
        [input, output] => Ok(Command::Convert { input: input.clone(), output: output.clone(), bits: parsed.bits, session_dir }),
        _ => Err(operand_error(&parsed.operands, 2, CONVERT_USAGE)),
    }
}

/// Parses arguments for `wavcraft inspect <file>`, requiring exactly one file operand.
fn inspect(args: &[OsString], session_dir: Option<PathBuf>) -> Result<Command, String> {
    let parsed = scan(args, "inspect", INSPECT_USAGE, false, false)?;
    match parsed.operands.as_slice() {
        [file] => Ok(Command::Inspect { file: file.clone(), session_dir }),
        _ => Err(operand_error(&parsed.operands, 1, INSPECT_USAGE)),
    }
}

/// `mcp [--attach]`: no operands; `--attach` is the only flag.
fn mcp(args: &[OsString]) -> Result<Command, String> {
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

/// `-x` or `--name`; a lone `-` is an operand (standard input by convention).
fn is_flag(text: &str) -> bool {
    text.starts_with('-') && text.len() > 1
}

/// The error for the wrong number of operands: a missing one, or the first extra one.
fn operand_error(operands: &[PathBuf], wanted: usize, usage: &str) -> String {
    match operands.get(wanted) {
        Some(extra) => format!("unexpected argument '{}'\n{usage}", extra.display()),
        None => format!("missing operand\n{usage}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argv(a: &[&str]) -> Vec<OsString> {
        a.iter().map(OsString::from).collect()
    }

    /// The error message, or an empty string when the parse succeeded (so the assertion on it fails).
    fn err(a: &[&str]) -> String {
        parse(argv(a)).err().unwrap_or_default()
    }

    #[test]
    fn convert_takes_in_and_out() {
        assert_eq!(
            parse(argv(&["convert", "a.wav", "b.flac"])),
            Ok(Command::Convert { input: "a.wav".into(), output: "b.flac".into(), bits: None, session_dir: None })
        );
    }

    #[test]
    fn convert_takes_bits() {
        assert_eq!(
            parse(argv(&["convert", "a.wav", "b.wav", "--bits", "24"])),
            Ok(Command::Convert { input: "a.wav".into(), output: "b.wav".into(), bits: Some(24), session_dir: None })
        );
        assert!(err(&["run", "s.txt", "a.wav", "--bits", "24"]).contains("--bits"));
    }

    #[test]
    fn convert_takes_session_dir_in_equals_form_before_the_subcommand() {
        assert_eq!(
            parse(argv(&["--session-dir=/x", "convert", "a.wav", "b.flac"])),
            Ok(Command::Convert { input: "a.wav".into(), output: "b.flac".into(), bits: None, session_dir: Some("/x".into()) })
        );
    }

    #[test]
    fn a_bad_flag_is_an_error_with_a_message() {
        assert!(err(&["convert", "a.wav", "b.flac", "--nope"]).contains("--nope"));
    }

    #[test]
    fn a_bad_flag_with_no_subcommand_is_an_error() {
        assert!(err(&["--nope"]).contains("--nope"));
    }

    #[test]
    fn a_missing_operand_is_an_error() {
        assert!(err(&["convert", "a.wav"]).contains("convert <in> <out>"));
    }

    #[test]
    fn version_is_a_command() {
        assert_eq!(parse(argv(&["--version"])), Ok(Command::Version));
        assert_eq!(parse(argv(&["--session-dir", "D", "--version"])), Ok(Command::Version));
    }

    #[test]
    fn a_subcommand_help_flag_is_help_with_its_usage() {
        assert_eq!(parse(argv(&["convert", "--help"])), Ok(Command::Help(CONVERT_USAGE)));
        assert!(err(&["--help"]).contains("--help"));
    }

    #[test]
    fn no_subcommand_is_the_window() {
        assert_eq!(
            parse(argv(&["a.wav", "--session-dir=D"])),
            Ok(Command::Window(Args { file: Some("a.wav".into()), session_dir: Some("D".into()), reset_preferences: false }))
        );
    }

    #[test]
    fn run_takes_o() {
        assert_eq!(
            parse(argv(&["run", "s.txt", "a.wav", "-o", "b.wav"])),
            Ok(Command::Run { script: "s.txt".into(), file: Some("a.wav".into()), out: Some("b.wav".into()), session_dir: None })
        );
    }

    #[test]
    fn inspect_takes_a_file() {
        assert_eq!(parse(argv(&["inspect", "a.wav"])), Ok(Command::Inspect { file: "a.wav".into(), session_dir: None }));
    }

    #[test]
    fn inspect_takes_session_dir_after_the_file() {
        assert_eq!(
            parse(argv(&["inspect", "a.wav", "--session-dir", "D"])),
            Ok(Command::Inspect { file: "a.wav".into(), session_dir: Some("D".into()) })
        );
    }

    #[test]
    fn inspect_takes_session_dir_before_the_subcommand() {
        assert_eq!(
            parse(argv(&["--session-dir=D", "inspect", "a.wav"])),
            Ok(Command::Inspect { file: "a.wav".into(), session_dir: Some("D".into()) })
        );
    }

    #[test]
    fn inspect_with_no_file_is_an_error() {
        assert!(err(&["inspect"]).contains("inspect <file>"));
    }

    #[test]
    fn mcp_takes_attach() {
        assert_eq!(parse(argv(&["mcp"])), Ok(Command::Mcp { attach: false }));
        assert_eq!(parse(argv(&["mcp", "--attach"])), Ok(Command::Mcp { attach: true }));
    }

    #[test]
    fn mcp_refuses_a_bad_flag_and_an_operand() {
        assert!(err(&["mcp", "--nope"]).contains("--nope"));
        assert!(err(&["mcp", "--nope"]).contains("usage: wavcraft mcp [--attach]"));
        assert!(err(&["mcp", "x.wav"]).contains("unexpected argument"));
    }

    #[test]
    fn subcommands_refuse_window_only_flags_before_and_after() {
        for flag in ["--reset-preferences", "--record-now", "--test-hang", "--window-size=800x600"] {
            for cmd in [
                vec![flag, "convert", "a.wav", "b.flac"],
                vec!["convert", "a.wav", "b.flac", flag],
                vec![flag, "inspect", "a.wav"],
                vec!["inspect", "a.wav", flag],
                vec![flag, "run", "s.txt", "a.wav"],
                vec!["run", "s.txt", "a.wav", flag],
                vec![flag, "mcp"],
                vec!["mcp", flag],
            ] {
                let name = flag.split('=').next().unwrap();
                let msg = err(&cmd);
                assert!(msg.contains(name), "{cmd:?} -> {msg:?}");
            }
        }
        // Two-token `--window-size <W>` before and after a subcommand, plus mixed with `--session-dir`.
        assert!(err(&["--window-size", "800x600", "convert", "a.wav", "b.flac"]).contains("--window-size"));
        assert!(err(&["inspect", "a.wav", "--window-size", "800x600"]).contains("--window-size"));
        assert!(err(&["--session-dir", "/x", "--reset-preferences", "convert", "a.wav", "b.flac"]).contains("--reset-preferences"));
        assert!(err(&["--reset-preferences", "--session-dir=/x", "inspect", "a.wav"]).contains("--reset-preferences"));
        // Window mode without a subcommand still accepts --reset-preferences.
        assert_eq!(
            parse(argv(&["--reset-preferences", "a.wav"])),
            Ok(Command::Window(Args { file: Some("a.wav".into()), session_dir: None, reset_preferences: true }))
        );
    }
}
