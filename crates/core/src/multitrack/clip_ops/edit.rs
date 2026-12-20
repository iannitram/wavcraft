//! Clip placement, moving, deletion, ripple delete, clipboard copy/paste, track duplication,
//! empty-track cleanup, and playhead splitting.

use super::super::{MtError, Multitrack, err};
use soundcraft_model::{Clip, ClipId, TrackId, TrackKind};

/// Clips copied to the Multitrack clipboard: each with how many clip-holding tracks below the
/// top copied one it sat, and its start made relative to the earliest copied clip.
pub type ClipboardClips = Vec<(usize, Clip)>;

impl Multitrack {
    /// The track a clip is on.
    pub fn clip_track(&self, clip: ClipId) -> Option<TrackId> {
        self.session.find_clip(clip).map(|(t, _)| t)
    }

    /// A clip by id.
    pub fn clip(&self, clip: ClipId) -> Option<&Clip> {
        self.session.find_clip(clip).map(|(_, c)| c)
    }

    /// The tracks that hold clips of `kind` (audio or video), top to bottom.
    pub fn clip_tracks(&self, kind: TrackKind) -> Vec<TrackId> {
        self.session.tracks.iter().filter(|t| t.kind == kind && t.playlist().is_some()).map(|t| t.id).collect()
    }

    /// Whether `clip` may sit on `track`: an audio clip on an audio track, a video clip on a
    /// video track.
    pub fn can_hold(&self, clip: ClipId, track: TrackId) -> bool {
        let (Some(from), Some(to)) = (self.clip_track(clip).and_then(|t| self.session.track(t)), self.session.track(track)) else { return false };
        from.kind == to.kind && matches!(to.kind, TrackKind::Audio | TrackKind::Video) && to.playlist().is_some()
    }

    /// Move `clip` to start at `start` on `track` (the Move tool's drag). A clip Locked in Time
    /// keeps its start; a start before the session's is taken as 0.
    pub fn move_clip(&mut self, clip: ClipId, track: TrackId, start: i64) -> Result<(), MtError> {
        let Some(from) = self.clip_track(clip) else { return err("no such clip") };
        if !self.can_hold(clip, track) {
            return err("that track cannot hold this clip");
        }
        let Some(mut c) = self.take_clip(from, clip) else { return err("no such clip") };
        if !c.time_locked {
            c.start = start.max(0);
        }
        let Some(pl) = self.session.track_mut(track).and_then(|t| t.playlist_mut()) else { return err("that track cannot hold this clip") };
        pl.clips.push(c);
        pl.sort();
        self.bring_clips_to_front(&[clip]);
        Ok(())
    }

    /// Remove a clip from whichever playlist of `track` holds it, and return it.
    fn take_clip(&mut self, track: TrackId, clip: ClipId) -> Option<Clip> {
        let t = self.session.track_mut(track)?;
        for pl in &mut t.playlists {
            if let Some(i) = pl.clips.iter().position(|c| c.id == clip) {
                return Some(pl.clips.remove(i));
            }
        }
        None
    }

    /// Delete a clip and forget what is kept beside it (its type and tempo).
    pub fn delete_clip(&mut self, clip: ClipId) -> Result<(), MtError> {
        let Some(track) = self.clip_track(clip) else { return err("no such clip") };
        self.take_clip(track, clip);
        self.clip_types.remove(&clip);
        self.tempo_meta.remove(&clip);
        Ok(())
    }

    /// Ripple Delete > Selected Clips: delete the clips and pull every later clip on their tracks
    /// left by each deleted clip's length. Returns how many clips were deleted.
    pub fn ripple_delete_clips(&mut self, clips: &[ClipId]) -> usize {
        let mut gone: Vec<(TrackId, i64, i64)> =
            clips.iter().filter_map(|id| Some((self.clip_track(*id)?, self.clip(*id)?.end(), self.clip(*id)?.length))).collect();
        // Last first, so each shift leaves the earlier deletions' positions alone.
        gone.sort_by_key(|(_, end, _)| std::cmp::Reverse(*end));
        let mut n = 0;
        for id in clips {
            if self.delete_clip(*id).is_ok() {
                n += 1;
            }
        }
        for (track, end, len) in gone {
            self.shift_after(track, end, -len);
        }
        n
    }

    /// Move every clip on `track` that starts at or after `at` by `by` samples.
    fn shift_after(&mut self, track: TrackId, at: i64, by: i64) {
        if let Some(t) = self.session.track_mut(track) {
            for pl in &mut t.playlists {
                for c in pl.clips.iter_mut().filter(|c| c.start >= at) {
                    c.start = (c.start + by).max(0);
                }
                pl.sort();
            }
        }
    }

    /// Ripple Delete > Time Selection: cut `a..b` out of the clips on `tracks` (only the clips in
    /// `only`, when given) and pull everything after `b` on those tracks left to `a`. Clips that
    /// cross an edge are split there first. Returns how many clips (or parts) were deleted.
    pub fn ripple_delete_time(&mut self, tracks: &[TrackId], a: i64, b: i64, only: Option<&[ClipId]>) -> Result<usize, MtError> {
        if a < 0 || b <= a {
            return err("make a time selection first");
        }
        let mut n = 0;
        for &track in tracks {
            let Some(t) = self.session.track(track) else { continue };
            if !matches!(t.kind, TrackKind::Audio | TrackKind::Video) {
                continue;
            }
            let hit: Vec<(ClipId, i64, i64)> = t
                .clips()
                .iter()
                .filter(|c| c.start < b && c.end() > a && only.is_none_or(|o| o.contains(&c.id)))
                .map(|c| (c.id, c.start, c.end()))
                .collect();
            for (id, start, end) in hit {
                let mid = if start < a { self.split_clip(track, id, a)? } else { id };
                if end > b {
                    self.split_clip(track, mid, b)?;
                }
                self.delete_clip(mid)?;
                n += 1;
            }
            self.shift_after(track, b, a - b);
        }
        Ok(n)
    }

