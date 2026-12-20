//! The metering `MixerModel` and its `MIXER` control-channel verbs.

mod control;
mod meter;

use std::collections::HashMap;

use soundcraft_dsp::pan::PanLaw;
use soundcraft_mix::MixEngine;
use soundcraft_model::TrackId;

/// Frames rendered for one meter reading.
const BLOCK: usize = 1024;

/// The mix engine that meters a session and the last readings. It holds no session.
pub struct MixerModel {
    engine: MixEngine,
    engine_rate: u32,
    pos: i64,
    peaks: HashMap<TrackId, f32>,
    master_peak: f32,
    master: Option<TrackId>,
    pub pan_law: PanLaw,
}

impl Default for MixerModel {
    fn default() -> Self {
        MixerModel::new()
    }
}

impl MixerModel {
    pub fn new() -> MixerModel {
        MixerModel {
            engine: MixEngine::new(48_000.0, BLOCK),
            engine_rate: 48_000,
            pos: 0,
            peaks: HashMap::new(),
            master_peak: 0.0,
            master: None,
            pan_law: PanLaw::Minus3,
        }
    }
}
