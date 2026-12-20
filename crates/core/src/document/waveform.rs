//! Pixel-column waveform queries combining overviews and zoomed sample reads.

use super::Document;
use super::peaks::PEAK_MIN_SPAN;

impl Document {
    /// `(min, max)` per pixel column for drawing channel `ch` over the frame range
    /// `[start, end)`.
    ///
    /// A column of at least [`PEAK_MIN_SPAN`] frames comes from the overview: it contains the
    /// column's own range and is within one [`PEAK_BLOCK`] of it on each side. Narrower columns
    /// (zoomed in) are computed from the samples, read from the store: only the frames on screen,
    /// at most `cols * PEAK_MIN_SPAN + 1` frames per call, so single samples stay visible and
    /// exact.
    pub fn waveform_columns(&self, ch: usize, start: f64, end: f64, cols: usize) -> Vec<(f32, f32)> {
        let silent = || vec![(0.0, 0.0); cols];
        let Some(peaks) = self.peaks.get(ch) else { return silent() };
        if cols == 0 || !start.is_finite() || !end.is_finite() || end <= start {
            return silent();
        }
        let per_col = (end - start) / cols as f64;
        if per_col >= PEAK_MIN_SPAN {
            return peaks.columns(start, end, cols);
        }
        let len = self.frames();
        // Only the frames this view shows are read: at most `cols * PEAK_MIN_SPAN + 1` of them.
        let first_frame = start.max(0.0).floor() as usize;
        let last_frame = (end.ceil().max(0.0) as usize).min(len);
        if first_frame >= last_frame {
            return silent();
        }
        let mut samples = vec![0.0f32; last_frame - first_frame];
        match self.state.read(ch, first_frame as u64, &mut samples) {
            Ok(n) => samples.truncate(n),
            Err(e) => {
                log::warn!(target: "wavcraft", "reading the waveform from the store failed: {e}");
                return silent();
            }
        }
        (0..cols)
            .map(|c| {
                let a = start + c as f64 * per_col;
                let b = a + per_col;
                if b <= 0.0 || a >= len as f64 {
                    return (0.0, 0.0);
                }
                let first = a.max(0.0).floor() as usize;
                let last = (b.ceil() as usize).clamp(first + 1, len);
                let span = samples.get(first.saturating_sub(first_frame)..last.saturating_sub(first_frame)).unwrap_or(&[]);
                let folded = span.iter().filter(|v| v.is_finite()).fold((f32::INFINITY, f32::NEG_INFINITY), |m, v| (m.0.min(*v), m.1.max(*v)));
                if folded.0 > folded.1 { (0.0, 0.0) } else { folded }
            })
            .collect()
    }
}
