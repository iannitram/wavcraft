//! CLI parsing, formatting, error-reporting, memory-reading, and gain-edit helpers for `wavcraft-edit-bench`.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use wavcraft_core::DocState;
use wavcraft_core::doc::edit::{self, ChannelMask, Crossfades};

use super::memory;

/// Parsed CLI options for `wavcraft-edit-bench`.
pub(super) struct Config {
    pub(super) path: PathBuf,
    pub(super) cache_mb: u64,
    pub(super) sessions: Option<PathBuf>,
    pub(super) edits: usize,
}

/// Parse command-line arguments into a benchmark configuration.
pub(super) fn parse_args() -> Result<Config, String> {
    let mut args = std::env::args_os().skip(1);
    let (mut path, mut cache_mb, mut sessions, mut edits) = (None, 512u64, None, 200usize);
    while let Some(a) = args.next() {
        match a.to_str() {
            Some("--cache-mb") => cache_mb = args.next().and_then(|v| v.to_str().and_then(|v| v.parse().ok())).ok_or("--cache-mb needs a number")?,
            Some("--edits") => edits = args.next().and_then(|v| v.to_str().and_then(|v| v.parse().ok())).ok_or("--edits needs a number")?,
            Some("--sessions") => sessions = args.next().map(PathBuf::from),
            _ => path = Some(PathBuf::from(a)),
        }
    }
    let path = path.ok_or("usage: wavcraft-edit-bench FILE [--cache-mb N] [--sessions DIR] [--edits N]")?;
    Ok(Config { path, cache_mb, sessions, edits })
}

/// Format an optional byte count as gigabytes (`1e9` bytes).
pub(super) fn gb(bytes: Option<u64>) -> String {
    bytes.map_or_else(|| "n/a".to_string(), |b| format!("{:.3} GB", b as f64 / 1e9))
}

/// Format a signed byte delta as megabytes (`1e6` bytes).
pub(super) fn mb(bytes: i128) -> String {
    format!("{:.1} MB", bytes as f64 / 1e6)
}

/// Format a duration in milliseconds with microsecond precision.
pub(super) fn ms(d: Duration) -> String {
    format!("{:.3} ms", d.as_secs_f64() * 1e3)
}

/// Print an error line to stderr and return a failing exit code.
pub(super) fn fail(why: &str) -> ExitCode {
    eprintln!("wavcraft-edit-bench: {why}");
    ExitCode::FAILURE
}

/// Read the current process working set in bytes, defaulting to `0` when unavailable.
pub(super) fn now_bytes() -> i128 {
    i128::from(memory::read().now.unwrap_or(0))
}

/// Build an Amplify edit multiplying all samples in `range` by `g`.
pub(super) fn gain(doc: &DocState, range: std::ops::Range<u64>, g: f32) -> Result<edit::Edit, edit::EditError> {
    edit::replace_range(doc, range, ChannelMask::ALL, "Amplify", Crossfades::default(), &AtomicBool::new(false), |_, i, o| {
        for (a, b) in i.iter().zip(o.iter_mut()) {
            for (x, y) in a.iter().zip(b.iter_mut()) {
                *y = x * g;
            }
        }
        Ok(())
    })
}
