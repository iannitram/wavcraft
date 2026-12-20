//! Core pointer-zone, modifier, and action types for mouse-wheel dispatch.

/// Where the pointer is when the wheel turns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WheelZone {
    Waveform,
    Spectral,
    TimeRuler,
    Navigator,
    AmpRuler,
    FreqRuler,
    TrackLanes,
    TrackHeaders,
}

/// The modifier keys held with the wheel. `ctrl` is Cmd on a Mac.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WheelMods {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

/// What the wheel does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WheelAction {
    /// Multiply the zoom by this (above 1 zooms in: fewer seconds across the view).
    ZoomTime(f64),
    /// Scroll through time by this fraction of the visible width (positive: later).
    ScrollTime(f32),
    /// Multiply the amplitude zoom by this (above 1: taller).
    ZoomAmplitude(f32),
    /// Multiply the frequency zoom by this (above 1: a narrower band, taller).
    ZoomFrequency(f32),
    /// Make the frequency scale more logarithmic (positive notches) or more linear (negative).
    FreqScale(f32),
    /// Scroll the track list by this many pixels (positive: down, later tracks).
    ScrollTracks(f32),
    /// Multiply every track's height by this (above 1: taller).
    AllTrackHeights(f32),
    None,
}
