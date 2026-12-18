use std::ffi::OsString;

use crate::Args;

use super::flags::CONVERT_USAGE;
use super::{Command, parse};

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
    assert_eq!(parse(argv(&["--session-dir=D", "inspect", "a.wav"])), Ok(Command::Inspect { file: "a.wav".into(), session_dir: Some("D".into()) }));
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
            let name = flag.split('=').next().unwrap_or(flag);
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
