//! The one theme (M3): every colour the UI draws comes from here, as a named design value.
//!
//! There is a dark set and a light set of [`Palette`]. `WaveApp::apply_look` picks the set
//! each frame with [`set_dark`]; every panel reads [`pal`] when it paints, so switching between
//! dark and light changes every panel. Outside this file, UI code names a role
//! (`theme::pal().alert`), never a colour value. User-chosen colours (track, marker and wave
//! colours from the settings) go through [`rgb`] and [`rgba`]; the test at the end of this file
//! fails on any other `Color32` constructor or named colour in the UI sources.
//!
//! The fixed values at the bottom (`white`, `black`, `CHANNEL`) are the same in both sets on purpose.
//!
//! Sizes are named here too, in [`Metrics`]: panels read [`metrics`], which gives the defaults or,
//! with Large controls on ([`set_large`], M4), 44 px controls and handle grabs.

use egui::{Color32, CornerRadius, Stroke};
use std::path::{Path, PathBuf};
use std::sync::Arc;
#[cfg(not(test))]
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

/// One set of design values. Field docs say what the role is for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    /// The editor and frequency-panel ground.
    pub background: Color32,
    /// Dark wells: the navigator strip, the amplitude ruler and the timeline lane.
    pub well: Color32,
    /// Ruler lanes and the amplitude ruler column.
    pub ruler: Color32,
    /// An off push button or key cap.
    pub button_off: Color32,
    /// The level meter's track.
    pub meter_track: Color32,
    /// A multitrack track header, and the selected one.
    pub track_header: Color32,
    pub track_header_selected: Color32,
    /// A track header with no track in it.
    pub track_header_idle: Color32,
    /// A multitrack track's lane.
    pub track_lane: Color32,
    /// Grid lines in the frequency and spectral displays.
    pub grid: Color32,
    /// Hairlines: frame edges and the lines under the waveform.
    pub hairline: Color32,
    /// Dividers between lanes and the tick marks of the rulers.
    pub divider: Color32,
    /// Primary text.
    pub text: Color32,
    /// Emphasised text and the meter's peak hold.
    pub text_strong: Color32,
    /// Secondary text, labels and rulers' numbers.
    pub text_dim: Color32,
    /// Faint text and zero labels.
    pub text_faint: Color32,
    /// Labels drawn directly on dark plot/graph canvases (`background` or `well`), so light-chrome
    /// themes with dark canvases (such as `Classic`) keep high contrast on both surfaces.
    pub canvas_text: Color32,
    /// Pure white, for text and marks on a coloured fill.
    pub white: Color32,
    /// Pure black, for text on a bright fill.
    pub black: Color32,
    /// Errors and clipping.
    pub alert: Color32,
    /// The text cursor and the warning colour of the status line.
    pub cursor: Color32,
    /// Caution: amber meter zone, scan limits and stale results.
    pub caution: Color32,
    /// Good: green meter zone and the input check that passes.
    pub ok: Color32,
    /// A dimmer green for the spectral lane's minimum.
    pub ok_dim: Color32,
    /// The accent: the navigator's view handle and selection strip, links and key outlines.
    pub accent: Color32,
    /// The fill of the navigator's view handle.
    pub accent_fill: Color32,
    /// The fill of a time range (a loop or punch range in the multitrack view).
    pub range_fill: Color32,
    /// The selection in the editor.
    pub selection: Color32,
    /// The playhead line.
    pub playhead: Color32,
    /// Large transport timecode readout (cyan in dark/charcoal, LED green in classic).
    pub timecode: Color32,
    /// The spectral band's fill and outline.
    pub band_fill: Color32,
    pub band_outline: Color32,
    /// Markers, and the default marker colour.
    pub marker: Color32,
    /// Episode Map (M2) columns: silence (peak under -60 dBFS), a shade above the well so the
    /// strip's extent still shows.
    pub map_silence: Color32,
    /// Episode Map columns of speech (peak from -60 up to -6 dBFS): a muted teal, kept off the
    /// accent blue of the view handle and the amber of markers that are drawn on top of it.
    pub map_speech: Color32,
    /// Episode Map columns that are loud (peak from -6 dBFS): a burnt orange, warm like the level
    /// meter's hot zone but duller than `alert` and `caution`, so finding pins stay readable on it.
    pub map_loud: Color32,
}

/// The dark set: the values the app drew before M3, so a dark session looks as it did.
pub static DARK: Palette = Palette {
    background: Color32::from_rgb(18, 20, 24),
    well: Color32::from_gray(24),
    ruler: Color32::from_gray(28),
    button_off: Color32::from_gray(48),
    meter_track: Color32::from_rgb(30, 33, 40),
    track_header: Color32::from_rgb(32, 36, 44),
    track_header_selected: Color32::from_rgb(44, 52, 66),
    track_header_idle: Color32::from_rgb(40, 40, 40),
    track_lane: Color32::from_rgb(14, 16, 20),
    grid: Color32::from_gray(45),
    hairline: Color32::from_gray(55),
    divider: Color32::from_gray(90),
    text: Color32::from_rgb(230, 230, 230),
    text_strong: Color32::from_gray(235),
    text_dim: Color32::from_gray(170),
    text_faint: Color32::from_gray(110),
    canvas_text: Color32::from_gray(170),
    white: Color32::WHITE,
    black: Color32::BLACK,
    alert: Color32::from_rgb(235, 70, 60),
    cursor: Color32::from_rgb(235, 80, 70),
    caution: Color32::from_rgb(225, 180, 60),
    ok: Color32::from_rgb(70, 190, 120),
    ok_dim: Color32::from_rgb(40, 110, 80),
    accent: Color32::from_rgb(90, 140, 230),
    accent_fill: Color32::from_rgba_premultiplied(60, 80, 120, 70),
    range_fill: Color32::from_rgba_premultiplied(24, 31, 50, 50),
    selection: Color32::from_rgba_premultiplied(70, 90, 130, 90),
    playhead: Color32::from_rgb(250, 250, 250),
    timecode: Color32::from_rgb(76, 198, 224),
    band_fill: Color32::from_rgba_premultiplied(60, 70, 20, 60),
    band_outline: Color32::from_rgb(240, 220, 90),
    marker: Color32::from_rgb(240, 190, 70),
    map_silence: Color32::from_rgb(36, 40, 48),
    map_speech: Color32::from_rgb(46, 112, 104),
    map_loud: Color32::from_rgb(196, 104, 48),
};

/// The light set: the same roles, with values that read on a light ground.
pub static LIGHT: Palette = Palette {
    background: Color32::from_rgb(246, 247, 249),
    well: Color32::from_rgb(226, 229, 234),
    ruler: Color32::from_rgb(222, 225, 230),
    button_off: Color32::from_rgb(208, 212, 218),
    meter_track: Color32::from_rgb(214, 218, 226),
    track_header: Color32::from_rgb(226, 229, 235),
    track_header_selected: Color32::from_rgb(205, 213, 228),
    track_header_idle: Color32::from_rgb(200, 200, 200),
    track_lane: Color32::from_rgb(236, 238, 242),
    grid: Color32::from_gray(214),
    hairline: Color32::from_gray(200),
    divider: Color32::from_gray(150),
    text: Color32::from_rgb(28, 31, 36),
    text_strong: Color32::from_rgb(10, 10, 12),
    text_dim: Color32::from_gray(100),
    text_faint: Color32::from_gray(140),
    canvas_text: Color32::from_gray(100),
    white: Color32::WHITE,
    black: Color32::BLACK,
    alert: Color32::from_rgb(190, 40, 34),
    cursor: Color32::from_rgb(200, 40, 30),
    caution: Color32::from_rgb(150, 100, 0),
    ok: Color32::from_rgb(30, 130, 70),
    ok_dim: Color32::from_rgb(150, 200, 170),
    accent: Color32::from_rgb(40, 100, 210),
    accent_fill: Color32::from_rgba_premultiplied(40, 80, 160, 60),
    range_fill: Color32::from_rgba_premultiplied(6, 16, 33, 40),
    selection: Color32::from_rgba_premultiplied(40, 70, 140, 70),
    playhead: Color32::from_rgb(20, 20, 20),
    timecode: Color32::from_rgb(16, 118, 152),
    band_fill: Color32::from_rgba_premultiplied(40, 60, 20, 50),
    band_outline: Color32::from_rgb(150, 120, 0),
    marker: Color32::from_rgb(170, 110, 0),
    map_silence: Color32::from_rgb(208, 212, 220),
    map_speech: Color32::from_rgb(112, 178, 166),
    map_loud: Color32::from_rgb(222, 132, 72),
};

