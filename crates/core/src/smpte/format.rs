//! Timecode text formatting and parsing.

use super::SmpteRate;

impl SmpteRate {
    /// `hh:mm:ss:ff`; drop-frame writes `;` before the frames.
    pub fn format_frame(self, n: u64) -> String {
        let (h, m, s, f) = self.label(n);
        if self == SmpteRate::Cd75 {
            return format!("{m:02}:{s:02}:{f:02}");
        }
        // Frame numbers past 99 (rates over 100) take three digits.
        let w = if self.nominal() > 100 { 3 } else { 2 };
        let sep = if self.is_drop() { ';' } else { ':' };
        format!("{h:02}:{m:02}:{s:02}{sep}{f:0w$}")
    }

    /// Sample frame `sample` at `rate` Hz as a timecode.
    pub fn format(self, sample: usize, rate: u32) -> String {
        self.format_frame(self.frame_number(sample, rate))
    }

    /// The timecode of the frame nearest `seconds` (for ruler ticks).
    pub fn format_seconds(self, seconds: f64) -> String {
        let (num, den) = self.ratio();
        self.format_frame((seconds.max(0.0) * num as f64 / den as f64).round() as u64)
    }

    /// The sample frame a typed timecode means (the first sample of its timecode frame), or `None`
    /// if it does not read. Takes `[[[hh:]mm:]ss:]ff`-style text: two to four fields, `:` or `;`
    /// between them, so `1:15` is one second and fifteen frames.
    pub fn parse(self, text: &str, rate: u32) -> Option<usize> {
        let text = text.trim();
        if text.is_empty() || rate == 0 {
            return None;
        }
        let fields: Vec<&str> = text.split([':', ';']).collect();
        if fields.len() < 2 || fields.len() > 4 || fields.iter().any(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit())) {
            return None;
        }
        let mut v = [0u64; 4];
        for (slot, field) in v[4 - fields.len()..].iter_mut().zip(&fields) {
            *slot = field.parse().ok()?;
        }
        let n = self.frame_of_label(v[0], v[1], v[2], v[3])?;
        usize::try_from(self.first_sample(n, rate)).ok()
    }
}
