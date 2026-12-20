use super::TimeFormat;
use crate::tempo::Tempo;

impl TimeFormat {
    /// How many frames one step of the digit group under character `char_idx` of `text` (a time
    /// written in this format) is worth, for scrubbing by dragging (roadmap A105). Decimal and
    /// Compact: hours, minutes, seconds, then the fraction (a fraction digit group of n digits
    /// steps by 10^(3-n) ms). SMPTE: hours, minutes, seconds, frames. Samples: the one digit
    /// (steps by its power of ten). `None` when `text` has no digit there or the rate is 0. At
    /// least 1 frame.
    pub fn unit_at(self, text: &str, char_idx: usize, sample_rate: u32) -> Option<usize> {
        self.unit_at_with(text, char_idx, sample_rate, &Tempo::default())
    }

    /// [`unit_at`](Self::unit_at) with the document's tempo for Bars and Beats: a bar, a beat or
    /// one tick at that tempo.
    pub fn unit_at_with(self, text: &str, char_idx: usize, sample_rate: u32, tempo: &Tempo) -> Option<usize> {
        let rate = u64::from(sample_rate);
        let chars: Vec<char> = text.chars().collect();
        if rate == 0 || chars.is_empty() {
            return None;
        }
        let idx = char_idx.min(chars.len() - 1);
        // A separator under the pointer belongs to the group on its right, then on its left.
        let idx = if chars[idx].is_ascii_digit() {
            idx
        } else {
            (idx + 1..chars.len()).find(|i| chars[*i].is_ascii_digit()).or_else(|| (0..idx).rev().find(|i| chars[*i].is_ascii_digit()))?
        };
        if self == TimeFormat::BarsBeats {
            let is_sep = |c: &char| matches!(c, ':' | '.');
            let group_start = (0..=idx).rev().find(|i| is_sep(&chars[*i])).map_or(0, |i| i + 1);
            let secs = f64::from(sample_rate);
            let frames = match group_start.checked_sub(1).map(|i| chars[i]) {
                // The tick: a beat is 960 * 4 / denominator ticks.
                Some('.') => {
                    let ticks_per_beat = 960.0 * 4.0 / f64::from(tempo.denominator.max(1));
                    (tempo.beat_seconds() * secs / ticks_per_beat).round().max(1.0)
                }
                Some(':') => (tempo.beat_seconds() * secs).round().max(1.0),
                _ => (tempo.bar_seconds() * secs).round().max(1.0),
            };
            return usize::try_from(frames as u64).ok();
        }
        if self == TimeFormat::Samples {
            let from_right = chars[idx + 1..].iter().filter(|c| c.is_ascii_digit()).count() as u32;
            return usize::try_from(10u64.checked_pow(from_right)?).ok();
        }
        let is_sep = |c: &char| matches!(c, ':' | ';' | '.');
        let group_start = (0..=idx).rev().find(|i| is_sep(&chars[*i])).map_or(0, |i| i + 1);
        let group_end = (idx..chars.len()).find(|i| is_sep(&chars[*i])).unwrap_or(chars.len());
        let has_fraction = matches!(self, TimeFormat::Decimal | TimeFormat::Compact) && chars.contains(&'.');
        let sep_before = group_start.checked_sub(1).map(|i| chars[i]);
        let seps_after = chars[group_end..].iter().filter(|c| is_sep(c)).count();
        let frames = if sep_before == Some('.') {
            let digits = group_end - group_start;
            let ms = 10u64.pow(3u32.saturating_sub(digits as u32));
            rate * ms / 1000
        } else {
            // Position among the whole-number groups, from the right (0 = the last one).
            let unit_secs = |from_right: usize| 60u64.pow(from_right.min(2) as u32);
            match self.smpte() {
                // The frame group: one frame of this format's rate (at least 1 sample).
                Some(r) if seps_after == 0 => ((f64::from(sample_rate) * r.frame_seconds()).round() as u64).max(1),
                Some(_) => rate * unit_secs(seps_after - 1),
                None => rate * unit_secs(seps_after - usize::from(has_fraction)),
            }
        };
        usize::try_from(frames.max(1)).ok()
    }

    /// `frame` moved by `steps` of `unit` frames, kept in `0..=total`.
    pub fn scrub(frame: usize, steps: i64, unit: usize, total: usize) -> usize {
        let moved = frame as i128 + i128::from(steps) * unit as i128;
        moved.clamp(0, total as i128) as usize
    }
}
