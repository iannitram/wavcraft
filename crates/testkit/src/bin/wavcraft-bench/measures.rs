//! Spectrogram, ordered-read, and open-split measurements for `wavcraft-bench`.

use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

use wavcraft_core::document::StoreChannel;
use wavcraft_core::spectrogram::{Columns, Overview, render_columns_from};
use wavcraft_core::{Document, SpectrogramParams};

use crate::memory::{self, Memory};
use crate::{gb, ms, timed};

/// Rows per channel of a picture: the most the app asks for.
const ROWS: usize = 384;
/// Frames per read, as a block of the planned document model holds.
const READ_CHUNK: usize = 65_536;

/// Builds per-channel spectrogram overviews and times whole-file pictures at three column widths.
pub(crate) fn run_spectrogram(doc: &Document) -> Memory {
    let (frames, channels, rate) = (doc.frames(), doc.channels(), doc.sample_rate());
    let params = SpectrogramParams::default();
    let t = Instant::now();
    let mut per_channel = Vec::new();
    let sources: Vec<StoreChannel> = (0..channels).map(|ch| StoreChannel::new(&doc.state, ch)).collect();
    let overviews: Vec<Overview> = sources
        .iter()
        .map(|samples| {
            let c = Instant::now();
            let o = Overview::build_from(samples, &params);
            per_channel.push(format!("{:.0}", ms(c)));
            o
        })
        .collect();
    let overview_ms = ms(t);
    println!("working set after the overviews: {}", gb(memory::read().now));
    let overview_bytes: usize = overviews.iter().map(Overview::bytes).sum();
    println!(
        "spectrogram overview build: {overview_ms:.0} ms for {channels} ch ({} ms per channel), {:.1} MB",
        per_channel.join(" / "),
        overview_bytes as f64 / 1e6
    );
    for cols in [640usize, 1280, 2048] {
        let columns = Columns { start: 0.0, end: frames as f64, cols };
        let (best, median) = timed(5, || {
            for (samples, overview) in sources.iter().zip(&overviews) {
                std::hint::black_box(render_columns_from(samples, rate, columns, ROWS, &params, Some(overview)));
            }
        });
        println!(
            "spectrogram picture, whole file, {cols} x {ROWS} per channel: best {best:.1} ms, median {median:.1} ms for {channels} ch ({:.1} ms per channel)",
            median / channels.max(1) as f64
        );
    }
    memory::read()
}

/// Reads every sample in order in 64K-frame chunks into a scratch buffer.
pub(crate) fn run_ordered_read(doc: &Document) {
    let (frames, channels) = (doc.frames(), doc.channels());
    let t = Instant::now();
    let mut scratch = vec![0.0f32; READ_CHUNK];
    let mut sum = 0.0f64;
    for ch in 0..channels {
        let mut at = 0u64;
        while at < frames as u64 {
            let got = doc.state.read(ch, at, &mut scratch).unwrap_or(0);
            if got == 0 {
                break;
            }
            sum += scratch.iter().take(got).map(|v| f64::from(*v)).sum::<f64>();
            at += got as u64;
        }
    }
    let read_ms = ms(t);
    let bytes = (frames * channels * 4) as f64;
    println!(
        "full ordered read, {READ_CHUNK} frames at a time: {read_ms:.0} ms ({:.2} GB/s of f32; checksum {:.6})",
        bytes / 1e9 / (read_ms / 1000.0).max(1e-9),
        std::hint::black_box(sum)
    );
}

/// Re-reads and decodes the source file separately to split open time between I/O and decoding.
pub(crate) fn run_open_split(path: &Path) -> ExitCode {
    let t = Instant::now();
    let Ok(bytes) = std::fs::read(path) else {
        eprintln!("wavcraft-bench: cannot read {} again", path.display());
        return ExitCode::FAILURE;
    };
    let read_ms = ms(t);
    let t = Instant::now();
    let decoded = soundcraft_audio_io::decode(&bytes, path.extension().and_then(|e| e.to_str()));
    let decode_ms = ms(t);
    drop(bytes);
    drop(decoded);
    println!("open split: read the file {read_ms:.0} ms, decode {decode_ms:.0} ms (the rest of open is the peaks)");
    println!("peak working set, whole run: {}", gb(memory::read().peak));
    ExitCode::SUCCESS
}
