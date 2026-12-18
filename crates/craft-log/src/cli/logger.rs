//! The installed command-line logger implementation (`CliLogger` and `log::Log`).

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

use crate::collapse::{self, Collapser};
use crate::filter::Filter;
use crate::line::{Line, timestamp};

use super::file::{ERROR_ROOM_BYTES, MAX_FILE_BYTES, ends_mid_line};
use super::secrets::hide;

struct Out {
    file: Option<File>,
    written: u64,
    /// The cap was reached and said so: only error lines from here.
    capped: bool,
    /// The file did not end in a newline (a run cut off mid-line): the first write starts with one.
    newline_first: bool,
}

/// The installed command-line logger.
pub struct CliLogger {
    filter: Filter,
    json: bool,
    stderr: bool,
    /// Values of secret arguments, longest first: shown as [`crate::cli::HIDDEN`] in every line.
    secrets: Vec<String>,
    path: Option<PathBuf>,
    out: Mutex<Out>,
    collapse: Mutex<Collapser>,
}

impl CliLogger {
    /// A logger writing to `file` (at `path`, already holding `written` bytes).
    pub fn new(filter: Filter, json: bool, stderr: bool, file: Option<(PathBuf, File, u64)>) -> CliLogger {
        let (path, file, written) = match file {
            Some((p, f, w)) => (Some(p), Some(f), w),
            None => (None, None, 0),
        };
        let newline_first = path.as_deref().is_some_and(ends_mid_line);
        let out = Out { file, written, capped: false, newline_first };
        CliLogger { filter, json, stderr, secrets: Vec::new(), path, out: Mutex::new(out), collapse: Mutex::new(Collapser::default()) }
    }

    /// The same logger, showing each of `values` (secret arguments' values) as [`crate::cli::HIDDEN`]
    /// wherever it appears in a line, an error's text included.
    #[must_use]
    pub fn with_secrets(mut self, values: Vec<String>) -> CliLogger {
        self.secrets = values.into_iter().filter(|v| !v.is_empty()).collect();
        self.secrets.sort_by_key(|v| std::cmp::Reverse(v.len()));
        self.secrets.dedup();
        self
    }

    /// `text` with every secret value shown as [`crate::cli::HIDDEN`].
    pub fn hide_secrets<'a>(&self, text: &'a str) -> std::borrow::Cow<'a, str> {
        hide(text, &self.secrets)
    }

    /// The log file, when there is one.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub(super) fn write(&self, level: log::Level, target: &str, message: &str) {
        let message = &*self.hide_secrets(message);
        let thread = std::thread::current();
        let line =
            Line { ts: &timestamp(SystemTime::now()), level, pid: Some(std::process::id()), thread: thread.name().unwrap_or("?"), target, message };
        let text = line.text();
        collapse::remember(&text);
        let formatted = if self.json { line.json() } else { text };
        if self.stderr {
            let _ = std::io::stderr().write_all(formatted.as_bytes());
        }
        let mut out = self.out.lock().unwrap_or_else(PoisonError::into_inner);
        let formatted = if std::mem::take(&mut out.newline_first) { format!("\n{formatted}") } else { formatted };
        let len = u64::try_from(formatted.len()).unwrap_or(u64::MAX);
        let end = out.written.saturating_add(len);
        let Out { file, written, capped, .. } = &mut *out;
        let Some(f) = file.as_mut() else { return };
        if end > MAX_FILE_BYTES {
            // capped: say so once, then write only errors (the reason a command failed must be in
            // the file its `log:` line names), up to ERROR_ROOM_BYTES more; never fail the command
            if !*capped {
                *capped = true;
                let note = format!("log file reached {MAX_FILE_BYTES} bytes; only errors are written from here, and the next run starts a new one\n");
                if f.write_all(note.as_bytes()).is_ok() {
                    *written = written.saturating_add(u64::try_from(note.len()).unwrap_or(u64::MAX));
                }
            }
            if level != log::Level::Error || written.saturating_add(len) > MAX_FILE_BYTES + ERROR_ROOM_BYTES {
                return;
            }
        }
        // One write per line, so lines from concurrent runs appending to the same file stay whole.
        if f.write_all(formatted.as_bytes()).is_ok() {
            *written = written.saturating_add(len);
        } else {
            // a full disk or a vanished file: stop writing, never fail the command
            *file = None;
        }
    }

    fn note(&self, (times, level, target, so_far): (u64, log::Level, String, bool)) {
        self.write(level, &target, &collapse::note_text(times, so_far));
    }
}

impl log::Log for CliLogger {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        metadata.level() <= self.filter.level_for(metadata.target())
    }

    fn log(&self, record: &log::Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let message = record.args().to_string();
        let action = self.collapse.lock().unwrap_or_else(PoisonError::into_inner).observe(record.level(), record.target(), &message);
        if let Some(note) = action.note {
            self.note(note);
        }
        if !action.swallow {
            self.write(record.level(), record.target(), &message);
        }
    }

    fn flush(&self) {
        let pending = self.collapse.lock().unwrap_or_else(PoisonError::into_inner).pending();
        if let Some(note) = pending {
            self.note(note);
        }
        if let Some(f) = self.out.lock().unwrap_or_else(PoisonError::into_inner).file.as_mut() {
            let _ = f.flush();
        }
    }
}
