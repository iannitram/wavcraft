//! A bounded, mono chorus made from several sine-modulated delay voices.

mod delay;
mod process;

pub use delay::{MAX_DELAY_MS, MIN_DELAY_MS};
pub use process::chorus;

#[cfg(test)]
#[path = "chorus_tests.rs"]
mod tests;
