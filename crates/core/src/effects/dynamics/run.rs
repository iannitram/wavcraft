//! Stateful offline and streaming processor for [`super::Dynamics`].

use std::io;

use super::super::{EffectStream, Run};
use super::curve::curve_core;
use super::detector::{Detector, Gate, level_db};
use super::params::{
    ATTACK, AUTOGATE_DB, COMP_ON, GATE_ATTACK, GATE_HOLD, GATE_ON, GATE_RELEASE, LIMIT, LIMIT_ON, LIMIT_RELEASE, LINK, LOOKAHEAD, MAKEUP, RELEASE, on,
};

pub(super) struct DynamicsRun {
    p: Vec<f64>,
    attack: f64,
    release: f64,
    limit_release: f64,
    gate_attack: f64,
    gate_release: f64,
    gate_hold: usize,
    linked: bool,
    det: Vec<Detector>,
    /// The limiter's detectors (same attack, the limiter's release).
    lim: Vec<Detector>,
    gates: Vec<Gate>,
    /// Per channel, the last `lookahead` input frames (empty when there is no lookahead).
    ring: Vec<Vec<f32>>,
    pos: usize,
    gains: Vec<f64>,
    heard: Vec<f32>,
}

impl DynamicsRun {
    /// A run for `channels` channels at `rate` Hz. All memory is made here.
    pub(super) fn new(p: &[f64], rate: u32, channels: usize) -> DynamicsRun {
        let rate = rate as f64;
        let n = channels;
        let delay = (p[LOOKAHEAD] * rate / 1000.0).round() as usize;
        let linked = p[LINK] == 0.0;
        let get = |i: usize, d: f64| p.get(i).copied().filter(|v| v.is_finite() && *v > 0.0).unwrap_or(d);
        let coef = |ms: f64| (-1.0 / (ms * rate / 1000.0)).exp();
        let dets = if linked { 1 } else { n };
        DynamicsRun {
            p: p.to_vec(),
            attack: coef(p[ATTACK]),
            release: coef(p[RELEASE]),
            limit_release: coef(get(LIMIT_RELEASE, p[RELEASE])),
            gate_attack: 1.0 - coef(get(GATE_ATTACK, 1.0)),
            gate_release: 1.0 - coef(get(GATE_RELEASE, 100.0)),
            gate_hold: (get(GATE_HOLD, 1.0) * rate / 1000.0).round() as usize,
            linked,
            det: vec![Detector::default(); dets],
            lim: vec![Detector::default(); dets],
            gates: vec![Gate::default(); dets],
            ring: vec![vec![0.0; delay]; n],
            pos: 0,
            gains: vec![0.0; n],
            heard: vec![0.0; n],
        }
    }

    /// The gain in dB for a detector level, with the ceiling for `delayed_peak` when there is a
    /// lookahead.
    /// `x_db` is the detectors' input for detector `k`.
    fn gain_db(&mut self, k: usize, x_db: f64, delayed_peak: Option<f32>) -> f64 {
        let level = self.det[k].follow(x_db, self.attack, self.release);
        let makeup = if on(&self.p, COMP_ON) { self.p[MAKEUP] } else { 0.0 };
        let mut g = curve_core(&self.p, level) + makeup - level;
        if on(&self.p, LIMIT_ON) {
            let lim = self.lim[k].follow(x_db, self.attack, self.limit_release);
            g = g.min(self.p[LIMIT] - lim);
            if let Some(d) = delayed_peak.filter(|d| *d > 0.0) {
                g = g.min(self.p[LIMIT] - level_db(d));
            }
        }
        if on(&self.p, GATE_ON) {
            g += self.gates[k].step(level, self.p[AUTOGATE_DB], self.gate_hold, self.gate_attack, self.gate_release);
        }
        g
    }
}

impl Run for DynamicsRun {
    fn process(&mut self, _first_frame: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> io::Result<()> {
        let n = input.len();
        if n != self.ring.len() {
            return Err(io::Error::other("the channel count changed during a run"));
        }
        let delay = self.ring.first().map_or(0, Vec::len);
        let frames = input.first().map_or(0, |c| c.len());
        for f in 0..frames {
            // what comes out this frame: the input, or the input from `delay` frames ago
            for (c, ch) in input.iter().enumerate() {
                self.heard[c] = if delay > 0 { self.ring[c][self.pos] } else { ch[f] };
            }
            if self.linked {
                let loudest = input.iter().map(|ch| if ch[f].is_finite() { ch[f].abs() } else { 1.0 }).fold(0.0f32, f32::max);
                let ceiling = (delay > 0).then(|| self.heard.iter().fold(0.0f32, |m, v| m.max(if v.is_finite() { v.abs() } else { 1.0 })));
                let g = self.gain_db(0, level_db(loudest), ceiling);
                self.gains.iter_mut().for_each(|x| *x = g);
            } else {
                for (c, ch) in input.iter().enumerate() {
                    let ceiling = (delay > 0).then(|| if self.heard[c].is_finite() { self.heard[c].abs() } else { 1.0 });
                    self.gains[c] = self.gain_db(c, level_db(ch[f]), ceiling);
                }
            }
            for c in 0..n {
                output[c][f] = (self.heard[c] as f64 * 10f64.powf(self.gains[c] / 20.0)) as f32;
                if delay > 0 {
                    self.ring[c][self.pos] = input[c][f];
                }
            }
            if delay > 0 {
                self.pos = (self.pos + 1) % delay;
            }
        }
        Ok(())
    }
}

impl EffectStream for DynamicsRun {
    fn process_block(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        // Check the channel count first: `Run::process` would build an error (an allocation) for it.
        if input.len() != self.ring.len() || output.len() != input.len() {
            for (i, o) in input.iter().zip(output.iter_mut()) {
                o.copy_from_slice(i);
            }
            return;
        }
        if Run::process(self, 0, input, output).is_err() {
            for (i, o) in input.iter().zip(output.iter_mut()) {
                o.copy_from_slice(i);
            }
        }
    }

    fn reset(&mut self) {
        self.det.iter_mut().for_each(|d| *d = Detector::default());
        self.lim.iter_mut().for_each(|d| *d = Detector::default());
        self.gates.iter_mut().for_each(|g| *g = Gate::default());
        self.ring.iter_mut().for_each(|r| r.fill(0.0));
        self.pos = 0;
        self.gains.fill(0.0);
        self.heard.fill(0.0);
    }
}
