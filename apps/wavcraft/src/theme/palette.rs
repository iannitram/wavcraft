use egui::Color32;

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

/// The four channel colours of the frequency display (same across all sets).
pub const CHANNEL: [Color32; 4] =
    [Color32::from_rgb(64, 200, 140), Color32::from_rgb(90, 160, 235), Color32::from_rgb(235, 190, 80), Color32::from_rgb(220, 110, 200)];

/// A colour from user settings (track, marker, wave and ground colours) or computed channels.
pub fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// A colour from channel bytes, with alpha (not premultiplied).
pub fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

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

/// `c` with its alpha replaced by `a` (not premultiplied).
pub fn with_alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}
