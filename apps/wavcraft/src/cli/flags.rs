//! Usage strings and flag classification helpers for the CLI parser.

pub(super) const WINDOW_USAGE: &str = "usage: wavcraft [--session-dir DIR] [--reset-preferences] [--version] [FILE]";
pub(super) const RUN_USAGE: &str = "usage: wavcraft run <script> [FILE] [-o OUT]";
pub(super) const CONVERT_USAGE: &str = "usage: wavcraft convert <in> <out> [--bits 16|24|32]";
pub(super) const INSPECT_USAGE: &str = "usage: wavcraft inspect <file>";
pub(super) const MCP_USAGE: &str = "usage: wavcraft mcp [--attach]";

/// Returns `true` if `text` matches one of the headless CLI subcommands (`run`, `convert`, `inspect`, `mcp`).
pub(super) fn is_subcommand_name(text: &str) -> bool {
    matches!(text, "run" | "convert" | "inspect" | "mcp")
}

/// Returns the static usage line printed on `--help` (exit 0) or argument parse errors (non-zero exit).
pub(super) fn subcommand_usage(sub: &str) -> &'static str {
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
pub(super) fn window_only_flag(text: &str) -> Option<&'static str> {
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

/// `-x` or `--name`; a lone `-` is an operand (standard input by convention).
pub(super) fn is_flag(text: &str) -> bool {
    text.starts_with('-') && text.len() > 1
}
