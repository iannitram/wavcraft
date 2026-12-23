//! The test kit's acceptance tests (task 02): the same bytes every run, every file opens through
//! WavCraft's own open path, and the ramp file reads back as its formula. Plus checks that each
//! file holds what its name says.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "kit/signals.rs"]
mod signals;

use std::path::{Path, PathBuf};

use wavcraft_core::Document;
use wavcraft_testkit::*;

/// A folder in the system's temp directory, removed when dropped.
pub(crate) struct TempDir(pub(crate) PathBuf);

impl TempDir {
    /// Creates a fresh temporary folder named for this process and `name`.
    pub(crate) fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-testkit-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    /// Removes the temporary folder when dropped.
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Writes the default test kit into a fresh temporary folder.
pub(crate) fn kit(name: &str) -> TempDir {
    let dir = TempDir::new(name);
    write_kit(&dir.0, &KitOptions::default()).unwrap();
    dir
}

/// FNV-1a, 64-bit: enough to name a file's contents in a failure message.
fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xCBF2_9CE4_8422_2325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0000_0100_0000_01B3))
}

/// Opens `name` inside `dir` through WavCraft's document open path.
pub(crate) fn open(dir: &Path, name: &str) -> Document {
    Document::open(&dir.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// The whole document as one buffer, to compare its content (the app never does this).
pub(crate) fn audio(doc: &Document) -> wavcraft_core::AudioBuffer {
    doc.audio_buffer().unwrap()
}

/// Acceptance test 1: two runs into two folders give byte-identical files.
#[test]
fn the_kit_is_the_same_bytes_every_time() {
    let (a, b) = (TempDir::new("run-a"), TempDir::new("run-b"));
    let first = write_kit(&a.0, &KitOptions::default()).unwrap();
    let second = write_kit(&b.0, &KitOptions::default()).unwrap();
    let names = |paths: &[PathBuf]| paths.iter().map(|p| p.file_name().unwrap().to_owned()).collect::<Vec<_>>();
    assert_eq!(names(&first), names(&second));
    assert_eq!(first.len(), 10, "8 audio files and 2 sidecars: {:?}", names(&first));
    for (x, y) in first.iter().zip(&second) {
        let (bx, by) = (std::fs::read(x).unwrap(), std::fs::read(y).unwrap());
        assert!(!bx.is_empty(), "{} is empty", x.display());
        assert_eq!((bx.len(), fnv(&bx)), (by.len(), fnv(&by)), "{} differs between runs", x.display());
        assert!(bx == by, "{} differs between runs", x.display());
    }
    // Another seed changes the noise, not the deterministic signals.
    let c = TempDir::new("run-c");
    write_kit(&c.0, &KitOptions { seed: 7, ..KitOptions::default() }).unwrap();
    assert_ne!(std::fs::read(a.0.join(PINK)).unwrap(), std::fs::read(c.0.join(PINK)).unwrap());
    assert_eq!(std::fs::read(a.0.join(RAMP)).unwrap(), std::fs::read(c.0.join(RAMP)).unwrap());
}

/// Acceptance test 2: every kit file opens through `Document::open` with the right shape.
#[test]
fn every_kit_file_opens_in_wavcrafts_open_path() {
    let dir = kit("open");
    for e in expected(false) {
        let doc = open(&dir.0, e.name);
        assert_eq!((doc.channels(), doc.sample_rate(), doc.frames()), (e.channels, e.sample_rate, e.frames), "{}", e.name);
        assert_eq!(doc.peaks.len(), e.channels, "{}: one waveform overview per channel", e.name);
    }
}

/// Acceptance test 3: the ramp file reads back as `(n mod 65536) - 32768` for every `n`. The
/// oracle later tasks check edits against.
#[test]
fn the_ramp_reads_back_as_its_formula() {
    let dir = kit("ramp");
    let doc = open(&dir.0, RAMP);
    let whole = audio(&doc);
    let samples = &whole.channels[0];
    assert_eq!(samples.len(), 480_000);
    for (n, v) in samples.iter().enumerate() {
        let want = ramp_value(n as u64);
        assert_eq!(*v * 32_768.0, want as f32, "sample {n}");
    }
    // What makes it an oracle: no value repeats within 65,536 samples (1.36 s at 48 kHz).
    assert_eq!(ramp_value(0), -32_768);
    assert_eq!(ramp_value(65_535), 32_767);
    assert_eq!(ramp_value(65_536), -32_768);
}

#[test]
fn the_tone_is_1_khz_at_minus_20_dbfs_and_its_copies_hold_the_same_samples() {
    let dir = kit("tone");
    let wav = open(&dir.0, TONE);
    for ch in &audio(&wav).channels {
        let peak = ch.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        assert!((20.0 * f64::from(peak).log10() + 20.0).abs() < 0.01, "peak {peak}");
        // 1 kHz at 48 kHz: 48 samples a cycle, so 10 s holds 10,000 cycles: 9,999 upward zero
        // crossings after the one at sample 0.
        let ups = ch.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
        assert_eq!(ups, 9_999);
    }
    assert_eq!(audio(&wav).channels[0], audio(&wav).channels[1]);
    for copy in [TONE_AIFF, TONE_FLAC] {
        assert_eq!(audio(&open(&dir.0, copy)), audio(&wav), "{copy}");
    }
}
