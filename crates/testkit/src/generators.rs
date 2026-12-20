//! Synthetic audio file generators for the test kit.

mod long_gen;
mod speech_gen;
mod tone_gen;

pub use self::long_gen::huge_counter;
pub(crate) use self::long_gen::{huge, long, tones};
pub(crate) use self::speech_gen::speech_plus_noise;
pub use self::tone_gen::{TONE_LIST, click_positions, ramp_value, rms_dbfs};
pub(crate) use self::tone_gen::{clicks, left_right, pink, ramp, tone};
