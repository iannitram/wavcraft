//! Parameter indices, bitmasks, and filter slope labels for [`super::ParametricEq`].

/// HP / LP filter slopes offered by the Parametric Equalizer (6..48 dB/Oct).
pub const PEQ_PASS_SLOPES: &[&str] = &["6 dB/Oct", "12 dB/Oct", "18 dB/Oct", "24 dB/Oct", "30 dB/Oct", "36 dB/Oct", "48 dB/Oct"];

/// Parameter indices of [`super::ParametricEq`], shared with the custom EQ UI.
pub mod peq {
    pub const LOW_FREQ: usize = 0;
    pub const LOW_GAIN: usize = 1;
    pub const B1_FREQ: usize = 2;
    pub const B1_GAIN: usize = 3;
    pub const B1_Q: usize = 4;
    pub const B2_FREQ: usize = 5;
    pub const B2_GAIN: usize = 6;
    pub const B2_Q: usize = 7;
    pub const HIGH_FREQ: usize = 8;
    pub const HIGH_GAIN: usize = 9;
    pub const B3_FREQ: usize = 10;
    pub const B3_GAIN: usize = 11;
    pub const B3_Q: usize = 12;
    pub const B4_FREQ: usize = 13;
    pub const B4_GAIN: usize = 14;
    pub const B4_Q: usize = 15;
    pub const B5_FREQ: usize = 16;
    pub const B5_GAIN: usize = 17;
    pub const B5_Q: usize = 18;
    pub const HP_ON: usize = 19;
    pub const HP_FREQ: usize = 20;
    pub const HP_SLOPE: usize = 21;
    pub const LP_ON: usize = 22;
    pub const LP_FREQ: usize = 23;
    pub const LP_SLOPE: usize = 24;
    pub const MASTER_GAIN: usize = 25;
    pub const BAND_MASK: usize = 26;
    pub const SHELF_FLAGS: usize = 27;
    pub const CONSTANT_WIDTH: usize = 28;
    pub const ULTRA_QUIET: usize = 29;
    pub const RANGE_96: usize = 30;
    pub const POWER: usize = 31;
    pub const COUNT: usize = 32;

    pub const BIT_LOW: u32 = 1 << 0;
    pub const BIT_B1: u32 = 1 << 1;
    pub const BIT_B2: u32 = 1 << 2;
    pub const BIT_B3: u32 = 1 << 3;
    pub const BIT_B4: u32 = 1 << 4;
    pub const BIT_B5: u32 = 1 << 5;
    pub const BIT_HIGH: u32 = 1 << 6;
    pub const ALL_BANDS: u32 = 0x7F;

    pub const SHELF_LOW_GENTLE: u32 = 1 << 0;
    pub const SHELF_HIGH_GENTLE: u32 = 1 << 1;
}
