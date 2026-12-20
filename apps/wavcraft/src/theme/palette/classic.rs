use egui::Color32;

use super::Palette;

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
