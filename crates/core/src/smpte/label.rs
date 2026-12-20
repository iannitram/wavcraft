//! Timecode frame-to-label conversion, including 29.97 drop-frame numbering.

use super::SmpteRate;

/// Timecode frames in ten minutes of 29.97 drop-frame.
const FRAMES_PER_TEN_MINUTES: u64 = 17_982;
/// Timecode frames in a minute that drops two numbers.
const FRAMES_PER_DROP_MINUTE: u64 = 1_798;

impl SmpteRate {
    /// The label of timecode frame `n`: (hours, minutes, seconds, frames).
    pub fn label(self, n: u64) -> (u64, u64, u64, u64) {
        let fps = self.nominal();
        let n = if self.is_drop() {
            // Put back the numbers the labels skipped, then count at a plain 30.
            let (tens, rest) = (n / FRAMES_PER_TEN_MINUTES, n % FRAMES_PER_TEN_MINUTES);
            n + 18 * tens + if rest >= 2 { 2 * ((rest - 2) / FRAMES_PER_DROP_MINUTE) } else { 0 }
        } else {
            n
        };
        let secs = n / fps;
        if self == SmpteRate::Cd75 {
            // No hours: minutes run on past 59.
            return (0, secs / 60, secs % 60, n % fps);
        }
        (secs / 3600, secs / 60 % 60, secs % 60, n % fps)
    }

    /// The timecode frame a label names, or `None` if the label does not exist (a frame number
    /// past the rate, a minute or second of 60 or more, or a number drop-frame skips).
    pub fn frame_of_label(self, h: u64, m: u64, s: u64, f: u64) -> Option<u64> {
        let fps = self.nominal();
        let cd = self == SmpteRate::Cd75;
        if (cd && h != 0) || (!cd && m >= 60) || s >= 60 || f >= fps || (self.is_drop() && s == 0 && f < 2 && !m.is_multiple_of(10)) {
            return None;
        }
        let minutes = h.checked_mul(60)?.checked_add(m)?;
        let labelled = minutes.checked_mul(60)?.checked_add(s)?.checked_mul(fps)?.checked_add(f)?;
        let skipped = if self.is_drop() { 2 * (minutes - minutes / 10) } else { 0 };
        Some(labelled - skipped)
    }
}
