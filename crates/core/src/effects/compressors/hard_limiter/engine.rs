use std::collections::VecDeque;

use super::lane::Lane;
use super::params::limiter;
use crate::effects::compressors::common::{Latent, coef, delay_line, from_db, get};

/// Brick-wall limiter: input boost, then a gain that is the smallest needed anywhere in the
/// next look-ahead window (so it is already down when a peak arrives), eased in over that window
/// and released at the release time. True Peak also counts the peaks between samples (estimated
/// by cubic interpolation at three points between each pair). A final clamp keeps every sample
/// at or under the ceiling.
pub(super) struct LimiterCore {
    ceiling: f64,
    boost: f64,
    look: usize,
    rel: f64,
    link: bool,
    true_peak: bool,
    /// Per gain lane (one when linked): sliding window minimum of needed gain.
    lanes: Vec<Lane>,
    /// Delay lines per channel.
    lines: Vec<VecDeque<f32>>,
    /// Per-channel needed gain scratch (avoids allocating in the audio callback).
    needs: Vec<f64>,
    /// Last four samples per channel, for the true-peak estimate.
    hist: Vec<[f64; 4]>,
}

impl LimiterCore {
    /// Configure ceiling, input boost, lookahead delay lines, and peak/true-peak lanes from `p`.
    pub(super) fn new(p: &[f64], channels: usize, rate: u32) -> LimiterCore {
        let rate = f64::from(rate.max(1));
        let look = ((get(p, limiter::LOOKAHEAD, 7.0).clamp(1.0, 20.0) * 0.001 * rate).round() as usize).max(1);
        let link = get(p, limiter::LINK, 1.0) >= 0.5;
        let lanes = if link { 1 } else { channels.max(1) };
        LimiterCore {
            ceiling: from_db(get(p, limiter::MAX_DB, -0.1).clamp(-100.0, 0.0)),
            boost: from_db(get(p, limiter::BOOST_DB, 0.0).clamp(-100.0, 50.0)),
            look,
            rel: coef(get(p, limiter::RELEASE, 100.0).clamp(1.0, 2000.0), rate),
            link,
            true_peak: get(p, limiter::MODE, 0.0) >= 0.5,
            lanes: (0..lanes).map(|_| Lane::with_capacity(look)).collect(),
            lines: (0..channels).map(|_| delay_line(look)).collect(),
            needs: vec![1.0; channels],
            hist: vec![[0.0; 4]; channels],
        }
    }

    /// Update channel `c`'s 4-sample history and return its sample peak or Catmull-Rom 4x true-peak estimate.
    fn peak_of(&mut self, c: usize, x: f64) -> f64 {
        let h = &mut self.hist[c];
        h.rotate_left(1);
        h[3] = x;
        if !self.true_peak {
            return x.abs();
        }
        // Catmull-Rom between h[1] and h[2] at quarter steps.
        let [p0, p1, p2, p3] = *h;
        let mut m = p2.abs().max(p1.abs());
        for t in [0.25, 0.5, 0.75] {
            let v = 0.5 * (2.0 * p1 + (-p0 + p2) * t + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t * t + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t * t * t);
            m = m.max(v.abs());
        }
        m.max(x.abs())
    }
}

impl Latent for LimiterCore {
    /// Return the limiter's lookahead delay in frames.
    fn latency(&self) -> usize {
        self.look
    }
    /// Boost input, compute linked or per-channel lookahead gain, apply it to delayed samples, and clamp at ceiling.
    fn run(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        let frames = input.first().map_or(0, |c| c.len());
        let chans = input.len().min(output.len()).min(self.lines.len());
        for f in 0..frames {
            let mut linked_need = 1.0f64;
            for (c, inp) in input.iter().enumerate().take(chans) {
                let raw = f64::from(inp[f]);
                let x = if raw.is_finite() { raw * self.boost } else { 0.0 };
                let pk = self.peak_of(c, x);
                let need = if pk > self.ceiling { self.ceiling / pk } else { 1.0 };
                linked_need = linked_need.min(need);
                self.needs[c] = need;
                self.lines[c].push_back(x as f32);
            }
            let look = self.look;
            let rel = self.rel;
            if self.link {
                let g = self.lanes[0].step(linked_need, look, rel);
                for (line, out) in self.lines.iter_mut().zip(output.iter_mut()).take(chans) {
                    let d = f64::from(line.pop_front().unwrap_or(0.0));
                    out[f] = (d * g).clamp(-self.ceiling, self.ceiling) as f32;
                }
            } else {
                for (((lane, need), line), out) in
                    self.lanes.iter_mut().zip(self.needs.iter().copied()).zip(self.lines.iter_mut()).zip(output.iter_mut()).take(chans)
                {
                    let g = lane.step(need, look, rel);
                    let d = f64::from(line.pop_front().unwrap_or(0.0));
                    out[f] = (d * g).clamp(-self.ceiling, self.ceiling) as f32;
                }
            }
        }
    }
    /// Zero all limiter delay lines, true-peak histories, and gain-smoothing deques.
    fn clear(&mut self) {
        for l in &mut self.lanes {
            l.clear();
        }
        for line in &mut self.lines {
            line.iter_mut().for_each(|v| *v = 0.0);
        }
        self.hist.iter_mut().for_each(|h| *h = [0.0; 4]);
    }
}
