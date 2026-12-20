use std::ops::Range;

use super::super::Transcript;

/// Returns the default shortest gap that counts as a pause: 1.5 seconds in frames at `sample_rate` (Hz).
pub fn default_pause_frames(sample_rate: u32) -> u64 {
    u64::from(sample_rate) * 3 / 2
}

/// Returns every inter-word gap (in frames) that is at least `min_frames` long, in order.
/// Gaps before the first word and after the last are excluded, and zero-length gaps are never pauses.
pub fn pauses(t: &Transcript, min_frames: u64) -> Vec<Range<u64>> {
    t.words
        .windows(2)
        .filter_map(|pair| {
            let (start, end) = (pair[0].end, pair[1].start);
            let len = end.saturating_sub(start);
            (len > 0 && len >= min_frames).then_some(start..end)
        })
        .collect()
}

/// Returns the middle subrange of `pause` (in frames) to remove so that `keep_frames` remain.
/// Kept frames are split between the start and end (front rounds down); pauses no longer than
/// `keep_frames` return an empty range at `pause.start`.
pub fn shorten_cut(pause: Range<u64>, keep_frames: u64) -> Range<u64> {
    let len = pause.end.saturating_sub(pause.start);
    if keep_frames >= len {
        return pause.start..pause.start;
    }
    let front = keep_frames / 2;
    let back = keep_frames - front;
    (pause.start + front)..(pause.end - back)
}

/// Returns the non-empty cut range for each pause in `pauses` when keeping `keep_frames` per pause, in order.
/// Pauses no longer than `keep_frames` are omitted.
pub fn plan_shortens(pauses: &[Range<u64>], keep_frames: u64) -> Vec<Range<u64>> {
    pauses.iter().map(|pause| shorten_cut(pause.start..pause.end, keep_frames)).filter(|cut| cut.start != cut.end).collect()
}