/// Neutral dark charcoal palette (blue accent): pure matte `#232323` chrome, `#1D1D1D`
/// multitrack lanes, pure black waveform canvas with deep green gridlines, and `#439D74` FX/mute LEDs.
pub static CHARCOAL: Palette = Palette {
    background: Color32::from_rgb(0, 0, 0),
    well: Color32::from_rgb(22, 22, 22),
    ruler: Color32::from_rgb(35, 35, 35),
    button_off: Color32::from_rgb(44, 44, 44),
    meter_track: Color32::from_rgb(20, 20, 20),
    track_header: Color32::from_rgb(35, 35, 35),
    track_header_selected: Color32::from_rgb(46, 48, 52),
    track_header_idle: Color32::from_rgb(32, 32, 32),
    track_lane: Color32::from_rgb(29, 29, 29),
    grid: Color32::from_rgb(0, 44, 14),
    hairline: Color32::from_rgb(44, 44, 44),
    divider: Color32::from_rgb(60, 60, 60),
    text: Color32::from_rgb(218, 218, 218),
    text_strong: Color32::from_rgb(242, 242, 242),
    text_dim: Color32::from_rgb(142, 142, 142),
    text_faint: Color32::from_rgb(96, 96, 96),
    canvas_text: Color32::from_rgb(156, 156, 156),
    white: Color32::WHITE,
    black: Color32::BLACK,
    alert: Color32::from_rgb(232, 56, 52),
    cursor: Color32::from_rgb(232, 64, 58),
    caution: Color32::from_rgb(228, 182, 48),
    ok: Color32::from_rgb(67, 157, 116),
    ok_dim: Color32::from_rgb(42, 102, 74),
    accent: Color32::from_rgb(56, 156, 240),
    accent_fill: Color32::from_rgba_premultiplied(56, 156, 240, 44),
    range_fill: Color32::from_rgba_premultiplied(46, 118, 196, 52),
    selection: Color32::from_rgba_premultiplied(210, 224, 240, 72),
    playhead: Color32::from_rgb(232, 56, 52),
    timecode: Color32::from_rgb(56, 156, 240),
    band_fill: Color32::from_rgba_premultiplied(48, 74, 24, 64),
    band_outline: Color32::from_rgb(244, 218, 78),
    marker: Color32::from_rgb(244, 194, 66),
    map_silence: Color32::from_rgb(29, 29, 29),
    map_speech: Color32::from_rgb(42, 126, 108),
    map_loud: Color32::from_rgb(212, 108, 46),
};

/// Neutral dark charcoal palette with green UI accents: identical matte `#232323` chrome
/// and `#1D1D1D` multitrack lanes with crisp emerald green accents, timecode, and highlights.
pub static CHARCOAL_GREEN: Palette = Palette {
    background: Color32::from_rgb(0, 0, 0),
    well: Color32::from_rgb(22, 22, 22),
    ruler: Color32::from_rgb(35, 35, 35),
    button_off: Color32::from_rgb(44, 44, 44),
    meter_track: Color32::from_rgb(20, 20, 20),
    track_header: Color32::from_rgb(35, 35, 35),
    track_header_selected: Color32::from_rgb(38, 48, 43),
    track_header_idle: Color32::from_rgb(32, 32, 32),
    track_lane: Color32::from_rgb(29, 29, 29),
    grid: Color32::from_rgb(0, 44, 14),
    hairline: Color32::from_rgb(44, 44, 44),
    divider: Color32::from_rgb(60, 60, 60),
    text: Color32::from_rgb(218, 220, 219),
    text_strong: Color32::from_rgb(242, 245, 243),
    text_dim: Color32::from_rgb(142, 146, 144),
    text_faint: Color32::from_rgb(96, 100, 98),
    canvas_text: Color32::from_rgb(156, 162, 158),
    white: Color32::WHITE,
    black: Color32::BLACK,
    alert: Color32::from_rgb(232, 56, 52),
    cursor: Color32::from_rgb(232, 64, 58),
    caution: Color32::from_rgb(228, 182, 48),
    ok: Color32::from_rgb(67, 157, 116),
    ok_dim: Color32::from_rgb(42, 102, 74),
    accent: Color32::from_rgb(66, 214, 140),
    accent_fill: Color32::from_rgba_premultiplied(54, 186, 118, 44),
    range_fill: Color32::from_rgba_premultiplied(40, 148, 92, 52),
    selection: Color32::from_rgba_premultiplied(190, 240, 214, 72),
    playhead: Color32::from_rgb(232, 56, 52),
    timecode: Color32::from_rgb(66, 214, 140),
    band_fill: Color32::from_rgba_premultiplied(48, 74, 24, 64),
    band_outline: Color32::from_rgb(244, 218, 78),
    marker: Color32::from_rgb(244, 194, 66),
    map_silence: Color32::from_rgb(29, 29, 29),
    map_speech: Color32::from_rgb(48, 142, 98),
    map_loud: Color32::from_rgb(212, 108, 46),
};

/// Classic retro audio-editor palette: neutral desktop-gray chrome and rulers paired with a pure
/// black waveform canvas, deep phosphor-green gridlines, and bright LED meters.
pub static CLASSIC: Palette = Palette {
    background: Color32::from_rgb(0, 0, 0),
    well: Color32::from_rgb(16, 18, 16),
    ruler: Color32::from_rgb(200, 196, 188),
    button_off: Color32::from_rgb(192, 188, 180),
    meter_track: Color32::from_rgb(12, 16, 12),
    track_header: Color32::from_rgb(212, 208, 200),
    track_header_selected: Color32::from_rgb(174, 194, 224),
    track_header_idle: Color32::from_rgb(196, 192, 184),
    track_lane: Color32::from_rgb(8, 12, 8),
    grid: Color32::from_rgb(0, 64, 0),
    hairline: Color32::from_rgb(0, 104, 0),
    divider: Color32::from_rgb(128, 128, 128),
    text: Color32::from_rgb(16, 16, 16),
    text_strong: Color32::from_rgb(255, 255, 160),
    text_dim: Color32::from_rgb(32, 32, 32),
    text_faint: Color32::from_rgb(96, 96, 96),
    canvas_text: Color32::from_rgb(144, 232, 144),
    white: Color32::WHITE,
    black: Color32::BLACK,
    alert: Color32::from_rgb(232, 24, 24),
    cursor: Color32::from_rgb(255, 255, 64),
    caution: Color32::from_rgb(220, 184, 0),
    ok: Color32::from_rgb(0, 216, 48),
    ok_dim: Color32::from_rgb(0, 112, 32),
    accent: Color32::from_rgb(10, 36, 106),
    accent_fill: Color32::from_rgba_premultiplied(32, 96, 56, 90),
    range_fill: Color32::from_rgba_premultiplied(24, 80, 48, 80),
    selection: Color32::from_rgba_premultiplied(185, 215, 200, 110),
    playhead: Color32::from_rgb(255, 255, 96),
    timecode: Color32::from_rgb(0, 232, 64),
    band_fill: Color32::from_rgba_premultiplied(50, 90, 20, 72),
    band_outline: Color32::from_rgb(255, 240, 64),
    marker: Color32::from_rgb(255, 204, 0),
    map_silence: Color32::from_rgb(16, 24, 16),
    map_speech: Color32::from_rgb(0, 156, 48),
    map_loud: Color32::from_rgb(232, 144, 24),
};

