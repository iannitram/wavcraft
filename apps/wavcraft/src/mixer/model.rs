//! The metering `MixerModel` and its `MIXER` control-channel verbs.

use std::collections::HashMap;

use soundcraft_dsp::pan::PanLaw;
use soundcraft_mix::MixEngine;
use soundcraft_model::{Session, TrackId};

use super::strip::{StripState, any_solo, audible, gain_to_db, master_id, parse_set, resolve, set, track_ids};

/// Frames rendered for one meter reading.
const BLOCK: usize = 1024;
/// Where the control channel measures (a steady stretch of the tones).
const MEASURE_AT: i64 = 9_600;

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

    /// `MIXER state`, one line: `OK tracks=<n> any_solo=<0|1> | master ... | t1 ... | t2 ...`.
    pub fn state_line(&mut self, s: &Session) -> String {
        self.measure(s);
        let one = |label: &str, st: &StripState| {
            format!(
                "{label} vol={:.2} pan={:.2} mute={} solo={} audible={} peak={:.1}",
                st.volume_db,
                st.pan,
                u8::from(st.mute),
                u8::from(st.solo),
                u8::from(st.audible),
                st.peak_db
            )
        };
        let ids = track_ids(s);
        let mut line = format!("OK tracks={} any_solo={}", ids.len(), u8::from(any_solo(s)));
        if let Some(st) = master_id(s).and_then(|m| self.strip(s, m)) {
            line.push_str(&format!(" | {}", one("master", &st)));
        }
        for (i, id) in ids.iter().enumerate() {
            if let Some(st) = self.strip(s, *id) {
                line.push_str(&format!(" | {}", one(&format!("t{}", i + 1), &st)));
            }
        }
        line
    }

    /// The control channel's `MIXER <state | set ...>` (what follows the verb); `None` is no session.
    pub fn control(&mut self, rest: &str, session: Option<&mut Session>) -> String {
        let Some(s) = session else { return "ERR MIXER: no multitrack session (SESSION new <name> first)".to_string() };
        let words: Vec<&str> = rest.split_whitespace().collect();
        match words.as_slice() {
            ["state"] => self.state_line(s),
            ["set", track, settings @ ..] => {
                let done = resolve(s, track).and_then(|id| parse_set(settings).and_then(|c| set(s, id, c)));
                match done {
                    Ok(()) => self.state_line(s),
                    Err(e) => format!("ERR MIXER set: {e}"),
                }
            }
            _ => "ERR MIXER state | MIXER set <track|master> vol=<db> pan=<p> mute=0|1 solo=0|1".to_string(),
        }
    }
}
