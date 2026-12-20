/// Vertical zoom of the waveform: 1 shows the full range, 8 shows one eighth of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AmpZoom(f32);

impl AmpZoom {
    pub const MIN: f32 = 1.0;
    pub const MAX: f32 = 1024.0;

    pub fn full() -> AmpZoom {
        AmpZoom(1.0)
    }

    pub fn get(self) -> f32 {
        self.0
    }

    /// Zoom by `factor` (above 1 zooms in), stopping at the limits; bad numbers change nothing.
    pub fn by(&mut self, factor: f32) {
        if factor.is_finite() && factor > 0.0 {
            self.0 = (self.0 * factor).clamp(Self::MIN, Self::MAX);
        }
    }
}

impl Default for AmpZoom {
    fn default() -> Self {
        AmpZoom::full()
    }
}
