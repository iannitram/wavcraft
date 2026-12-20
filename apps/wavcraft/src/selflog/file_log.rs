//! Capped, line-flushing file sink implementing [`log::Log`] for `wavcraft.log`.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

use craft_log::filter::Filter;
use craft_log::line::{Line, timestamp};

/// A log stops growing here (a last line says so).
const CAP: u64 = 16 << 20;

struct Out {
    file: BufWriter<File>,
    len: u64,
    capped: bool,
}

pub(super) struct FileLog {
    filter: Filter,
    out: Mutex<Out>,
}

impl FileLog {
    pub(super) fn new(filter: Filter, file: File) -> Self {
        Self { filter, out: Mutex::new(Out { file: BufWriter::new(file), len: 0, capped: false }) }
    }
}

impl log::Log for FileLog {
    fn enabled(&self, m: &log::Metadata<'_>) -> bool {
        m.level() <= self.filter.level_for(m.target())
    }

    fn log(&self, record: &log::Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let thread = std::thread::current();
        let message = record.args().to_string();
        let ts = timestamp(SystemTime::now());
        let line =
            Line { ts: &ts, level: record.level(), pid: None, thread: thread.name().unwrap_or("?"), target: record.target(), message: &message }
                .text();
        let mut out = self.out.lock().unwrap_or_else(PoisonError::into_inner);
        if out.capped {
            return;
        }
        if out.len + line.len() as u64 > CAP {
            out.capped = true;
            let _ = writeln!(out.file, "{ts} WARN [{}] wavcraft: log reached 16 MiB; nothing more is written this run", thread.name().unwrap_or("?"));
            let _ = out.file.flush();
            return;
        }
        out.len += line.len() as u64;
        // `Line::text` ends with its own newline.
        let _ = write!(out.file, "{line}");
        // Every line reaches the disk at once, so the log of a run that hangs or is killed says
        // what it was doing (the 2026-10-19 by-eye check found it empty while the app ran).
        let _ = out.file.flush();
    }

    fn flush(&self) {
        let _ = self.out.lock().unwrap_or_else(PoisonError::into_inner).file.flush();
    }
}
