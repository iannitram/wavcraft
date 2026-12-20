//! Fade handle drag to effect call (v1 E1.1, issue #27).

mod call;
#[cfg(test)]
mod unit_tests;

use std::ops::Range;

pub use call::effect_call;

/// The effect call a fade handle drag turns into.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FadeCall {
    /// The effect id: `fade_in` or `fade_out`.
    pub id: &'static str,
    /// The value of the effect's `curve` parameter (0 Linear, 1 Logarithmic, 2 Cosine).
    pub curve_param: u32,
    /// The frame range to apply the effect over.
    pub range: Range<u64>,
}
