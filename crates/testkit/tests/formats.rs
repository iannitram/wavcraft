//! Item f91: Sony Wave64, Apple CAF and Sun/NeXT AU written by `save_as` and read back by our
//! own readers, sample for sample, and raw (headerless) import of known bytes.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "formats/containers.rs"]
mod containers;
#[path = "formats/raw_import.rs"]
mod raw_import;

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use wavcraft_core::AudioBuffer;
use wavcraft_core::doc::DocState;
use wavcraft_core::io::{OpenError, OpenOptions, open};
use wavcraft_core::save::{SampleType, quantize};

/// A folder in the system's temp directory, removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    /// Creates a fresh temporary folder named with the process ID and `name`.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-formats-test-{}-{name}", std::process::id()));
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

/// Opens `path` with session folders under `root`.
fn load(path: &Path, root: &Path) -> Result<DocState, OpenError> {
    open(path, &opts(root), &mut |_| {}, &AtomicBool::new(false))
}

/// Generates a deterministic multi-channel `AudioBuffer` covering near-full-scale, zero, and PRNG samples.
fn buffer(channels: usize, frames: usize) -> AudioBuffer {
    let mut x = 0x1234_5678u32;
    let channels = (0..channels)
        .map(|c| {
            (0..frames)
                .map(|n| match n % 5 {
                    0 => 0.999,
                    1 => -1.0,
                    2 => 0.0,
                    _ => {
                        x ^= x << 13;
                        x ^= x >> 17;
                        x ^= x << 5;
                        ((x as f32 / u32::MAX as f32) * 2.0 - 1.0) * (0.5 + 0.1 * c as f32)
                    }
                })
                .collect()
        })
        .collect();
    AudioBuffer { sample_rate: 44_100, channels }
}

/// A document holding `buf`: written as a float WAV (exact), opened.
fn doc_of(buf: &AudioBuffer, dir: &Path) -> DocState {
    let src = dir.join("src.wav");
    let d = {
        let tmp = dir.join("seed.wav");
        let bytes = soundcraft_audio_io::encode(
            buf,
            &soundcraft_audio_io::EncodeOptions {
                format: soundcraft_audio_io::FileFormat::Wav,
                bit_depth: soundcraft_audio_io::BitDepth::Float32,
                dither: false,
                bwf: None,
            },
        )
        .unwrap();
        std::fs::write(&tmp, bytes).unwrap();
        tmp
    };
    std::fs::rename(&d, &src).unwrap();
    load(&src, &dir.join("sessions")).unwrap()
}

/// What `ty` stores of `x` and reads back.
fn expected(x: f32, ty: SampleType) -> f32 {
    match ty {
        SampleType::Int16 => (f64::from(quantize(x, 16)) / 32_768.0) as f32,
        SampleType::Int24 => (f64::from(quantize(x, 24)) / 8_388_608.0) as f32,
        SampleType::Int32 => (f64::from(quantize(x, 32)) / 2_147_483_648.0) as f32,
        SampleType::Float32 | SampleType::Float64 => x,
    }
}