/// Which concrete palette set is active (`System` resolves to `Dark` or `Light`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ThemeSet {
    Dark = 0,
    Light = 1,
    Charcoal = 2,
    Classic = 3,
}

impl ThemeSet {
    /// Whether the surrounding chrome (`egui::Visuals` base) is dark.
    pub fn is_dark_chrome(self) -> bool {
        matches!(self, ThemeSet::Dark | ThemeSet::Charcoal)
    }

    fn from_u8(v: u8) -> ThemeSet {
        match v {
            1 => ThemeSet::Light,
            2 => ThemeSet::Charcoal,
            3 => ThemeSet::Classic,
            _ => ThemeSet::Dark,
        }
    }
}

/// The four channel colours of the frequency display (same across all sets).
pub const CHANNEL: [Color32; 4] =
    [Color32::from_rgb(64, 200, 140), Color32::from_rgb(90, 160, 235), Color32::from_rgb(235, 190, 80), Color32::from_rgb(220, 110, 200)];

/// Which palette set is showing. The app sets it every frame.
#[cfg(not(test))]
static ACTIVE_SET: AtomicU8 = AtomicU8::new(ThemeSet::Dark as u8);
/// Whether the UI uses green accents instead of blue.
#[cfg(not(test))]
static GREEN_ACCENT: AtomicBool = AtomicBool::new(false);

#[cfg(test)]
thread_local! {
    static ACTIVE_SET: std::cell::Cell<u8> = const { std::cell::Cell::new(ThemeSet::Dark as u8) };
    static GREEN_ACCENT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static LARGE_SHOWING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Show the chosen palette set (`Dark`, `Light`, `Charcoal`, or `Classic`).
pub fn set_theme(set: ThemeSet) {
    #[cfg(not(test))]
    ACTIVE_SET.store(set as u8, Ordering::Relaxed);
    #[cfg(test)]
    ACTIVE_SET.with(|s| s.set(set as u8));
}

/// Switch the UI accent between green (`true`) and blue (`false`).
pub fn set_green_accent(green: bool) {
    #[cfg(not(test))]
    GREEN_ACCENT.store(green, Ordering::Relaxed);
    #[cfg(test)]
    GREEN_ACCENT.with(|g| g.set(green));
}

/// Whether the green UI accent is active.
pub fn green_accent() -> bool {
    #[cfg(not(test))]
    return GREEN_ACCENT.load(Ordering::Relaxed);
    #[cfg(test)]
    GREEN_ACCENT.with(std::cell::Cell::get)
}

/// Show the dark set (`true`) or the light set (`false`).
#[cfg(test)]
pub fn set_dark(dark: bool) {
    set_theme(if dark { ThemeSet::Dark } else { ThemeSet::Light });
}

/// The palette set currently active.
pub fn active_set() -> ThemeSet {
    #[cfg(not(test))]
    let v = ACTIVE_SET.load(Ordering::Relaxed);
    #[cfg(test)]
    let v = ACTIVE_SET.with(std::cell::Cell::get);
    ThemeSet::from_u8(v)
}

/// The set that is showing now. Panels call this when they paint.
pub fn pal() -> &'static Palette {
    match active_set() {
        ThemeSet::Dark => &DARK,
        ThemeSet::Light => &LIGHT,
        ThemeSet::Charcoal if green_accent() => &CHARCOAL_GREEN,
        ThemeSet::Charcoal => &CHARCOAL,
        ThemeSet::Classic => &CLASSIC,
    }
}

/// Base egui visuals for `set`, before user brightness and contrast adjustments.
#[cfg(test)]
pub fn visuals_for(set: ThemeSet) -> egui::Visuals {
    visuals_for_accent(set, green_accent())
}

/// Base egui visuals for `set` with optional green UI accent (`green = true`).
pub fn visuals_for_accent(set: ThemeSet, green: bool) -> egui::Visuals {
    match set {
        ThemeSet::Dark => {
            let mut v = egui::Visuals::dark();
            if green {
                v.widgets.active.bg_fill = Color32::from_rgb(34, 142, 88);
                v.selection.bg_fill = Color32::from_rgb(28, 124, 76);
                v.selection.stroke = Stroke::new(1.0, Color32::from_rgb(236, 255, 244));
            }
            v
        }
        ThemeSet::Light => egui::Visuals::light(),
        ThemeSet::Charcoal => {
            let mut v = egui::Visuals::dark();
            v.panel_fill = Color32::from_rgb(35, 35, 35);
            v.window_fill = Color32::from_rgb(30, 30, 30);
            v.extreme_bg_color = Color32::from_rgb(22, 22, 22);
            v.faint_bg_color = Color32::from_rgb(40, 40, 40);
            v.code_bg_color = Color32::from_rgb(24, 24, 24);
            v.window_corner_radius = CornerRadius::same(2);
            v.window_stroke = Stroke::new(1.0, Color32::from_rgb(54, 54, 54));
            v.widgets.noninteractive.bg_fill = Color32::from_rgb(35, 35, 35);
            v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, Color32::from_rgb(52, 52, 52));
            v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, Color32::from_rgb(206, 206, 206));
            v.widgets.inactive.bg_fill = Color32::from_rgb(42, 42, 42);
            v.widgets.inactive.weak_bg_fill = Color32::from_rgb(35, 35, 35);
            v.widgets.inactive.bg_stroke = Stroke::new(1.0, Color32::from_rgb(56, 56, 56));
            v.widgets.inactive.fg_stroke = Stroke::new(1.0, Color32::from_rgb(206, 206, 206));
            v.widgets.inactive.corner_radius = CornerRadius::same(2);
            v.widgets.hovered.bg_fill = Color32::from_rgb(54, 54, 54);
            v.widgets.hovered.weak_bg_fill = Color32::from_rgb(46, 46, 46);
            v.widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(82, 82, 82));
            v.widgets.hovered.corner_radius = CornerRadius::same(2);
            v.widgets.open.bg_fill = Color32::from_rgb(46, 46, 46);
            v.widgets.open.bg_stroke = Stroke::new(1.0, Color32::from_rgb(76, 76, 76));
            v.widgets.open.corner_radius = CornerRadius::same(2);
            if green {
                v.widgets.active.bg_fill = Color32::from_rgb(36, 98, 68);
                v.widgets.active.bg_stroke = Stroke::new(1.0, Color32::from_rgb(66, 214, 140));
                v.widgets.active.corner_radius = CornerRadius::same(2);
                v.selection.bg_fill = Color32::from_rgb(34, 86, 62);
                v.selection.stroke = Stroke::new(1.0, Color32::from_rgb(132, 240, 184));
            } else {
                v.widgets.active.bg_fill = Color32::from_rgb(34, 78, 126);
                v.widgets.active.bg_stroke = Stroke::new(1.0, Color32::from_rgb(56, 156, 240));
                v.widgets.active.corner_radius = CornerRadius::same(2);
                v.selection.bg_fill = Color32::from_rgb(34, 72, 114);
                v.selection.stroke = Stroke::new(1.0, Color32::from_rgb(138, 204, 255));
            }
            v
        }
        ThemeSet::Classic => {
            let mut v = egui::Visuals::light();
            let chrome = Color32::from_rgb(212, 208, 200);
            let face = Color32::from_rgb(200, 196, 188);
            let hover = Color32::from_rgb(220, 216, 208);
            let pressed = Color32::from_rgb(180, 176, 168);
            let border = Color32::from_rgb(128, 128, 128);
            let highlight = if green { Color32::from_rgb(0, 104, 52) } else { Color32::from_rgb(10, 36, 106) };
            v.panel_fill = chrome;
            v.window_fill = chrome;
            v.extreme_bg_color = Color32::from_rgb(255, 255, 255);
            v.faint_bg_color = face;
            v.code_bg_color = Color32::from_rgb(232, 228, 220);
            v.window_corner_radius = CornerRadius::ZERO;
            v.window_stroke = Stroke::new(1.0, border);
            let ink = Color32::from_rgb(16, 16, 16);
            for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
                w.corner_radius = CornerRadius::ZERO;
                w.fg_stroke = Stroke::new(1.0, ink);
            }
            v.widgets.noninteractive.bg_fill = chrome;
            v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, border);
            v.widgets.inactive.bg_fill = face;
            v.widgets.inactive.weak_bg_fill = chrome;
            v.widgets.inactive.bg_stroke = Stroke::new(1.0, border);
            v.widgets.hovered.bg_fill = hover;
            v.widgets.hovered.weak_bg_fill = hover;
            v.widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(64, 64, 64));
            v.widgets.active.bg_fill = pressed;
            v.widgets.active.weak_bg_fill = pressed;
            v.widgets.active.bg_stroke = Stroke::new(1.0, Color32::from_rgb(32, 32, 32));
            v.widgets.open.bg_fill = face;
            v.widgets.open.weak_bg_fill = face;
            v.widgets.open.bg_stroke = Stroke::new(1.0, border);
            v.selection.bg_fill = highlight;
            v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
            v
        }
    }
}

