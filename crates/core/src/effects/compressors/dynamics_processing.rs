//! Dynamics Processing effect with piecewise/spline transfer curves and sidechain band limiting.

use std::collections::VecDeque;
use std::io;

use super::common::{Ahead, BUTTER_Q, Biquad, Envelope, FLOOR_DB, Latent, Live, Smooth, delay_line, from_db, get, to_db};
use crate::effects::{Effect, EffectStream, ParamDesc, Run, RunContext};

pub mod dynproc {
    /// How many thresholds the curve has (1 to 4); segments are one more.
    pub const POINTS: usize = 0;
    /// Thresholds T1 > T2 > ... (dB), at `THRESHOLD + k`.
    pub const THRESHOLD: usize = 1;
    /// Segment `s` (0 is above T1, `s` is below T`s`): type at `SEGMENT + 2 * s`, ratio next.
    pub const SEGMENT: usize = 5;
    pub const SPLINE: usize = 15;
    pub const MAKEUP: usize = 16;
    pub const LOOKAHEAD: usize = 17;
    pub const NOISE_GATING: usize = 18;
    pub const INPUT_GAIN: usize = 19;
    pub const LD_ATTACK: usize = 20;
    pub const LD_RELEASE: usize = 21;
    pub const DETECTOR: usize = 22;
    pub const OUTPUT_GAIN: usize = 23;
    pub const GP_ATTACK: usize = 24;
    pub const GP_RELEASE: usize = 25;
    pub const LINK: usize = 26;
    pub const LOW_CUT: usize = 27;
    pub const HIGH_CUT: usize = 28;
    /// Segment types.
    pub const NEUTRAL: f64 = 0.0;
    pub const COMPRESSOR: f64 = 1.0;
    pub const EXPANDER: f64 = 2.0;
    /// A ratio at or above this is "Infinite".
    pub const INFINITE: f64 = 1000.0;
}

const SEG_TYPES: &[&str] = &["Neutral", "Compressor", "Expander"];

static DYNPROC_PARAMS: [ParamDesc; 29] = [
    ParamDesc::number("points", "Thresholds", 1.0, 4.0, 1.0, ""),
    ParamDesc::db("t1_db", "Threshold 1", -100.0, 0.0, -20.0),
    ParamDesc::db("t2_db", "Threshold 2", -100.0, 0.0, -40.0),
    ParamDesc::db("t3_db", "Threshold 3", -100.0, 0.0, -60.0),
    ParamDesc::db("t4_db", "Threshold 4", -100.0, 0.0, -80.0),
    ParamDesc::choice("s0_type", "Segment 1 Type", SEG_TYPES, 0),
    ParamDesc::number("s0_ratio", "Segment 1 Ratio", 1.0, 1000.0, 1.0, ":1"),
    ParamDesc::choice("s1_type", "Segment 2 Type", SEG_TYPES, 0),
    ParamDesc::number("s1_ratio", "Segment 2 Ratio", 1.0, 1000.0, 1.0, ":1"),
    ParamDesc::choice("s2_type", "Segment 3 Type", SEG_TYPES, 0),
    ParamDesc::number("s2_ratio", "Segment 3 Ratio", 1.0, 1000.0, 1.0, ":1"),
    ParamDesc::choice("s3_type", "Segment 4 Type", SEG_TYPES, 0),
    ParamDesc::number("s3_ratio", "Segment 4 Ratio", 1.0, 1000.0, 1.0, ":1"),
    ParamDesc::choice("s4_type", "Segment 5 Type", SEG_TYPES, 0),
    ParamDesc::number("s4_ratio", "Segment 5 Ratio", 1.0, 1000.0, 1.0, ":1"),
    ParamDesc::choice("spline", "Spline Curves", &["off", "on"], 0),
    ParamDesc::db("makeup_db", "Make-Up Gain", -40.0, 40.0, 0.0),
    ParamDesc::time("lookahead_ms", "Look-Ahead Time", 0.0, 500.0, 3.0, "ms"),
    ParamDesc::choice("noise_gating", "Noise Gating (if expanding more than 50:1)", &["off", "on"], 0),
    ParamDesc::db("input_gain_db", "Level Detector Input Gain", -40.0, 40.0, 0.0),
    ParamDesc::time("ld_attack_ms", "Level Detector Attack Time", 0.0, 500.0, 1.0, "ms"),
    ParamDesc::time("ld_release_ms", "Level Detector Release Time", 0.0, 2000.0, 100.0, "ms"),
    ParamDesc::choice("detector", "Level Detector", &["Peak", "RMS"], 1),
    ParamDesc::db("output_gain_db", "Gain Processor Output Gain", -40.0, 40.0, 0.0),
    ParamDesc::time("gp_attack_ms", "Gain Processor Attack Time", 0.0, 500.0, 24.0, "ms"),
    ParamDesc::time("gp_release_ms", "Gain Processor Release Time", 0.0, 2000.0, 100.0, "ms"),
    ParamDesc::choice("link", "Link Channels", &["off", "on"], 0),
    ParamDesc::frequency("low_cut_hz", "Low Cutoff", 20.0, 24000.0, 20.0),
    ParamDesc::frequency("high_cut_hz", "High Cutoff", 20.0, 24000.0, 24000.0),
];

