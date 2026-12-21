//! `wavcraft-bench FILE`: how fast and how big WavCraft is on one file, with no window.
//!
//! One line per measure: open time and the process's peak memory during it, memory held after
//! it, the waveform peaks' build time, the spectrogram overview's build time and the time of a
//! whole-file picture at 640, 1280 and 2048 columns (the spectrogram worker's own calls, channel
//! by channel, as the app makes them), and a full read of every sample in order. Then how open's
//! time splits between reading the bytes and decoding them.
//!
//! Run it in a release build; it needs about three times the file's size in memory for the
//! moment of opening (bytes + decoded samples), as the app does.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

mod measures;
mod memory;

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use wavcraft_core::Document;
use wavcraft_core::document::WavePeaks;

/// Formats an optional byte count in decimal gigabytes.
pub(crate) fn gb(bytes: Option<u64>) -> String {
    bytes.map_or_else(|| "n/a".to_string(), |b| format!("{:.2} GB", b as f64 / 1e9))
}

/// Returns elapsed milliseconds since `t`.
pub(crate) fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

/// Run `work` once to warm up, then `runs` times: the best and the median time in ms.
pub(crate) fn timed(runs: usize, mut work: impl FnMut()) -> (f64, f64) {
    work();
    let mut times: Vec<f64> = (0..runs)
        .map(|_| {
            let t = Instant::now();
            work();
            ms(t)
        })
        .collect();
    times.sort_by(f64::total_cmp);
    (times.first().copied().unwrap_or(0.0), times.get(times.len() / 2).copied().unwrap_or(0.0))
}

/// Runs the headless open, peaks, spectrogram, ordered-read, and decode-split benchmarks.
fn main() -> ExitCode {
    let Some(path) = std::env::args_os().nth(1).map(PathBuf::from) else {
        eprintln!("usage: wavcraft-bench FILE");
        return ExitCode::FAILURE;
    };
    let size = std::fs::metadata(&path).map_or(0, |m| m.len());
    println!("file: {} ({size} bytes)", path.display());
    println!("threads: {} (rayon)", rayon::current_num_threads());
    println!("working set at start: {}", gb(memory::read().now));

    // 1. Open, as the app does: read, decode, build one waveform overview per channel.
    let t = Instant::now();
    let doc = match Document::open(&path) {
        Ok(doc) => doc,
        Err(e) => {
            eprintln!("wavcraft-bench: {}: {e}", path.display());
            return ExitCode::FAILURE;
        }
    };
    let open_ms = ms(t);
    let after_open = memory::read();
    let (frames, channels, rate) = (doc.frames(), doc.channels(), doc.sample_rate());
    println!("opened: {:?} {:?}, {rate} Hz, {channels} ch, {frames} frames ({:.1} s)", doc.info.format, doc.info.sample_format, doc.duration_secs());
    println!("open (read + decode + peaks): {open_ms:.0} ms");
    println!("peak working set during open: {}", gb(after_open.peak));
    println!("working set after open: {}", gb(after_open.now));
    println!("samples as f32 (what the old whole-file copy held): {:.2} GB", (frames * channels * 4) as f64 / 1e9);

    // 2. Waveform peaks: built eagerly inside open; timed again alone, channels side by side as open does.
    let t = Instant::now();
    let peaks: Vec<WavePeaks> = std::thread::scope(|s| {
        let state = &doc.state;
        let jobs: Vec<_> = (0..channels).map(|ch| s.spawn(move || WavePeaks::build(state, ch))).collect();
        jobs.into_iter().filter_map(|job| job.join().ok().and_then(Result::ok)).collect()
    });
    println!("peaks build (inside open; timed again alone): {:.0} ms for {} channels", ms(t), peaks.len());
    drop(peaks);

    let after_spectrogram = measures::run_spectrogram(&doc);
    measures::run_ordered_read(&doc);
    println!("working set after the spectrogram: {}", gb(after_spectrogram.now));
    drop(doc);

    measures::run_open_split(&path)
}
