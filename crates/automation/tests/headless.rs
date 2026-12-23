//! The headless backend against real files: a 16-bit WAV written here with known samples, the
//! edits run through the control channel's verbs, and the saved file read back and compared
//! sample for sample with what those edits must produce.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};

use wavcraft_automation::Backend;
use wavcraft_automation::headless::Headless;
use wavcraft_core::DocState;

#[path = "headless/core.rs"]
mod core;
#[path = "headless/effects.rs"]
mod effects;
#[path = "headless/save_formats.rs"]
mod save_formats;
#[path = "headless/save_options.rs"]
mod save_options;

const RATE: u32 = 48_000;
pub(crate) const FRAMES: usize = 20_000;

/// Create and return a clean scratch folder for one test.
pub(crate) fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wavcraft-automation-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    dir
}

/// Two channels of distinct, deterministic 16-bit samples (never -32768, so inverting is exact).
pub(crate) fn source_samples() -> Vec<Vec<i32>> {
    let l = (0..FRAMES).map(|i| ((i * 7919) % 20_001) as i32 - 10_000).collect();
    let r = (0..FRAMES).map(|i| ((i * 104_729) % 20_011) as i32 - 10_005).collect();
    vec![l, r]
}

/// A plain PCM WAV, 16-bit, interleaved.
pub(crate) fn write_wav(path: &Path, channels: &[Vec<i32>]) {
    let ch = channels.len() as u16;
    let frames = channels[0].len();
    let data_len = (frames * usize::from(ch) * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&ch.to_le_bytes());
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * u32::from(ch) * 2).to_le_bytes());
    out.extend_from_slice(&(ch * 2).to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for f in 0..frames {
        for c in channels {
            out.extend_from_slice(&(c[f] as i16).to_le_bytes());
        }
    }
    std::fs::write(path, out).expect("write the test WAV");
}

/// Every channel of an open document, as 16-bit sample values.
fn read_back(doc: &DocState) -> Vec<Vec<i32>> {
    (0..doc.channel_count())
        .map(|ch| {
            let mut buf = vec![0f32; doc.len_frames() as usize];
            let n = doc.read(ch, 0, &mut buf).expect("read a channel");
            assert_eq!(n, buf.len(), "a whole channel reads back");
            buf.iter().map(|v| (v * 32_768.0).round() as i32).collect()
        })
        .collect()
}

/// The document a `Headless` has open, read back.
pub(crate) fn current(backend: &Headless) -> Vec<Vec<i32>> {
    read_back(backend.document().expect("a document is open"))
}

/// `source_samples` with `f` applied to every sample whose frame is in `range`: what the document
/// must hold after an edit that touches exactly those frames.
pub(crate) fn source_with(range: std::ops::Range<usize>, f: impl Fn(i32) -> i32) -> Vec<Vec<i32>> {
    source_samples().into_iter().map(|c| c.into_iter().enumerate().map(|(p, v)| if range.contains(&p) { f(v) } else { v }).collect()).collect()
}

/// Save what `b` has open as `name` in `dir`, open that file in a fresh backend and read it back.
pub(crate) fn saved(b: &mut Headless, dir: &Path, name: &str) -> Vec<Vec<i32>> {
    let out = dir.join(name);
    assert_eq!(b.answer_line(&format!("SAVE {}", out.display())), "OK");
    let mut reread = Headless::new(dir);
    assert_eq!(reread.answer_line(&format!("OPEN {}", out.display())), "OK");
    current(&reread)
}
