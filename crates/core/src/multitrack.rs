//! Multitrack basics (f103, roadmap C074/C097): a session of audio tracks with clips, built on
//! SoundCraft's session model (`soundcraft-model`). This module owns no data format of its own:
//! the session, its tracks, clips and sources are the model's, and its save format is the model's
//! JSON (`Session::to_json`). What lives here is the editing vocabulary the app and the control
//! channel share: make a session, add / remove / rename tracks, set mute / solo / volume, and put
//! a file or an open document on a track as a clip.
//!
//! Memory: the model keeps a clip's audio in RAM (`SourcePool`), so an import is capped
//! ([`MAX_IMPORT_SAMPLES`]) and longer files are refused with a message. They wait for the
//! disk-backed source trait being added to the fork (issue #302).

use std::collections::{BTreeMap, HashMap};

use serde_json::json;
pub use soundcraft_audio_io::AudioBuffer as ModelBuffer;
use soundcraft_model::time::SampleRate;
use soundcraft_model::{BitDepthSetting, ChannelFormat, Clip, ClipId, MarkerKind, Session, SourceId, TrackId, TrackKind};

pub mod automation;
pub mod automation_shape;
pub mod clip_ops;
mod media;
mod types;
mod video;

pub use media::{MAX_IMPORT_FILE_BYTES, MAX_IMPORT_SAMPLES, fit_channels};
pub(crate) use media::{read_audio_file, resample_model_buffer};
pub use soundcraft_model;
pub use types::{AudioType, BPM_RANGE, ClipProps, ClipTempo, MtError, SourceChange, TRACK_FORMATS, bit_depth_from_bits, bits_of, parse_track_format};
use types::{clean_name, err};
pub use video::{VideoMeta, VideoShot};

pub mod invert;
pub mod marker_export;
pub mod master_mode;
pub mod notes;
pub mod properties;
pub mod reorder;
pub mod split;
pub mod timeline;
pub mod track_height;
pub mod track_info;

/// A multitrack session being edited.
pub struct Multitrack {
    pub session: Session,
    /// The recorded takes placed so far (f120), oldest first.
    pub takes: Vec<crate::mtrecord::TakeInfo>,
    /// Punch in/out (f126): the range, whether it is on, and the pre-roll in frames.
    pub punch: crate::mtrecord::Punch,
    /// The session file this was opened from or last saved to (f117).
    pub file: Option<std::path::PathBuf>,
    /// Tempo / beat metadata per clip (f119). The pinned model's `Clip` has no such field, so it
    /// lives beside the session until the fork adds one; see [`ClipTempo`].
    pub tempo_meta: BTreeMap<ClipId, ClipTempo>,
    /// Audio types by clip (f123). The model's `Clip` has no type field, so this is a side map: it is
    /// not part of the model's session JSON and is not saved yet (it waits for a model field or
    /// the session-file work). Entries die with their clip. `pub(crate)` so the session file can build the struct.
    pub(crate) clip_types: HashMap<ClipId, AudioType>,
    /// Show only clips of this type in the Multitrack view (`None` shows all).
    pub type_filter: Option<AudioType>,
    /// Preserved host-specific XML blocks when opened from a `.sesx` session, so saving back to
    /// `.sesx` keeps plugin racks, device maps, and XMP metadata intact alongside edits.
    pub sesx_meta: Option<crate::sesx::SesxPassthrough>,
}

impl Multitrack {
    /// A new, empty session with a stereo master. The rate must be 8 kHz to 768 kHz; an empty name is refused.
    pub fn new(name: &str, rate_hz: u32, depth: BitDepthSetting) -> Result<Multitrack, MtError> {
        Multitrack::new_with_master(name, rate_hz, depth, ChannelFormat::Stereo)
    }

    /// A new, empty session whose master track has the given format: stereo or 5.1 (`Surround51`).
    /// The format is kept in the session model (the master track and the first output path).
    /// The rate must be 8 kHz to 768 kHz; an empty name is refused.
    pub fn new_with_master(name: &str, rate_hz: u32, depth: BitDepthSetting, master: ChannelFormat) -> Result<Multitrack, MtError> {
        if !matches!(master, ChannelFormat::Stereo | ChannelFormat::Surround51) {
            return err("a session's master is stereo or 5.1");
        }
        let name = clean_name(name)?;
        let rate = SampleRate::new(rate_hz).map_err(|_| MtError(format!("a session's sample rate must be 8000 to 768000 Hz, not {rate_hz}")))?;
        let mut session = Session::new(name, rate);
        session.bit_depth = depth;
        let punch = crate::mtrecord::Punch::new(rate.samples(crate::mtrecord::DEFAULT_PREROLL_S));
        // The Mixer panel's master strip (f113), in the chosen format (f118); the audio-track views skip it.
        session.add_track(TrackKind::Master, master, None);
        if let Some(o) = session.outputs.first_mut() {
            o.format = master;
        }
        Ok(Multitrack {
            session,
            takes: Vec::new(),
            punch,
            tempo_meta: BTreeMap::new(),
            file: None,
            clip_types: HashMap::new(),
            type_filter: None,
            sesx_meta: None,
        })
    }

    /// The master's format (stereo or 5.1).
    pub fn master_format(&self) -> ChannelFormat {
        self.session.master().map_or(ChannelFormat::Stereo, |m| m.format)
    }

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

    pub fn set_master_mute(&mut self, on: bool) -> Result<(), MtError> {
        self.master_mut()?.mixer.mute = on;
        Ok(())
    }

    pub fn name(&self) -> &str {
        &self.session.name
    }

    pub fn rate(&self) -> u32 {
        self.session.sample_rate.hz()
    }

    /// The audio tracks, in order (the model may also hold a master or buses; not made here).
    pub fn track_ids(&self) -> Vec<TrackId> {
        self.session.tracks.iter().filter(|t| t.kind == TrackKind::Audio).map(|t| t.id).collect()
    }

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

    /// Add a stereo (`channels` 2) or mono (1) audio track; `None` names it "Audio 1", "Audio 2"…
    pub fn add_track(&mut self, name: Option<&str>, channels: usize) -> Result<TrackId, MtError> {
        let format = match channels {
            1 => ChannelFormat::Mono,
            2 => ChannelFormat::Stereo,
            6 => ChannelFormat::Surround51,
            n => return err(format!("an audio track here has 1, 2 or 6 channels (mono, stereo, 5.1), not {n}")),
        };
        self.add_track_format(name, format)
    }

