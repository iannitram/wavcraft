//! Audio and transcript fixture builders for the L4.4 filler removal tests.

use std::path::Path;

use super::{Transcript, Word, transcript};

/// Sample rate of the test fixture WAV in Hz.
pub(super) const RATE: u32 = 48_000;
/// 30 s at 48 kHz.
pub(super) const FRAMES: u32 = 1_440_000;
/// Near-silence reaches this far either side of a filler word: word times are only good to tens
/// of milliseconds, so a real pause around a filler is a little wider than its timestamps.
const SILENCE_PAD: u64 = 480;
/// The one long gap between words: 2.0 s at 48 kHz.
const PAUSE: u64 = 96_000;

/// A 16-bit, 48000 Hz, mono WAV, `FRAMES` long: a quiet ramp for speech, and near-silence (zeros)
/// around each filler word and through the long pause.
pub(super) fn write_wav(path: &Path) {
    let data_len = FRAMES * 2;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    let t = words();
    let mut quiet: Vec<std::ops::Range<u64>> = transcript::filler::fillers(&t, &transcript::filler::DEFAULT_FILLERS)
        .into_iter()
        .map(|w| t.words[w].start.saturating_sub(SILENCE_PAD)..t.words[w].end + SILENCE_PAD)
        .collect();
    quiet.push(132_000..132_000 + PAUSE);
    for i in 0..FRAMES {
        let silent = quiet.iter().any(|r| r.contains(&u64::from(i)));
        let v = if silent { 0 } else { (100 * ((i % 100) + 1)) as i16 };
        out.extend_from_slice(&v.to_le_bytes());
    }
    std::fs::write(path, out).expect("write the test WAV");
}

/// Seven words with three fillers ("um", "uh", "umm") and one 2.0 s gap before "end".
pub(super) fn words() -> Transcript {
    let word = |text: &str, start: u64, end: u64| Word { text: text.to_string(), start, end };
    Transcript::new(
        RATE,
        vec![
            word("hello", 48_000, 72_000),
            word("um", 72_000, 84_000),
            word("world", 84_000, 96_000),
            word("uh", 96_000, 108_000),
            word("again", 108_000, 120_000),
            word("umm", 120_000, 132_000),
            word("end", 132_000 + PAUSE, 144_000 + PAUSE),
        ],
    )
}