    /// Copy clips for the clipboard (see [`ClipboardClips`]), top track and earliest start first.
    pub fn copy_clips(&self, clips: &[ClipId]) -> ClipboardClips {
        let order: Vec<TrackId> = self.session.tracks.iter().filter(|t| t.playlist().is_some()).map(|t| t.id).collect();
        let mut picked: Vec<(usize, Clip)> = clips
            .iter()
            .filter_map(|id| {
                let (t, c) = self.session.find_clip(*id)?;
                Some((order.iter().position(|x| *x == t)?, c.clone()))
            })
            .collect();
        let (Some(top), Some(first)) = (picked.iter().map(|(i, _)| *i).min(), picked.iter().map(|(_, c)| c.start).min()) else { return Vec::new() };
        for (i, c) in &mut picked {
            *i -= top;
            c.start -= first;
        }
        picked.sort_by_key(|(i, c)| (*i, c.start));
        picked
    }

    /// Paste clipboard clips with the earliest at `at` and the top one on `track`; the others go on
    /// the tracks below it that can hold them (the last such track when they run out). The clips get
    /// new ids. Clips whose audio is not in this session are skipped. Returns the new clips.
    pub fn paste_clips(&mut self, clips: &[(usize, Clip)], track: TrackId, at: i64) -> Result<Vec<ClipId>, MtError> {
        let Some(kind) = self.session.track(track).map(|t| t.kind) else { return err("no such track") };
        let targets: Vec<TrackId> = self.clip_tracks(kind);
        let Some(first) = targets.iter().position(|t| *t == track) else { return err("that track cannot hold clips") };
        let mut made = Vec::new();
        for (offset, c) in clips {
            let present = c.source().is_none_or(|s| self.session.sources.iter().any(|x| x.id == s));
            if !present || (kind == TrackKind::Video) != c.is_video() {
                continue;
            }
            let Some(&to) = targets.get(first + offset).or(targets.last()) else { continue };
            let mut copy = c.clone();
            copy.id = self.session.new_clip_id();
            copy.start = at.max(0) + c.start;
            copy.group = None;
            if let Some(pl) = self.session.track_mut(to).and_then(|t| t.playlist_mut()) {
                pl.clips.push(copy.clone());
                pl.sort();
                if let Some(ty) = self.clip_types.get(&c.id).copied() {
                    self.clip_types.insert(copy.id, ty);
                }
                made.push(copy.id);
            }
        }
        if made.is_empty() {
            return err("there is nothing on the clipboard to paste here");
        }
        Ok(made)
    }

    /// Track > Duplicate Selected Track: a copy of an audio track (its mixer and its clips, the
    /// clips with new ids) right below it, named "<name> Copy".
    pub fn duplicate_track(&mut self, id: TrackId) -> Result<TrackId, MtError> {
        let Some(t) = self.session.track(id).cloned() else { return err("no such track") };
        if t.kind != TrackKind::Audio {
            return err("only an audio track can be duplicated");
        }
        let name = self.session.unique_track_name(&format!("{} Copy", t.name));
        let new_id = self.session.add_track(TrackKind::Audio, t.format, Some(&name));
        let mut clips = Vec::new();
        for c in t.clips() {
            let mut copy = c.clone();
            copy.id = self.session.new_clip_id();
            copy.group = None;
            clips.push(copy);
        }
        let Some(i) = self.session.track_index(new_id) else { return err("no such track") };
        let mut new_track = self.session.tracks.remove(i);
        new_track.mixer = t.mixer.clone();
        new_track.mixer.record_arm = false;
        new_track.height = t.height;
        if let Some(pl) = new_track.playlist_mut() {
            pl.clips = clips;
            pl.sort();
        }
        let at = self.session.track_index(id).map_or(self.session.tracks.len(), |k| k + 1);
        self.session.tracks.insert(at.min(self.session.tracks.len()), new_track);
        Ok(new_id)
    }

    /// Track > Delete Empty Tracks: remove every audio track with no clips. Returns how many.
    pub fn delete_empty_tracks(&mut self) -> usize {
        let empty: Vec<TrackId> = self
            .session
            .tracks
            .iter()
            .filter(|t| t.kind == TrackKind::Audio && t.playlists.iter().all(|p| p.clips.is_empty()))
            .map(|t| t.id)
            .collect();
        empty.into_iter().filter(|id| self.remove_track(*id).is_ok()).count()
    }

    /// Split All Clips under Playhead: split every clip that `at` falls strictly inside.
    /// Returns how many were split.
    pub fn split_all_at(&mut self, at: i64) -> usize {
        let hit: Vec<(TrackId, ClipId)> =
            self.session.tracks.iter().flat_map(|t| t.clips().iter().filter(|c| c.start < at && c.end() > at).map(move |c| (t.id, c.id))).collect();
        hit.into_iter().filter(|(t, c)| self.split_clip(*t, *c, at).is_ok()).count()
    }

    /// Duplicate `clips` onto `track` at `at`, making each audio copy a unique source when `unique`
    /// is true (used by Alt+drag and right-drag Copy Here / Copy Unique Here).
    pub fn duplicate_clips_to(&mut self, clips: &[ClipId], track: TrackId, at: i64, unique: bool) -> Result<Vec<ClipId>, MtError> {
        let copied = self.copy_clips(clips);
        let made = self.paste_clips(&copied, track, at)?;
        if unique {
            for &cid in &made {
                let _ = self.convert_clip_to_unique(cid);
            }
        }
        self.bring_clips_to_front(&made);
        Ok(made)
    }
}
