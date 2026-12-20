//! Lookahead dynamics processor and [`Effect`] implementation for Dynamics Processing.

use std::collections::VecDeque;
use std::io;

use super::super::common::{Ahead, BUTTER_Q, Biquad, Envelope, Latent, Live, Smooth, delay_line, from_db, get, to_db};
use super::curve::Curve;
use super::params::{DYNPROC_PARAMS, dynproc};
use crate::effects::{Effect, EffectStream, ParamDesc, Run, RunContext};

struct DynProcCore {
    curve: Curve,
    look: usize,
    lines: Vec<VecDeque<f32>>,
    det: Vec<f64>,
    in_gain: f64,
    rms: bool,
    env: Vec<Envelope>,
    smooth: Vec<Smooth>,
    link: bool,
    side: Vec<[Biquad; 2]>,
    use_low: bool,
    use_high: bool,
    out: f64,
}

impl DynProcCore {
    /// Initialize the transfer curve, lookahead lines, sidechain band-limiting biquads, and detector/gain smoothers.
    fn new(p: &[f64], channels: usize, rate: u32) -> DynProcCore {
        let r = f64::from(rate.max(1));
        let look = (get(p, dynproc::LOOKAHEAD, 3.0).clamp(0.0, 500.0) * 0.001 * r).round() as usize;
        let low = get(p, dynproc::LOW_CUT, 20.0);
        let high = get(p, dynproc::HIGH_CUT, 24000.0);
        let lanes = channels.max(1);
        DynProcCore {
            curve: Curve::from_params(p),
            look,
            lines: (0..channels).map(|_| delay_line(look)).collect(),
            det: vec![0.0; channels],
            in_gain: from_db(get(p, dynproc::INPUT_GAIN, 0.0)),
            rms: get(p, dynproc::DETECTOR, 1.0) >= 0.5,
            env: vec![Envelope::new(get(p, dynproc::LD_ATTACK, 1.0), get(p, dynproc::LD_RELEASE, 100.0), r); lanes],
            smooth: vec![Smooth::new(get(p, dynproc::GP_ATTACK, 24.0), get(p, dynproc::GP_RELEASE, 100.0), r); lanes],
            link: get(p, dynproc::LINK, 0.0) >= 0.5,
            side: (0..channels).map(|_| [Biquad::highpass(low, BUTTER_Q, r), Biquad::lowpass(high.min(0.45 * r), BUTTER_Q, r)]).collect(),
            use_low: low > 21.0,
            use_high: high < 0.45 * r,
            out: get(p, dynproc::MAKEUP, 0.0) + get(p, dynproc::OUTPUT_GAIN, 0.0),
        }
    }

    /// Update detector `lane` with sample `x`, returning smoothed RMS or peak linear amplitude.
    fn level(&mut self, lane: usize, x: f64) -> f64 {
        if self.rms { (self.env[lane].step(x * x)).sqrt() } else { self.env[lane].step(x.abs()) }
    }
}

impl Latent for DynProcCore {
    /// Return the Dynamics Processing lookahead latency in frames.
    fn latency(&self) -> usize {
        self.look
    }
    /// Filter the sidechain, evaluate the piecewise/spline gain curve, smooth gain, and scale lookahead-delayed audio.
    fn run(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        let frames = input.first().map_or(0, |c| c.len());
        let chans = input.len().min(output.len()).min(self.lines.len());
        let mut det = std::mem::take(&mut self.det);
        for f in 0..frames {
            for c in 0..chans {
                let x = f64::from(input[c][f]);
                self.lines[c].push_back(x as f32);
                let mut s = x * self.in_gain;
                if self.use_low {
                    s = self.side[c][0].tick(s);
                }
                if self.use_high {
                    s = self.side[c][1].tick(s);
                }
                det[c] = s;
            }
            if self.link {
                let loud = det.iter().take(chans).map(|v| v.abs()).fold(0.0, f64::max);
                let lvl = to_db(self.level(0, loud));
                let target = self.curve.gain_db(lvl);
                let g = from_db(self.smooth[0].step(target) + self.out);
                for (line, out) in self.lines.iter_mut().zip(output.iter_mut()).take(chans) {
                    let d = f64::from(line.pop_front().unwrap_or(0.0));
                    out[f] = (d * g) as f32;
                }
            } else {
                for c in 0..chans {
                    let lvl = to_db(self.level(c, det[c]));
                    let target = self.curve.gain_db(lvl);
                    let g = from_db(self.smooth[c].step(target) + self.out);
                    let d = f64::from(self.lines[c].pop_front().unwrap_or(0.0));
                    output[c][f] = (d * g) as f32;
                }
            }
        }
        self.det = det;
    }
    /// Clear lookahead delay lines, level envelopes, gain smoothers, and sidechain biquads.
    fn clear(&mut self) {
        for l in &mut self.lines {
            l.iter_mut().for_each(|v| *v = 0.0);
        }
        self.env.iter_mut().for_each(|e| e.e = 0.0);
        self.smooth.iter_mut().for_each(|s| s.g = 0.0);
        self.side.iter_mut().flatten().for_each(Biquad::clear);
    }
}

pub struct DynamicsProcessing;

impl Effect for DynamicsProcessing {
    /// Return the stable effect identifier (`"dynamics_processing"`).
    fn id(&self) -> &'static str {
        "dynamics_processing"
    }
    /// Return the display name (`"Dynamics Processing"`).
    fn name(&self) -> &'static str {
        "Dynamics Processing"
    }
    /// Return the 29-parameter descriptor table for curve points, segments, lookahead, detector, and sidechain filters.
    fn parameters(&self) -> &'static [ParamDesc] {
        &DYNPROC_PARAMS
    }
    /// Start an offline lookahead-compensated Dynamics Processing run.
    fn begin(&self, p: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        Ok(Some(Box::new(Ahead::new(ctx, Box::new(DynProcCore::new(p, ctx.channels.len(), ctx.sample_rate))))))
    }
    /// Create a real-time Effects Rack Dynamics Processing stream.
    fn stream(&self, p: &[f64], channels: usize, rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        Ok(Some(Box::new(Live(Box::new(DynProcCore::new(p, channels, rate))))))
    }
    /// Reject stateless processing because Dynamics Processing requires lookahead and envelope state.
    fn process(&self, _p: &[f64], _f: u64, _i: &[&[f32]], _o: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("Dynamics Processing runs through Effect::begin"))
    }
}