/// The named sizes the UI lays out with (M3), in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    /// The navigator strip's height.
    pub nav_height: f32,
    /// The time ruler's height.
    pub ruler_height: f32,
    /// The frequency ruler's width.
    pub freq_ruler_width: f32,
    /// The amplitude ruler's width.
    pub amp_ruler_width: f32,
    /// How far either side of a handle edge or a marker flag a press grabs it.
    pub handle_grab: f32,
    /// The least height of a button or other control.
    pub control_height: f32,
    /// Small text.
    pub text_small: f32,
    /// Spacing, from extra small to large.
    pub space_xs: f32,
    pub space_3: f32,
    pub space_s: f32,
    pub space_m: f32,
    pub space_l: f32,
    /// Six-point spacing.
    pub space_6: f32,
    /// Ten-point spacing.
    pub space_10: f32,
    /// One-pixel hairline width.
    pub line_width: f32,
    /// Text sizes used by compact UI labels, standard text and the time readout.
    pub text_9: f32,
    pub text_10: f32,
    pub text_12: f32,
    pub text_14: f32,
    pub text_large: f32,
    /// Preferences dialog width.
    pub preferences_dialog_width: f32,
    /// Preferences: the page list's width, the page area's height, the OK button's width and a
    /// device or choice field's width.
    pub preferences_list_width: f32,
    pub preferences_page_height: f32,
    pub preferences_ok_width: f32,
    pub preferences_field_width: f32,
    /// Floating panel minimum size.
    pub float_min_width: f32,
    pub float_min_height: f32,
    /// About, keyboard shortcuts, batch, diagnostics and statistics dialog dimensions.
    pub about_dialog_width: f32,
    pub about_dialog_height: f32,
    pub shortcuts_dialog_width: f32,
    pub shortcuts_dialog_height: f32,
    pub shortcut_editor_width: f32,
    pub shortcut_key_unit: f32,
    pub batch_dialog_width: f32,
    pub diagnostics_dialog_width: f32,
    pub diagnostics_anchor_offset_y: f32,
    pub stats_dialog_width: f32,
    /// The amplitude HUD's approximate size and its fallback inset from the window corner.
    pub amplitude_hud_width: f32,
    pub amplitude_hud_height: f32,
    pub amplitude_hud_inset: f32,
    /// Widths of text inputs and progress bars.
    pub text_field_tiny_width: f32,
    pub text_field_compact_width: f32,
    pub text_field_short_width: f32,
    pub text_field_small_width: f32,
    pub text_field_narrow_width: f32,
    pub text_field_mid_width: f32,
    pub text_field_name_width: f32,
    pub text_field_standard_width: f32,
    pub text_field_medium_width: f32,
    pub text_field_preset_width: f32,
    pub text_field_wide_width: f32,
    pub text_field_pattern_width: f32,
    pub progress_width: f32,
    /// Time readout input width.
    pub time_input_width: f32,
    /// Compact channel label and ruler button dimensions.
    pub channel_chip_width: f32,
    pub channel_chip_height: f32,
    pub channel_button_width: f32,
    pub channel_button_height: f32,
    /// Right-side video and metadata panel widths and mixer panel height.
    pub video_panel_width: f32,
    pub metadata_panel_width: f32,
    pub mixer_panel_height: f32,
    /// The hit area at the intersection of dock dividers and the spectral split divider height.
    pub divider_corner_hit_size: f32,
    pub spectral_divider_height: f32,
    /// Width and height of the menu button in an editor panel.
    pub panel_menu_button_width: f32,
    pub panel_menu_button_height: f32,
    /// Meter strip, mixer meter and Episode Check finding row dimensions.
    pub meter_panel_height: f32,
    pub mixer_meter_width: f32,
    pub mixer_meter_height: f32,
    pub finding_row_height: f32,
    /// Multitrack timeline layout dimensions.
    pub multitrack_header_width: f32,
    pub multitrack_row_height: f32,
    pub multitrack_ruler_height: f32,
    pub multitrack_clip_tag_height: f32,
    /// Two-pane workbench layout dimensions.
    pub workbench_left_width: f32,
    pub workbench_bottom_height: f32,
    pub workbench_selection_width: f32,
    pub workbench_transport_height: f32,
    pub workbench_timecode_size: f32,
    pub workbench_mt_nav_height: f32,
    /// Half-point text sizes and extra spacing used by the Mixer, Parametric EQ and Multitrack.
    pub text_8_5: f32,
    pub text_9_5: f32,
    pub text_10_5: f32,
    pub space_5: f32,
    pub space_14: f32,
    pub space_16: f32,
    /// Console Mixer: fader width, fader cap size, meter strip width and the track-colour bar.
    pub mixer_fader_width: f32,
    pub mixer_fader_cap_width: f32,
    pub mixer_fader_cap_height: f32,
    pub mixer_meter_strip_width: f32,
    pub mixer_colour_bar_height: f32,
    /// Multitrack Effects Rack: power switch size and the EQ curve's size.
    pub mt_rack_power_size: f32,
    pub mt_rack_curve_width: f32,
    pub mt_rack_curve_height: f32,
    /// Multitrack: playhead cap size and the track-name field's width.
    pub multitrack_playhead_cap: f32,
    pub multitrack_track_name_width: f32,
    /// Parametric EQ window: preset name field, gap before the gain fader, Close/Apply button
    /// size, gain-slider inset and band on/off switch size.
    pub eq_preset_name_width: f32,
    pub eq_gain_gap: f32,
    pub eq_button_width: f32,
    pub eq_button_height: f32,
    pub eq_gain_slider_inset: f32,
    pub eq_band_switch_width: f32,
    pub eq_band_switch_height: f32,
    /// Effects Rack preset name field and the marker name field's widths.
    pub rack_preset_name_width: f32,
    pub marker_name_width: f32,
}