/// The transfer curve of Dynamics Processing, from the segment table as Audition lists it.
pub struct Curve {
    thresholds: Vec<f64>,
    /// Slopes (output dB per input dB) of segment 0 (above T1) down to the last.
    slopes: Vec<f64>,
    spline: bool,
}

/// Map a segment type (Neutral, Compressor, Expander) and ratio to its transfer-curve slope (dB out per dB in).
fn slope(kind: f64, ratio: f64, gate_over_50: bool) -> f64 {
    let r = ratio.max(1.0);
    match kind.round() as i64 {
        1 => 1.0 / r,
        2 => {
            if r >= dynproc::INFINITE || (gate_over_50 && r > 50.0) {
                f64::INFINITY
            } else {
                r
            }
        }
        _ => 1.0,
    }
}

impl Curve {
    /// Parse sorted thresholds, segment slopes, noise-gating flag, and spline smoothing from `p`.
    pub fn from_params(p: &[f64]) -> Curve {
        let n = get(p, dynproc::POINTS, 1.0).round().clamp(1.0, 4.0) as usize;
        let gate = get(p, dynproc::NOISE_GATING, 0.0) >= 0.5;
        let mut thresholds: Vec<f64> = (0..n).map(|k| get(p, dynproc::THRESHOLD + k, -20.0)).collect();
        for k in 1..thresholds.len() {
            thresholds[k] = thresholds[k].min(thresholds[k - 1]);
        }
        let slopes = (0..=n).map(|s| slope(get(p, dynproc::SEGMENT + 2 * s, 0.0), get(p, dynproc::SEGMENT + 2 * s + 1, 1.0), gate)).collect();
        Curve { thresholds, slopes, spline: get(p, dynproc::SPLINE, 0.0) >= 0.5 }
    }

    /// Output level (dB) for input level `x` (dB) on the straight-line curve: the first
    /// threshold sits on the unity line and each segment runs from its threshold at its slope.
    /// `inf_out` is the output returned when an infinite-slope gate segment is reached.
    fn linear_with(&self, x: f64, inf_out: f64) -> f64 {
        let Some(&t1) = self.thresholds.first() else { return x };
        if x >= t1 {
            return t1 + (x - t1) * self.slopes[0];
        }
        let mut y = t1;
        for (k, &t) in self.thresholds.iter().enumerate() {
            let s = self.slopes[k + 1];
            let lower = self.thresholds.get(k + 1).copied().unwrap_or(f64::NEG_INFINITY);
            if x >= lower {
                return if s.is_infinite() { inf_out } else { y + (x - t) * s };
            }
            if s.is_infinite() {
                return inf_out;
            }
            y += (lower - t) * s;
        }
        y
    }

