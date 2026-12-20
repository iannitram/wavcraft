//! Clip placement, moving, deletion, ripple delete, clipboard copy/paste, track duplication,
//! empty-track cleanup, and playhead splitting.

mod clipboard;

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
}
