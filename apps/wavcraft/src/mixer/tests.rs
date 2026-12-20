//! Shared rig and helpers for the mixer model and strip tests.

mod fader_pan;
mod routing_control;

pub(super) use soundcraft_audio_io::AudioBuffer;
pub(super) use soundcraft_dsp::pan::{PanLaw, gains};
pub(super) use soundcraft_model::time::Range;
pub(super) use soundcraft_model::{TrackId, fader_db_to_pos};
pub(super) use wavcraft_core::multitrack::Multitrack;
pub(super) use wavcraft_core::multitrack::soundcraft_model::BitDepthSetting;

pub(super) use super::model::MixerModel;
pub(super) use super::strip::{SetCmd, StripState, audible, db_text, fader_pos, gain_to_db, parse_set, set, set_fader_pos, track_ids};

pub(super) const RATE: u32 = 48_000;

/// The mixer over a real multitrack session of `n` mono tracks, a sine each (0.5 amplitude,
/// different pitches), with the old method names so the tests read the same.
pub(super) struct Rig {
    pub(super) m: MixerModel,
    pub(super) mt: Multitrack,
}

/// Generate a 4-second mono sine buffer at `hz` with 0.5 amplitude.
pub(super) fn tone(hz: f32) -> AudioBuffer {
    let frames = RATE as usize * 4;
    let t: Vec<f32> = (0..frames).map(|k| 0.5 * (std::f32::consts::TAU * hz * k as f32 / RATE as f32).sin()).collect();
    AudioBuffer { sample_rate: RATE, channels: vec![t] }
}

/// Build a test `Rig` with `n` mono tone tracks.
pub(super) fn rig(n: usize) -> Rig {
    let mut mt = Multitrack::new("Mix", RATE, BitDepthSetting::Int24).unwrap();
    for i in 0..n {
        let t = mt.add_track(None, 1).unwrap();
        mt.add_clip_buffer(t, "tone", "tone.wav", tone(220.0 * 2f32.powf(i as f32 / 2.0)), 0.0).unwrap();
    }
    Rig { m: MixerModel::new(), mt }
}

impl Rig {
    /// Return the session's track IDs in order.
    pub(super) fn track_ids(&self) -> Vec<TrackId> {
        track_ids(&self.mt.session)
    }

    /// Apply a strip control command to `id`.
    pub(super) fn set(&mut self, id: TrackId, c: SetCmd) -> Result<(), String> {
        set(&mut self.mt.session, id, c)
    }

    /// Read the current strip state for `id`.
    pub(super) fn strip(&self, id: TrackId) -> Option<StripState> {
        self.m.strip(&self.mt.session, id)
    }

    /// Read the normalized fader position for `id`.
    pub(super) fn fader_pos(&self, id: TrackId) -> f32 {
        fader_pos(&self.mt.session, id)
    }

    /// Set the normalized fader position for `id`.
    pub(super) fn set_fader_pos(&mut self, id: TrackId, p: f32) {
        set_fader_pos(&mut self.mt.session, id, p)
    }

    /// Measure strip peaks across the session.
    pub(super) fn measure(&mut self) {
        self.m.measure(&self.mt.session)
    }

    /// Return the measured peak level in dB for `id`.
    pub(super) fn peak_db(&self, id: TrackId) -> f32 {
        self.m.peak_db(id)
    }

    /// Return whether `id` is currently audible under mute/solo rules.
    pub(super) fn audible(&self, id: TrackId) -> bool {
        audible(&self.mt.session, id)
    }

    /// Execute a mixer control command against the session.
    pub(super) fn control(&mut self, rest: &str) -> String {
        self.m.control(rest, Some(&mut self.mt.session))
    }

    /// Render the main bus across `range`.
    pub(super) fn render_main(&self, range: Range) -> Vec<Vec<f32>> {
        soundcraft_mix::render_range(&self.mt.session, range, 512)
    }
}

/// Build the default 3-track test `Rig`.
pub(super) fn model() -> Rig {
    rig(3)
}

/// Return the `n`-th track ID in `m`.
pub(super) fn id(m: &Rig, n: usize) -> TrackId {
    m.track_ids()[n]
}
