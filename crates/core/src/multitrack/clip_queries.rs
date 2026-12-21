//! Clip splitting, positional clip lookup, and clip tempo/gain property editing.

use soundcraft_model::{ClipId, TrackId};

use super::{BPM_RANGE, ClipProps, ClipTempo, MtError, Multitrack, clean_name, err};

impl Multitrack {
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

    /// The factor that would make the clip follow the session's tempo (session BPM over the
    /// clip's), or `None` with no clip tempo. Reported only; applying it is C206.
    pub fn follow_ratio(&self, clip: ClipId) -> Option<f64> {
        let bpm = self.tempo_meta.get(&clip)?.bpm?;
        Some(self.tempo_bpm() / bpm)
    }
}