    /// Add an audio track of a chosen format (mono, stereo or 5.1; f115, C098).
    pub fn add_track_format(&mut self, name: Option<&str>, format: ChannelFormat) -> Result<TrackId, MtError> {
        if !TRACK_FORMATS.contains(&format) {
            return err(format!("an audio track here is mono, stereo or 5.1, not {}", format.label()));
        }
        let name = match name {
            Some(n) => {
                let n = clean_name(n)?;
                if self.session.tracks.iter().any(|t| t.name.eq_ignore_ascii_case(&n)) {
                    return err(format!("there is already a track named {n:?}"));
                }
                Some(n)
            }
            None => None,
        };
        Ok(self.session.add_track(TrackKind::Audio, format, name.as_deref()))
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

    /// Split `clip` on `track` at timeline sample `at`, returning the new right-hand clip's id.
    pub fn split_clip(&mut self, track: TrackId, clip: ClipId, at: i64) -> Result<ClipId, MtError> {
        let Some(orig) = self.session.track(track).and_then(|t| t.playlist()).and_then(|p| p.clip(clip)).cloned() else {
            return err("no such clip");
        };
        if at <= orig.start || at >= orig.end() {
            return err("playhead must be strictly inside the clip to split it");
        }
        let right_id = self.session.new_clip_id();
        let mut right = orig.clone();
        right.id = right_id;
        right.trim_start_to(at);
        if let Some(pl) = self.session.track_mut(track).and_then(|t| t.playlist_mut()) {
            if let Some(left) = pl.clip_mut(clip) {
                left.trim_end_to(at);
            }
            pl.clips.push(right);
            pl.sort();
        }
        if let Some(meta) = self.sesx_meta.as_mut()
            && let Some(rack) = meta.clip_racks.get(&clip).cloned()
        {
            meta.clip_racks.insert(right_id, rack);
        }
        Ok(right_id)
    }

    /// A track by name (any case) or by 1-based position among the audio tracks ("2", or "#2").
    pub fn find_track(&self, key: &str) -> Result<TrackId, MtError> {
        let ids = self.track_ids();
        if let Some(t) =
            self.session.tracks.iter().find(|t| matches!(t.kind, TrackKind::Audio | TrackKind::Video) && t.name.eq_ignore_ascii_case(key))
        {
            return Ok(t.id);
        }
        if let Ok(n) = key.trim_start_matches('#').parse::<usize>()
            && n >= 1
            && let Some(id) = ids.get(n - 1)
        {
            return Ok(*id);
        }
        err(format!("no track {key:?}"))
    }

    /// The clip at 0-based position `i` on the track's active playlist.
    pub fn clip_at_index(&self, track: TrackId, i: usize) -> Result<ClipId, MtError> {
        let Some(t) = self.session.track(track) else { return err("no such track") };
        match t.clips().get(i) {
            Some(c) => Ok(c.id),
            None => err(format!("the track has {} clip(s); there is no clip {i}", t.clips().len())),
        }
    }

    /// A clip by 1-based position on a track (the numbering `CLIPTYPE` uses; [`Multitrack::clip_source`] is 1-based too).
    pub fn clip_at(&self, track: TrackId, position: usize) -> Result<ClipId, MtError> {
        let Some(t) = self.session.track(track) else { return err("no such track") };
        match position.checked_sub(1).and_then(|i| self.clip_at_index(track, i).ok()) {
            Some(id) => Ok(id),
            None => err(format!("no clip {position} on {}", t.name)),
        }
    }

    /// A clip's tempo metadata (empty if none was set).
    pub fn clip_tempo(&self, id: ClipId) -> ClipTempo {
        self.tempo_meta.get(&id).cloned().unwrap_or_default()
    }

    /// Change a clip's name, gain and tempo metadata together. Everything is checked first, so a
    /// refused change alters nothing. Gain is -60 to +24 dB; BPM is [`BPM_RANGE`]; beats > 0.
    pub fn set_clip_props(&mut self, track: TrackId, clip: ClipId, p: &ClipProps) -> Result<(), MtError> {
        let name = p.name.as_deref().map(clean_name).transpose()?;
        if let Some(g) = p.gain_db
            && !(g.is_finite() && (-60.0..=24.0).contains(&g))
        {
            return err("a clip gain is -60 to +24 dB");
        }
        if let Some(Some(b)) = p.bpm
            && !(b.is_finite() && (BPM_RANGE.0..=BPM_RANGE.1).contains(&b))
        {
            return err(format!("a tempo is {} to {} BPM", BPM_RANGE.0, BPM_RANGE.1));
        }
        if let Some(Some(b)) = p.beats
            && !(b.is_finite() && b > 0.0 && b <= 1.0e6)
        {
            return err("beats is a number above 0");
        }
        let key = p.key.as_ref().map(|k| k.as_ref().map(|k| k.trim().chars().take(32).collect::<String>()));
        let Some(c) = self.session.track_mut(track).and_then(|t| t.playlist_mut()).and_then(|p| p.clip_mut(clip)) else { return err("no such clip") };
        if let Some(n) = name {
            c.name = n;
        }
        if let Some(g) = p.gain_db {
            c.gain_db = g;
        }
        let m = self.tempo_meta.entry(clip).or_default();
        if let Some(b) = p.bpm {
            m.bpm = b;
        }
        if let Some(b) = p.beats {
            m.beats = b;
        }
        if let Some(k) = key {
            m.key = k.filter(|k| !k.is_empty());
        }
        if *m == ClipTempo::default() {
            self.tempo_meta.remove(&clip);
        }
        Ok(())
    }

    /// The type of a clip (`None`: not assigned).
    pub fn clip_type(&self, clip: ClipId) -> Option<AudioType> {
        self.clip_types.get(&clip).copied()
    }

    /// Give every clip in `clips` this type (`None` clears it). All must exist, or nothing changes.
    pub fn set_clip_type(&mut self, clips: &[ClipId], t: Option<AudioType>) -> Result<(), MtError> {
        if clips.is_empty() {
            return err("no clips to assign");
        }
        let exists = |id: ClipId| self.session.tracks.iter().any(|tr| tr.clips().iter().any(|c| c.id == id));
        if let Some(bad) = clips.iter().find(|c| !exists(**c)) {
            return err(format!("no clip {bad}"));
        }
        for c in clips {
            match t {
                Some(t) => self.clip_types.insert(*c, t),
                None => self.clip_types.remove(c),
            };
        }
        Ok(())
    }

    /// The factor that would make the clip follow the session's tempo (session BPM over the
    /// clip's), or `None` with no clip tempo. Reported only; applying it is C206.
    pub fn follow_ratio(&self, clip: ClipId) -> Option<f64> {
        let bpm = self.tempo_meta.get(&clip)?.bpm?;
        Some(self.tempo_bpm() / bpm)
    }

    /// The clips of one type, as (track, clip): the hook the one-click repairs per type
    /// (Essential Sound panel, C214) will use to find what to act on.
    pub fn clips_of_type(&self, t: AudioType) -> Vec<(TrackId, ClipId)> {
        let mut out = Vec::new();
        for tr in self.session.tracks.iter().filter(|tr| tr.kind == TrackKind::Audio) {
            out.extend(tr.clips().iter().filter(|c| self.clip_type(c.id) == Some(t)).map(|c| (tr.id, c.id)));
        }
        out
    }

    /// Whether the Multitrack view shows this clip under the current type filter.
    pub fn clip_visible(&self, clip: ClipId) -> bool {
        self.type_filter.is_none_or(|f| self.clip_type(clip) == Some(f))
    }

    /// The first clip on `track`'s active playlist that covers `seconds` and that the type
    /// filter shows (`None` if there is none). A lane click picks with it, so it can only
    /// select a clip the Multitrack view draws.
    pub fn visible_clip_at(&self, track: TrackId, seconds: f64) -> Option<ClipId> {
        let t = self.session.track(track)?;
        let rate = f64::from(self.rate());
        t.clips()
            .iter()
            .find(|c| (c.start as f64 / rate..(c.start + c.length) as f64 / rate).contains(&seconds) && self.clip_visible(c.id))
            .map(|c| c.id)
    }

    /// Remove a track with its clips; sources no clip uses any more are dropped with it.
    pub fn remove_track(&mut self, id: TrackId) -> Result<(), MtError> {
        let Some(i) = self.session.track_index(id) else { return err("no such track") };
        let used: Vec<SourceId> = self.session.tracks[i].playlists.iter().flat_map(|p| p.clips.iter().filter_map(Clip::source)).collect();
        let gone: Vec<ClipId> = self.session.tracks[i].playlists.iter().flat_map(|p| p.clips.iter().map(|c| c.id)).collect();
        for c in &gone {
            self.clip_types.remove(c);
        }
        self.session.tracks.remove(i);
        self.takes.retain(|k| k.track != id);
        for c in gone {
            self.tempo_meta.remove(&c);
        }
        for s in used {
            if self.session.clips_using(s).next().is_none() {
                self.session.sources.retain(|x| x.id != s);
                self.session.pool.remove(s);
            }
        }
        Ok(())
    }

    /// Change a track's format. Refused while the track has clips (their audio has the old count).
    pub fn set_track_format(&mut self, id: TrackId, format: ChannelFormat) -> Result<(), MtError> {
        if !TRACK_FORMATS.contains(&format) {
            return err(format!("an audio track here is mono, stereo or 5.1, not {}", format.label()));
        }
        let Some(t) = self.session.track_mut(id) else { return err("no such track") };
        let clips: usize = t.playlists.iter().map(|p| p.clips.len()).sum();
        if clips > 0 {
            return err(format!(
                "track {:?} has {clips} clip(s); remove them before changing its format from {} to {}",
                t.name,
                t.format.label(),
                format.label()
            ));
        }
        t.format = format;
        Ok(())
    }

    pub fn rename_track(&mut self, id: TrackId, name: &str) -> Result<(), MtError> {
        let name = clean_name(name)?;
        if self.session.tracks.iter().any(|t| t.id != id && t.name.eq_ignore_ascii_case(&name)) {
            return err(format!("there is already a track named {name:?}"));
        }
        let Some(t) = self.session.track_mut(id) else { return err("no such track") };
        t.name = name;
        Ok(())
    }

    pub fn set_mute(&mut self, id: TrackId, on: bool) -> Result<(), MtError> {
        let Some(t) = self.session.track_mut(id) else { return err("no such track") };
        t.mixer.mute = on;
        Ok(())
    }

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

    // ---- session markers and ranges (f110, roadmap C084) ----------------------------------
    // They are the model's memory locations (`Session::markers`, kept sorted by start): a marker
    // is a point (kind `Marker`), a range has an end after its start (kind `Selection`). The
    // control channel and the tests address one by its 1-based position in time order.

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

    /// Add a marker at `start` seconds, or a range when `end` is given and later than `start`.
    /// `None` names it "Marker N" / "Range N" from its number. Returns its 1-based position.
    pub fn add_marker(&mut self, name: Option<&str>, start: f64, end: Option<f64>) -> Result<usize, MtError> {
        if !start.is_finite() || start < 0.0 || end.is_some_and(|e| !e.is_finite() || e < 0.0) {
            return err("marker times are seconds, 0 or more");
        }
        let rate = self.session.sample_rate;
        let (s0, s1) = (rate.samples(start), rate.samples(end.unwrap_or(start)));
        if s1 < s0 {
            return err("a range ends after it starts");
        }
        let kind = if s1 > s0 { MarkerKind::Selection } else { MarkerKind::Marker };
        let name = match name {
            Some(n) => clean_name(n)?,
            None => {
                let n = self.session.markers.iter().map(|m| m.number).max().unwrap_or(0) + 1;
                format!("{} {n}", if kind == MarkerKind::Selection { "Range" } else { "Marker" })
            }
        };
        let id = self.session.add_marker(&name, kind, s0, s1);
        Ok(self.session.markers.iter().position(|m| m.id == id).map_or(0, |i| i + 1))
    }

    /// A marker at the playhead.
    pub fn add_marker_at_playhead(&mut self) -> Result<usize, MtError> {
        self.add_marker(None, self.playhead_seconds(), None)
    }

    /// A range from the time selection (a marker at the playhead when the selection is a point).
    pub fn add_marker_from_selection(&mut self) -> Result<usize, MtError> {
        match self.selection_seconds() {
            Some((a, b)) => self.add_marker(None, a, Some(b)),
            None => self.add_marker_at_playhead(),
        }
    }

    pub fn marker_count(&self) -> usize {
        self.session.markers.len()
    }

    fn marker_index(&self, pos: usize) -> Result<usize, MtError> {
        if pos >= 1 && pos <= self.session.markers.len() {
            Ok(pos - 1)
        } else {
            err(format!("no marker {pos}; there are {}", self.session.markers.len()))
        }
    }

    pub fn rename_marker(&mut self, pos: usize, name: &str) -> Result<(), MtError> {
        let name = clean_name(name)?;
        let i = self.marker_index(pos)?;
        self.session.markers[i].name = name;
        Ok(())
    }

    pub fn delete_marker(&mut self, pos: usize) -> Result<(), MtError> {
        let i = self.marker_index(pos)?;
        self.session.markers.remove(i);
        Ok(())
    }

    /// Move the playhead to the next marker's start (after the playhead). Returns the marker's
    /// 1-based position, or an error when there is none (the playhead stays).
    pub fn next_marker(&mut self) -> Result<usize, MtError> {
        let ph = self.session.edit.playhead;
        match self.session.markers.iter().position(|m| m.start > ph) {
            Some(i) => {
                self.session.edit.playhead = self.session.markers[i].start;
                Ok(i + 1)
            }
            None => err("no marker after the playhead"),
        }
    }

    /// Move the playhead to the previous marker's start (before the playhead).
    pub fn prev_marker(&mut self) -> Result<usize, MtError> {
        let ph = self.session.edit.playhead;
        match self.session.markers.iter().rposition(|m| m.start < ph) {
            Some(i) => {
                self.session.edit.playhead = self.session.markers[i].start;
                Ok(i + 1)
            }
            None => err("no marker before the playhead"),
        }
    }

    /// Playhead, selection and markers as one line of JSON (for `SMARKER state`).
    pub fn markers_state_json(&self) -> String {
        json!({"playhead": self.playhead_seconds(), "selection": self.selection_seconds(), "markers": self.markers_json()}).to_string()
    }

    /// The markers as JSON values (position, name, kind, start and end in seconds).
    pub fn markers_json(&self) -> Vec<serde_json::Value> {
        let rate = self.session.sample_rate;
        self.session
            .markers
            .iter()
            .enumerate()
            .map(|(i, m)| {
                json!({"index": i + 1, "name": m.name, "range": m.kind == MarkerKind::Selection, "start": rate.seconds(m.start), "end": rate.seconds(m.end)})
            })
            .collect()
    }

    /// The session as the model's own JSON (audio is not in it; the sources' file names are).
    pub fn to_json(&self) -> Result<String, MtError> {
        self.session.to_json().map_err(|e| MtError(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Document;

    fn tone(rate: u32, secs: f32, ch: usize) -> ModelBuffer {
        let n = (rate as f32 * secs) as usize;
        ModelBuffer { sample_rate: rate, channels: (0..ch).map(|_| (0..n).map(|i| (i as f32 * 0.05).sin() * 0.5).collect()).collect() }
    }

    fn two_tracks() -> (Multitrack, TrackId, TrackId) {
        let mut m = Multitrack::new("Demo", 48_000, BitDepthSetting::Int24).unwrap_or_else(|e| panic!("{e}"));
        let a = m.add_track(None, 2).unwrap_or_else(|e| panic!("{e}"));
        let b = m.add_track(Some("Voice"), 1).unwrap_or_else(|e| panic!("{e}"));
        (m, a, b)
    }

    fn meta(duration: f64) -> VideoMeta {
        VideoMeta { width: 160, height: 96, fps: 24.0, duration, codec: "h264".into() }
    }

    #[test]
    fn a_video_track_holds_a_movie_and_maps_session_time_to_movie_time() {
        let mut m = Multitrack::new("V", 48_000, BitDepthSetting::Int24).unwrap_or_else(|e| panic!("{e}"));
        let a = m.add_track(None, 2).unwrap_or_else(|e| panic!("{e}"));
        let v = m.add_video_track(None).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(m.session.track(v).map(|t| t.kind), Some(TrackKind::Video));
        assert_eq!(m.find_track("video"), Ok(v));
        assert!(m.add_clip_video(a, "/x/c.mp4", &meta(2.0), 1.0).is_err(), "not on an audio track");
        assert!(!m.has_video());
        m.add_clip_video(v, "/x/c.mp4", &meta(2.0), 1.0).unwrap_or_else(|e| panic!("{e}"));
        assert!(m.has_video());
        assert_eq!(m.clip_count(), 1);
        assert_eq!(m.video_at(0.5), None, "before the clip");
        assert_eq!(m.video_at(-1.0), None);
        let at = |s: f64| m.video_at(s).map(|x| (x.path, x.movie_secs));
        assert_eq!(at(1.0), Some(("/x/c.mp4".into(), 0.0)));
        assert_eq!(at(1.5), Some(("/x/c.mp4".into(), 0.5)));
        assert_eq!(at(2.9), Some(("/x/c.mp4".into(), 1.9)));
        assert_eq!(at(3.0), None, "the clip ends at 3.0 s");
        let json = m.state_json();
        assert!(json.contains("\"kind\":\"video\""), "{json}");
    }

    #[test]
    fn a_trimmed_video_clip_counts_its_offset_and_a_muted_track_shows_nothing() {
        let mut m = Multitrack::new("V", 48_000, BitDepthSetting::Int24).unwrap_or_else(|e| panic!("{e}"));
        let v = m.add_video_track(Some("Pic")).unwrap_or_else(|e| panic!("{e}"));
        let id = m.add_clip_video(v, "/x/c.mp4", &meta(2.0), 4.0).unwrap_or_else(|e| panic!("{e}"));
        if let Some(c) = m.session.track_mut(v).and_then(|t| t.playlist_mut()).and_then(|p| p.clips.iter_mut().find(|c| c.id == id)) {
            c.trim_start_to(c.start + 48_000);
        }
        assert_eq!(m.video_at(4.5), None, "the trimmed-off head");
        let shot = m.video_at(5.5).unwrap_or_else(|| panic!("a picture"));
        assert!((shot.movie_secs - 1.5).abs() < 1e-9, "{}", shot.movie_secs);
        m.set_mute(v, true).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(m.video_at(5.5), None);
    }

    #[test]
    fn a_session_is_made_with_its_name_rate_and_depth() {
        let m = Multitrack::new("  Mix  ", 44_100, BitDepthSetting::Float32).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((m.name(), m.rate(), bits_of(m.session.bit_depth)), ("Mix", 44_100, 32));
        assert_eq!((m.track_count(), m.clip_count()), (0, 0));
        assert!(Multitrack::new("", 48_000, BitDepthSetting::Int24).is_err());
        assert!(Multitrack::new("x", 100, BitDepthSetting::Int24).is_err());
        assert_eq!(bit_depth_from_bits(20), None);
    }

    #[test]
    fn tracks_are_added_found_renamed_and_removed() {
        let (mut m, a, b) = two_tracks();
        assert_eq!(m.track_count(), 2);
        assert_eq!(m.session.track(a).map(|t| t.name.as_str()), Some("Audio 1"));
        assert_eq!(m.find_track("voice"), Ok(b));
        assert_eq!(m.find_track("#1"), Ok(a));
        assert_eq!(m.find_track("2"), Ok(b));
        assert!(m.find_track("nope").is_err());
        assert!(m.add_track(Some("VOICE"), 1).is_err(), "names are unique");
        assert!(m.add_track(None, 3).is_err());
        m.rename_track(a, "Music").unwrap_or_else(|e| panic!("{e}"));
        assert!(m.rename_track(a, "voice").is_err());
        assert!(m.rename_track(a, " ").is_err());
        assert_eq!(m.find_track("music"), Ok(a));
        m.remove_track(a).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((m.track_count(), m.find_track("Music").is_err()), (1, true));
        assert!(m.remove_track(a).is_err());
    }

    #[test]
    fn clip_properties_round_trip_in_the_model() {
        let (mut m, a, _) = two_tracks();
        let id = m.add_clip_buffer(a, "Loop", "loop.wav", tone(48_000, 1.0, 2), 0.0).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(m.clip_at_index(a, 0), Ok(id));
        assert!(m.clip_at_index(a, 1).is_err());
        assert_eq!(m.clip_tempo(id), ClipTempo::default());
        let p = ClipProps {
            name: Some(" Drum Loop ".into()),
            gain_db: Some(-3.5),
            bpm: Some(Some(96.0)),
            beats: Some(Some(4.0)),
            key: Some(Some("A minor".into())),
        };
        m.set_clip_props(a, id, &p).unwrap_or_else(|e| panic!("{e}"));
        let c = m.session.track(a).and_then(|t| t.clips().iter().find(|c| c.id == id)).unwrap_or_else(|| panic!("clip"));
        assert_eq!((c.name.as_str(), c.gain_db), ("Drum Loop", -3.5));
        assert_eq!(m.clip_tempo(id), ClipTempo { bpm: Some(96.0), beats: Some(4.0), key: Some("A minor".into()) });
        // The session is 120 BPM by default: following it would speed the clip up by 1.25.
        assert_eq!(m.follow_ratio(id), Some(120.0 / 96.0));
        let s = m.state_json();
        assert!(s.contains(r#""tempo":96.0"#) && s.contains(r#""beats":4.0"#) && s.contains(r#""gain_db":-3.5"#), "{s}");
        // A partial change keeps the rest; Some(None) clears.
        m.set_clip_props(a, id, &ClipProps { bpm: Some(None), ..Default::default() }).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(m.clip_tempo(id).bpm, None);
        assert_eq!(m.clip_tempo(id).beats, Some(4.0));
        assert_eq!(m.follow_ratio(id), None);
    }

    #[test]
    fn bad_clip_properties_are_refused_and_change_nothing() {
        let (mut m, a, _) = two_tracks();
        let id = m.add_clip_buffer(a, "Loop", "loop.wav", tone(48_000, 0.5, 1), 0.0).unwrap_or_else(|e| panic!("{e}"));
        for p in [
            ClipProps { name: Some(String::new()), gain_db: Some(-1.0), ..Default::default() },
            ClipProps { gain_db: Some(f32::NAN), ..Default::default() },
            ClipProps { gain_db: Some(80.0), ..Default::default() },
            ClipProps { name: Some("X".into()), bpm: Some(Some(0.0)), ..Default::default() },
            ClipProps { name: Some("X".into()), beats: Some(Some(-2.0)), ..Default::default() },
        ] {
            assert!(m.set_clip_props(a, id, &p).is_err());
        }
        let c = m.session.track(a).and_then(|t| t.clips().iter().find(|c| c.id == id)).unwrap_or_else(|| panic!("clip"));
        assert_eq!((c.name.as_str(), c.gain_db), ("Loop", 0.0));
        assert!(m.set_clip_props(a, ClipId(999_999), &ClipProps::default()).is_err());
    }

    #[test]
    fn removing_a_track_drops_its_clip_metadata() {
        let (mut m, a, _) = two_tracks();
        let id = m.add_clip_buffer(a, "Loop", "loop.wav", tone(48_000, 0.5, 1), 0.0).unwrap_or_else(|e| panic!("{e}"));
        m.set_clip_props(a, id, &ClipProps { bpm: Some(Some(100.0)), ..Default::default() }).unwrap_or_else(|e| panic!("{e}"));
        m.remove_track(a).unwrap_or_else(|e| panic!("{e}"));
        assert!(m.tempo_meta.is_empty());
    }

    #[test]
    fn mute_solo_and_volume_are_kept_on_the_track() {
        let (mut m, a, _) = two_tracks();
        m.set_mute(a, true).unwrap_or_else(|e| panic!("{e}"));
        m.set_solo(a, true).unwrap_or_else(|e| panic!("{e}"));
        m.set_volume_db(a, -6.0).unwrap_or_else(|e| panic!("{e}"));
        let t = m.session.track(a).unwrap_or_else(|| panic!("track"));
        assert_eq!((t.mixer.mute, t.mixer.solo, t.mixer.volume_db), (true, true, -6.0));
        m.set_volume_db(a, 99.0).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(m.session.track(a).map(|t| t.mixer.volume_db), Some(12.0));
        assert!(m.set_volume_db(a, f32::NAN).is_err());
    }

    #[test]
    fn a_clip_lands_on_the_track_at_its_position() {
        let (mut m, a, b) = two_tracks();
        m.add_clip_buffer(a, "Tone", "tone.wav", tone(48_000, 2.0, 2), 1.5).unwrap_or_else(|e| panic!("{e}"));
        m.add_clip_buffer(b, "Short", "short.wav", tone(48_000, 0.5, 1), 0.0).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(m.clip_count(), 2);
        let c = &m.session.track(a).unwrap_or_else(|| panic!("track")).clips()[0];
        assert_eq!((c.start, c.length), (72_000, 96_000));
        assert!((m.end_seconds() - 3.5).abs() < 1e-9);
        assert_eq!(m.session.pool.len(), 2);
    }

    #[test]
    fn clips_resample_on_import_and_refuse_bad_inputs() {
        let (mut m, a, _) = two_tracks();
        // 44.1 kHz audio imported into a 48 kHz session resamples cleanly to 48 kHz.
        m.add_clip_buffer(a, "r44", "r44.wav", tone(44_100, 0.25, 2), 0.0).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(m.clip_count(), 1);
        let src = &m.session.sources[0];
        assert_eq!(src.sample_rate, 48_000);
        assert!((src.frames as i64 - 12_000).abs() <= 2, "expected ~12000 frames at 48 kHz, got {}", src.frames);

        // Invalid rate, negative position, empty buffer, and unknown track are still refused.
        assert!(m.add_clip_buffer(a, "z", "z", ModelBuffer { sample_rate: 0, channels: vec![vec![0.1; 10]] }, 0.0).is_err());
        assert!(m.add_clip_buffer(a, "x", "x", tone(48_000, 0.1, 1), -1.0).is_err());
        assert!(m.add_clip_buffer(a, "x", "x", ModelBuffer { sample_rate: 48_000, channels: vec![vec![]] }, 0.0).is_err());
        assert!(m.add_clip_buffer(TrackId(999), "x", "x", tone(48_000, 0.1, 1), 0.0).is_err());
        assert_eq!(m.clip_count(), 1);
        assert_eq!(m.session.sources.len(), 1, "refused clips leave no extra sources behind");
    }

    #[test]
    fn removing_a_track_drops_its_clips_and_unused_sources() {
        let (mut m, a, b) = two_tracks();
        m.add_clip_buffer(a, "A", "a.wav", tone(48_000, 0.1, 1), 0.0).unwrap_or_else(|e| panic!("{e}"));
        m.add_clip_buffer(b, "B", "b.wav", tone(48_000, 0.1, 1), 0.0).unwrap_or_else(|e| panic!("{e}"));
        m.remove_track(a).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((m.clip_count(), m.session.sources.len(), m.session.pool.len()), (1, 1, 1));
    }

    #[test]
    fn the_session_round_trips_through_the_models_own_json() {
        let (mut m, a, b) = two_tracks();
        m.add_clip_buffer(a, "Tone", "tone.wav", tone(48_000, 1.0, 2), 2.0).unwrap_or_else(|e| panic!("{e}"));
        m.add_clip_buffer(b, "Voice", "voice.wav", tone(48_000, 0.5, 1), 0.25).unwrap_or_else(|e| panic!("{e}"));
        m.set_mute(b, true).unwrap_or_else(|e| panic!("{e}"));
        let text = m.to_json().unwrap_or_else(|e| panic!("{e}"));
        let back = Session::from_json(&text).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((back.name.as_str(), back.sample_rate, back.bit_depth), ("Demo", m.session.sample_rate, BitDepthSetting::Int24));
        assert_eq!(back.tracks, m.session.tracks);
        assert_eq!(back.sources, m.session.sources);
        assert!(back.pool.is_empty(), "the audio is not in the session file");
    }

    #[test]
    fn a_wav_file_and_a_document_import_as_clips() {
        let dir = std::env::temp_dir().join(format!("wavcraft-mt-{}-{}", std::process::id(), crate::random::hex(4).unwrap_or_default()));
        std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
        let path = dir.join("tone.wav");
        let buf = tone(48_000, 0.5, 2);
        let bytes = soundcraft_audio_io::encode(&buf, &soundcraft_audio_io::EncodeOptions::default()).unwrap_or_else(|e| panic!("{e}"));
        std::fs::write(&path, bytes).unwrap_or_else(|e| panic!("{e}"));
        let (mut m, a, b) = two_tracks();
        m.add_clip_file(a, &path, 1.0).unwrap_or_else(|e| panic!("{e}"));
        let c = &m.session.track(a).unwrap_or_else(|| panic!("track")).clips()[0];
        assert_eq!((c.name.as_str(), c.start, c.length), ("tone", 48_000, 24_000));
        assert!(m.add_clip_file(a, &dir.join("missing.wav"), 0.0).is_err());
        let doc = Document::from_buffer(crate::AudioBuffer { sample_rate: 48_000, channels: tone(48_000, 0.25, 1).channels })
            .unwrap_or_else(|e| panic!("{e}"));
        m.add_clip_document(b, &doc, 3.0).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(m.clip_count(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_state_line_names_tracks_and_clips() {
        let (mut m, a, _) = two_tracks();
        m.add_clip_buffer(a, "Tone", "tone.wav", tone(48_000, 1.0, 2), 2.0).unwrap_or_else(|e| panic!("{e}"));
        let v: serde_json::Value = serde_json::from_str(&m.state_json()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((v["rate"].as_u64(), v["bits"].as_u64(), v["tracks"].as_array().map(Vec::len)), (Some(48_000), Some(24), Some(2)));
        assert_eq!(v["tracks"][0]["clips"][0]["start"].as_f64(), Some(2.0));
        assert_eq!(v["end"].as_f64(), Some(3.0));
    }

    #[test]
    fn a_track_is_made_in_mono_stereo_or_5_1() {
        let mut m = Multitrack::new("F", 48_000, BitDepthSetting::Int24).unwrap_or_else(|e| panic!("{e}"));
        let ids: Vec<TrackId> = ["mono", "Stereo", "5.1"]
            .iter()
            .map(|f| m.add_track_format(None, parse_track_format(f).unwrap_or_else(|e| panic!("{e}"))).unwrap_or_else(|e| panic!("{e}")))
            .collect();
        let got: Vec<(ChannelFormat, usize)> = ids.iter().filter_map(|i| m.session.track(*i)).map(|t| (t.format, t.channels())).collect();
        assert_eq!(got, vec![(ChannelFormat::Mono, 1), (ChannelFormat::Stereo, 2), (ChannelFormat::Surround51, 6)]);
        assert!(parse_track_format("7.1").is_err());
        assert!(m.add_track_format(None, ChannelFormat::Surround71).is_err());
        let v: serde_json::Value = serde_json::from_str(&m.state_json()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(v["tracks"][2]["format"], "5.1");
        assert_eq!(v["tracks"][0]["format"], "Mono");
    }

    #[test]
    fn a_clip_of_the_same_channel_count_goes_on_as_it_is() {
        let mut m = Multitrack::new("F", 48_000, BitDepthSetting::Int24).unwrap_or_else(|e| panic!("{e}"));
        let t = m.add_track_format(Some("Sur"), ChannelFormat::Surround51).unwrap_or_else(|e| panic!("{e}"));
        m.add_clip_buffer(t, "s", "s.wav", tone(48_000, 0.1, 6), 0.0).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(m.session.sources[0].channels, 6);
    }

    #[test]
    fn mono_into_stereo_is_duplicated_and_stereo_into_mono_averaged() {
        let mono = ModelBuffer { sample_rate: 48_000, channels: vec![vec![0.5, -0.25]] };
        let st = fit_channels(mono, ChannelFormat::Stereo).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(st.channels, vec![vec![0.5, -0.25], vec![0.5, -0.25]]);
        let back = fit_channels(ModelBuffer { sample_rate: 48_000, channels: vec![vec![1.0, 0.5], vec![0.0, 0.5]] }, ChannelFormat::Mono)
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(back.channels, vec![vec![0.5, 0.5]]);
        let (mut m, a, b) = two_tracks();
        m.add_clip_buffer(a, "m", "m", tone(48_000, 0.1, 1), 0.0).unwrap_or_else(|e| panic!("{e}"));
        m.add_clip_buffer(b, "s", "s", tone(48_000, 0.1, 2), 0.0).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(m.session.sources.iter().map(|s| s.channels).collect::<Vec<_>>(), vec![2, 1]);
    }

    #[test]
    fn a_clip_that_does_not_fit_the_track_is_refused_with_a_message() {
        let mut m = Multitrack::new("F", 48_000, BitDepthSetting::Int24).unwrap_or_else(|e| panic!("{e}"));
        let sur = m.add_track_format(Some("Sur"), ChannelFormat::Surround51).unwrap_or_else(|e| panic!("{e}"));
        let mono = m.add_track_format(Some("Mon"), ChannelFormat::Mono).unwrap_or_else(|e| panic!("{e}"));
        let e1 = m.add_clip_buffer(sur, "x", "x", tone(48_000, 0.1, 2), 0.0).unwrap_or_default_err();
        assert!(e1.contains("2-channel") && e1.contains("5.1"), "{e1}");
        let e2 = m.add_clip_buffer(mono, "x", "x", tone(48_000, 0.1, 6), 0.0).unwrap_or_default_err();
        assert!(e2.contains("6-channel") && e2.contains("Mono"), "{e2}");
        assert!(m.add_clip_buffer(sur, "x", "x", tone(48_000, 0.1, 1), 0.0).is_err());
        assert_eq!((m.clip_count(), m.session.sources.len(), m.session.pool.len()), (0, 0, 0), "refusals leave nothing behind");
    }

    #[test]
    fn a_format_changes_only_on_a_track_without_clips() {
        let (mut m, a, _) = two_tracks();
        m.set_track_format(a, ChannelFormat::Mono).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(m.session.track(a).map(|t| t.format), Some(ChannelFormat::Mono));
        m.add_clip_buffer(a, "c", "c", tone(48_000, 0.1, 1), 0.0).unwrap_or_else(|e| panic!("{e}"));
        let e = m.set_track_format(a, ChannelFormat::Surround51).unwrap_or_default_err();
        assert!(e.contains("1 clip"), "{e}");
        assert_eq!(m.session.track(a).map(|t| t.format), Some(ChannelFormat::Mono));
        assert!(m.set_track_format(a, ChannelFormat::Quad).is_err());
        assert!(m.set_track_format(TrackId(999), ChannelFormat::Mono).is_err());
    }

    fn dc(rate: u32, frames: usize, ch: usize, v: f32) -> ModelBuffer {
        ModelBuffer { sample_rate: rate, channels: vec![vec![v; frames]; ch] }
    }

    #[test]
    fn a_session_has_a_master_with_the_chosen_format() {
        let m = Multitrack::new("A", 48_000, BitDepthSetting::Int24).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(m.master_format(), ChannelFormat::Stereo);
        assert_eq!(m.session.tracks.iter().filter(|t| t.kind == TrackKind::Master).count(), 1, "one master, not two");
        let m = Multitrack::new_with_master("B", 48_000, BitDepthSetting::Int24, ChannelFormat::Surround51).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((m.master_format(), m.session.main_format()), (ChannelFormat::Surround51, ChannelFormat::Surround51));
        assert_eq!(m.track_count(), 0, "the master is not an audio track");
        assert!(Multitrack::new_with_master("C", 48_000, BitDepthSetting::Int24, ChannelFormat::Quad).is_err());
        let v: serde_json::Value = serde_json::from_str(&m.state_json()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((v["master"]["format"].as_str(), v["master"]["channels"].as_u64()), (Some("5.1"), Some(6)));
    }

    #[test]
    fn the_masters_settings_survive_the_models_json() {
        let mut m = Multitrack::new_with_master("B", 48_000, BitDepthSetting::Int24, ChannelFormat::Surround51).unwrap_or_else(|e| panic!("{e}"));
        m.set_master_volume_db(-6.0).unwrap_or_else(|e| panic!("{e}"));
        m.set_master_mute(true).unwrap_or_else(|e| panic!("{e}"));
        let back = Session::from_json(&m.to_json().unwrap_or_else(|e| panic!("{e}"))).unwrap_or_else(|e| panic!("{e}"));
        let t = back.master().unwrap_or_else(|| panic!("master"));
        assert_eq!(
            (t.format, t.mixer.volume_db, t.mixer.mute, back.main_format()),
            (ChannelFormat::Surround51, -6.0, true, ChannelFormat::Surround51)
        );
        assert!(m.set_master_volume_db(f32::NAN).is_err());
    }

    #[test]
    fn a_five_one_track_is_made_beside_any_master() {
        // A 5.1 track is allowed in a stereo session too (main's per-track formats, #333): the
        // stereo master folds it down. The track's own format is 5.1 either way.
        let mut st = Multitrack::new("S", 48_000, BitDepthSetting::Int24).unwrap_or_else(|e| panic!("{e}"));
        let t = st.add_track(Some("Surround"), 6).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(st.session.track(t).map(|t| t.channels()), Some(6));
        let mut m = Multitrack::new_with_master("M", 48_000, BitDepthSetting::Int24, ChannelFormat::Surround51).unwrap_or_else(|e| panic!("{e}"));
        let t = m.add_track(Some("Surround"), 6).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(m.session.track(t).map(|t| t.channels()), Some(6));
        assert_eq!(m.track_ids(), vec![t]);
        assert!(m.add_track(None, 3).is_err());
    }

    #[test]
    fn master_volume_and_mute_apply_in_a_render() {
        let db = |d: f32| 10.0_f32.powf(d / 20.0);
        let (mut m, a, _) = two_tracks();
        m.add_clip_buffer(a, "dc", "dc.wav", dc(48_000, 1000, 2, 0.5), 0.0).unwrap_or_else(|e| panic!("{e}"));
        let r = crate::mtplay::render(&m, 0, 100);
        assert!((r[0][10] - 0.5).abs() < 1e-6 && (r[1][10] - 0.5).abs() < 1e-6, "{:?}", (r[0][10], r[1][10]));
        m.set_master_volume_db(-6.0).unwrap_or_else(|e| panic!("{e}"));
        let g = db(-6.0) * 0.5;
        assert!((crate::mtplay::render(&m, 0, 100)[0][10] - g).abs() < 1e-6, "master -6 dB");
        m.set_volume_db(a, -6.0).unwrap_or_else(|e| panic!("{e}"));
        assert!((crate::mtplay::render(&m, 0, 100)[0][10] - g * db(-6.0)).abs() < 1e-6, "track and master faders multiply");
    }

    #[test]
    fn master_mute_silences_a_render() {
        let (mut m, a, _) = two_tracks();
        m.add_clip_buffer(a, "dc", "dc.wav", dc(48_000, 1000, 2, 0.5), 0.0).unwrap_or_else(|e| panic!("{e}"));
        m.set_master_mute(true).unwrap_or_else(|e| panic!("{e}"));
        assert!(crate::mtplay::render(&m, 0, 100).iter().flatten().all(|&sample| sample == 0.0));
        assert_eq!(m.session.master().map(|t| t.mixer.volume_db), Some(0.0));
    }

    #[test]
    fn a_five_one_track_downmixes_into_a_stereo_master_and_stays_six_in_a_five_one_session() {
        let mut buf = dc(48_000, 100, 6, 0.0);
        buf.channels[2] = vec![1.0; 100];
        let k = std::f32::consts::FRAC_1_SQRT_2;
        let mut st = Multitrack::new("S", 48_000, BitDepthSetting::Int24).unwrap_or_else(|e| panic!("{e}"));
        let t = st.add_track(Some("Surround"), 6).unwrap_or_else(|e| panic!("{e}"));
        st.add_clip_buffer(t, "x", "x", buf.clone(), 0.0).unwrap_or_else(|e| panic!("{e}"));
        let r = crate::mtplay::render(&st, 0, 10);
        assert_eq!(r.len(), 2, "a stereo master");
        assert!((r[0][5] - k).abs() < 1e-6 && (r[1][5] - k).abs() < 1e-6, "the centre is -3 dB in both");
        let mut five = Multitrack::new_with_master("F", 48_000, BitDepthSetting::Int24, ChannelFormat::Surround51).unwrap_or_else(|e| panic!("{e}"));
        let t5 = five.add_track(None, 6).unwrap_or_else(|e| panic!("{e}"));
        five.add_clip_buffer(t5, "x", "x", buf, 0.0).unwrap_or_else(|e| panic!("{e}"));
        let r = crate::mtplay::render(&five, 0, 10);
        assert_eq!(r.len(), 6, "a 5.1 master");
        assert!((r[2][5] - 1.0).abs() < 1e-6 && r[0][5].abs() < 1e-6, "the centre stays on the centre channel");
    }

    #[test]
    fn replacing_a_source_keeps_clip_starts_and_trims_to_the_new_length() {
        let (mut m, a, b) = two_tracks();
        let c1 = m.add_clip_buffer(a, "Tone", "tone.wav", tone(48_000, 2.0, 2), 1.5).unwrap_or_else(|e| panic!("{e}"));
        m.add_clip_buffer(b, "Other", "o.wav", tone(48_000, 1.0, 1), 0.0).unwrap_or_else(|e| panic!("{e}"));
        let (id, src) = m.clip_source(a, 1).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(id, c1);
        assert!(m.clip_source(a, 2).is_err() && m.clip_source(a, 0).is_err());
        let mut audio = m.source_buffer(src).unwrap_or_else(|e| panic!("{e}"));
        for ch in &mut audio.channels {
            ch.drain(0..48_000);
        }
        audio.channels[0][0] = 0.75;
        let ch = m.replace_source_audio(src, audio).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((ch.old_frames, ch.new_frames, ch.trimmed, ch.removed), (96_000, 48_000, 1, 0));
        let c = &m.session.track(a).unwrap_or_else(|| panic!("track")).clips()[0];
        assert_eq!((c.start, c.length), (72_000, 48_000), "the start stays, the length is cut to the new source");
        assert_eq!(m.session.source(src).map(|s| s.frames), Some(48_000));
        assert_eq!(m.source_buffer(src).map(|b| (b.frames(), b.channels[0][0])), Ok((48_000, 0.75)));
        assert_eq!(m.clip_count(), 2, "the other source is untouched");
        let mut longer = m.source_buffer(src).unwrap_or_else(|e| panic!("{e}"));
        for ch in &mut longer.channels {
            ch.extend(std::iter::repeat_n(0.0, 96_000));
        }
        let ch = m.replace_source_audio(src, longer).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((ch.trimmed, ch.removed), (0, 0));
        assert_eq!(m.session.track(a).map(|t| t.clips()[0].length), Some(48_000), "growing never lengthens a clip");
    }

    #[test]
    fn a_clip_whose_offset_is_past_the_new_end_is_removed_and_bad_audio_is_refused() {
        let (mut m, a, _) = two_tracks();
        m.add_clip_buffer(a, "Tone", "tone.wav", tone(48_000, 1.0, 2), 0.0).unwrap_or_else(|e| panic!("{e}"));
        let (_, src) = m.clip_source(a, 1).unwrap_or_else(|e| panic!("{e}"));
        if let Some(c) = m.session.track_mut(a).and_then(|t| t.playlist_mut()).and_then(|p| p.clips.first_mut()) {
            c.content = soundcraft_model::ClipContent::Audio { source: src, offset: 24_000 };
            c.length = 24_000;
        }
        assert!(m.replace_source_audio(src, tone(44_100, 0.2, 2)).is_err(), "wrong rate");
        assert!(m.replace_source_audio(src, tone(48_000, 0.2, 1)).is_err(), "wrong channel count");
        assert!(m.replace_source_audio(src, ModelBuffer { sample_rate: 48_000, channels: vec![vec![], vec![]] }).is_err(), "empty");
        let ch = m.replace_source_audio(src, tone(48_000, 0.25, 2)).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((ch.removed, m.clip_count()), (1, 0));
    }

    #[test]
    fn the_source_wav_is_float_exact() {
        let (mut m, a, _) = two_tracks();
        m.add_clip_buffer(a, "Tone", "tone.wav", tone(48_000, 0.1, 2), 0.0).unwrap_or_else(|e| panic!("{e}"));
        let (_, src) = m.clip_source(a, 1).unwrap_or_else(|e| panic!("{e}"));
        let bytes = m.source_wav(src).unwrap_or_else(|e| panic!("{e}"));
        let (_, back) = soundcraft_audio_io::decode(&bytes, Some("wav")).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(Some(&back), m.session.pool.get(src).map(|a| &a.buffer));
        assert_eq!(m.source_name(src), "Tone");
    }

    #[test]
    fn a_clip_is_given_a_type_and_it_can_be_cleared() {
        let (mut m, a, _) = two_tracks();
        let c = m.add_clip_buffer(a, "V", "v.wav", tone(48_000, 0.1, 1), 0.0).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(m.clip_type(c), None);
        m.set_clip_type(&[c], Some(AudioType::Dialogue)).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(m.clip_type(c), Some(AudioType::Dialogue));
        m.set_clip_type(&[c], Some(AudioType::Music)).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(m.clip_type(c), Some(AudioType::Music), "types are exclusive: the last one wins");
        let v: serde_json::Value = serde_json::from_str(&m.state_json()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(v["tracks"][0]["clips"][0]["type"].as_str(), Some("music"));
        m.set_clip_type(&[c], None).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(m.clip_type(c), None);
        assert!(m.set_clip_type(&[ClipId(9999)], Some(AudioType::Sfx)).is_err());
        assert!(m.set_clip_type(&[], Some(AudioType::Sfx)).is_err());
        assert_eq!(AudioType::parse("SFX"), Ok(Some(AudioType::Sfx)));
        assert_eq!(AudioType::parse("none"), Ok(None));
        assert!(AudioType::parse("foley").is_err());
    }

    #[test]
    fn several_clips_are_assigned_at_once_and_a_bad_id_changes_nothing() {
        let (mut m, a, b) = two_tracks();
        let c1 = m.add_clip_buffer(a, "1", "1.wav", tone(48_000, 0.1, 1), 0.0).unwrap_or_else(|e| panic!("{e}"));
        let c2 = m.add_clip_buffer(a, "2", "2.wav", tone(48_000, 0.1, 1), 1.0).unwrap_or_else(|e| panic!("{e}"));
        let c3 = m.add_clip_buffer(b, "3", "3.wav", tone(48_000, 0.1, 1), 0.0).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(m.clip_at(a, 2), Ok(c2));
        assert!(m.clip_at(a, 0).is_err() && m.clip_at(a, 3).is_err());
        assert!(m.set_clip_type(&[c1, ClipId(9999)], Some(AudioType::Sfx)).is_err());
        assert_eq!(m.clip_type(c1), None, "all or nothing");
        m.set_clip_type(&[c1, c3], Some(AudioType::Ambience)).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((m.clip_type(c1), m.clip_type(c2), m.clip_type(c3)), (Some(AudioType::Ambience), None, Some(AudioType::Ambience)));
        assert_eq!(m.clips_of_type(AudioType::Ambience), vec![(a, c1), (b, c3)]);
    }

    #[test]
    fn the_type_filter_shows_only_that_type_and_removed_tracks_forget_types() {
        let (mut m, a, b) = two_tracks();
        let c1 = m.add_clip_buffer(a, "1", "1.wav", tone(48_000, 0.1, 1), 0.0).unwrap_or_else(|e| panic!("{e}"));
        let c2 = m.add_clip_buffer(b, "2", "2.wav", tone(48_000, 0.1, 1), 0.0).unwrap_or_else(|e| panic!("{e}"));
        m.set_clip_type(&[c1], Some(AudioType::Dialogue)).unwrap_or_else(|e| panic!("{e}"));
        assert!(m.clip_visible(c1) && m.clip_visible(c2), "no filter shows everything");
        m.type_filter = Some(AudioType::Dialogue);
        assert!(m.clip_visible(c1) && !m.clip_visible(c2));
        m.type_filter = Some(AudioType::Music);
        assert!(!m.clip_visible(c1));
        assert!(m.state_json().contains(r#""filter":"music""#));
        m.remove_track(a).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(m.clip_type(c1), None);
    }

    trait ErrText {
        fn unwrap_or_default_err(self) -> String;
    }
    impl<T> ErrText for Result<T, MtError> {
        fn unwrap_or_default_err(self) -> String {
            self.err().map(|e| e.0).unwrap_or_default()
        }
    }

    #[test]
    fn markers_and_ranges_are_added_renamed_deleted_in_time_order() {
        let mut mt = Multitrack::new("s", 48_000, BitDepthSetting::Int24).unwrap();
        assert_eq!(mt.add_marker(None, 5.0, None).unwrap(), 1);
        assert_eq!(mt.add_marker(Some("Intro"), 1.0, Some(3.0)).unwrap(), 1, "sorted by start");
        let j = mt.markers_json();
        assert_eq!(j[0]["name"], "Intro");
        assert_eq!(j[0]["range"], true);
        assert_eq!(j[1]["name"], "Marker 1");
        assert_eq!(j[1]["range"], false);
        mt.rename_marker(2, "Chorus").unwrap();
        assert_eq!(mt.markers_json()[1]["name"], "Chorus");
        assert!(mt.rename_marker(3, "x").is_err());
        assert!(mt.rename_marker(1, "  ").is_err());
        mt.delete_marker(1).unwrap();
        assert_eq!(mt.marker_count(), 1);
        assert!(mt.delete_marker(2).is_err());
        assert!(mt.add_marker(None, -1.0, None).is_err());
        assert!(mt.add_marker(None, 4.0, Some(2.0)).is_err());
        assert!(mt.add_marker(None, f64::NAN, None).is_err());
    }

    #[test]
    fn markers_come_from_the_playhead_and_the_selection() {
        let mut mt = Multitrack::new("s", 48_000, BitDepthSetting::Int24).unwrap();
        mt.set_playhead(2.5).unwrap();
        mt.add_marker_at_playhead().unwrap();
        assert_eq!(mt.markers_json()[0]["start"], 2.5);
        mt.set_selection(9.0, 6.0).unwrap();
        let i = mt.add_marker_from_selection().unwrap();
        let m = &mt.markers_json()[i - 1];
        assert_eq!((m["start"].as_f64(), m["end"].as_f64(), m["range"].as_bool()), (Some(6.0), Some(9.0), Some(true)));
        mt.set_selection(1.0, 1.0).unwrap();
        assert_eq!(mt.selection_seconds(), None);
        mt.add_marker_from_selection().unwrap();
        assert_eq!(mt.marker_count(), 3, "a point selection makes a marker at the playhead");
    }

    #[test]
    fn next_and_previous_move_the_playhead_between_marker_starts() {
        let mut mt = Multitrack::new("s", 48_000, BitDepthSetting::Int24).unwrap();
        for t in [1.0, 4.0, 8.0] {
            mt.add_marker(None, t, None).unwrap();
        }
        assert!(mt.prev_marker().is_err());
        assert_eq!(mt.next_marker().unwrap(), 1);
        assert_eq!(mt.playhead_seconds(), 1.0);
        assert_eq!(mt.next_marker().unwrap(), 2);
        assert_eq!(mt.next_marker().unwrap(), 3);
        assert!(mt.next_marker().is_err());
        assert_eq!(mt.playhead_seconds(), 8.0);
        assert_eq!(mt.prev_marker().unwrap(), 2);
        mt.set_playhead(4.5).unwrap();
        assert_eq!(mt.prev_marker().unwrap(), 2);
        assert_eq!(mt.playhead_seconds(), 4.0);
    }

    #[test]
    fn markers_survive_the_model_json_round_trip() {
        let mut mt = Multitrack::new("s", 48_000, BitDepthSetting::Int24).unwrap();
        mt.add_marker(Some("A"), 1.0, Some(2.0)).unwrap();
        let back = Session::from_json(&mt.to_json().unwrap()).unwrap();
        assert_eq!(back.markers.len(), 1);
        assert_eq!(back.markers[0].name, "A");
    }
}
