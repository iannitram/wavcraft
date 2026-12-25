use super::super::ParamDesc;

pub const FFT_SIZE: usize = 0;
pub const WINDOW: usize = 1;
/// Logarithmic or Linear: how the graph is drawn. The filter is the same.
pub const SCALE: usize = 2;
pub const SPLINE: usize = 3;
pub const COUNT: usize = 4;
/// Point `n` (0-based) is at `POINTS + 2 n` (Hz) and `POINTS + 2 n + 1` (dB).
pub const POINTS: usize = 5;
pub const MAX_POINTS: usize = 40;
/// This many dB and less stands for minus infinity: no signal.
pub const MIN_DB: f64 = -180.0;
pub const FFT_SIZES: [&str; 11] = ["32", "64", "128", "256", "512", "1024", "2048", "4096", "8192", "16384", "32768"];
pub const WINDOWS: [&str; 8] = ["Triangular", "Hann", "Hamming", "Blackman", "Gaussian", "Blackman-Harris", "Kaiser (140 dB)", "Kaiser (180 dB)"];

/// One point's frequency and gain.
macro_rules! point {
    ($hz:literal, $db:literal, $n:literal, $default:expr) => {
        [
            ParamDesc::frequency($hz, concat!("Point ", $n, " Frequency"), 0.0, 96_000.0, $default),
            ParamDesc::db($db, concat!("Point ", $n, " Gain"), MIN_DB, 15.0, 0.0),
        ]
    };
}

const LIST: [[ParamDesc; 2]; MAX_POINTS] = [
    point!("p1_hz", "p1_db", 1, 20.0),
    point!("p2_hz", "p2_db", 2, 24000.0),
    point!("p3_hz", "p3_db", 3, 24000.0),
    point!("p4_hz", "p4_db", 4, 24000.0),
    point!("p5_hz", "p5_db", 5, 24000.0),
    point!("p6_hz", "p6_db", 6, 24000.0),
    point!("p7_hz", "p7_db", 7, 24000.0),
    point!("p8_hz", "p8_db", 8, 24000.0),
    point!("p9_hz", "p9_db", 9, 24000.0),
    point!("p10_hz", "p10_db", 10, 24000.0),
    point!("p11_hz", "p11_db", 11, 24000.0),
    point!("p12_hz", "p12_db", 12, 24000.0),
    point!("p13_hz", "p13_db", 13, 24000.0),
    point!("p14_hz", "p14_db", 14, 24000.0),
    point!("p15_hz", "p15_db", 15, 24000.0),
    point!("p16_hz", "p16_db", 16, 24000.0),
    point!("p17_hz", "p17_db", 17, 24000.0),
    point!("p18_hz", "p18_db", 18, 24000.0),
    point!("p19_hz", "p19_db", 19, 24000.0),
    point!("p20_hz", "p20_db", 20, 24000.0),
    point!("p21_hz", "p21_db", 21, 24000.0),
    point!("p22_hz", "p22_db", 22, 24000.0),
    point!("p23_hz", "p23_db", 23, 24000.0),
    point!("p24_hz", "p24_db", 24, 24000.0),
    point!("p25_hz", "p25_db", 25, 24000.0),
    point!("p26_hz", "p26_db", 26, 24000.0),
    point!("p27_hz", "p27_db", 27, 24000.0),
    point!("p28_hz", "p28_db", 28, 24000.0),
    point!("p29_hz", "p29_db", 29, 24000.0),
    point!("p30_hz", "p30_db", 30, 24000.0),
    point!("p31_hz", "p31_db", 31, 24000.0),
    point!("p32_hz", "p32_db", 32, 24000.0),
    point!("p33_hz", "p33_db", 33, 24000.0),
    point!("p34_hz", "p34_db", 34, 24000.0),
    point!("p35_hz", "p35_db", 35, 24000.0),
    point!("p36_hz", "p36_db", 36, 24000.0),
    point!("p37_hz", "p37_db", 37, 24000.0),
    point!("p38_hz", "p38_db", 38, 24000.0),
    point!("p39_hz", "p39_db", 39, 24000.0),
    point!("p40_hz", "p40_db", 40, 24000.0),
];

const fn params() -> [ParamDesc; POINTS + 2 * MAX_POINTS] {
    let mut out = [ParamDesc::number("points", "Points", 2.0, MAX_POINTS as f64, 2.0, ""); POINTS + 2 * MAX_POINTS];
    out[FFT_SIZE] = ParamDesc::choice("fft_size", "FFT Size", &FFT_SIZES, 6);
    out[WINDOW] = ParamDesc::choice("window", "Window", &WINDOWS, 3);
    out[SCALE] = ParamDesc::choice("scale", "Scale", &["Logarithmic", "Linear"], 0);
    out[SPLINE] = ParamDesc::choice("spline", "Spline Curves", &["Off", "On"], 0);
    let mut n = 0;
    while n < MAX_POINTS {
        out[POINTS + 2 * n] = LIST[n][0];
        out[POINTS + 2 * n + 1] = LIST[n][1];
        n += 1;
    }
    out
}

pub(super) static PARAMS: [ParamDesc; POINTS + 2 * MAX_POINTS] = params();
