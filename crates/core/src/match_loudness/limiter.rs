//! Streamed true-peak-aware look-ahead limiter for Match Loudness.

use std::collections::VecDeque;
use std::io;

use crate::doc::DocState;

use super::target::{LIMITER_MARGIN_DB, Target};

/// The streamed look-ahead limiter: [`Limiter::gains`] gives the gain for a chunk.
pub(super) struct Limiter {
    look: usize,
    /// Frames read before a chunk: the minimum-filter and averaging history plus the interpolator's.
    pad_before: usize,
    ceiling: f32,
    release_coef: f32,
    pre: f32,
    channels: usize,
    len: u64,
    /// Gain at the end of the previous chunk (for the release).
    prev: f32,
}

impl Limiter {
    pub(super) fn new(doc: &DocState, t: &Target, pre: f32) -> Limiter {
        let rate = f64::from(doc.sample_rate().max(1));
        let look = ((t.look_ahead_ms.max(0.0) / 1000.0 * rate).round() as usize).max(1);
        let release = (t.release_ms.max(0.1) / 1000.0 * rate).max(1.0);
        Limiter {
            look,
            pad_before: 2 * look + 2,
            ceiling: 10f64.powf((t.max_true_peak_dbtp - LIMITER_MARGIN_DB) / 20.0) as f32,
            release_coef: (1.0 - (-1.0 / release).exp()) as f32,
            pre,
            channels: doc.channel_count(),
            len: doc.len_frames(),
            prev: 1.0,
        }
    }

    /// The gain (after `pre`) for frames `at..at + count`, in `(0, 1]`.
    pub(super) fn gains(&mut self, doc: &DocState, at: u64, count: usize) -> io::Result<Vec<f32>> {
        let lo = at.saturating_sub(self.pad_before as u64);
        let hi = (at + count as u64 + self.look as u64 + 3).min(self.len);
        let n = (hi - lo) as usize;
        let mut planar: Vec<Vec<f32>> = vec![vec![0.0; n]; self.channels];
        {
            let mut bufs: Vec<&mut [f32]> = planar.iter_mut().map(Vec::as_mut_slice).collect();
            doc.read_frames(lo, &mut bufs)?;
        }
        // Required gain at each sample: the ceiling over the larger of the sample and the three
        // interpolated points after it, over every channel.
        let at_ = |c: &[f32], i: isize| -> f32 {
            let j = i.clamp(0, c.len() as isize - 1) as usize;
            c[j] * self.pre
        };
        let mut req = vec![1.0f32; n];
        for (i, r) in req.iter_mut().enumerate() {
            let mut peak = 0.0f32;
            for c in &planar {
                let (p0, p1, p2, p3) = (at_(c, i as isize - 1), at_(c, i as isize), at_(c, i as isize + 1), at_(c, i as isize + 2));
                peak = peak.max(p1.abs());
                for t in [0.25f32, 0.5, 0.75] {
                    // Catmull-Rom between p1 and p2.
                    let v = 0.5
                        * (2.0 * p1 + (p2 - p0) * t + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t * t + (3.0 * p1 - p0 - 3.0 * p2 + p3) * t * t * t);
                    peak = peak.max(v.abs());
                }
            }
            if peak > self.ceiling {
                *r = self.ceiling / peak;
            }
        }
        // Minimum over [j, j + look], by a monotonic queue.
        let mut mn = vec![1.0f32; n];
        let mut q: VecDeque<usize> = VecDeque::new();
        let mut next = 0usize;
        for (j, m) in mn.iter_mut().enumerate() {
            let end = (j + self.look).min(n - 1);
            while next <= end {
                while q.back().is_some_and(|&b| req[b] >= req[next]) {
                    q.pop_back();
                }
                q.push_back(next);
                next += 1;
            }
            while q.front().is_some_and(|&f| f < j) {
                q.pop_front();
            }
            *m = q.front().map_or(1.0, |&f| req[f]);
        }
        // Mean of mn over [i - look, i], then the release.
        let mut prefix = vec![0.0f64; n + 1];
        for (i, m) in mn.iter().enumerate() {
            prefix[i + 1] = prefix[i] + f64::from(*m);
        }
        let mut out = Vec::with_capacity(count);
        for k in 0..count {
            let i = (at - lo) as usize + k;
            if i >= n {
                out.push(self.prev);
                continue;
            }
            let from = i.saturating_sub(self.look);
            let avg = ((prefix[i + 1] - prefix[from]) / (i + 1 - from) as f64) as f32;
            let recovered = self.prev + (1.0 - self.prev) * self.release_coef;
            self.prev = avg.min(recovered);
            out.push(self.prev);
        }
        Ok(out)
    }
}
