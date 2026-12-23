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
    /// Text on an `ok` fill: a lit power button or LED.
    pub on_ok: Color32,
    /// The outline of check boxes, radio buttons, text fields and buttons at rest: at least 3:1
    /// against the dialog behind it.
    pub control_edge: Color32,
    /// The ground of a chosen control (a picked radio tab, a selected row, selected text).
    pub selected_fill: Color32,
    /// Text and marks on `selected_fill`, and the outline of a focused field.
    pub selected_text: Color32,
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
