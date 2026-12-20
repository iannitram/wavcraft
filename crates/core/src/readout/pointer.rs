use crate::spectrogram::SpectrogramParams;
use crate::view::{Viewport, format_time};

use super::format::{dbfs_text, hz_text};
use super::layout::{EditorLayout, Pane};

/// What the pointer is over, in numbers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Readout {
    /// The frame under the pointer, rounded and kept inside the file (the same rounding the
    /// editor uses for a click).
    pub frame: usize,
    pub pane: Pane,
}

impl Readout {
    /// The channel the pointer is over, when it is over a lane.
    pub fn channel(&self) -> Option<usize> {
        match self.pane {
            Pane::Wave { channel, .. } => channel,
            Pane::Spectrum { channel, .. } => Some(channel),
            _ => None,
        }
    }

    /// The readout for pixel (`x`, `y`); `None` outside the editor.
    pub fn at(
        layout: &EditorLayout,
        view: &Viewport,
        params: &SpectrogramParams,
        sample_rate: u32,
        total_frames: usize,
        x: f32,
        y: f32,
    ) -> Option<Readout> {
        let pane = layout.locate(x, y, params, sample_rate);
        if pane == Pane::Outside {
            return None;
        }
        let frame = view.frame_at(x).clamp(0.0, total_frames as f64).round() as usize;
        Some(Readout { frame, pane })
    }

    /// The line for the status bar. `sample` is the stored sample at `frame` in the channel
    /// (the app reads it from the document), shown beside the level at the pointer's height.
    pub fn text(&self, sample_rate: u32, sample: Option<f32>) -> String {
        let mut s = format_time(self.frame, sample_rate);
        match self.pane {
            Pane::Wave { channel, amplitude } => {
                let channel = channel.map_or_else(|| "all channels".to_string(), |ch| format!("ch {}", ch + 1));
                s += &format!("  {channel}  {amplitude:+.4} ({})", dbfs_text(amplitude));
                if let Some(v) = sample {
                    s += &format!("  sample {v:+.6}");
                }
            }
            Pane::Spectrum { channel, hz } => {
                s += &format!("  ch {}  {}", channel + 1, hz_text(hz));
            }
            _ => {}
        }
        s
    }
}
