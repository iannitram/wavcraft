//! Task 03 acceptance tests 8-11: streamed open of the kit files (and other layouts) against
//! `soundcraft-audio-io`'s whole-file decode, the ramp oracle, cancel, and damaged files.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "open/damaged.rs"]
mod damaged;
#[path = "open/encodings.rs"]
mod encodings;
#[path = "open/layouts.rs"]
mod layouts;
#[path = "open/streams_and_cancel.rs"]
mod streams_and_cancel;

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use soundcraft_audio_io::{AudioBuffer, FileFormat, SampleFormat};
use wavcraft_core::doc::DocState;
use wavcraft_core::io::{OpenError, OpenOptions, open};
use wavcraft_core::store::Encoding;

/// A folder in the system's temp directory, removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    /// Creates a fresh temporary folder named with the process ID and `name`.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-open-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    /// Removes the temporary folder on drop.
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Builds `OpenOptions` placing session folders under `root`.
fn opts(root: &Path) -> OpenOptions {
    OpenOptions { sessions_root: Some(root.to_path_buf()), ..OpenOptions::default() }
}

/// Opens `path` with session folders under `root` and no progress callback or cancellation.
fn stream(path: &Path, root: &Path) -> Result<DocState, OpenError> {
    open(path, &opts(root), &mut |_| {}, &AtomicBool::new(false))
}

/// Converts every sample of `buf` into raw `f32::to_bits` values per channel.
fn bits(buf: &AudioBuffer) -> Vec<Vec<u32>> {
    buf.channels.iter().map(|c| c.iter().map(|v| v.to_bits()).collect()).collect()
}

/// Streamed open and audio-io's whole-file decode of `path` agree on every sample, bit for bit,
/// and on the rate and channel count.
fn same_as_audio_io(path: &Path, root: &Path) -> DocState {
    let bytes = std::fs::read(path).unwrap();
    let (info, want) = soundcraft_audio_io::decode(&bytes, path.extension().and_then(|e| e.to_str())).unwrap();
    let doc = stream(path, root).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let got = doc.to_audio_buffer().unwrap();
    let name = path.file_name().unwrap().to_string_lossy();
    assert_eq!((got.sample_rate, got.num_channels(), got.frames()), (want.sample_rate, want.num_channels(), want.frames()), "{name}");
    assert!(bits(&got) == bits(&want), "{name}: samples differ");
    let src = doc.source();
    assert_eq!((src.format, src.sample_format), (info.format, info.sample_format), "{name}");
    assert_eq!(src.bwf, info.bwf, "{name}");
    // Task 04b: 16- and 24-bit WAV, AIFF and FLAC are stored as integers, all else as f32.
    let want_encoding = match (src.format, src.sample_format) {
        (FileFormat::Wav | FileFormat::Aiff | FileFormat::Flac, SampleFormat::Int16) => Encoding::I16,
        (FileFormat::Wav | FileFormat::Aiff | FileFormat::Flac, SampleFormat::Int24) => Encoding::I24,
        _ => Encoding::F32,
    };
    assert_eq!(encodings(&doc), vec![want_encoding], "{name}: block encodings");
    doc
}

/// Every encoding the document's (non-zero) blocks use, without repeats.
fn encodings(doc: &DocState) -> Vec<Encoding> {
    let mut out = Vec::new();
    for ch in doc.channels() {
        for p in ch.pieces() {
            let e = p.block().encoding();
            if !p.block().is_zero() && !out.contains(&e) {
                out.push(e);
            }
        }
    }
    out
}

/// Writes `bytes` to `path` and returns `path` as a `PathBuf`.
fn write(path: &Path, bytes: &[u8]) -> PathBuf {
    std::fs::write(path, bytes).unwrap();
    path.to_path_buf()
}

/// A 32-bit float buffer with values that exercise every conversion: full scale both ways,
/// tiny values, and over full scale (float keeps it, integers clamp).
fn awkward(channels: usize, frames: usize) -> AudioBuffer {
    let mut x = 0x2545_F491u32;
    let channels = (0..channels)
        .map(|c| {
            (0..frames)
                .map(|n| match n % 7 {
                    0 => 1.0,
                    1 => -1.0,
                    2 => 1.0e-7 * c as f32,
                    3 => 1.5,
                    _ => {
                        x ^= x << 13;
                        x ^= x >> 17;
                        x ^= x << 5;
                        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
                    }
                })
                .collect()
        })
        .collect();
    AudioBuffer { sample_rate: 44_100, channels }
}

/// One MPEG-1 Layer III frame of silence: 128 kbit/s, 44.1 kHz, mono, no CRC (417 bytes). Side
/// info all zero means no Huffman data: it decodes to 1,152 zeros.
fn mp3_frame() -> Vec<u8> {
    let mut f = vec![0u8; 417];
    f[..4].copy_from_slice(&[0xFF, 0xFB, 0x90, 0xC0]);
    f
}
