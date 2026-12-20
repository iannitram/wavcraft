//! Resampler quality presets and their Kaiser-windowed sinc design parameters.

/// How much work the interpolator does per output frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Quality {
    /// 16 taps, cut-off at 90 % of the lower Nyquist: for slow machines.
    Fast,
    /// 64 taps, cut-off at 95 % of the lower Nyquist.
    #[default]
    High,
}

impl Quality {
    /// The word used in the settings file and on the control channel.
    pub fn as_str(self) -> &'static str {
        match self {
            Quality::Fast => "fast",
            Quality::High => "high",
        }
    }

    /// `fast` or `high` (any case), else `None`.
    pub fn parse(s: &str) -> Option<Quality> {
        match s.trim().to_ascii_lowercase().as_str() {
            "fast" => Some(Quality::Fast),
            "high" => Some(Quality::High),
            _ => None,
        }
    }

    /// (taps each side at unity ratio, Kaiser beta, cut-off as a fraction of Nyquist, table steps per frame)
    pub(super) fn design(self) -> (f64, f64, f64, usize) {
        match self {
            Quality::Fast => (8.0, 5.0, 0.90, 128),
            Quality::High => (32.0, 9.0, 0.95, 1024),
        }
    }
}
