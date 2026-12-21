//! Amplify (E2, issue #28): per-channel gain in decibels with linked sliders on by default.
//!
//! Range `-80.0` to `+40.0` dB, default `0.0` dB, `Link Sliders` (`link`) on by default.

use std::io;

use super::{Effect, EffectStream, ParamDesc, Run, RunContext};

/// Lowest gain setting in decibels.
pub const MIN_GAIN_DB: f64 = -80.0;

/// Highest gain setting in decibels.
pub const MAX_GAIN_DB: f64 = 40.0;

/// Default gain setting in decibels.
pub const DEFAULT_GAIN_DB: f64 = 0.0;

/// Convert a decibel gain into a linear amplitude multiplier: `10^(db / 20)`.
pub fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

/// Linear amplitude multipliers for the active document `channels` (in slice order).
///
/// When `link` is `true`, every active channel uses the same decibel gain: `left_db` if
/// `left_db != DEFAULT_GAIN_DB`, otherwise `right_db`. When `link` is `false`, document channel
/// `0` uses `left_db` and any document channel with index `>= 1` uses `right_db`.
pub fn amplify_gains(left_db: f64, right_db: f64, link: bool, channels: &[usize]) -> Vec<f64> {
    channels
        .iter()
        .map(|&ch| {
            let db = if link {
                if left_db != DEFAULT_GAIN_DB { left_db } else { right_db }
            } else if ch == 0 {
                left_db
            } else {
                right_db
            };
            db_to_linear(db)
        })
        .collect()
}

/// The settings as `(left_db, right_db, link)`, read from `params` in parameter order. A missing
/// value takes its default, so a short list cannot panic.
fn settings(params: &[f64]) -> (f64, f64, bool) {
    let at = |i: usize, default: f64| params.get(i).copied().unwrap_or(default);
    (at(0, DEFAULT_GAIN_DB), at(1, DEFAULT_GAIN_DB), at(2, 1.0) >= 0.5)
}

/// Scale each channel by its gain, in f64, writing f32. No clamping: the document keeps headroom
/// above 0 dBFS until save.
fn scale(gains: &[f64], input: &[&[f32]], output: &mut [&mut [f32]]) {
    for ((i, o), g) in input.iter().zip(output.iter_mut()).zip(gains) {
        for (a, b) in i.iter().zip(o.iter_mut()) {
            *b = (f64::from(*a) * g) as f32;
        }
    }
}

/// The linear gains for a run or a stream, fixed when it starts (so the audio path allocates
/// nothing).
struct Gains(Vec<f64>);

impl Run for Gains {
    /// Apply fixed per-channel gains to an offline block.
    fn process(&mut self, _first_frame: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> io::Result<()> {
        scale(&self.0, input, output);
        Ok(())
    }
}

impl EffectStream for Gains {
    /// Apply fixed per-channel gains to a streaming block.
    fn process_block(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        scale(&self.0, input, output);
    }

    /// No-op because gains are stateless constants.
    fn reset(&mut self) {
        // The gains are fixed settings, not state from the signal: there is nothing to clear.
    }
}

/// Amplify effect (`effect.amplify`).
pub struct Amplify;

impl Effect for Amplify {
    /// Return the stable effect identifier.
    fn id(&self) -> &'static str {
        "amplify"
    }

    /// Return the display name.
    fn name(&self) -> &'static str {
        "Amplify"
    }

    /// Return the parameter descriptors for Amplify.
    fn parameters(&self) -> &'static [ParamDesc] {
        const P: &[ParamDesc] = &[
            ParamDesc::db("left_db", "Left", MIN_GAIN_DB, MAX_GAIN_DB, DEFAULT_GAIN_DB),
            ParamDesc::db("right_db", "Right", MIN_GAIN_DB, MAX_GAIN_DB, DEFAULT_GAIN_DB),
            ParamDesc::choice("link", "Link Sliders", &["off", "on"], 1),
        ];
        P
    }

    /// Start an offline run with fixed gains.
    fn begin(&self, params: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        let (left, right, link) = settings(params);
        Ok(Some(Box::new(Gains(amplify_gains(left, right, link, &ctx.channels)))))
    }

    /// Process a single offline block with Amplify.
    fn process(&self, params: &[f64], _first_frame: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> io::Result<()> {
        let (left, right, link) = settings(params);
        let channels: Vec<usize> = (0..input.len()).collect();
        scale(&amplify_gains(left, right, link, &channels), input, output);
        Ok(())
    }

    /// Create a real-time effect stream with fixed gains.
    fn stream(&self, params: &[f64], channels: usize, _rate: u32) -> Result<Option<Box<dyn EffectStream>>, String> {
        let (left, right, link) = settings(params);
        let channels: Vec<usize> = (0..channels).collect();
        Ok(Some(Box::new(Gains(amplify_gains(left, right, link, &channels)))))
    }
}

#[cfg(test)]
mod tests;
