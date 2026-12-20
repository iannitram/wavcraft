//! Clipboard copy/paste, track duplication, empty-track cleanup, and playhead splitting.

use super::ClipboardClips;
use crate::multitrack::{MtError, Multitrack, err};
use soundcraft_model::{Clip, ClipId, TrackId, TrackKind};

impl Multitrack {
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
