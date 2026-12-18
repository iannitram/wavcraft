//! Block metering and per-strip state snapshots for `MixerModel`.

use soundcraft_mix::MixEngine;
use soundcraft_model::{Session, TrackId};

use super::super::strip::{StripState, audible, gain_to_db, master_id};
use super::{BLOCK, MixerModel};

/// Where the control channel measures (a steady stretch of the tones).
const MEASURE_AT: i64 = 9_600;

impl MixerModel {
    /// Render the next block of the session and read the meters (the panel calls this each frame).
    pub fn step(&mut self, s: &Session) {
        let end = s.content_end();
        if self.pos + BLOCK as i64 >= end {
            self.pos = 0;
        }
        let at = self.pos;
        self.pos += BLOCK as i64;
        self.render_at(s, at);
    }

    /// A steady reading for the control channel: two blocks from a fixed place.
    pub fn measure(&mut self, s: &Session) {
        self.render_at(s, MEASURE_AT);
        self.render_at(s, MEASURE_AT + BLOCK as i64);
    }

    fn render_at(&mut self, s: &Session, at: i64) {
        let rate = s.sample_rate.hz();
        if rate != self.engine_rate {
            self.engine = MixEngine::new(rate as f32, BLOCK);
            self.engine_rate = rate;
        }
        let mut out = vec![vec![0.0f32; BLOCK]; 2];
        self.engine.pan_law = self.pan_law;
        self.engine.render(s, at, BLOCK, &mut out);
        // Only tracks still in the session keep a reading.
        self.peaks = self
            .engine
            .meters
            .iter()
            .filter(|(id, _)| s.track(**id).is_some())
            .map(|(id, m)| (*id, m.peaks.iter().copied().fold(0.0, f32::max)))
            .collect();
        self.master = master_id(s);
        self.master_peak = self.engine.main_meter.peaks.iter().copied().fold(0.0, f32::max);
    }

    /// Peak dB of a strip at the last reading (the master's is the main mix).
    pub fn peak_db(&self, id: TrackId) -> f32 {
        let lin = if Some(id) == self.master { self.master_peak } else { self.peaks.get(&id).copied().unwrap_or(0.0) };
        gain_to_db(lin)
    }

    pub fn strip(&self, s: &Session, id: TrackId) -> Option<StripState> {
        let t = s.track(id)?;
        let pan = t.mixer.pan.first().copied().unwrap_or(0.0);
        Some(StripState {
            name: t.name.clone(),
            volume_db: t.mixer.volume_db,
            pan,
            mute: t.mixer.mute,
            solo: t.mixer.solo,
            audible: audible(s, id),
            peak_db: self.peak_db(id),
        })
    }
}