/// The sizes as drawn with Large controls off.
pub const DEFAULT_METRICS: Metrics = Metrics {
    nav_height: 34.0,
    ruler_height: 22.0,
    freq_ruler_width: 54.0,
    amp_ruler_width: 60.0,
    handle_grab: 6.0,
    control_height: 18.0,
    text_small: 11.0,
    space_xs: 2.0,
    space_3: 3.0,
    space_s: 4.0,
    space_m: 8.0,
    space_l: 12.0,
    space_6: 6.0,
    space_10: 10.0,
    line_width: 1.0,
    text_9: 9.0,
    text_10: 10.0,
    text_12: 12.0,
    text_14: 14.0,
    text_large: 34.0,
    preferences_dialog_width: 760.0,
    preferences_list_width: 160.0,
    preferences_page_height: 460.0,
    preferences_ok_width: 64.0,
    preferences_field_width: 300.0,
    float_min_width: 160.0,
    float_min_height: 100.0,
    about_dialog_width: 640.0,
    about_dialog_height: 480.0,
    shortcuts_dialog_width: 420.0,
    shortcuts_dialog_height: 560.0,
    shortcut_editor_width: 460.0,
    shortcut_key_unit: 27.0,
    batch_dialog_width: 520.0,
    diagnostics_dialog_width: 420.0,
    diagnostics_anchor_offset_y: 40.0,
    stats_dialog_width: 420.0,
    amplitude_hud_width: 260.0,
    amplitude_hud_height: 90.0,
    amplitude_hud_inset: 8.0,
    text_field_tiny_width: 36.0,
    text_field_compact_width: 40.0,
    text_field_short_width: 48.0,
    text_field_small_width: 70.0,
    text_field_narrow_width: 80.0,
    text_field_mid_width: 90.0,
    text_field_name_width: 110.0,
    text_field_standard_width: 120.0,
    text_field_medium_width: 140.0,
    text_field_preset_width: 150.0,
    text_field_wide_width: 160.0,
    text_field_pattern_width: 180.0,
    progress_width: 120.0,
    time_input_width: 260.0,
    channel_chip_width: 34.0,
    channel_chip_height: 14.0,
    channel_button_width: 26.0,
    channel_button_height: 16.0,
    video_panel_width: 360.0,
    metadata_panel_width: 260.0,
    mixer_panel_height: 260.0,
    divider_corner_hit_size: 20.0,
    spectral_divider_height: 8.0,
    panel_menu_button_width: 26.0,
    panel_menu_button_height: 20.0,
    meter_panel_height: 54.0,
    mixer_meter_width: 12.0,
    mixer_meter_height: 120.0,
    finding_row_height: 28.0,
    multitrack_header_width: 246.0,
    multitrack_row_height: 96.0,
    multitrack_ruler_height: 22.0,
    multitrack_clip_tag_height: 14.0,
    workbench_left_width: 268.0,
    workbench_bottom_height: 92.0,
    workbench_selection_width: 290.0,
    workbench_transport_height: 32.0,
    workbench_timecode_size: 20.0,
    workbench_mt_nav_height: 28.0,
    text_8_5: 8.5,
    text_9_5: 9.5,
    text_10_5: 10.5,
    space_5: 5.0,
    space_14: 14.0,
    space_16: 16.0,
    mixer_fader_width: 42.0,
    mixer_fader_cap_width: 16.0,
    mixer_fader_cap_height: 22.0,
    mixer_meter_strip_width: 38.0,
    mixer_colour_bar_height: 5.0,
    mt_rack_power_size: 18.0,
    mt_rack_curve_width: 380.0,
    mt_rack_curve_height: 140.0,
    multitrack_playhead_cap: 9.0,
    multitrack_track_name_width: 105.0,
    eq_preset_name_width: 130.0,
    eq_gain_gap: 120.0,
    eq_button_width: 68.0,
    eq_button_height: 22.0,
    eq_gain_slider_inset: 18.0,
    eq_band_switch_width: 34.0,
    eq_band_switch_height: 20.0,
    rack_preset_name_width: 82.0,
    marker_name_width: 220.0,
};

/// The least size of a touch target with Large controls on (M4).
const TOUCH_TARGET: f32 = 44.0;

/// The sizes with Large controls on (`large`) or off: on, every control is at least 44 px high
/// and a handle grabs 22 px either side, a 44 px target.
pub fn metrics_for(large: bool) -> Metrics {
    if large { Metrics { control_height: TOUCH_TARGET, handle_grab: TOUCH_TARGET / 2.0, ..DEFAULT_METRICS } } else { DEFAULT_METRICS }
}

/// Whether Large controls is on. The app sets it from the setting.
#[cfg(not(test))]
static LARGE_SHOWING: AtomicBool = AtomicBool::new(false);

/// Turn Large controls on or off for everything that reads [`metrics`].
pub fn set_large(large: bool) {
    #[cfg(not(test))]
    LARGE_SHOWING.store(large, Ordering::Relaxed);
    #[cfg(test)]
    LARGE_SHOWING.with(|l| l.set(large));
}

/// The sizes in use now. Panels call this when they lay out or hit-test.
pub fn metrics() -> Metrics {
    #[cfg(not(test))]
    let large = LARGE_SHOWING.load(Ordering::Relaxed);
    #[cfg(test)]
    let large = LARGE_SHOWING.with(std::cell::Cell::get);
    metrics_for(large)
}

/// Maximum size of a single OS fallback font file we read into memory (64 MiB).
const MAX_FALLBACK_FONT_BYTES: u64 = 64 * 1024 * 1024;

