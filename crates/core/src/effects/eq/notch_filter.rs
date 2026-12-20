//! Notch Filter effect, coefficient design, and magnitude response.

use std::io;

use soundcraft_dsp::biquad::{Coeffs, FilterType};

use super::super::{Effect, EffectStream, ParamDesc, Run, RunContext};
use super::common::{ParametricRun, param_or, rate};

/// Notch Filter settings: six notches of three values each (frequency, gain, on), then the
/// shared ones.
pub mod notch {
    /// Values per notch, and the notch count.
    pub const STRIDE: usize = 3;
    pub const COUNT: usize = 6;
    /// Notch Width (0 Narrow, 1 Very Narrow, 2 Super Narrow).
    pub const WIDTH: usize = 18;
    pub const ULTRA_QUIET: usize = 19;
    /// "Fix Gain to": when on, every notch takes this one gain.
    pub const FIX_GAIN: usize = 20;
    pub const FIX_GAIN_DB: usize = 21;
    /// The Q behind each Notch Width.
    pub const WIDTH_Q: [f32; 3] = [8.0, 20.0, 50.0];
}

/// The peaking sections of the Notch Filter's enabled notches (a gain of 0 dB adds none).
pub fn notch_coeffs(params: &[f64], sr: f32) -> Vec<Coeffs> {
    let width = param_or(params, notch::WIDTH, 0.0).round().clamp(0.0, 2.0) as usize;
    let q = notch::WIDTH_Q[width];
    let fixed = (param_or(params, notch::FIX_GAIN, 0.0) >= 0.5).then(|| param_or(params, notch::FIX_GAIN_DB, 0.0));
    let nyquist = sr * 0.49;
    (0..notch::COUNT)
        .filter_map(|n| {
            let at = n * notch::STRIDE;
            let on = param_or(params, at + 2, 0.0) >= 0.5;
            let f = param_or(params, at, 1000.0) as f32;
            let g = fixed.unwrap_or_else(|| param_or(params, at + 1, 0.0));
            (on && g != 0.0 && f < nyquist).then(|| Coeffs::design(FilterType::Peak, f, q, g as f32, sr))
        })
        .collect()
}

/// The Notch Filter's magnitude response in dB at `freq_hz`.
pub fn notch_response_db(params: &[f64], freq_hz: f64, sample_rate: f64) -> f64 {
    let sr = sample_rate.max(8000.0) as f32;
    notch_coeffs(params, sr).iter().map(|c| f64::from(c.magnitude_db(freq_hz as f32, sr))).sum()
}

/// Build a [`ParametricRun`] executing the enabled notch peaking biquads in `f32` or `f64` precision.
fn notch_run(params: &[f64], channels: usize, sr: f32) -> ParametricRun {
    let sections = notch_coeffs(params, sr);
    let ultra_quiet = param_or(params, notch::ULTRA_QUIET, 0.0) >= 0.5;
    ParametricRun::from_sections(&sections, channels, 1.0, ultra_quiet)
}

/// Notch Filter, as Audition's: up to six narrow peaking cuts (or boosts, with a positive gain),
/// a shared Notch Width, Ultra Quiet (double-precision filters) and "Fix Gain to", which gives
/// every notch the same gain.
pub struct Notch;

macro_rules! notch_band {
    ($f:literal, $g:literal, $on:literal, $hz:expr, $db:expr) => {
        [
            ParamDesc::frequency($f, "Frequency", 20.0, 20000.0, $hz),
            ParamDesc::db($g, "Gain", -96.0, 48.0, $db),
            ParamDesc::choice($on, "Enabled", &["off", "on"], 1),
        ]
    };
}

const NOTCH_PARAMS: [ParamDesc; 22] = {
    let b = [
        notch_band!("freq1", "gain1", "on1", 60.0, -25.0),
        notch_band!("freq2", "gain2", "on2", 180.0, -18.0),
        notch_band!("freq3", "gain3", "on3", 300.0, -12.0),
        notch_band!("freq4", "gain4", "on4", 420.0, -8.0),
        notch_band!("freq5", "gain5", "on5", 540.0, -3.0),
        notch_band!("freq6", "gain6", "on6", 660.0, -2.0),
    ];
    [
        b[0][0],
        b[0][1],
        b[0][2],
        b[1][0],
        b[1][1],
        b[1][2],
        b[2][0],
        b[2][1],
        b[2][2],
        b[3][0],
        b[3][1],
        b[3][2],
        b[4][0],
        b[4][1],
        b[4][2],
        b[5][0],
        b[5][1],
        b[5][2],
        ParamDesc::choice("width", "Notch Width", &["Narrow", "Very Narrow", "Super Narrow"], 0),
        ParamDesc::choice("ultra_quiet", "Ultra Quiet", &["off", "on"], 0),
        ParamDesc::choice("fix_gain", "Fix Gain to", &["off", "on"], 0),
        ParamDesc::db("fix_gain_db", "Fixed gain", -96.0, 48.0, -30.0),
    ]
};

impl Effect for Notch {
    /// Return the stable effect identifier (`"notch"`).
    fn id(&self) -> &'static str {
        "notch"
    }
    /// Return the display name (`"Notch Filter"`).
    fn name(&self) -> &'static str {
        "Notch Filter"
    }
    /// Return the 6-band notch frequency/gain/enable and global width/precision parameter descriptors.
    fn parameters(&self) -> &'static [ParamDesc] {
        &NOTCH_PARAMS
    }
    /// Start an offline Notch Filter run.
    fn begin(&self, params: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        Ok(Some(Box::new(notch_run(params, ctx.channels.len(), rate(ctx)))))
    }
    /// Create a real-time Effects Rack Notch Filter stream.
    fn stream(&self, params: &[f64], channels: usize, rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        if params.len() != NOTCH_PARAMS.len() {
            return Ok(None);
        }
        Ok(Some(Box::new(notch_run(params, channels, rate as f32))))
    }
    /// Reject stateless processing because notch biquads require sample rate and cross-chunk state.
    fn process(&self, _params: &[f64], _first_frame: u64, _input: &[&[f32]], _output: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::new(io::ErrorKind::Unsupported, "Notch Filter needs the sample rate: run it through effects::apply"))
    }
}
