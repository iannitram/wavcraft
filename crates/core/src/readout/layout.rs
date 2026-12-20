use crate::spectrogram::SpectrogramParams;

/// The editor's geometry: the ruler on top, then the waveform lanes (if shown) over the spectral
/// lanes (if shown). Layered waveforms share one lane; spectral lanes stay per channel.
/// Must match how the app paints (`lane()` there splits an area evenly between channels; the spectral picture is inset one pixel top and bottom, the
/// waveform keeps two pixels of margin above and below full scale).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EditorLayout {
    pub width: f32,
    pub height: f32,
    pub ruler_height: f32,
    pub show_waveform: bool,
    pub show_spectrum: bool,
    pub channels: usize,
    /// Fraction of the body occupied by the waveform when both displays are shown.
    pub split_fraction: f32,
    /// All waveform channels share a lane (spectral channels remain stacked).
    pub layered: bool,
    /// The painter multiplies samples by this vertical zoom.
    pub amp_zoom: f32,
}

/// Pixels between a waveform lane's edge and full scale.
const WAVE_MARGIN: f32 = 2.0;
/// Pixels between a spectral lane's edge and its picture.
const SPECTRUM_INSET: f32 = 1.0;

/// Which part of the editor a pixel is in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pane {
    Outside,
    Ruler,
    /// A waveform lane: `amplitude` is the level at the pointer's height, clamped to ±1 / zoom.
    Wave {
        /// No single channel when the waveform is Layered.
        channel: Option<usize>,
        amplitude: f32,
    },
    /// A spectral lane: `hz` is the frequency at the pointer's height.
    Spectrum {
        channel: usize,
        hz: f32,
    },
}

impl EditorLayout {
    /// The part of the editor at pixel (`x`, `y`) and what the height means there. A spectral
    /// lane's frequency needs the sample rate and the display's parameters.
    pub fn locate(&self, x: f32, y: f32, params: &SpectrogramParams, sample_rate: u32) -> Pane {
        if !(x.is_finite() && y.is_finite()) || x < 0.0 || y < 0.0 || x >= self.width || y >= self.height {
            return Pane::Outside;
        }
        if y < self.ruler_height {
            return Pane::Ruler;
        }
        let body_top = self.ruler_height;
        let body_h = self.height - body_top;
        let split = if self.split_fraction.is_finite() { self.split_fraction.clamp(0.0, 1.0) } else { 0.5 };
        let wave_h = body_h * split;
        let (wave, spectrum) = match (self.show_waveform, self.show_spectrum) {
            (true, true) => (Some((body_top, wave_h)), Some((body_top + wave_h, body_h - wave_h))),
            (true, false) => (Some((body_top, body_h)), None),
            (false, true) => (None, Some((body_top, body_h))),
            (false, false) => (None, None),
        };
        let channels = self.channels.max(1);
        let layered = self.layered && channels > 1;
        let in_area = |area: Option<(f32, f32)>, lanes: usize| -> Option<(usize, f32, f32)> {
            let (top, h) = area?;
            if h <= 0.0 || y < top || y >= top + h {
                return None;
            }
            let lane_h = h / lanes as f32;
            let channel = (((y - top) / lane_h) as usize).min(lanes - 1);
            Some((channel, y - top - lane_h * channel as f32, lane_h))
        };
        if let Some((channel, ly, lane_h)) = in_area(wave, if layered { 1 } else { channels }) {
            let half = lane_h * 0.5 - WAVE_MARGIN;
            let zoom = if self.amp_zoom.is_finite() && self.amp_zoom > 0.0 { self.amp_zoom } else { 1.0 };
            let amplitude = if half != 0.0 { ((lane_h * 0.5 - ly) / half).clamp(-1.0, 1.0) / zoom } else { 0.0 };
            return Pane::Wave { channel: (!layered).then_some(channel), amplitude };
        }
        if let Some((channel, ly, lane_h)) = in_area(spectrum, channels) {
            let picture_h = (lane_h - 2.0 * SPECTRUM_INSET).max(1.0);
            let t = 1.0 - ((ly - SPECTRUM_INSET) / picture_h).clamp(0.0, 1.0);
            return Pane::Spectrum { channel, hz: params.hz_at(t, sample_rate) };
        }
        Pane::Outside
    }
}

impl SpectrogramParams {
    /// The frequency a fraction `t` of the way up the picture (0 bottom, 1 top).
    pub fn hz_at(&self, t: f32, sample_rate: u32) -> f32 {
        let t = if t.is_finite() { t.clamp(0.0, 1.0) } else { 0.0 };
        crate::freq_axis::FreqAxis::from_params(self).clamped(sample_rate).hz_at_fraction(t)
    }
}
