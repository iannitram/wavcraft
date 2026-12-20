//! Mapping a fade handle drag gesture to its effect call parameters.

use wavcraft_core::dsp::fade::FadeCurve;
use wavcraft_core::fade_handles::{FadeGesture, FadeHandle};

use super::FadeCall;

/// Turn a fade handle gesture into the effect id, curve parameter and frame range to apply.
pub fn effect_call(gesture: &FadeGesture) -> FadeCall {
    let id = match gesture.handle {
        FadeHandle::In => "fade_in",
        FadeHandle::Out => "fade_out",
    };
    let curve_param = match gesture.curve {
        FadeCurve::Linear => 0,
        FadeCurve::Logarithmic => 1,
        FadeCurve::Cosine => 2,
    };
    FadeCall { id, curve_param, range: gesture.range.clone() }
}