    /// The curve, smoothed over +-3 dB when Spline Curves is on.
    pub fn out_db(&self, x: f64) -> f64 {
        if !self.spline {
            return self.linear_with(x, FLOOR_DB).max(FLOOR_DB);
        }
        let n = 7;
        // 7-point uniform boxcar average over [x - 3 dB, x + 3 dB] rounds sharp threshold knees.
        let sum: f64 = (0..n).map(|i| self.linear_with(x - 3.0 + i as f64, FLOOR_DB)).sum();
        (sum / n as f64).max(FLOOR_DB)
    }

    /// Target gain change (dB) at input level `lvl` (dB). Keeps infinite/steep expanders closed at
    /// `FLOOR_DB` down to silence rather than cancelling `FLOOR_DB - FLOOR_DB` back to 0 dB.
    fn gain_db(&self, lvl: f64) -> f64 {
        let eval = |x: f64| (self.linear_with(x, x + FLOOR_DB) - x).clamp(FLOOR_DB, 100.0);
        if !self.spline {
            return eval(lvl);
        }
        let n = 7;
        let sum: f64 = (0..n).map(|i| eval(lvl - 3.0 + i as f64)).sum();
        (sum / n as f64).clamp(FLOOR_DB, 100.0)
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;

    fn dp(points: usize, t: &[f64], segs: &[(f64, f64)]) -> Vec<f64> {
        let mut p: Vec<f64> = DYNPROC_PARAMS.iter().map(|d| d.default).collect();
        p[dynproc::POINTS] = points as f64;
        for (k, v) in t.iter().enumerate() {
            p[dynproc::THRESHOLD + k] = *v;
        }
        for (s, (kind, r)) in segs.iter().enumerate() {
            p[dynproc::SEGMENT + 2 * s] = *kind;
            p[dynproc::SEGMENT + 2 * s + 1] = *r;
        }
        p
    }

    #[test]
    fn dynamics_processing_curves_match_audition_graphs() {
        use dynproc::{COMPRESSOR as C, EXPANDER as E, INFINITE, NEUTRAL as N};
        // "3:1, Expander < 10dB": Audition's graph puts its points at (-38.8, -96.4) and
        // (-93.9, -100).
        let c = Curve::from_params(&dp(3, &[-10.0, -38.8, -93.9], &[(N, 1.0), (E, 3.0), (C, 15.31), (E, INFINITE)]));
        assert!((c.out_db(-10.0) + 10.0).abs() < 1e-9);
        assert!((c.out_db(-38.8) + 96.4).abs() < 1e-6);
        assert!((c.out_db(-93.9) + 100.0).abs() < 0.01);
        assert_eq!(c.out_db(-95.0), FLOOR_DB);
        // "Voice Over": 2.5:1 above -15, 2:1 below: 0 dB in gives -9, -100 gives -57.5.
        let c = Curve::from_params(&dp(1, &[-15.0], &[(C, 2.5), (C, 2.0)]));
        assert!((c.out_db(0.0) + 9.0).abs() < 1e-9);
        assert!((c.out_db(-100.0) + 57.5).abs() < 1e-9);
    }

    #[test]
    fn dynamics_processing_infinite_expander_stays_closed_on_silence() {
        use dynproc::{COMPRESSOR as C, EXPANDER as E, INFINITE, NEUTRAL as N};
        let c = Curve::from_params(&dp(3, &[-10.0, -38.8, -93.9], &[(N, 1.0), (E, 3.0), (C, 15.31), (E, INFINITE)]));
        assert_eq!(c.gain_db(FLOOR_DB), FLOOR_DB);
        assert_eq!(c.gain_db(-95.0), FLOOR_DB);
        // Neutral default remains unity on silence.
        let flat = Curve::from_params(&dp(1, &[-20.0], &[(N, 1.0), (N, 1.0)]));
        assert_eq!(flat.gain_db(FLOOR_DB), 0.0);
    }
}
