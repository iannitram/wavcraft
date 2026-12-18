//! Filters and EQ (f27): Parametric EQ, High-Pass and Low-Pass quick filters, Notch, and DC Offset
//! removal. The biquad designs are `soundcraft-dsp`'s (RBJ cookbook). Each effect starts a
//! [`Run`](super::Run) that keeps every channel's filter memory from one 64 K-frame chunk to the
//! next, so chunk joins are seamless; the filters start at rest at the first frame of the range.

mod common;
mod dc_offset;
mod notch_filter;
mod parametric;
mod pass;

pub use dc_offset::DcOffset;
pub use notch_filter::{Notch, notch, notch_coeffs, notch_response_db};
pub use parametric::{PEQ_PASS_SLOPES, ParametricEq, parametric_coeffs, parametric_eq_factory_presets, parametric_eq_response_db, peq};
pub use pass::{HighPass, LowPass};
