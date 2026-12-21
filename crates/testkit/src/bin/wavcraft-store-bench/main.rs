//! `wavcraft-store-bench FILE [--cache-mb N] [--sessions DIR] [--huge]`: task 03's measures (and
//! task 04b's: the store's size on disk and its block encodings).
//!
//! Streamed open into a session store (time, and the process's peak memory above what it held
//! before), a sequential read of the whole document 64 K frames at a time (block cache cleared
//! first, then again), and 10,000 random 4,096-frame reads (median, 99th percentile, worst).
//! `--huge` also checks the huge kit file's frame counter at its far end.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

#[path = "../wavcraft-bench/memory.rs"]
mod memory;
mod reads;

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use wavcraft_core::io::{OpenOptions, open};
use wavcraft_core::store::StoreOptions;

/// Formats an optional byte count in decimal gigabytes.
pub(crate) fn gb(bytes: Option<u64>) -> String {
    bytes.map_or_else(|| "n/a".to_string(), |b| format!("{:.3} GB", b as f64 / 1e9))
}

/// Formats a byte count in decimal megabytes.
fn mb(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1e6)
}

/// How many blocks of each encoding the document's channels use (task 04b).
fn encodings(doc: &wavcraft_core::DocState) -> Vec<(wavcraft_core::store::Encoding, usize)> {
    let mut out: Vec<(wavcraft_core::store::Encoding, usize)> = Vec::new();
    for p in doc.channels().iter().flat_map(|c| c.pieces()) {
        let e = p.block().encoding();
        match out.iter_mut().find(|(k, _)| *k == e) {
            Some((_, n)) => *n += 1,
            None => out.push((e, 1)),
        }
    }
    out
}

/// Prints a benchmark error message to stderr and returns a failure exit code.
pub(crate) fn fail(why: &str) -> ExitCode {
    eprintln!("wavcraft-store-bench: {why}");
    ExitCode::FAILURE
}

/// Runs the session-store open, sequential-read, and random-read benchmarks.
fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let (mut path, mut cache_mb, mut sessions, mut huge) = (None, 512u64, None, false);
    while let Some(a) = args.next() {
        match a.to_str() {
            Some("--cache-mb") => match args.next().and_then(|v| v.to_str().and_then(|v| v.parse().ok())) {
                Some(n) => cache_mb = n,
                None => return fail("--cache-mb needs a number"),
            },
            Some("--sessions") => sessions = args.next().map(PathBuf::from),
            Some("--huge") => huge = true,
            _ => path = Some(PathBuf::from(a)),
        }
    }
    let Some(path) = path else { return fail("usage: wavcraft-store-bench FILE [--cache-mb N] [--sessions DIR] [--huge]") };
    let size = std::fs::metadata(&path).map_or(0, |m| m.len());
    println!("file: {} ({size} bytes)", path.display());
    let rest = memory::read();
    println!("working set at rest: {}", gb(rest.now));

    // 1. Streamed open.
    let opts = OpenOptions {
        sessions_root: sessions,
        store: StoreOptions { cache_bytes: cache_mb << 20, ..StoreOptions::default() },
        ..OpenOptions::default()
    };
    let t = Instant::now();
    let doc = match open(&path, &opts, &mut |_| {}, &AtomicBool::new(false)) {
        Ok(d) => d,
        Err(e) => return fail(&format!("{}: {e}", path.display())),
    };
    let open_s = t.elapsed().as_secs_f64();
    let after = memory::read();
    let store = doc.store().clone();
    let (frames, channels, rate) = (doc.len_frames(), doc.channel_count(), doc.sample_rate());
    println!(
        "opened: {:?} {:?} rf64={} {rate} Hz, {channels} ch, {frames} frames ({:.1} s), {} pieces per channel, warnings {:?}",
        doc.source().format,
        doc.source().sample_format,
        doc.source().rf64,
        frames as f64 / f64::from(rate),
        doc.piece_count(0),
        doc.source().warnings
    );
    println!("session folder: {}", store.dir().display());
    println!(
        "streamed open: {open_s:.2} s; store written {} ({:.2} GB/s written; {:.3} GB as f32 would be); block encodings {:?}",
        gb(Some(store.bytes_on_disk())),
        store.bytes_on_disk() as f64 / 1e9 / open_s.max(1e-9),
        (frames * channels as u64 * 4) as f64 / 1e9,
        encodings(&doc)
    );
    let above = after.peak.zip(rest.now).map(|(p, r)| p.saturating_sub(r));
    println!(
        "peak working set during open: {} = {} above at rest; working set after open: {}",
        gb(after.peak),
        above.map_or_else(|| "n/a".into(), mb),
        gb(after.now)
    );
    println!("cache after open: {:?}", store.cache_stats());

    if let Err(code) = reads::run_sequential(&doc) {
        return code;
    }
    if let Err(code) = reads::run_random(&doc, cache_mb) {
        return code;
    }
    if huge {
        reads::verify_huge(&doc);
    }
    println!("peak working set, whole run: {}", gb(memory::read().peak));
    let t = Instant::now();
    drop(doc);
    drop(store);
    println!("closing (session folder removed): {:.0} ms", t.elapsed().as_secs_f64() * 1000.0);
    ExitCode::SUCCESS
}
