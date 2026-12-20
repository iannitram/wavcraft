use std::collections::BTreeMap;

use soundcraft_model::{ChannelFormat, ClipContent, SourceId, TrackId, TrackKind};

use super::super::{MtError, Multitrack, err};
use super::names::{check_name_conflicts, split_name};
use super::sources::check_clip_audio;

impl Multitrack {
    /// Splits the stereo audio track `id` into a hard-panned mono pair `(left_id, right_id)` in its place.
    /// Rejects missing, non-audio, non-stereo, name-colliding, or incomplete-audio tracks without modifying state.
    pub fn split_to_mono(&mut self, id: TrackId) -> Result<(TrackId, TrackId), MtError> {
        let Some(i) = self.session.track_index(id) else { return err("no such track") };
        let old = self.session.tracks[i].clone();

        if old.kind != TrackKind::Audio {
            return err(format!("track {:?} is not an audio track", old.name));
        }
        if old.format != ChannelFormat::Stereo {
            return err(format!("track {:?} is {}; only a stereo track can be split", old.name, old.format.label()));
        }

        let (ln, rn) = (split_name(&old.name, 'L'), split_name(&old.name, 'R'));
        check_name_conflicts(&self.session.tracks, old.id, &ln, &rn)?;
        check_clip_audio(self, &old)?;

        let mut made: BTreeMap<SourceId, (SourceId, SourceId)> = BTreeMap::new();
        let mut left = old.clone();
        let mut right = old.clone();
        let lid = TrackId(self.session.alloc());
        let rid = TrackId(self.session.alloc());

        left.id = lid;
        right.id = rid;
        left.name = ln;
        right.name = rn;
        left.format = ChannelFormat::Mono;
        right.format = ChannelFormat::Mono;
        left.mixer.pan = vec![-1.0];
        right.mixer.pan = vec![1.0];
        left.mixer.record_arm = false;
        left.mixer.input_monitor = false;
        right.mixer.record_arm = false;
        right.mixer.input_monitor = false;

        for (p, playlist) in old.playlists.iter().enumerate() {
            for (k, clip) in playlist.clips.iter().enumerate() {
                if clip.is_audio() {
                    let Some(src) = clip.source() else { continue };
                    let (ls, rs) = match made.get(&src).copied() {
                        Some(ids) => ids,
                        None => {
                            let new_ids = self.mono_sources(src)?;
                            made.insert(src, new_ids);
                            new_ids
                        }
                    };
                    let ClipContent::Audio { offset, .. } = clip.content else { continue };
                    let mut lc = clip.clone();
                    lc.id = self.session.new_clip_id();
                    lc.content = ClipContent::Audio { source: ls, offset };
                    let mut rc = clip.clone();
                    rc.id = self.session.new_clip_id();
                    rc.content = ClipContent::Audio { source: rs, offset };
                    left.playlists[p].clips[k] = lc;
                    right.playlists[p].clips[k] = rc;
                } else {
                    let mut lc = clip.clone();
                    lc.id = self.session.new_clip_id();
                    let mut rc = clip.clone();
                    rc.id = self.session.new_clip_id();
                    left.playlists[p].clips[k] = lc;
                    right.playlists[p].clips[k] = rc;
                }
            }
        }

        self.session.tracks[i] = left;
        self.session.tracks.insert(i + 1, right);
        self.takes.retain(|k| k.track != id);

        for (old_src_id, _) in made {
            if self.session.clips_using(old_src_id).next().is_none() {
                self.session.sources.retain(|x| x.id != old_src_id);
                self.session.pool.remove(old_src_id);
            }
        }

        Ok((lid, rid))
    }
}
