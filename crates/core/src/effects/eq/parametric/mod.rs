//! Parametric Equalizer effect, coefficient design, magnitude response, and factory presets.

mod coeffs;
mod params;
mod presets;

use std::io;

use super::super::{Effect, EffectStream, ParamDesc, Run, RunContext};
use super::common::{ParametricRun, param_or, rate};

pub use coeffs::{parametric_coeffs, parametric_eq_response_db};
pub use params::{PEQ_PASS_SLOPES, peq};
pub use presets::parametric_eq_factory_presets;

/// Build a parametric EQ runner with either `f32` or `f64` (Ultra-Quiet) per-channel biquad chains.
fn parametric_run(params: &[f64], channels: usize, sr: f32) -> ParametricRun {
    let power = param_or(params, peq::POWER, 1.0) >= 0.5;
    if !power {
        return ParametricRun::bypass();
    }
    let master_db = param_or(params, peq::MASTER_GAIN, 0.0);
    let gain = if master_db.abs() < 1e-6 { 1.0 } else { 10f64.powf(master_db / 20.0) as f32 };
    let ultra_quiet = param_or(params, peq::ULTRA_QUIET, 0.0) >= 0.5;
    if ultra_quiet || coeffs::has_high_q_bell(params) {
        let sections64 = coeffs::parametric_coeffs64(params, sr);
        ParametricRun::from_sections64(&sections64, channels, gain)
    } else {
        let sections = parametric_coeffs(params, sr);
        ParametricRun::from_sections(&sections, channels, gain, false)
    }
}

/// Parametric Equalizer: high-pass (6..48 dB/Oct), low shelf, five peaking bells, high shelf,
/// low-pass (6..48 dB/Oct), master gain (-96..+48 dB), band enables, Ultra-Quiet mode, and bypass.
pub struct ParametricEq;

impl Effect for ParametricEq {
    /// Return the stable effect identifier (`"parametric_eq"`).
    fn id(&self) -> &'static str {
        "parametric_eq"
    }
    /// Return the display name (`"Parametric EQ"`).
    fn name(&self) -> &'static str {
        "Parametric EQ"
    }
    /// Return the 32-parameter descriptor table for shelves, five bells, pass filters, and EQ options.
    fn parameters(&self) -> &'static [ParamDesc] {
        const P: &[ParamDesc] = &[
            ParamDesc::frequency("low_freq", "Low shelf frequency", 20.0, 24000.0, 40.0),
            ParamDesc::db("low_gain_db", "Low shelf gain", -48.0, 48.0, 0.0),
            ParamDesc::frequency("mid1_freq", "Band 1 frequency", 20.0, 24000.0, 50.0),
            ParamDesc::db("mid1_gain_db", "Band 1 gain", -48.0, 48.0, 0.0),
            ParamDesc::number("mid1_q", "Band 1 Q", 0.05, 10000.0, 2.0, ""),
            ParamDesc::frequency("mid2_freq", "Band 2 frequency", 20.0, 24000.0, 200.0),
            ParamDesc::db("mid2_gain_db", "Band 2 gain", -48.0, 48.0, 0.0),
            ParamDesc::number("mid2_q", "Band 2 Q", 0.05, 10000.0, 2.0, ""),
            ParamDesc::frequency("high_freq", "High shelf frequency", 20.0, 24000.0, 18000.0),
            ParamDesc::db("high_gain_db", "High shelf gain", -48.0, 48.0, 0.0),
            ParamDesc::frequency("mid3_freq", "Band 3 frequency", 20.0, 24000.0, 800.0),
            ParamDesc::db("mid3_gain_db", "Band 3 gain", -48.0, 48.0, 0.0),
            ParamDesc::number("mid3_q", "Band 3 Q", 0.05, 10000.0, 2.0, ""),
            ParamDesc::frequency("mid4_freq", "Band 4 frequency", 20.0, 24000.0, 3200.0),
            ParamDesc::db("mid4_gain_db", "Band 4 gain", -48.0, 48.0, 0.0),
            ParamDesc::number("mid4_q", "Band 4 Q", 0.05, 10000.0, 2.0, ""),
            ParamDesc::frequency("mid5_freq", "Band 5 frequency", 20.0, 24000.0, 12800.0),
            ParamDesc::db("mid5_gain_db", "Band 5 gain", -48.0, 48.0, 0.0),
            ParamDesc::number("mid5_q", "Band 5 Q", 0.05, 10000.0, 2.0, ""),
            ParamDesc::number("hp_on", "High-pass enabled", 0.0, 1.0, 0.0, ""),
            ParamDesc::frequency("hp_freq", "High-pass frequency", 20.0, 24000.0, 40.0),
            ParamDesc::choice("hp_slope", "High-pass slope", PEQ_PASS_SLOPES, 3),
            ParamDesc::number("lp_on", "Low-pass enabled", 0.0, 1.0, 0.0, ""),
            ParamDesc::frequency("lp_freq", "Low-pass frequency", 20.0, 24000.0, 18000.0),
            ParamDesc::choice("lp_slope", "Low-pass slope", PEQ_PASS_SLOPES, 3),
            ParamDesc::db("master_gain_db", "Master gain", -96.0, 48.0, 0.0),
            ParamDesc::number("band_mask", "Enabled bands", 0.0, 127.0, 127.0, ""),
            ParamDesc::number("shelf_flags", "Shelf slope flags", 0.0, 3.0, 0.0, ""),
            ParamDesc::number("constant_width", "Constant Width mode", 0.0, 1.0, 0.0, ""),
            ParamDesc::number("ultra_quiet", "Ultra-Quiet mode", 0.0, 1.0, 0.0, ""),
            ParamDesc::number("range_96", "96 dB graph range", 0.0, 1.0, 0.0, ""),
            ParamDesc::number("power", "Master power", 0.0, 1.0, 1.0, ""),
        ];
        P
    }
    /// Start an offline Parametric EQ run for `ctx`'s channel count and sample rate.
    fn begin(&self, params: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        Ok(Some(Box::new(parametric_run(params, ctx.channels.len(), rate(ctx)))))
    }
    /// Create a real-time Effects Rack Parametric EQ stream (accepting current 32-param or legacy 10-param layouts).
    fn stream(&self, params: &[f64], channels: usize, rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        if params.len() != peq::COUNT && params.len() != 10 {
            return Ok(None);
        }
        Ok(Some(Box::new(parametric_run(params, channels, rate as f32))))
    }
    /// Reject stateless processing because biquad filters require sample rate and cross-chunk state.
    fn process(&self, _params: &[f64], _first_frame: u64, _input: &[&[f32]], _output: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::new(io::ErrorKind::Unsupported, "Parametric Equalizer needs the sample rate: run it through effects::apply"))
    }
}
