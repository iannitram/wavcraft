use super::super::ParamDesc;

/// Time Smoothing, in percent.
pub const TIME_SMOOTHING: usize = 0;
/// dB Range: the level at the left and bottom edge of both graphs.
pub const RANGE: usize = 1;
/// Linear Scale: the graphs' axes are amplitude (0 to 1) instead of dB.
pub const LINEAR: usize = 2;
/// Curve Smoothing in percent, for the Positive curve and the Negative one.
pub const CURVE_SMOOTHING: [usize; 2] = [3, 4];
/// How many points the Positive and the Negative curve have.
pub const COUNT: [usize; 2] = [5, 6];
pub const MAX_POINTS: usize = 20;
/// Point `n` (0-based) of a curve is at `POINTS[side] + 2 n` (input dB) and `+ 1` (output dB).
pub const POINTS: [usize; 2] = [7, 7 + 2 * MAX_POINTS];

/// One point's input and output level.
macro_rules! level {
    ($id:literal, $name:literal, $default:expr) => {
        ParamDesc::db($id, $name, -120.0, 0.0, $default)
    };
}

pub(super) static PARAMS: [ParamDesc; 7 + 4 * MAX_POINTS] = [
    ParamDesc::percent("time_smoothing", "Time Smoothing", 0.0, 100.0, 0.0),
    ParamDesc::db("range_db", "dB Range", -120.0, -10.0, -60.0),
    ParamDesc::choice("linear", "Linear Scale", &["Off", "On"], 0),
    ParamDesc::percent("pos_smoothing", "Positive Curve Smoothing", 0.0, 100.0, 0.0),
    ParamDesc::percent("neg_smoothing", "Negative Curve Smoothing", 0.0, 100.0, 0.0),
    ParamDesc::number("pos_points", "Positive Points", 2.0, MAX_POINTS as f64, 2.0, ""),
    ParamDesc::number("neg_points", "Negative Points", 2.0, MAX_POINTS as f64, 2.0, ""),
    level!("p1_in", "Positive Point 1 Input", -60.0),
    level!("p1_out", "Positive Point 1 Output", -60.0),
    level!("p2_in", "Positive Point 2 Input", 0.0),
    level!("p2_out", "Positive Point 2 Output", 0.0),
    level!("p3_in", "Positive Point 3 Input", 0.0),
    level!("p3_out", "Positive Point 3 Output", 0.0),
    level!("p4_in", "Positive Point 4 Input", 0.0),
    level!("p4_out", "Positive Point 4 Output", 0.0),
    level!("p5_in", "Positive Point 5 Input", 0.0),
    level!("p5_out", "Positive Point 5 Output", 0.0),
    level!("p6_in", "Positive Point 6 Input", 0.0),
    level!("p6_out", "Positive Point 6 Output", 0.0),
    level!("p7_in", "Positive Point 7 Input", 0.0),
    level!("p7_out", "Positive Point 7 Output", 0.0),
    level!("p8_in", "Positive Point 8 Input", 0.0),
    level!("p8_out", "Positive Point 8 Output", 0.0),
    level!("p9_in", "Positive Point 9 Input", 0.0),
    level!("p9_out", "Positive Point 9 Output", 0.0),
    level!("p10_in", "Positive Point 10 Input", 0.0),
    level!("p10_out", "Positive Point 10 Output", 0.0),
    level!("p11_in", "Positive Point 11 Input", 0.0),
    level!("p11_out", "Positive Point 11 Output", 0.0),
    level!("p12_in", "Positive Point 12 Input", 0.0),
    level!("p12_out", "Positive Point 12 Output", 0.0),
    level!("p13_in", "Positive Point 13 Input", 0.0),
    level!("p13_out", "Positive Point 13 Output", 0.0),
    level!("p14_in", "Positive Point 14 Input", 0.0),
    level!("p14_out", "Positive Point 14 Output", 0.0),
    level!("p15_in", "Positive Point 15 Input", 0.0),
    level!("p15_out", "Positive Point 15 Output", 0.0),
    level!("p16_in", "Positive Point 16 Input", 0.0),
    level!("p16_out", "Positive Point 16 Output", 0.0),
    level!("p17_in", "Positive Point 17 Input", 0.0),
    level!("p17_out", "Positive Point 17 Output", 0.0),
    level!("p18_in", "Positive Point 18 Input", 0.0),
    level!("p18_out", "Positive Point 18 Output", 0.0),
    level!("p19_in", "Positive Point 19 Input", 0.0),
    level!("p19_out", "Positive Point 19 Output", 0.0),
    level!("p20_in", "Positive Point 20 Input", 0.0),
    level!("p20_out", "Positive Point 20 Output", 0.0),
    level!("n1_in", "Negative Point 1 Input", -60.0),
    level!("n1_out", "Negative Point 1 Output", -60.0),
    level!("n2_in", "Negative Point 2 Input", 0.0),
    level!("n2_out", "Negative Point 2 Output", 0.0),
    level!("n3_in", "Negative Point 3 Input", 0.0),
    level!("n3_out", "Negative Point 3 Output", 0.0),
    level!("n4_in", "Negative Point 4 Input", 0.0),
    level!("n4_out", "Negative Point 4 Output", 0.0),
    level!("n5_in", "Negative Point 5 Input", 0.0),
    level!("n5_out", "Negative Point 5 Output", 0.0),
    level!("n6_in", "Negative Point 6 Input", 0.0),
    level!("n6_out", "Negative Point 6 Output", 0.0),
    level!("n7_in", "Negative Point 7 Input", 0.0),
    level!("n7_out", "Negative Point 7 Output", 0.0),
    level!("n8_in", "Negative Point 8 Input", 0.0),
    level!("n8_out", "Negative Point 8 Output", 0.0),
    level!("n9_in", "Negative Point 9 Input", 0.0),
    level!("n9_out", "Negative Point 9 Output", 0.0),
    level!("n10_in", "Negative Point 10 Input", 0.0),
    level!("n10_out", "Negative Point 10 Output", 0.0),
    level!("n11_in", "Negative Point 11 Input", 0.0),
    level!("n11_out", "Negative Point 11 Output", 0.0),
    level!("n12_in", "Negative Point 12 Input", 0.0),
    level!("n12_out", "Negative Point 12 Output", 0.0),
    level!("n13_in", "Negative Point 13 Input", 0.0),
    level!("n13_out", "Negative Point 13 Output", 0.0),
    level!("n14_in", "Negative Point 14 Input", 0.0),
    level!("n14_out", "Negative Point 14 Output", 0.0),
    level!("n15_in", "Negative Point 15 Input", 0.0),
    level!("n15_out", "Negative Point 15 Output", 0.0),
    level!("n16_in", "Negative Point 16 Input", 0.0),
    level!("n16_out", "Negative Point 16 Output", 0.0),
    level!("n17_in", "Negative Point 17 Input", 0.0),
    level!("n17_out", "Negative Point 17 Output", 0.0),
    level!("n18_in", "Negative Point 18 Input", 0.0),
    level!("n18_out", "Negative Point 18 Output", 0.0),
    level!("n19_in", "Negative Point 19 Input", 0.0),
    level!("n19_out", "Negative Point 19 Output", 0.0),
    level!("n20_in", "Negative Point 20 Input", 0.0),
    level!("n20_out", "Negative Point 20 Output", 0.0),
];
