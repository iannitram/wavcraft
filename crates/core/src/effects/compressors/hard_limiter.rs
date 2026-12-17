//! Brick-wall Hard Limiter effect with lookahead peak and Catmull-Rom true-peak detection.

use std::collections::VecDeque;
use std::io;

use super::common::{Ahead, Latent, Live, coef, delay_line, from_db, get};
use crate::effects::{Effect, EffectStream, ParamDesc, Run, RunContext};

pub mod limiter {
    pub const MODE: usize = 0;
    pub const MAX_DB: usize = 1;
    pub const BOOST_DB: usize = 2;
    pub const LOOKAHEAD: usize = 3;
    pub const RELEASE: usize = 4;
    pub const LINK: usize = 5;
}

pub struct HardLimiter;

static LIMITER_PARAMS: [ParamDesc; 6] = [
    ParamDesc::choice("mode", "Peak or True Peak", &["Peak", "True Peak"], 0),
    ParamDesc::db("max_amplitude_db", "Maximum Amplitude", -100.0, 0.0, -0.1),
    ParamDesc::db("boost_db", "Input Boost", -100.0, 50.0, 0.0),
    ParamDesc::time("lookahead_ms", "Look-Ahead Time", 1.0, 20.0, 7.0, "ms"),
    ParamDesc::time("release_ms", "Release Time", 10.0, 200.0, 100.0, "ms"),
    ParamDesc::choice("link", "Link Channels", &["off", "on"], 1),
];

/// Brick-wall limiter: input boost, then a gain that is the smallest needed anywhere in the
/// next look-ahead window (so it is already down when a peak arrives), eased in over that window
/// and released at the release time. True Peak also counts the peaks between samples (estimated
/// by cubic interpolation at three points between each pair). A final clamp keeps every sample
/// at or under the ceiling.
struct LimiterCore {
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

struct Lane {
    t: u64,
    window: VecDeque<(u64, f64)>,
    held: f64,
    boxed: VecDeque<f64>,
    sum: f64,
}

impl Lane {
    /// Preallocate monotonic-minimum and boxcar-smoothing deques for a `look`-frame lookahead window.
    fn with_capacity(look: usize) -> Lane {
        Lane { t: 0, window: VecDeque::with_capacity(look + 2), held: 1.0, boxed: VecDeque::with_capacity(look + 2), sum: 0.0 }
    }
    /// Push the gain needed now; returns the gain for the frame `look` frames ago.
    fn step(&mut self, need: f64, look: usize, rel: f64) -> f64 {
        let t = self.t;
        self.t += 1;
        // Monotonic deque maintains the minimum required gain across the next `look` frames in O(1) amortized time.
        while self.window.back().is_some_and(|(_, v)| *v >= need) {
            self.window.pop_back();
        }
        self.window.push_back((t, need));
        while self.window.front().is_some_and(|(i, _)| *i + (look as u64) < t) {
            self.window.pop_front();
        }
        let m = self.window.front().map_or(1.0, |(_, v)| *v);
        // Release towards unity, never above what the window needs.
        self.held = (self.held + rel * (1.0 - self.held)).min(m);
        self.boxed.push_back(self.held);
        self.sum += self.held;
        if self.boxed.len() > look {
            self.sum -= self.boxed.pop_front().unwrap_or(1.0);
        }
        // Boxcar moving average over `look` frames eases gain transitions linearly into upcoming peaks.
        (self.sum / self.boxed.len().max(1) as f64).clamp(0.0, 1.0)
    }
}

impl LimiterCore {
    /// Configure ceiling, input boost, lookahead delay lines, and peak/true-peak lanes from `p`.
    fn new(p: &[f64], channels: usize, rate: u32) -> LimiterCore {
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
            l.t = 0;
            l.window.clear();
            l.held = 1.0;
            l.boxed.clear();
            l.sum = 0.0;
        }
        for line in &mut self.lines {
            line.iter_mut().for_each(|v| *v = 0.0);
        }
        self.hist.iter_mut().for_each(|h| *h = [0.0; 4]);
    }
}

impl Effect for HardLimiter {
    /// Return the stable effect identifier (`"hard_limiter"`).
    fn id(&self) -> &'static str {
        "hard_limiter"
    }
    /// Return the display name (`"Hard Limiter"`).
    fn name(&self) -> &'static str {
        "Hard Limiter"
    }
    /// Return the peak/true-peak mode, ceiling, boost, lookahead, release, and link parameter descriptors.
    fn parameters(&self) -> &'static [ParamDesc] {
        &LIMITER_PARAMS
    }
    /// Start an offline lookahead-compensated Hard Limiter run.
    fn begin(&self, p: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        Ok(Some(Box::new(Ahead::new(ctx, Box::new(LimiterCore::new(p, ctx.channels.len(), ctx.sample_rate))))))
    }
    /// Create a real-time Effects Rack Hard Limiter stream.
    fn stream(&self, p: &[f64], channels: usize, rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        Ok(Some(Box::new(Live(Box::new(LimiterCore::new(p, channels, rate))))))
    }
    /// Reject stateless processing because the hard limiter requires lookahead buffering and state.
    fn process(&self, _p: &[f64], _f: u64, _i: &[&[f32]], _o: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("Hard Limiter runs through Effect::begin"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hard_limiter_holds_the_ceiling_with_lookahead() {
        let p = [0.0, -6.0, 10.0, 7.0, 100.0, 1.0];
        let mut core = LimiterCore::new(&p, 1, 48_000);
        let x: Vec<f32> = (0..9600).map(|n| (0.8 * (n as f64 * 0.05).sin()) as f32).collect();
        let mut y = vec![0.0f32; x.len()];
        core.run(&[&x], &mut [&mut y]);
        let ceiling = from_db(-6.0) as f32;
        assert!(y.iter().all(|v| v.abs() <= ceiling + 1e-6));
        assert!(y.iter().fold(0.0f32, |m, v| m.max(v.abs())) > 0.9 * ceiling);
    }
}
