//! Parameter indices, descriptors, and parsed settings for Audition-style Mastering.

use super::super::ParamDesc;

pub const LOW_ON: usize = 0;
pub const LOW_FREQ_HZ: usize = 1;
pub const LOW_GAIN_DB: usize = 2;
pub const LOW_Q: usize = 3;

pub const PEAK_ON: usize = 4;
pub const PEAK_FREQ_HZ: usize = 5;
pub const PEAK_GAIN_DB: usize = 6;
pub const PEAK_Q: usize = 7;

pub const HIGH_ON: usize = 8;
pub const HIGH_FREQ_HZ: usize = 9;
pub const HIGH_GAIN_DB: usize = 10;
pub const HIGH_Q: usize = 11;

pub const REVERB: usize = 12;
pub const EXCITER_MODE: usize = 13;
pub const EXCITER: usize = 14;
pub const WIDENER: usize = 15;
pub const MAXIMIZER: usize = 16;
pub const OUTPUT_GAIN_DB: usize = 17;

pub const OFF_ON: &[&str] = &["Off", "On"];
pub const EXCITER_MODES: &[&str] = &["Retro", "Tape", "Tube"];

pub const PARAMS: &[ParamDesc] = &[
    ParamDesc::choice("low_on", "Low Shelf Enable", OFF_ON, 0),
    ParamDesc::frequency("low_freq_hz", "Low Shelf Frequency", 20.0, 20_000.0, 30.0),
    ParamDesc::db("low_gain_db", "Low Shelf Gain", -30.0, 15.0, 0.0),
    ParamDesc::number("low_q", "Low Shelf Q", 0.2, 12.0, 6.0, "Q"),
    ParamDesc::choice("peak_on", "Peaking Enable", OFF_ON, 1),
    ParamDesc::frequency("peak_freq_hz", "Peaking Frequency", 20.0, 20_000.0, 2033.0),
    ParamDesc::db("peak_gain_db", "Peaking Gain", -30.0, 15.0, 1.4),
    ParamDesc::number("peak_q", "Peaking Q", 0.2, 12.0, 0.6, "Q"),
    ParamDesc::choice("high_on", "High Shelf Enable", OFF_ON, 0),
    ParamDesc::frequency("high_freq_hz", "High Shelf Frequency", 20.0, 20_000.0, 12_000.0),
    ParamDesc::db("high_gain_db", "High Shelf Gain", -30.0, 15.0, 0.0),
    ParamDesc::number("high_q", "High Shelf Q", 0.2, 12.0, 6.0, "Q"),
    ParamDesc::percent("reverb", "Reverb Amount", 0.0, 100.0, 20.0),
    ParamDesc::choice("exciter_mode", "Exciter Mode", EXCITER_MODES, 0),
    ParamDesc::percent("exciter", "Exciter Amount", 0.0, 100.0, 15.0),
    ParamDesc::percent("widener", "Widener Amount", -100.0, 100.0, 30.0),
    ParamDesc::percent("maximizer", "Loudness Maximizer", 0.0, 100.0, 30.0),
    ParamDesc::db("output_gain_db", "Output Gain", -30.0, 15.0, 0.0),
];

#[derive(Clone, Copy, Debug)]
pub(super) struct BandConfig {
    pub enabled: bool,
    pub freq_hz: f64,
    pub gain_db: f64,
    pub q: f64,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Settings {
    pub low: BandConfig,
    pub peak: BandConfig,
    pub high: BandConfig,
    pub reverb: f64,
    pub exciter_mode: usize,
    pub exciter: f64,
    pub widener: f64,
    pub maximizer: f64,
    pub output_gain_db: f64,
}

fn at(params: &[f64], idx: usize, fallback: f64) -> f64 {
    params.get(idx).copied().filter(|v| v.is_finite()).unwrap_or(fallback)
}

impl Settings {
    pub(super) fn from_params(p: &[f64]) -> Self {
        Self {
            low: BandConfig {
                enabled: at(p, LOW_ON, 0.0) >= 0.5,
                freq_hz: at(p, LOW_FREQ_HZ, 30.0).clamp(20.0, 20_000.0),
                gain_db: at(p, LOW_GAIN_DB, 0.0).clamp(-30.0, 15.0),
                q: at(p, LOW_Q, 6.0).clamp(0.2, 12.0),
            },
            peak: BandConfig {
                enabled: at(p, PEAK_ON, 1.0) >= 0.5,
                freq_hz: at(p, PEAK_FREQ_HZ, 2033.0).clamp(20.0, 20_000.0),
                gain_db: at(p, PEAK_GAIN_DB, 1.4).clamp(-30.0, 15.0),
                q: at(p, PEAK_Q, 0.6).clamp(0.2, 12.0),
            },
            high: BandConfig {
                enabled: at(p, HIGH_ON, 0.0) >= 0.5,
                freq_hz: at(p, HIGH_FREQ_HZ, 12_000.0).clamp(20.0, 20_000.0),
                gain_db: at(p, HIGH_GAIN_DB, 0.0).clamp(-30.0, 15.0),
                q: at(p, HIGH_Q, 6.0).clamp(0.2, 12.0),
            },
            reverb: at(p, REVERB, 20.0).clamp(0.0, 100.0),
            exciter_mode: (at(p, EXCITER_MODE, 0.0).round().max(0.0) as usize).min(2),
            exciter: at(p, EXCITER, 15.0).clamp(0.0, 100.0),
            widener: at(p, WIDENER, 30.0).clamp(-100.0, 100.0),
            maximizer: at(p, MAXIMIZER, 30.0).clamp(0.0, 100.0),
            output_gain_db: at(p, OUTPUT_GAIN_DB, 0.0).clamp(-30.0, 15.0),
        }
    }
}
