//! C239-a: the batch command-line parser. Pure functions over argument lists; no file is touched.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "batch_cli/errors.rs"]
mod errors;
#[path = "batch_cli/parsing.rs"]
mod parsing;
#[path = "batch_cli/steps_and_jobs.rs"]
mod steps_and_jobs;

use std::path::PathBuf;

use wavcraft_core::batch_cli::{BatchCli, parse_batch_args};

/// Convert static string slices into owned `String` arguments.
fn argv(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| (*w).to_string()).collect()
}

/// Parse a slice of argument words with `parse_batch_args`.
fn parse(words: &[&str]) -> Result<BatchCli, String> {
    parse_batch_args(&argv(words))
}

/// Parse argument words and assert they succeed, returning the `BatchCli`.
fn ok(words: &[&str]) -> BatchCli {
    parse(words).unwrap()
}

/// Parse argument words and assert they fail, returning the error string.
fn err(words: &[&str]) -> String {
    parse(words).unwrap_err()
}

/// Construct a `PathBuf` from a string slice.
fn p(text: &str) -> PathBuf {
    PathBuf::from(text)
}
