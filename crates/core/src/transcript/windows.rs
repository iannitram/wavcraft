//! The pause-aligned window plan for the transcript runner (L1.20): given the pauses found in
//! the transcript and the length of the audio (both in 16 kHz frames, the rate
//! [`crate::transcript::mel::SAMPLE_RATE`]), the frame ranges the runner feeds the engine.

use std::ops::Range;

use crate::transcript::Word;

/// The shortest whole window: 24 seconds at 16 kHz (the transcription rate).
pub const MIN_WINDOW: u64 = 24 * 16_000;
/// The longest whole window: 30 seconds at 16 kHz.
pub const MAX_WINDOW: u64 = 30 * 16_000;
/// The overlap between two neighbouring windows: 1 second at 16 kHz.
pub const OVERLAP: u64 = 16_000;

/// The windows to transcribe, in order, for `total` frames at 16 kHz, ending windows on a pause
/// where one lies in the allowed range.
pub fn plan(pauses: &[Range<u64>], total: u64) -> Vec<Range<u64>> {
    let mut windows = Vec::new();
    if total == 0 {
        return windows;
    }
    let mut start: u64 = 0;
    loop {
        if start + MIN_WINDOW >= total {
            windows.push(Range { start, end: total });
            break;
        }
        let aligned = pauses.iter().filter(|pause| pause.end >= start + MIN_WINDOW && pause.end <= start + MAX_WINDOW).map(|pause| pause.end).max();
        let end = match aligned {
            Some(end) => end,
            None => (start + MAX_WINDOW).min(total),
        };
        windows.push(Range { start, end });
        if end >= total {
            break;
        }
        let next = end - OVERLAP;
        start = if next > start { next } else { start + 1 };
    }
    windows
}

/// One list of words from two overlapping windows, with a word at the seam kept once.
/// Every word of `first` is kept, in order. A word of `second` is kept unless a word already
/// kept has the same `text` and its frames overlap it (`w.start < k.end && k.start < w.end`).
pub fn dedupe(first: &[Word], second: &[Word]) -> Vec<Word> {
    let mut kept: Vec<Word> = first.to_vec();
    for w in second {
        let repeated = kept.iter().any(|k| k.text == w.text && w.start < k.end && k.start < w.end);
        if !repeated {
            kept.push(w.clone());
        }
    }
    kept
}
