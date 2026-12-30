//! Factory presets for Audition-style Mastering (`Effects > Special > Mastering`).

mod bank_a;
mod bank_b;

use super::super::Effect;

/// Add all 10 named Audition Mastering presets after `(Default)`.
pub(super) fn mastering(e: &dyn Effect, out: &mut Vec<(&'static str, Vec<f64>)>) {
    bank_a::push(e, out);
    bank_b::push(e, out);
}
