//! SMPTE frame rate definitions and rate properties.

/// A SMPTE frame rate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmpteRate {
    Fps24,
    Fps25,
    Fps2997Df,
    Fps2997Ndf,
    Fps30,
    Fps5994,
    /// A user-set whole rate, [`CUSTOM_MIN_FPS`] to [`CUSTOM_MAX_FPS`] (A102); non-drop.
    Custom(u16),
    /// Compact Disc: 75 frames (sectors) a second, written `mm:ss:ff` with minutes past 59 kept (A103).
    Cd75,
}

/// The lowest user-set frame rate.
pub const CUSTOM_MIN_FPS: u16 = 2;
/// The highest user-set frame rate.
pub const CUSTOM_MAX_FPS: u16 = 1000;
/// The custom rate before a person sets one.
pub const CUSTOM_DEFAULT_FPS: u16 = 48;

impl SmpteRate {
    pub const ALL: [SmpteRate; 6] =
        [SmpteRate::Fps24, SmpteRate::Fps25, SmpteRate::Fps2997Df, SmpteRate::Fps2997Ndf, SmpteRate::Fps30, SmpteRate::Fps5994];

    /// A custom rate, or `None` outside 2 to 1000.
    pub fn custom(fps: u32) -> Option<SmpteRate> {
        u16::try_from(fps).ok().filter(|f| (CUSTOM_MIN_FPS..=CUSTOM_MAX_FPS).contains(f)).map(SmpteRate::Custom)
    }

    /// Frames counted to a labelled second.
    pub fn nominal(self) -> u64 {
        match self {
            SmpteRate::Custom(n) => u64::from(n.clamp(CUSTOM_MIN_FPS, CUSTOM_MAX_FPS)),
            SmpteRate::Cd75 => 75,
            SmpteRate::Fps24 => 24,
            SmpteRate::Fps25 => 25,
            SmpteRate::Fps2997Df | SmpteRate::Fps2997Ndf | SmpteRate::Fps30 => 30,
            SmpteRate::Fps5994 => 60,
        }
    }

    /// The true rate as (numerator, denominator) frames per second.
    pub fn ratio(self) -> (u64, u64) {
        match self {
            SmpteRate::Custom(_) | SmpteRate::Cd75 => (self.nominal(), 1),
            SmpteRate::Fps24 => (24, 1),
            SmpteRate::Fps25 => (25, 1),
            SmpteRate::Fps2997Df | SmpteRate::Fps2997Ndf => (30_000, 1001),
            SmpteRate::Fps30 => (30, 1),
            SmpteRate::Fps5994 => (60_000, 1001),
        }
    }

    pub fn is_drop(self) -> bool {
        self == SmpteRate::Fps2997Df
    }

    /// Seconds in one timecode frame.
    pub fn frame_seconds(self) -> f64 {
        let (n, d) = self.ratio();
        d as f64 / n as f64
    }
}
