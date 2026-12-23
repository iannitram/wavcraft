//! Integration tests and shared WAV fixtures for `wavcraft_automation::script`.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};

use wavcraft_automation::Backend;
use wavcraft_automation::headless::Headless;
use wavcraft_core::doc::edit::Crossfades;

#[path = "script/parse.rs"]
mod parse;
#[path = "script/run.rs"]
mod run;

const RATE: u32 = 48_000;
const FRAMES: u32 = 20_000;
/// One 16-bit step: the save rounds each sample to the nearest 1/32768.
pub(crate) const LSB: f32 = 1.0 / 32768.0;

/// A 16-bit, 48000 Hz, stereo WAV, `FRAMES` long. Channel 0 at frame i is `100 * ((i % 100) + 1)`
/// (100 to 10000, never 0); channel 1 is its negative.
fn write_wav(path: &Path) {
    let data_len = FRAMES * 2 * 2;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 4).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for i in 0..FRAMES {
        let v = (100 * ((i % 100) + 1)) as i16;
        out.extend_from_slice(&v.to_le_bytes());
        out.extend_from_slice(&(-v).to_le_bytes());
    }
    std::fs::write(path, out).expect("write the test WAV");
}

/// A headless backend with `tone.wav` open, in a fresh scratch folder named after the test.
pub(crate) fn open_tone(name: &str) -> Headless {
    let dir: PathBuf = std::env::temp_dir().join(format!("wavcraft-script-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    let wav = dir.join("tone.wav");
    write_wav(&wav);
    let mut head = Headless::with_crossfades(dir.join("sessions"), Crossfades::NONE);
    head.execute(&wavcraft_automation::Request::Open(wav)).expect("open the test WAV");
    head
}

/// Frames `start..start + n` of channel `ch` of the open document.
pub(crate) fn read(head: &Headless, ch: usize, start: u64, n: usize) -> Vec<f32> {
    let doc = head.document().expect("a document is open");
    let mut out = vec![0.0f32; n];
    let got = doc.read(ch, start, &mut out).expect("read the document");
    assert_eq!(got, n, "the document ends before frame {}", start + n as u64);
    out
}

/// The source value of channel `ch` at frame `i`, as the file holds it.
pub(crate) fn source(ch: usize, i: u64) -> f32 {
    let v = (100 * ((i % 100) + 1)) as f32 / 32768.0;
    if ch == 0 { v } else { -v }
}
