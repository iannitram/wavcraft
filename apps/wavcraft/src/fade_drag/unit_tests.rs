use wavcraft_core::dsp::fade::FadeCurve;
use wavcraft_core::effects::Effect;
use wavcraft_core::effects::fade::{FadeIn, FadeOut, curve_from_param};
use wavcraft_core::fade_handles::{FadeGesture, FadeHandle};

use super::{FadeCall, effect_call};

#[test]
fn e1_gesture_maps_to_effect_call() {
    let fade_in = effect_call(&FadeGesture { handle: FadeHandle::In, range: 0..48000, curve: FadeCurve::Cosine });
    assert_eq!(fade_in, FadeCall { id: "fade_in", curve_param: 2, range: 0..48000 });

    let fade_out = effect_call(&FadeGesture { handle: FadeHandle::Out, range: 24000..48000, curve: FadeCurve::Linear });
    assert_eq!(fade_out, FadeCall { id: "fade_out", curve_param: 0, range: 24000..48000 });

    let log_in = effect_call(&FadeGesture { handle: FadeHandle::In, range: 0..10, curve: FadeCurve::Logarithmic });
    let log_out = effect_call(&FadeGesture { handle: FadeHandle::Out, range: 0..10, curve: FadeCurve::Logarithmic });
    assert_eq!(log_in.curve_param, 1);
    assert_eq!(log_out.curve_param, 1);

    // Agreement with the core: the parameter decodes back to the same curve, and the ids match the effects.
    for curve in [FadeCurve::Linear, FadeCurve::Logarithmic, FadeCurve::Cosine] {
        let call = effect_call(&FadeGesture { handle: FadeHandle::In, range: 0..10, curve });
        assert_eq!(curve_from_param(&[call.curve_param as f64]), curve);
    }
    let in_call = effect_call(&FadeGesture { handle: FadeHandle::In, range: 0..10, curve: FadeCurve::Linear });
    let out_call = effect_call(&FadeGesture { handle: FadeHandle::Out, range: 0..10, curve: FadeCurve::Linear });
    assert_eq!(in_call.id, FadeIn.id());
    assert_eq!(out_call.id, FadeOut.id());
}
