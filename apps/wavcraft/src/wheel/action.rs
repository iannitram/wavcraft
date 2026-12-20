//! Notch step constants and zone-based mouse-wheel action dispatch.

use super::types::{WheelAction, WheelMods, WheelZone};

/// The step of one notch, measured in Audition 2025: each notch zooms time by 1.33x. The
/// Zoom In / Out factor preference (2 by default, the step of the = and - keys) scales it, so a
/// notch is `factor ^ NOTCH_SHARE` and the default gives 4/3.
pub const NOTCH_SHARE: f64 = 0.415_037_499_278_843_8; // ln(4/3) / ln(2)
/// One notch of amplitude or frequency zoom.
pub(super) const NOTCH_VERTICAL_ZOOM: f32 = 1.25;
/// One notch of time scrolling, as a share of the visible width.
pub(super) const NOTCH_SCROLL_SHARE: f32 = 0.1;
/// One notch of track-list scrolling, in pixels.
pub(super) const NOTCH_TRACK_SCROLL_PX: f32 = 48.0;
/// One notch of track-height zoom.
pub(super) const NOTCH_TRACK_ZOOM: f32 = 4.0 / 3.0;

/// The time zoom of one notch for a Zoom In / Out factor preference (non-numbers and values at or
/// below 1 are taken as the default 2).
pub fn notch_zoom(zoom_factor: f32) -> f64 {
    let f = if zoom_factor.is_finite() && zoom_factor > 1.0 { f64::from(zoom_factor) } else { 2.0 };
    f.powf(NOTCH_SHARE)
}

/// What `notches` of the wheel do over `zone` with `mods` held. `notches` is positive for wheel up
/// (away from you), and may be fractional (a high-resolution wheel or a trackpad); `sideways` is
/// a tilt wheel or a sideways trackpad swipe, positive to the right. `zoom_factor` is the
/// Zoom In / Out factor preference.
pub fn action(zone: WheelZone, mods: WheelMods, notches: f32, sideways: f32, zoom_factor: f32) -> WheelAction {
    if !notches.is_finite() || !sideways.is_finite() {
        return WheelAction::None;
    }
    if notches == 0.0 {
        return if sideways == 0.0 { WheelAction::None } else { WheelAction::ScrollTime(sideways * NOTCH_SCROLL_SHARE) };
    }
    let n = notches;
    let zoom_time = WheelAction::ZoomTime(notch_zoom(zoom_factor).powf(f64::from(n)));
    let scroll_time = WheelAction::ScrollTime(-n * NOTCH_SCROLL_SHARE);
    let vertical = NOTCH_VERTICAL_ZOOM.powf(n);
    let heights = WheelAction::AllTrackHeights(NOTCH_TRACK_ZOOM.powf(n));
    match zone {
        WheelZone::Waveform | WheelZone::Spectral | WheelZone::TimeRuler | WheelZone::Navigator if mods.shift => scroll_time,
        WheelZone::Waveform if mods.alt && !mods.ctrl => WheelAction::ZoomAmplitude(vertical),
        WheelZone::Spectral if mods.alt && !mods.ctrl => WheelAction::ZoomFrequency(vertical),
        WheelZone::Waveform | WheelZone::Spectral | WheelZone::TimeRuler | WheelZone::Navigator => zoom_time,
        WheelZone::AmpRuler => WheelAction::ZoomAmplitude(vertical),
        WheelZone::FreqRuler if mods.shift => WheelAction::FreqScale(n),
        WheelZone::FreqRuler => WheelAction::ZoomFrequency(vertical),
        WheelZone::TrackLanes | WheelZone::TrackHeaders if mods.shift => scroll_time,
        WheelZone::TrackLanes | WheelZone::TrackHeaders if mods.ctrl => zoom_time,
        WheelZone::TrackLanes | WheelZone::TrackHeaders if mods.alt => heights,
        WheelZone::TrackHeaders => heights,
        WheelZone::TrackLanes => WheelAction::ScrollTracks(-n * NOTCH_TRACK_SCROLL_PX),
    }
}
