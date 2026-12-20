//! Snapshot of a single channel strip's settings.

/// One strip's settings as the control channel and the tests see them.
#[derive(Debug, Clone, PartialEq)]
pub struct StripState {
    pub name: String,
    pub volume_db: f32,
    pub pan: f32,
    pub mute: bool,
    pub solo: bool,
    /// Not silenced by a mute, or by another track's solo.
    pub audible: bool,
    /// Peak of the strip's loudest channel, dB (floor at `-144`).
    pub peak_db: f32,
}
