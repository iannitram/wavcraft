//! Metronome settings, pre-rendered click buffers and stereo downmix tables.

/// The metronome's settings as the app keeps them (roadmap C201).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Metronome {
    pub on: bool,
    /// 0 to 1.
    pub volume: f32,
    /// Bars of clicks before playback starts.
    pub count_in_bars: u32,
}

impl Default for Metronome {
    fn default() -> Metronome {
        Metronome { on: false, volume: 0.5, count_in_bars: 0 }
    }
}

/// The click sounds at the output's rate, made when the stream opens so the callback allocates nothing.
pub(in crate::player) struct ClickSounds {
    pub(in crate::player) accent: Vec<f32>,
    pub(in crate::player) normal: Vec<f32>,
}

/// The stereo fold-down of the playing file (A134), a fixed table so the callback never
/// allocates. `gains[c]` is file channel `c`'s `[left, right]` gain; see `core::channels`.
#[derive(Clone, Copy)]
pub(in crate::player) struct Downmix {
    pub(in crate::player) gains: [[f32; 2]; wavcraft_core::channels::MAX_CHANNELS],
}

impl Downmix {
    pub(in crate::player) fn for_file(mask: Option<u32>, channels: usize) -> Downmix {
        let mut gains = [[0.0; 2]; wavcraft_core::channels::MAX_CHANNELS];
        for (slot, g) in gains.iter_mut().zip(wavcraft_core::channels::stereo_downmix(mask, channels)) {
            *slot = g;
        }
        Downmix { gains }
    }
}
