//! Master strip, bus tracks, bus routing, track mixer controls, and undo side-map snapshots.

use std::collections::{BTreeMap, HashMap};

use soundcraft_model::{ChannelFormat, ClipId, TrackId, TrackKind};

use super::{AudioType, ClipTempo, MtError, Multitrack, TRACK_FORMATS, clean_name, err};

impl Multitrack {
    /// The master's format (stereo or 5.1).
    pub fn master_format(&self) -> ChannelFormat {
        self.session.master().map_or(ChannelFormat::Stereo, |m| m.format)
    }

    /// Mutable borrow of the session's master track, or an error if none exists.
    fn master_mut(&mut self) -> Result<&mut soundcraft_model::Track, MtError> {
        self.session.tracks.iter_mut().find(|t| t.kind == TrackKind::Master).ok_or_else(|| MtError("this session has no master track".into()))
    }

    /// The master fader, in dB (-60 to +12).
    pub fn set_master_volume_db(&mut self, db: f32) -> Result<(), MtError> {
        if !db.is_finite() {
            return err("a volume must be a number of dB");
        }
        self.master_mut()?.mixer.volume_db = db.clamp(-60.0, 12.0);
        Ok(())
    }

    /// Mute or unmute the master track strip.
    pub fn set_master_mute(&mut self, on: bool) -> Result<(), MtError> {
        self.master_mut()?.mixer.mute = on;
        Ok(())
    }

    /// Bus (Aux) tracks in session order.
    pub fn bus_track_ids(&self) -> Vec<TrackId> {
        self.session.tracks.iter().filter(|t| t.kind == TrackKind::Aux).map(|t| t.id).collect()
    }

    /// Add a stereo/mono/5.1 Bus track (`TrackKind::Aux`) backed by a matching internal `Bus`.
    pub fn add_bus_track(&mut self, name: Option<&str>, format: ChannelFormat) -> Result<(soundcraft_model::BusId, TrackId), MtError> {
        if !TRACK_FORMATS.contains(&format) {
            return err(format!("a bus track here is mono, stereo or 5.1, not {}", format.label()));
        }
        let base = match name {
            Some(n) => clean_name(n)?,
            None => {
                let n = self.bus_track_ids().len() + 1;
                format!("Bus {n}")
            }
        };
        let unique = self.session.unique_track_name(&base);
        let bus_id = self.session.add_bus(&unique, format);
        let tid = self.session.add_track(TrackKind::Aux, format, Some(&unique));
        if let Some(t) = self.session.track_mut(tid) {
            t.mixer.input = soundcraft_model::Route::Bus(bus_id);
            t.mixer.output = soundcraft_model::Route::Main;
        }
        Ok((bus_id, tid))
    }

    /// Route `track`'s output to `bus` (or `Route::Main` when `None`).
    pub fn route_track_to_bus(&mut self, track: TrackId, bus: Option<soundcraft_model::BusId>) -> Result<(), MtError> {
        if let Some(bid) = bus
            && self.session.bus(bid).is_none()
        {
            return err("no such bus");
        }
        let Some(t) = self.session.track_mut(track) else { return err("no such track") };
        if t.kind == TrackKind::Master {
            return err("the master track always routes to Main");
        }
        if let Some(bid) = bus
            && t.mixer.input == soundcraft_model::Route::Bus(bid)
        {
            return err("cannot route a bus directly into itself");
        }
        t.mixer.output = bus.map_or(soundcraft_model::Route::Main, soundcraft_model::Route::Bus);
        Ok(())
    }

    /// Mute or unmute track `id`.
    pub fn set_mute(&mut self, id: TrackId, on: bool) -> Result<(), MtError> {
        let Some(t) = self.session.track_mut(id) else { return err("no such track") };
        t.mixer.mute = on;
        Ok(())
    }

    /// Enable or disable live input monitoring on track `id`.
    pub fn set_input_monitor(&mut self, id: TrackId, on: bool) -> Result<(), MtError> {
        let Some(t) = self.session.track_mut(id) else { return err("no such track") };
        t.mixer.input_monitor = on;
        Ok(())
    }

    /// Snapshot side maps (`clip_types` and `tempo_meta`) for Multitrack Undo/Redo.
    pub fn snapshot_extras(&self) -> (HashMap<ClipId, AudioType>, BTreeMap<ClipId, ClipTempo>) {
        (self.clip_types.clone(), self.tempo_meta.clone())
    }

    /// Restore side maps (`clip_types` and `tempo_meta`) during Multitrack Undo/Redo.
    pub fn restore_extras(&mut self, clip_types: HashMap<ClipId, AudioType>, tempo_meta: BTreeMap<ClipId, ClipTempo>) {
        self.clip_types = clip_types;
        self.tempo_meta = tempo_meta;
    }

    /// Solo or unsolo track `id`.
    pub fn set_solo(&mut self, id: TrackId, on: bool) -> Result<(), MtError> {
        let Some(t) = self.session.track_mut(id) else { return err("no such track") };
        t.mixer.solo = on;
        Ok(())
    }

    /// The track's fader, in dB (-60 to +12).
    pub fn set_volume_db(&mut self, id: TrackId, db: f32) -> Result<(), MtError> {
        if !db.is_finite() {
            return err("a volume must be a number of dB");
        }
        let Some(t) = self.session.track_mut(id) else { return err("no such track") };
        t.mixer.volume_db = db.clamp(-60.0, 12.0);
        Ok(())
    }
}
