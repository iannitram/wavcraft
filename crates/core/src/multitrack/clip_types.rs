//! Essential Sound clip audio-type tags, type filtering, and hit-testing visible clips.

use soundcraft_model::{ClipId, TrackId, TrackKind};

use super::{AudioType, MtError, Multitrack, err};

impl Multitrack {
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
}
