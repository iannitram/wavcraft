use super::super::ParamDesc;

pub const EXTRACT: usize = 0;
/// Phase Angle, Pan and Delay: used by the Custom extract only.
pub const PHASE: usize = 1;
pub const PAN: usize = 2;
pub const DELAY: usize = 3;
pub const RANGE: usize = 4;
/// Start and End: used by the Custom range only.
pub const START_HZ: usize = 5;
pub const END_HZ: usize = 6;
pub const BLEED: usize = 7;
pub const PHASE_DISCRIMINATION: usize = 8;
pub const AMP_DISCRIMINATION: usize = 9;
pub const AMP_BANDWIDTH: usize = 10;
pub const DECAY: usize = 11;
pub const CENTER_DB: usize = 12;
pub const SIDE_DB: usize = 13;
pub const FFT_SIZE: usize = 14;
pub const OVERLAYS: usize = 15;
pub const WINDOW_WIDTH: usize = 16;

pub const EXTRACTS: &[&str] = &["Center", "Left", "Right", "Surround", "Custom"];
pub const RANGES: &[&str] = &["Low Voice", "High Voice", "Bass", "Full Spectrum", "Custom"];
/// The named ranges' start and end, Hz.
pub const RANGE_HZ: [(f64, f64); 4] = [(90.0, 20_000.0), (180.0, 20_000.0), (20.0, 120.0), (20.0, 24_000.0)];
pub const FFT_SIZES: &[&str] = &["512", "1024", "2048", "4096", "8192", "16384", "32768"];

pub(super) static PARAMS: [ParamDesc; 17] = [
    ParamDesc::choice("extract", "Extract", EXTRACTS, 0),
    ParamDesc::number("phase", "Phase Angle", -180.0, 180.0, 0.0, "°"),
    ParamDesc::percent("pan", "Pan", -100.0, 100.0, 0.0),
    ParamDesc::time("delay_ms", "Delay", -5.0, 5.0, 0.0, "ms"),
    ParamDesc::choice("range", "Frequency Range", RANGES, 3),
    ParamDesc::frequency("start_hz", "Start", 0.0, 96_000.0, 20.0),
    ParamDesc::frequency("end_hz", "End", 0.0, 96_000.0, 24_000.0),
    ParamDesc::percent("bleed", "Crossover Bleed", 0.0, 100.0, 50.0),
    ParamDesc::number("phase_disc", "Phase Discrimination", 0.0, 20.0, 5.0, "°"),
    ParamDesc::number("amp_disc", "Amplitude Discrimination", 0.0, 40.0, 1.0, "dB"),
    ParamDesc::number("amp_bandwidth", "Amplitude Bandwidth", 0.0, 40.0, 4.0, "dB"),
    ParamDesc::number("decay", "Spectral Decay Rate", 0.0, 100.0, 0.0, "ms/60dB"),
    ParamDesc::db("center_db", "Center Channel Level", -48.0, 48.0, 0.0),
    ParamDesc::db("side_db", "Side Channel Levels", -48.0, 48.0, -30.0),
    ParamDesc::choice("fft_size", "FFT Size", FFT_SIZES, 4),
    ParamDesc::number("overlays", "Overlays", 2.0, 12.0, 4.0, ""),
    ParamDesc::percent("window_width", "Window Width", 10.0, 100.0, 54.9),
];

/// The frequencies the center is looked for in, Hz.
pub fn range_hz(p: &[f64]) -> (f64, f64) {
    let get = |i: usize| p.get(i).copied().filter(|v| v.is_finite()).unwrap_or(0.0);
    RANGE_HZ.get(get(RANGE).round().max(0.0) as usize).copied().unwrap_or((get(START_HZ), get(END_HZ)))
}
