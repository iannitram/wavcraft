//! Clip grouping, z-order stacking, nudging, looping, and vari-speed stretch.

mod timing;

use super::super::{MtError, Multitrack, err};
use super::render_prep::{clip_z_in, z_key};
use soundcraft_model::{ClipId, TrackId};

impl Multitrack {
    /// The clips in `clip`'s group (just `clip` when it has none).
    pub fn group_members(&self, clip: ClipId) -> Vec<ClipId> {
        match self.clip(clip).and_then(|c| c.group) {
            Some(g) => self.session.all_clips().filter(|c| c.group == Some(g)).map(|c| c.id).collect(),
            None => vec![clip],
        }
    }

    /// Assign or clear the group identifier on each clip in `clips`.
    fn set_group(&mut self, clips: &[ClipId], group: Option<u64>) {
        for id in clips {
            if let Some(c) = self.session.find_clip_mut(*id) {
                c.group = group;
            }
        }
    }

    /// Groups > Group Clips: two or more clips become one group. Returns the group's id.
    pub fn group_clips(&mut self, clips: &[ClipId]) -> Result<u64, MtError> {
        let found: Vec<ClipId> = clips.iter().copied().filter(|c| self.clip(*c).is_some()).collect();
        if found.len() < 2 {
            return err("select two or more clips to group them");
        }
        let g = self.session.alloc();
        self.set_group(&found, Some(g));
        Ok(g)
    }

    /// Groups > Ungroup Selected Clips: the groups of these clips are dissolved.
    pub fn ungroup_clips(&mut self, clips: &[ClipId]) {
        let all: Vec<ClipId> = clips.iter().flat_map(|c| self.group_members(*c)).collect();
        self.set_group(&all, None);
    }

    /// Groups > Remove Focus Clip from Group; a group left with one clip is dissolved.
    pub fn remove_from_group(&mut self, clip: ClipId) {
        let members = self.group_members(clip);
        self.set_group(&[clip], None);
        let rest: Vec<ClipId> = members.into_iter().filter(|c| *c != clip).collect();
        if rest.len() == 1 {
            self.set_group(&rest, None);
        }
    }

    /// Z-order of `clip` on its track (higher sits in front).
    pub fn clip_z(&self, clip: ClipId) -> i64 {
        clip_z_in(&self.session, clip)
    }

    /// Clip > Bring Clip to Front: place `clips` in front of every other clip on their tracks.
    pub fn bring_clips_to_front(&mut self, clips: &[ClipId]) -> usize {
        let mut changed = 0;
        for &cid in clips {
            let Some(tid) = self.clip_track(cid) else { continue };
            let max_z = self.session.track(tid).map(|t| t.clips().iter().map(|c| self.clip_z(c.id)).max().unwrap_or(0)).unwrap_or(0);
            let cur = self.clip_z(cid);
            if cur <= max_z {
                self.session.edit.values.insert(z_key(cid), (max_z + 1) as f64);
                changed += 1;
            }
        }
        changed
    }

    /// Clip > Send Clip to Back: place `clips` behind every other clip on their tracks.
    pub fn send_clips_to_back(&mut self, clips: &[ClipId]) -> usize {
        let mut changed = 0;
        for &cid in clips {
            let Some(tid) = self.clip_track(cid) else { continue };
            let min_z = self.session.track(tid).map(|t| t.clips().iter().map(|c| self.clip_z(c.id)).min().unwrap_or(0)).unwrap_or(0);
            let cur = self.clip_z(cid);
            if cur >= min_z {
                self.session.edit.values.insert(z_key(cid), (min_z - 1) as f64);
                changed += 1;
            }
        }
        changed
    }

    /// Clip > Nudge Left / Nudge Right: shift `clips` (skipping time-locked clips) by `delta_samples`.
    pub fn nudge_clips(&mut self, clips: &[ClipId], delta_samples: i64) -> usize {
        if delta_samples == 0 {
            return 0;
        }
        let mut touched_tracks: Vec<TrackId> = Vec::new();
        let mut moved = 0;
        for &cid in clips {
            let Some(tid) = self.clip_track(cid) else { continue };
            if let Some(c) = self.session.find_clip_mut(cid)
                && !c.time_locked
            {
                let next = (c.start.saturating_add(delta_samples)).max(0);
                if next != c.start {
                    c.start = next;
                    moved += 1;
                    if !touched_tracks.contains(&tid) {
                        touched_tracks.push(tid);
                    }
                }
            }
        }
        for tid in touched_tracks {
            if let Some(pl) = self.session.track_mut(tid).and_then(|t| t.playlist_mut()) {
                pl.sort();
            }
        }
        moved
    }
}
