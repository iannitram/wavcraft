use super::action::{NOTCH_SCROLL_SHARE, NOTCH_TRACK_SCROLL_PX, NOTCH_TRACK_ZOOM, NOTCH_VERTICAL_ZOOM};
use super::*;

const NONE: WheelMods = WheelMods { shift: false, ctrl: false, alt: false };
const SHIFT: WheelMods = WheelMods { shift: true, ctrl: false, alt: false };
const CTRL: WheelMods = WheelMods { shift: false, ctrl: true, alt: false };
const ALT: WheelMods = WheelMods { shift: false, ctrl: false, alt: true };

fn zoom(a: WheelAction) -> f64 {
    match a {
        WheelAction::ZoomTime(f) => f,
        other => panic!("expected a time zoom, got {other:?}"),
    }
}

#[test]
fn a_notch_zooms_time_by_a_third_at_the_default_factor() {
    let f = zoom(action(WheelZone::Waveform, NONE, 1.0, 0.0, 2.0));
    assert!((f - 4.0 / 3.0).abs() < 1e-9, "{f}");
    let back = zoom(action(WheelZone::Waveform, NONE, -1.0, 0.0, 2.0));
    assert!((f * back - 1.0).abs() < 1e-9, "a notch down undoes a notch up");
    assert!((zoom(action(WheelZone::Waveform, NONE, 1.0, 0.0, f32::NAN)) - 4.0 / 3.0).abs() < 1e-9);
    assert!(zoom(action(WheelZone::Waveform, NONE, 1.0, 0.0, 8.0)) > 2.0, "a bigger factor makes bigger steps");
}

#[test]
fn the_waveform_editor_follows_the_table() {
    for zone in [WheelZone::Waveform, WheelZone::Spectral, WheelZone::TimeRuler, WheelZone::Navigator] {
        assert!(zoom(action(zone, NONE, 1.0, 0.0, 2.0)) > 1.0, "{zone:?}");
        assert!(zoom(action(zone, CTRL, 1.0, 0.0, 2.0)) > 1.0, "{zone:?}");
        assert_eq!(action(zone, SHIFT, 1.0, 0.0, 2.0), WheelAction::ScrollTime(-NOTCH_SCROLL_SHARE), "{zone:?}");
    }
    assert_eq!(action(WheelZone::Waveform, ALT, 1.0, 0.0, 2.0), WheelAction::ZoomAmplitude(NOTCH_VERTICAL_ZOOM));
    assert_eq!(action(WheelZone::Spectral, ALT, 1.0, 0.0, 2.0), WheelAction::ZoomFrequency(NOTCH_VERTICAL_ZOOM));
    assert!(zoom(action(WheelZone::TimeRuler, ALT, 1.0, 0.0, 2.0)) > 1.0);
    for mods in [NONE, SHIFT, CTRL, ALT] {
        assert_eq!(action(WheelZone::AmpRuler, mods, 1.0, 0.0, 2.0), WheelAction::ZoomAmplitude(NOTCH_VERTICAL_ZOOM));
    }
    assert_eq!(action(WheelZone::FreqRuler, NONE, -1.0, 0.0, 2.0), WheelAction::ZoomFrequency(1.0 / NOTCH_VERTICAL_ZOOM));
    assert_eq!(action(WheelZone::FreqRuler, SHIFT, 2.0, 0.0, 2.0), WheelAction::FreqScale(2.0));
}

#[test]
fn the_multitrack_editor_follows_the_table() {
    assert_eq!(action(WheelZone::TrackLanes, NONE, -1.0, 0.0, 2.0), WheelAction::ScrollTracks(NOTCH_TRACK_SCROLL_PX));
    // Over the headers the plain wheel zooms every track's height (down: shorter).
    assert_eq!(action(WheelZone::TrackHeaders, NONE, 1.0, 0.0, 2.0), WheelAction::AllTrackHeights(NOTCH_TRACK_ZOOM));
    assert_eq!(action(WheelZone::TrackHeaders, NONE, -1.0, 0.0, 2.0), WheelAction::AllTrackHeights(1.0 / NOTCH_TRACK_ZOOM));
    for zone in [WheelZone::TrackLanes, WheelZone::TrackHeaders] {
        assert!(zoom(action(zone, CTRL, 1.0, 0.0, 2.0)) > 1.0, "{zone:?}");
        assert_eq!(action(zone, ALT, 1.0, 0.0, 2.0), WheelAction::AllTrackHeights(NOTCH_TRACK_ZOOM), "{zone:?}");
        assert_eq!(action(zone, SHIFT, -1.0, 0.0, 2.0), WheelAction::ScrollTime(NOTCH_SCROLL_SHARE), "{zone:?}");
    }
}

#[test]
fn sideways_scrolls_time_and_nothing_does_nothing() {
    assert_eq!(action(WheelZone::Waveform, NONE, 0.0, 1.0, 2.0), WheelAction::ScrollTime(NOTCH_SCROLL_SHARE));
    assert_eq!(action(WheelZone::TrackLanes, ALT, 0.0, -2.0, 2.0), WheelAction::ScrollTime(-2.0 * NOTCH_SCROLL_SHARE));
    assert_eq!(action(WheelZone::Waveform, NONE, 0.0, 0.0, 2.0), WheelAction::None);
    assert_eq!(action(WheelZone::Waveform, NONE, f32::NAN, 0.0, 2.0), WheelAction::None);
}

#[test]
fn input_gathers_notches_and_unswaps_a_platform_shift_wheel() {
    let mut w = WheelInput::default();
    assert!(w.is_empty());
    w.add(0.0, 1.0, NONE);
    w.add(0.0, 1.0, NONE);
    assert_eq!((w.notches, w.sideways), (2.0, 0.0));
    let mut s = WheelInput::default();
    s.add(1.0, 0.0, SHIFT);
    assert_eq!((s.notches, s.sideways, s.mods), (1.0, 0.0, SHIFT), "macOS sends Shift+wheel sideways");
    let mut t = WheelInput::default();
    t.add(-1.0, 0.0, NONE);
    assert_eq!((t.notches, t.sideways), (0.0, 1.0), "a swipe to the left moves the view right in egui's sign");
    t.add(f32::NAN, 1.0, NONE);
    assert_eq!(t.notches, 0.0);
}