/// Candidate groups of OS fallback fonts (M3.11): at most one existing readable font is loaded per
/// group (general Latin/Cyrillic/Greek first, then CJK), never bundled in the repository.
fn system_fallback_groups() -> Vec<Vec<PathBuf>> {
    #[cfg(target_os = "windows")]
    {
        let root = std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        let fonts = root.join("Fonts");
        vec![
            vec![fonts.join("segoeui.ttf"), fonts.join("arial.ttf")],
            vec![fonts.join("YuGothR.ttc"), fonts.join("YuGothM.ttc"), fonts.join("msyh.ttc"), fonts.join("malgun.ttf"), fonts.join("meiryo.ttc")],
        ]
    }
    #[cfg(target_os = "macos")]
    {
        vec![
            vec![PathBuf::from("/System/Library/Fonts/SFNS.ttf"), PathBuf::from("/System/Library/Fonts/Helvetica.ttc")],
            vec![
                PathBuf::from("/System/Library/Fonts/PingFang.ttc"),
                PathBuf::from("/System/Library/Fonts/Hiragino Sans GB.ttc"),
                PathBuf::from("/System/Library/Fonts/Supplemental/Arial Unicode.ttf"),
            ],
        ]
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        vec![
            vec![
                PathBuf::from("/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf"),
                PathBuf::from("/usr/share/fonts/noto/NotoSans-Regular.ttf"),
                PathBuf::from("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
                PathBuf::from("/usr/share/fonts/TTF/DejaVuSans.ttf"),
            ],
            vec![
                PathBuf::from("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc"),
                PathBuf::from("/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc"),
                PathBuf::from("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.otf"),
                PathBuf::from("/usr/share/fonts/truetype/wqy/wqy-microhei.ttc"),
            ],
        ]
    }
}

/// Read one font file from disk if it exists, is non-empty and fits within [`MAX_FALLBACK_FONT_BYTES`].
fn read_font_file(path: &Path) -> Option<Vec<u8>> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_FALLBACK_FONT_BYTES {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    if bytes.len() < 12 {
        return None;
    }
    // Check OpenType / TrueType / TTC header magic so malformed files are skipped cleanly.
    let magic = &bytes[..4];
    let valid = matches!(magic, b"\x00\x01\x00\x00" | b"OTTO" | b"true" | b"typ1" | b"ttcf");
    valid.then_some(bytes)
}

/// Build egui `FontDefinitions` keeping bundled default fonts first and appending each readable
/// fallback font from `candidates` to both `Proportional` and `Monospace` fallback chains.
pub fn build_font_definitions_with_fallbacks(candidates: &[PathBuf]) -> (egui::FontDefinitions, usize) {
    let mut defs = egui::FontDefinitions::default();
    let mut loaded = 0usize;
    for path in candidates {
        let Some(bytes) = read_font_file(path) else { continue };
        let key = format!("wavcraft_sys_fallback_{loaded}");
        defs.font_data.insert(key.clone(), Arc::new(egui::FontData::from_owned(bytes)));
        defs.families.entry(egui::FontFamily::Proportional).or_default().push(key.clone());
        defs.families.entry(egui::FontFamily::Monospace).or_default().push(key);
        loaded += 1;
    }
    (defs, loaded)
}

/// Load available system fallback fonts from `candidates` into `ctx` (keeping bundled fonts intact).
/// Returns how many fallback fonts were attached.
pub fn install_system_fallback_fonts_from(ctx: &egui::Context, candidates: &[PathBuf]) -> usize {
    let (defs, loaded) = build_font_definitions_with_fallbacks(candidates);
    if loaded > 0 {
        ctx.set_fonts(defs);
    }
    loaded
}

/// Load OS system fallback fonts lazily into egui's `FontDefinitions` at startup (M3.11) so CJK,
/// Cyrillic, Greek and accented filenames, markers and multilingual transcripts render legibly.
/// Missing or unreadable system font paths degrade cleanly with egui's bundled fonts intact.
pub fn install_system_fallback_fonts(ctx: &egui::Context) -> usize {
    let mut chosen = Vec::new();
    for group in system_fallback_groups() {
        if let Some(found) = group.into_iter().find(|p| p.is_file()) {
            chosen.push(found);
        }
    }
    let loaded = install_system_fallback_fonts_from(ctx, &chosen);
    if loaded > 0 {
        log::info!(target: "wavcraft", "loaded {loaded} system fallback font(s)");
    }
    loaded
}

/// A colour from user settings (track, marker, wave and ground colours) or computed channels.
pub fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// A colour from channel bytes, with alpha (not premultiplied).
pub fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

/// `c` with its alpha replaced by `a` (not premultiplied).
/// The ground of a time selection in the waveform, as in Audition: near white, with the waveform
/// drawn dark on it (a light canvas gets a blue-grey so the selection still shows).
pub fn selection_ground(dark_canvas: bool) -> Color32 {
    if dark_canvas { Color32::from_rgb(232, 236, 244) } else { Color32::from_rgb(200, 212, 232) }
}

/// A light veil over a selected time range where the content keeps its own colours (the spectral
/// display, multitrack clips).
pub fn selection_veil() -> Color32 {
    Color32::from_rgba_unmultiplied(255, 255, 255, 46)
}

/// The edge of a selected time range in the Multitrack Editor.
pub fn selection_edge() -> Color32 {
    Color32::from_rgba_unmultiplied(255, 255, 255, 90)
}

pub fn with_alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

/// Tests that switch the set showing hold this while they run: the switch is one flag for the whole
/// process and tests run on several threads.
#[cfg(test)]
pub(crate) static SET_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;

    /// The roles that must change between the dark and the light set. `white`, `black` and the
    /// fixed `CHANNEL` colours are not in this list: they are the same in both on purpose.
    fn themed(p: &Palette) -> Vec<(&'static str, Color32)> {
        vec![
            ("background", p.background),
            ("well", p.well),
            ("ruler", p.ruler),
            ("button_off", p.button_off),
            ("meter_track", p.meter_track),
            ("track_header", p.track_header),
            ("track_header_selected", p.track_header_selected),
            ("track_header_idle", p.track_header_idle),
            ("track_lane", p.track_lane),
            ("grid", p.grid),
            ("hairline", p.hairline),
            ("divider", p.divider),
            ("text", p.text),
            ("text_strong", p.text_strong),
            ("text_dim", p.text_dim),
            ("text_faint", p.text_faint),
            ("canvas_text", p.canvas_text),
            ("alert", p.alert),
            ("cursor", p.cursor),
            ("caution", p.caution),
            ("ok", p.ok),
            ("ok_dim", p.ok_dim),
            ("accent", p.accent),
            ("accent_fill", p.accent_fill),
            ("range_fill", p.range_fill),
            ("selection", p.selection),
            ("playhead", p.playhead),
            ("timecode", p.timecode),
            ("band_fill", p.band_fill),
            ("band_outline", p.band_outline),
            ("marker", p.marker),
            ("map_silence", p.map_silence),
            ("map_speech", p.map_speech),
            ("map_loud", p.map_loud),
        ]
    }

    #[test]
    fn every_themed_role_differs_between_dark_and_light() {
        for ((name, dark), (_, light)) in themed(&DARK).into_iter().zip(themed(&LIGHT)) {
            assert_ne!(dark, light, "role {name} is the same in both sets");
        }
    }

    #[test]
    fn metrics_have_the_default_values() {
        let m = metrics_for(false);
        assert_eq!(m.nav_height, 34.0);
        assert_eq!(m.ruler_height, 22.0);
        assert_eq!(m.handle_grab, 6.0);
        assert_eq!(m.space_m, 8.0);
        assert_eq!(m.space_3, 3.0);
        assert_eq!(m.space_6, 6.0);
        assert_eq!(m.space_10, 10.0);
        assert_eq!(m.line_width, 1.0);
        assert_eq!((m.text_9, m.text_10, m.text_12, m.text_14, m.text_large), (9.0, 10.0, 12.0, 14.0, 34.0));
        assert_eq!(m.preferences_dialog_width, 760.0);
        assert_eq!((m.float_min_width, m.float_min_height), (160.0, 100.0));
        assert_eq!((m.about_dialog_width, m.about_dialog_height), (640.0, 480.0));
        assert_eq!((m.shortcuts_dialog_width, m.shortcuts_dialog_height), (420.0, 560.0));
        assert_eq!((m.shortcut_editor_width, m.shortcut_key_unit), (460.0, 27.0));
        assert_eq!(
            (m.batch_dialog_width, m.diagnostics_dialog_width, m.diagnostics_anchor_offset_y, m.stats_dialog_width),
            (520.0, 420.0, 40.0, 420.0)
        );
        assert_eq!((m.amplitude_hud_width, m.amplitude_hud_height, m.amplitude_hud_inset), (260.0, 90.0, 8.0));
        assert_eq!(
            (m.text_field_tiny_width, m.text_field_compact_width, m.text_field_short_width, m.text_field_small_width),
            (36.0, 40.0, 48.0, 70.0)
        );
        assert_eq!(
            (m.text_field_narrow_width, m.text_field_mid_width, m.text_field_name_width, m.text_field_standard_width),
            (80.0, 90.0, 110.0, 120.0)
        );
        assert_eq!(
            (m.text_field_medium_width, m.text_field_preset_width, m.text_field_wide_width, m.text_field_pattern_width),
            (140.0, 150.0, 160.0, 180.0)
        );
        assert_eq!(m.progress_width, 120.0);
        assert_eq!(m.time_input_width, 260.0);
        assert_eq!((m.channel_chip_width, m.channel_chip_height), (34.0, 14.0));
        assert_eq!((m.channel_button_width, m.channel_button_height), (26.0, 16.0));
        assert_eq!(m.video_panel_width, 360.0);
        assert_eq!(m.metadata_panel_width, 260.0);
        assert_eq!(m.mixer_panel_height, 260.0);
        assert_eq!((m.divider_corner_hit_size, m.spectral_divider_height), (20.0, 8.0));
        assert_eq!((m.panel_menu_button_width, m.panel_menu_button_height), (26.0, 20.0));
        assert_eq!((m.meter_panel_height, m.mixer_meter_width, m.mixer_meter_height, m.finding_row_height), (54.0, 12.0, 120.0, 28.0));
        assert_eq!(
            (m.multitrack_header_width, m.multitrack_row_height, m.multitrack_ruler_height, m.multitrack_clip_tag_height),
            (246.0, 96.0, 22.0, 14.0)
        );
        let all = [
            m.nav_height,
            m.ruler_height,
            m.freq_ruler_width,
            m.amp_ruler_width,
            m.handle_grab,
            m.control_height,
            m.text_small,
            m.space_xs,
            m.space_3,
            m.space_s,
            m.space_m,
            m.space_l,
            m.space_6,
            m.space_10,
            m.line_width,
            m.text_9,
            m.text_10,
            m.text_12,
            m.text_14,
            m.text_large,
            m.preferences_dialog_width,
            m.preferences_list_width,
            m.preferences_page_height,
            m.preferences_ok_width,
            m.preferences_field_width,
            m.float_min_width,
            m.float_min_height,
            m.about_dialog_width,
            m.about_dialog_height,
            m.shortcuts_dialog_width,
            m.shortcuts_dialog_height,
            m.shortcut_editor_width,
            m.shortcut_key_unit,
            m.batch_dialog_width,
            m.diagnostics_dialog_width,
            m.diagnostics_anchor_offset_y,
            m.stats_dialog_width,
            m.amplitude_hud_width,
            m.amplitude_hud_height,
            m.amplitude_hud_inset,
            m.text_field_tiny_width,
            m.text_field_compact_width,
            m.text_field_short_width,
            m.text_field_small_width,
            m.text_field_narrow_width,
            m.text_field_mid_width,
            m.text_field_name_width,
            m.text_field_standard_width,
            m.text_field_medium_width,
            m.text_field_preset_width,
            m.text_field_wide_width,
            m.text_field_pattern_width,
            m.progress_width,
            m.time_input_width,
            m.channel_chip_width,
            m.channel_chip_height,
            m.channel_button_width,
            m.channel_button_height,
            m.video_panel_width,
            m.metadata_panel_width,
            m.mixer_panel_height,
            m.divider_corner_hit_size,
            m.spectral_divider_height,
            m.panel_menu_button_width,
            m.panel_menu_button_height,
            m.meter_panel_height,
            m.mixer_meter_width,
            m.mixer_meter_height,
            m.finding_row_height,
            m.multitrack_header_width,
            m.multitrack_row_height,
            m.multitrack_ruler_height,
            m.multitrack_clip_tag_height,
            m.text_8_5,
            m.text_9_5,
            m.text_10_5,
            m.space_5,
            m.space_14,
            m.space_16,
            m.mixer_fader_width,
            m.mixer_fader_cap_width,
            m.mixer_fader_cap_height,
            m.mixer_meter_strip_width,
            m.mixer_colour_bar_height,
            m.mt_rack_power_size,
            m.mt_rack_curve_width,
            m.mt_rack_curve_height,
            m.multitrack_playhead_cap,
            m.multitrack_track_name_width,
            m.eq_preset_name_width,
            m.eq_gain_gap,
            m.eq_button_width,
            m.eq_button_height,
            m.eq_gain_slider_inset,
            m.eq_band_switch_width,
            m.eq_band_switch_height,
            m.rack_preset_name_width,
            m.marker_name_width,
        ];
        assert!(all.iter().all(|v| *v > 0.0), "every size is above 0: {all:?}");
        let _guard = SET_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        set_large(false);
        assert_eq!(metrics(), m, "metrics() gives the defaults with Large controls off");
    }

    #[test]
    fn large_controls_are_at_least_44_px() {
        let large = metrics_for(true);
        assert_eq!(large.control_height, 44.0);
        assert_eq!(large.handle_grab, 22.0, "22 px each side: a 44 px target");
        let normal = metrics_for(false);
        assert_eq!(normal, DEFAULT_METRICS);
        assert_eq!((normal.control_height, normal.handle_grab), (18.0, 6.0));
        let _guard = SET_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        set_large(true);
        assert_eq!(metrics(), large);
        set_large(false);
        assert_eq!(metrics(), normal);
    }

    #[test]
    fn switching_the_set_changes_what_panels_read() {
        let _guard = SET_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        set_dark(true);
        assert_eq!(pal(), &DARK);
        assert_ne!(pal().background, LIGHT.background);
        set_dark(false);
        assert_eq!(pal(), &LIGHT);
        assert_ne!(pal().text, DARK.text);
        set_theme(ThemeSet::Charcoal);
        assert_eq!(pal(), &CHARCOAL);
        assert!(active_set().is_dark_chrome());
        assert_ne!(CHARCOAL.background, DARK.background);
        set_theme(ThemeSet::Classic);
        assert_eq!(pal(), &CLASSIC);
        assert!(!active_set().is_dark_chrome());
        assert_eq!(CLASSIC.background, Color32::BLACK);
        assert_ne!(CLASSIC.ruler, DARK.ruler);
        assert_ne!(CLASSIC.canvas_text, CLASSIC.background);
        let classic_v = visuals_for(ThemeSet::Classic);
        assert_eq!(classic_v.window_corner_radius, CornerRadius::ZERO);
        let charcoal_v = visuals_for(ThemeSet::Charcoal);
        assert_ne!(charcoal_v.panel_fill, egui::Visuals::dark().panel_fill);
        set_green_accent(true);
        set_theme(ThemeSet::Charcoal);
        assert_eq!(pal(), &CHARCOAL_GREEN);
        let green_v = visuals_for(ThemeSet::Charcoal);
        assert!(green_v.selection.bg_fill.g() > green_v.selection.bg_fill.b(), "green accent uses green selection fill");
        set_green_accent(false);
        set_dark(true);
    }

    /// Sources of the UI, read from disk. Test modules and `*_tests.rs` files are not UI code.
    fn ui_sources() -> Vec<(String, String)> {
        let mut pending = vec![std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src")];
        let mut out = Vec::new();
        while let Some(dir) = pending.pop() {
            for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().into_owned();
                if path.is_dir() {
                    pending.push(path);
                } else if path.extension().is_some_and(|e| e == "rs") && name != "theme.rs" && !name.ends_with("_tests.rs") {
                    out.push((name, std::fs::read_to_string(&path).unwrap_or_default()));
                }
            }
        }
        out
    }

    /// Each line of `src` (outside test modules and comments) that names a colour value:
    /// a `Color32` constructor such as `from_rgb`, or a named colour such as `WHITE`.
    fn inline_colours(src: &str) -> Vec<(usize, String)> {
        let mut found = Vec::new();
        let mut skipping_test_mod: Option<i32> = None;
        let mut pending_cfg_test = false;
        for (i, line) in src.lines().enumerate() {
            let t = line.trim_start();
            if let Some(depth) = skipping_test_mod.as_mut() {
                *depth += line.matches('{').count() as i32 - line.matches('}').count() as i32;
                if *depth <= 0 {
                    skipping_test_mod = None;
                }
                continue;
            }
            if t.starts_with("#[cfg(test)]") {
                pending_cfg_test = true;
                continue;
            }
            if pending_cfg_test && (t.starts_with("mod ") || t.starts_with("pub mod ")) && line.contains('{') {
                let depth = line.matches('{').count() as i32 - line.matches('}').count() as i32;
                if depth > 0 {
                    skipping_test_mod = Some(depth);
                }
                pending_cfg_test = false;
                continue;
            }
            pending_cfg_test = false;
            if t.starts_with("//") {
                continue;
            }
            let mut rest = line;
            while let Some(at) = rest.find("Color32::") {
                let after = &rest[at + "Color32::".len()..];
                let named = after.chars().next().is_some_and(|c| c.is_ascii_uppercase());
                if after.starts_with("from_") || named {
                    found.push((i + 1, line.trim().to_string()));
                    break;
                }
                rest = after;
            }
        }
        found
    }

    #[test]
    fn scanner_flags_inline_colour_values() {
        assert_eq!(inline_colours("let c = egui::Color32::from_rgb(1, 2, 3);").len(), 1);
        assert_eq!(inline_colours("ui.colored_label(Color32::LIGHT_RED, t);").len(), 1);
        assert_eq!(inline_colours("p.rect_filled(r, 0.0, Color32::from_gray(24));").len(), 1);
        assert!(inline_colours("let c = theme::pal().alert;").is_empty());
        assert!(inline_colours("let c = theme::rgb(1, 2, 3);").is_empty());
        assert!(inline_colours("// Color32::from_rgb(1, 2, 3) in a comment").is_empty());
        assert!(inline_colours("fn f(c: Color32) -> Color32 { c }").is_empty());
        assert!(inline_colours("#[cfg(test)]\nmod tests {\n    fn t() { Color32::from_rgb(1, 2, 3); }\n}\n").is_empty());
    }

    /// The argument text of a call whose `(` is at byte `open` in `line`: from after the `(` up to
    /// its matching `)`, or the rest of the line if the `)` is missing.
    fn call_args(line: &str, open: usize) -> &str {
        let rest = &line[open + 1..];
        let mut depth = 0i32;
        for (k, c) in rest.char_indices() {
            match c {
                '(' => depth += 1,
                ')' if depth == 0 => return &rest[..k],
                ')' => depth -= 1,
                _ => {}
            }
        }
        rest
    }

    /// True if `args` holds a non-zero float literal: digits, `.`, digits, with an optional `f32`
    /// suffix (which does not change the result). The first digit must not follow a letter,
    /// digit or `_`, so `x1.5` is not a literal. `0.0` and `0.00` are zero.
    fn has_nonzero_float(args: &str) -> bool {
        let b = args.as_bytes();
        let mut i = 0;
        while i < b.len() {
            let starts_token = b[i].is_ascii_digit() && (i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_'));
            if !starts_token {
                i += 1;
                continue;
            }
            let int_start = i;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            let int_end = i;
            if i < b.len() && b[i] == b'.' {
                let frac_start = i + 1;
                let mut j = frac_start;
                while j < b.len() && b[j].is_ascii_digit() {
                    j += 1;
                }
                if j > frac_start && b[int_start..int_end].iter().chain(&b[frac_start..j]).any(|&d| d != b'0') {
                    return true;
                }
                i = j;
            }
        }
        false
    }

    /// Each line of `src` (outside test modules and comments) that puts a non-zero float literal
    /// in a size or spacing call: `add_space`, `vec2`, `min_size`, `default_size`, `default_width`,
    /// `desired_width`, `FontId::` or `.size(`. `moved_files_have_no_inline_sizes` runs it on UI
    /// files moved onto metrics (starting with `app.rs` in M3.4).
    fn inline_sizes(src: &str) -> Vec<(usize, String)> {
        const SIZE_CALLS: [&str; 8] = ["add_space(", "vec2(", "min_size(", "default_size(", "default_width(", "desired_width(", "FontId::", ".size("];
        let mut found = Vec::new();
        let mut skipping_test_mod: Option<i32> = None;
        let mut pending_cfg_test = false;
        for (i, line) in src.lines().enumerate() {
            let t = line.trim_start();
            if let Some(depth) = skipping_test_mod.as_mut() {
                *depth += line.matches('{').count() as i32 - line.matches('}').count() as i32;
                if *depth <= 0 {
                    skipping_test_mod = None;
                }
                continue;
            }
            if t.starts_with("#[cfg(test)]") {
                pending_cfg_test = true;
                continue;
            }
            if pending_cfg_test && (t.starts_with("mod ") || t.starts_with("pub mod ")) && line.contains('{') {
                let depth = line.matches('{').count() as i32 - line.matches('}').count() as i32;
                if depth > 0 {
                    skipping_test_mod = Some(depth);
                }
                pending_cfg_test = false;
                continue;
            }
            pending_cfg_test = false;
            if t.starts_with("//") {
                continue;
            }
            let flagged = SIZE_CALLS.iter().any(|pat| {
                let mut from = 0;
                while let Some(at) = line.get(from..).and_then(|rest| rest.find(pat)) {
                    let start = from + at;
                    let open = line.get(start..).and_then(|rest| rest.find('(')).map(|o| start + o);
                    if open.is_some_and(|o| has_nonzero_float(call_args(line, o))) {
                        return true;
                    }
                    from = start + pat.len();
                }
                false
            });
            if flagged {
                found.push((i + 1, line.trim().to_string()));
            }
        }
        found
    }

    #[test]
    fn scanner_flags_inline_sizes() {
        assert_eq!(inline_sizes("ui.add_space(6.0);").len(), 1);
        assert_eq!(inline_sizes("let s = egui::vec2(640.0, 480.0);").len(), 1);
        assert!(inline_sizes("ui.add_space(theme::metrics().space_s);").is_empty());
        assert!(inline_sizes("let s = vec2(0.0, 0.0);").is_empty());
        assert_eq!(inline_sizes("let f = FontId::proportional(13.0);").len(), 1);
        assert_eq!(inline_sizes("ui.set_min_size(vec2(0.0, 18.0));").len(), 1);
        assert!(inline_sizes("// ui.add_space(6.0) in a comment").is_empty());
        assert!(inline_sizes("#[cfg(test)]\nmod tests {\n    fn t() { ui.add_space(6.0); }\n}\n").is_empty());
        assert_eq!(inline_sizes("a\nui.add_space(6.0);\n"), vec![(2, "ui.add_space(6.0);".to_string())]);
        assert!(inline_sizes("let x = ui.add_space(x1.5);").is_empty());
        assert_eq!(inline_sizes("ui.add_space(6.0f32);").len(), 1);
    }

    #[test]
    fn no_inline_sizes_in_ui_sources() {
        let sources = ui_sources();
        assert!(!sources.is_empty(), "the UI sources were not found");
        let mut bad = Vec::new();
        for (file, src) in &sources {
            for (line, text) in inline_sizes(src) {
                bad.push(format!("{file}:{line}: {text}"));
            }
        }
        assert!(bad.is_empty(), "inline size values in the UI (use theme::metrics()):\n{}", bad.join("\n"));
    }

    #[test]
    fn fallback_fonts_degrade_cleanly_and_cover_non_ascii_when_supplied() {
        let default_defs = egui::FontDefinitions::default();
        let (defs_missing, count_missing) = build_font_definitions_with_fallbacks(&[PathBuf::from("/nonexistent/wavcraft_missing_font.ttf")]);
        assert_eq!(count_missing, 0, "missing paths load nothing");
        assert_eq!(defs_missing.font_data.len(), default_defs.font_data.len(), "bundled fonts remain intact");

        let ctx = egui::Context::default();
        assert_eq!(install_system_fallback_fonts_from(&ctx, &[PathBuf::from("/nonexistent/wavcraft_missing_font.ttf")]), 0);

        let loaded = install_system_fallback_fonts(&ctx);
        let font = egui::FontId::proportional(14.0);
        let mut sample_width = 0.0f32;
        let mut cjk_glyph_present = false;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let sample = "Caf\u{00e9} \u{65e5}\u{672c}\u{8a9e}";
            let galley = ui.fonts_mut(|f| f.layout_no_wrap(sample.to_string(), font.clone(), Color32::WHITE));
            sample_width = galley.size().x;
            cjk_glyph_present = ui.fonts_mut(|f| f.has_glyphs(&font, sample));
        });
        output.textures_delta.clear();
        assert!(sample_width > 0.0, "text renders without panic whether or not system fonts are present");
        let has_cjk_on_host =
            system_fallback_groups().into_iter().nth(1).is_some_and(|group| group.into_iter().any(|p| read_font_file(&p).is_some()));
        if has_cjk_on_host {
            assert!(loaded > 0, "at least one fallback font loads when system fonts exist");
            assert!(cjk_glyph_present, "CJK glyph coverage is available when a CJK fallback font is supplied");
        }
    }

    #[test]
    fn no_inline_colour_values_in_ui_sources() {
        let sources = ui_sources();
        assert!(!sources.is_empty(), "the UI sources were not found");
        let mut bad = Vec::new();
        for (file, src) in &sources {
            for (line, text) in inline_colours(src) {
                bad.push(format!("{file}:{line}: {text}"));
            }
        }
        assert!(bad.is_empty(), "inline colour values in the UI (use theme::pal() or theme::rgb):\n{}", bad.join("\n"));
    }
}
