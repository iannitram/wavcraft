//! Session playhead/selection cursor helpers and JSON state/model serialization.

use serde_json::json;
use soundcraft_model::{TrackId, TrackKind};

use super::{AudioType, MtError, Multitrack, bits_of, err};

impl Multitrack {
    /// The audio tracks, in order (the model may also hold a master or buses; not made here).
    pub fn track_ids(&self) -> Vec<TrackId> {
        self.session.tracks.iter().filter(|t| t.kind == TrackKind::Audio).map(|t| t.id).collect()
    }

    /// Count of audio tracks in the session.
    pub fn track_count(&self) -> usize {
        self.track_ids().len()
    }

    /// Total clips on the audio tracks' active playlists.
    pub fn clip_count(&self) -> usize {
        self.session.tracks.iter().filter(|t| matches!(t.kind, TrackKind::Audio | TrackKind::Video)).map(|t| t.clips().len()).sum()
    }

    /// The end of the last clip, in seconds.
    pub fn end_seconds(&self) -> f64 {
        self.session.sample_rate.seconds(self.session.content_end())
    }

    /// One line of JSON for the control channel and the tests: the session and every audio track
    /// with its clips (start and length in seconds).
    pub fn state_json(&self) -> String {
        self.state_value().to_string()
    }

    /// [`Multitrack::state_json`] as a value, so a caller can add fields (the app adds the transport).
    pub fn state_value(&self) -> serde_json::Value {
        let rate = self.session.sample_rate;
        let tracks: Vec<_> = self
            .session
            .tracks
            .iter()
            .filter(|t| matches!(t.kind, TrackKind::Audio | TrackKind::Video))
            .map(|t| {
                let clips: Vec<_> = t
                    .clips()
                    .iter()
                    .map(|c| {
                        let m = self.clip_tempo(c.id);
                        let mut j = json!({"name": c.name, "start": rate.seconds(c.start), "length": rate.seconds(c.length), "channels": c.source().and_then(|s| self.session.source(s)).map_or(0, |s| s.channels), "gain_db": c.gain_db, "offline": self.clip_offline(c),
                            "tempo": m.bpm, "beats": m.beats, "key": m.key, "follow_ratio": self.follow_ratio(c.id)});
                        if let Some(t) = self.clip_type(c.id) {
                            j["type"] = json!(t.key());
                        }
                        j
                    })
                    .collect();
                json!({"name": t.name, "kind": if t.kind == TrackKind::Video { "video" } else { "audio" }, "format": t.format.label(), "channels": t.channels(), "armed": t.mixer.record_arm, "input": crate::mtrecord::input_label(&t.mixer.input), "mute": t.mixer.mute, "solo": t.mixer.solo, "volume_db": t.mixer.volume_db, "pan": t.mixer.pan.first().copied().unwrap_or(0.0), "clips": clips, "automation": t.automation.iter().map(|l| json!({"param": l.param.label(), "points": l.points.len()})).collect::<Vec<_>>()})
            })
            .collect();
        let master = self
            .session
            .master()
            .map(|m| json!({"format": m.format.label(), "channels": m.channels(), "mute": m.mixer.mute, "volume_db": m.mixer.volume_db}));
        let takes: Vec<_> = self
            .takes
            .iter()
            .map(|k| {
                let track = self.session.track(k.track).map_or("?", |t| t.name.as_str());
                json!({"track": track, "take": k.number, "start": rate.seconds(k.start), "length": rate.seconds(k.length), "file": k.path.file_name().and_then(|n| n.to_str()).unwrap_or(""), "playlist": k.playlist, "on_top": self.session.track(k.track).is_some_and(|t| t.active_playlist == k.playlist)})
            })
            .collect();
        json!({"name": self.session.name, "rate": rate.hz(), "bits": bits_of(self.session.bit_depth), "end": self.end_seconds(), "playhead": self.playhead_seconds(), "selection": self.selection_seconds(), "markers": self.markers_json(), "master": master, "tracks": tracks, "takes": takes, "punch": self.punch.to_json(rate), "filter": self.type_filter.map_or("all", AudioType::key)})
    }

    /// The playhead in seconds (the model's `edit.playhead`).
    pub fn playhead_seconds(&self) -> f64 {
        self.session.sample_rate.seconds(self.session.edit.playhead)
    }

    /// Put the playhead at `seconds` (not below 0).
    pub fn set_playhead(&mut self, seconds: f64) -> Result<(), MtError> {
        if !seconds.is_finite() {
            return err("a time is a finite number of seconds");
        }
        self.session.edit.playhead = self.session.sample_rate.samples(seconds.max(0.0));
        Ok(())
    }

    /// The time selection in seconds, or `None` when it is only a point.
    pub fn selection_seconds(&self) -> Option<(f64, f64)> {
        let r = self.session.edit.selection;
        let rate = self.session.sample_rate;
        (r.end > r.start).then(|| (rate.seconds(r.start), rate.seconds(r.end)))
    }

    /// Set the time selection (the two times in either order; equal times make it a point).
    pub fn set_selection(&mut self, a: f64, b: f64) -> Result<(), MtError> {
        if !a.is_finite() || !b.is_finite() {
            return err("a time is a finite number of seconds");
        }
        let rate = self.session.sample_rate;
        self.session.edit.selection = soundcraft_model::time::Range::new(rate.samples(a.max(0.0)), rate.samples(b.max(0.0)));
        Ok(())
    }

    /// The session as the model's own JSON (audio is not in it; the sources' file names are).
    pub fn to_json(&self) -> Result<String, MtError> {
        self.session.to_json().map_err(|e| MtError(e.to_string()))
    }
}
