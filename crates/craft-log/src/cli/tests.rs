//! Unit tests for the command-line logger, split into file lifecycle and secret masking suites.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use log::Log;

use super::*;

mod file_tests;
mod secret_tests;

/// Returns a unique temporary directory path for a CLI logger test.
fn temp_dir(tag: &str) -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let d = std::env::temp_dir().join(format!("craft-log-cli-{tag}-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&d);
    d
}

/// Builds a [`CliLogger`] writing into `dir` with the standard test filter.
fn logger_in(dir: &Path, json: bool) -> CliLogger {
    CliLogger::new(Filter::parse("warn,app=debug"), json, false, open(dir, "app").ok())
}

/// Emits one log record through `l`.
fn rec(l: &CliLogger, level: log::Level, target: &str, msg: &str) {
    l.log(&log::Record::builder().level(level).target(target).args(format_args!("{msg}")).build());
}
