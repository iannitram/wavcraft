use std::collections::VecDeque;

use super::super::compressors::Latent;
use super::MODE;
use super::filter::{Filter, Shape};
use super::softener::Softener;
use Shape::{HighPass, LowPass, Peak};

/// One mode's fixed settings.
struct Mode {
    /// Filters before the compressor, and after it.
    before: &'static [Shape],
    after: &'static [Shape],
    threshold_db: f64,
    ratio: f64,
    attack_ms: f64,
    /// How fast the level detector falls.
    detector_ms: f64,
    /// The highest level the detector reads.
    ceiling: f64,
    /// Gain after the compressor, dB.
    gain_db: f64,
    /// Sudden starts are softened.
    soft: bool,
}

const MODES: [Mode; 3] = [
    Mode {
        before: &[HighPass(120.0, 0.841), Peak(2771.0, 0.909, 2.103), LowPass(16116.0, 0.561)],
        after: &[HighPass(105.0, 1.349)],
        threshold_db: -14.55,
        ratio: 5.26,
        attack_ms: 0.23,
        detector_ms: 0.0,
        ceiling: 1.0,
        gain_db: 4.0,
        soft: true,
    },
    Mode {
        before: &[HighPass(219.1, 0.78), Peak(4713.0, 0.912, 3.0), LowPass(15334.0, 0.561)],
        after: &[HighPass(156.9, 0.91)],
        threshold_db: -14.55,
        ratio: 5.26,
        attack_ms: 0.23,
        detector_ms: 0.0,
        ceiling: 1.0,
        gain_db: 4.0,
        soft: true,
    },
    Mode {
        before: &[HighPass(37.0, 1.21), HighPass(20.0, 0.29), Peak(2552.0, 0.4, -4.2), Peak(326.0, 1.09, 2.1)],
        after: &[],
        threshold_db: -9.556,
        ratio: 3.68,
        attack_ms: 3.36,
        detector_ms: 0.46,
        ceiling: f64::INFINITY,
        gain_db: -1.301,
        soft: false,
    },
];

const LOOK_AHEAD_MS: f64 = 1.0;
const RELEASE_MS: f64 = 50.0;

/// The share a follower moves each frame for a time constant of `ms`.
fn share(ms: f64, rate: f64) -> f64 {
    if ms <= 0.0 { 1.0 } else { 1.0 - (-1000.0 / (ms * rate)).exp() }
}

struct Lane {
    before: Vec<Filter>,
    after: Vec<Filter>,
    line: VecDeque<f64>,
}

/// The running effect: filters, one compressor gain for all channels, filters.
pub(super) struct Chain {
    mode: &'static Mode,
    softener: Option<Softener>,
    look: usize,
    lanes: Vec<Lane>,
    /// The filtered frame going into the look-ahead lines.
    frame: Vec<f64>,
    level: f64,
    gain: f64,
    attack: f64,
    release: f64,
    fall: f64,
    makeup: f64,
}

impl Chain {
    pub(super) fn new(p: &[f64], channels: usize, rate: u32) -> Chain {
        let rate = f64::from(rate.max(1));
        let mode = &MODES[(p.get(MODE).copied().unwrap_or(0.0).round() as usize).min(MODES.len() - 1)];
        let look = ((LOOK_AHEAD_MS * 0.001 * rate).round() as usize).max(1);
        let make = |shapes: &[Shape]| shapes.iter().map(|s| Filter::new(*s, rate)).collect::<Vec<_>>();
        let line = || {
            let mut q = VecDeque::with_capacity(look + 1);
            q.extend(std::iter::repeat_n(0.0, look));
            q
        };
        Chain {
            softener: mode.soft.then(|| Softener::new(channels, rate)),
            look,
            lanes: (0..channels).map(|_| Lane { before: make(mode.before), after: make(mode.after), line: line() }).collect(),
            frame: vec![0.0; channels],
            level: 0.0,
            gain: 1.0,
            attack: share(mode.attack_ms, rate),
            release: share(RELEASE_MS, rate),
            fall: share(mode.detector_ms, rate),
            makeup: 10f64.powf(mode.gain_db / 20.0),
            mode,
        }
    }

    /// The compressor's gain for a frame whose louder channel is at `peak`.
    fn step(&mut self, peak: f64) -> f64 {
        let peak = peak.min(self.mode.ceiling);
        self.level = if peak > self.level { peak } else { self.level + self.fall * (peak - self.level) };
        let over = 20.0 * self.level.max(1e-10).log10() - self.mode.threshold_db;
        let target = 10f64.powf((1.0 / self.mode.ratio - 1.0) * over.max(0.0) / 20.0);
        self.gain += (if target < self.gain { self.attack } else { self.release }) * (target - self.gain);
        self.gain
    }
}

impl Latent for Chain {
    fn latency(&self) -> usize {
        self.look
    }
    fn run(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        let chans = input.len().min(output.len()).min(self.lanes.len());
        let inputs = &input[..chans];
        let outputs = &mut output[..chans];
        let frames = inputs.iter().map(|c| c.len()).chain(outputs.iter().map(|c| c.len())).min().unwrap_or(0);
        for f in 0..frames {
            let clean = |x: f32| if x.is_finite() { f64::from(x) } else { 0.0 };
            let soft = self.softener.as_mut().map_or(1.0, |s| s.gain(inputs.iter().map(|i| clean(i.get(f).copied().unwrap_or(0.0)))));
            let mut peak = 0.0f64;
            for ((i, lane), held) in inputs.iter().zip(&mut self.lanes).zip(&mut self.frame) {
                let x = clean(i.get(f).copied().unwrap_or(0.0));
                *held = lane.before.iter_mut().fold(x * soft, |y, q| q.tick(y));
                peak = peak.max(held.abs());
            }
            let g = self.step(peak) * self.makeup;
            for ((o, lane), held) in outputs.iter_mut().zip(&mut self.lanes).zip(&self.frame) {
                lane.line.push_back(*held);
                let y = lane.line.pop_front().unwrap_or(0.0) * g;
                if let Some(slot) = o.get_mut(f) {
                    *slot = lane.after.iter_mut().fold(y, |y, q| q.tick(y)) as f32;
                }
            }
        }
    }
    fn clear(&mut self) {
        for lane in &mut self.lanes {
            lane.before.iter_mut().chain(lane.after.iter_mut()).for_each(Filter::clear);
            lane.line.iter_mut().for_each(|v| *v = 0.0);
        }
        if let Some(s) = &mut self.softener {
            s.clear();
        }
        self.level = 0.0;
        self.gain = 1.0;
    }
}
