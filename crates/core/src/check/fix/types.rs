use std::ops::Range;

use crate::settings::DEFAULT_TRUE_PEAK_DBTP;

/// Every channel: the mask of a finding that covers all of them.
pub const ALL_CHANNELS: ChannelMask = u64::MAX;

/// The channels a fix covers, one bit per channel (bit 0 is channel 0). See [`ALL_CHANNELS`].
pub type ChannelMask = u64;

/// Cutoff of the plosive fix, Hz: the band the plosive detector measures ([`crate::check::Config`]'s
/// `plosive_band_hz`).
pub const PLOSIVE_CUTOFF_HZ: f64 = 120.0;

/// The plosive fix's `slope` setting: the index of High-Pass Filter's slope choice, which is 1 for
/// 24 dB per octave (choices `12`, `24`).
pub const PLOSIVE_SLOPE_CHOICE: f64 = 1.0;

/// The true-peak fix's ceiling, dBTP: the default `true_peak_ceiling_dbtp` (`suggest` is pure, so it
/// cannot read the session's setting).
pub const TRUE_PEAK_CEILING_DB: f64 = DEFAULT_TRUE_PEAK_DBTP as f64;

/// The true-peak fix's lookahead, ms (Dynamics allows 0 to 10).
pub const LIMITER_LOOKAHEAD_MS: f64 = 5.0;

/// Safety margin under the ceiling, dB, subtracted from the true-peak fix's `limit_db`: the
/// excess (`Finding::excess_db`) is measured on the input, and the limiter's gain moves it by a
/// little, and a tone that starts or ends abruptly makes the interpolator overshoot at its
/// edges (measured on the planted tone: 0.1 to 0.15 dB over the ceiling at 0.1 dB of margin, clean
/// at 0.3 dB). So the true peak after one fix lands under the ceiling only with this margin.
pub const TRUE_PEAK_MARGIN_DB: f64 = 0.3;

/// Input frames the true-peak interpolator reads on each side of a sample, so the frames the
/// true-peak fix pads its range by. soundcraft's `LoudnessMeter` (the meter `loudness::measure`
/// and a finding's `value` use) is a 12-tap FIR (`TP_TAPS` in soundcraft-dsp's `meter.rs`, private
/// to it), and one sample reaches 11 later outputs; the scan's own detector reads 8 on each side
/// (`HALF_TAPS`). The larger, 12, covers both.
pub const TRUE_PEAK_SUPPORT_FRAMES: u64 = 12;

/// A fix a finding suggests.
#[derive(Debug, Clone, PartialEq)]
pub struct Fix {
    /// The fix's name, in Audition's words.
    pub label: &'static str,
    /// The frames it covers: the finding's start up to, not including, its end.
    pub range: Range<u64>,
    /// The channels it covers.
    pub channels: ChannelMask,
    /// What it does to them.
    pub operation: Operation,
}

/// What a fix does.
#[derive(Debug, Clone, PartialEq)]
pub enum Operation {
    /// Run the effect with this id (its `Effect::id`). Each setting is keyed by its
    /// `ParamDesc::id` and given in the effect's own units (a choice is its index). A setting left
    /// out takes the effect's default.
    Effect { id: &'static str, settings: Vec<(&'static str, f64)> },
    /// Delete the range.
    Delete,
    /// Run DeClipper with these settings (`declip::Params`).
    DeClip { threshold_db: f64, min_run: u32 },
}
