//! The command line: `wavcraft [--session-dir DIR] [--reset-preferences] [FILE]` opens the window,
//! `--version` prints the version and the commit, and the subcommands `run`, `convert`, `inspect` and `mcp` work
//! without one. A pure parser: it opens no file and prints nothing.

mod dispatch;
mod flags;
mod subcommands;
#[cfg(test)]
mod tests;

use std::path::PathBuf;

use crate::Args;

pub use dispatch::parse;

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
