//! Clip duplication, merging, and in-place time-selection silencing.

use std::sync::Arc;

use soundcraft_model::{ChannelFormat, Clip, ClipContent, ClipId, Source, SourceAudio, SourceId, TrackId, TrackKind};

use crate::mixdown::{MixdownOptions, render_to_buffer};
use crate::multitrack::{MAX_IMPORT_SAMPLES, ModelBuffer, MtError, Multitrack, err, fit_channels};

impl Multitrack {
    /// Clip > Convert To Unique Copy: clone `clip`'s underlying audio buffer into a new independent
    /// `SourceId` so future edits to this clip do not affect sibling clips sharing the original file.
    pub fn convert_clip_to_unique(&mut self, clip: ClipId) -> Result<SourceId, MtError> {
        let Some(c) = self.clip(clip).cloned() else { return err("no such clip") };
        let ClipContent::Audio { source, offset } = c.content else { return err("only audio clips can be converted to a unique copy") };
        let audio = self.source_buffer(source)?;
        let base_name = self.source_name(source);
        let new_name = format!("{base_name} (Unique)");
        let frames = audio.frames();
        let channels = u16::try_from(audio.num_channels()).unwrap_or(2);
        let rate = audio.sample_rate;
        let new_src = SourceId(self.session.alloc());
        self.session.sources.push(Source {
            id: new_src,
            name: new_name.clone(),
            path: new_name.clone(),
            channels,
            frames: frames as u64,
            sample_rate: rate,
            format: soundcraft_audio_io::FileFormat::Wav,
            time_reference: 0,
            unsaved: true,
        });
        self.session.pool.insert(new_src, Arc::new(SourceAudio::new(audio)));
        if let Some(cm) = self.session.find_clip_mut(clip) {
            cm.content = ClipContent::Audio { source: new_src, offset };
            if !cm.name.ends_with(" (Unique)") {
                cm.name = format!("{} (Unique)", cm.name);
            }
        }
        Ok(new_src)
    }

    /// Clip > Merge Clips: render selected audio clips per track into a single merged audio clip,
    /// replacing the originals. Requires at least two audio clips on at least one track.
    pub fn merge_clips(&mut self, clips: &[ClipId]) -> Result<Vec<ClipId>, MtError> {
        let mut by_track: Vec<(TrackId, Vec<ClipId>)> = Vec::new();
        for &cid in clips {
            let Some((tid, c)) = self.session.find_clip(cid) else { continue };
            if !c.is_audio() {
                continue;
            }
            if let Some((_, list)) = by_track.iter_mut().find(|(t, _)| *t == tid) {
                if !list.contains(&cid) {
                    list.push(cid);
                }
            } else {
                by_track.push((tid, vec![cid]));
            }
        }
        by_track.retain(|(_, list)| list.len() >= 2);
        if by_track.is_empty() {
            return err("select two or more audio clips on the same track to merge");
        }
        let rate = self.session.sample_rate;
        let mut merged_ids = Vec::new();
        for (tid, list) in by_track {
            let Some(track_fmt) = self.session.track(tid).map(|t| t.format) else { continue };
            let (Some(lo), Some(hi)) = (
                list.iter().filter_map(|id| self.clip(*id)).map(|c| c.start).min(),
                list.iter().filter_map(|id| self.clip(*id)).map(Clip::end).max(),
            ) else {
                continue;
            };
            let first_name = list
                .iter()
                .filter_map(|id| self.clip(*id))
                .min_by_key(|c| c.start)
                .map_or_else(|| "Merged".to_string(), |c| format!("{} (Merged)", c.name));
            // Isolate only these clips on a neutral copy of the track so track volume/pan are not baked in.
            let mut render_s = self.session.clone();
            for t in &mut render_s.tracks {
                if t.id == tid {
                    t.mixer.volume_db = 0.0;
                    t.mixer.mute = false;
                    t.mixer.solo = false;
                    t.mixer.inserts.iter_mut().for_each(|i| *i = None);
                    t.mixer.sends.iter_mut().for_each(|s| *s = None);
                    t.mixer.output = soundcraft_model::Route::Main;
                    if t.format == ChannelFormat::Stereo {
                        t.mixer.pan = vec![-1.0, 1.0];
                    }
                } else if t.kind == TrackKind::Master {
                    t.mixer.volume_db = 0.0;
                    t.mixer.mute = false;
                    t.mixer.inserts.iter_mut().for_each(|i| *i = None);
                } else {
                    t.mixer.mute = true;
                }
            }
            let opts = MixdownOptions { only_clips: Some(list.clone()), normalize_db: None, range: Some((lo, hi)), ..MixdownOptions::default() };
            let (planes, _) = render_to_buffer(&render_s, &opts, MAX_IMPORT_SAMPLES)?;
            let buf = fit_channels(ModelBuffer { sample_rate: rate.hz(), channels: planes }, track_fmt)?;
            for cid in &list {
                let _ = self.delete_clip(*cid);
            }
            let new_clip = self.add_clip_buffer(tid, &first_name, &format!("{first_name}.wav"), buf, rate.seconds(lo))?;
            self.bring_clips_to_front(&[new_clip]);
            merged_ids.push(new_clip);
        }
        Ok(merged_ids)
    }

    /// Clip > Silence Time Selection in Selected Clips: split overlapping selected clips at `[a, b)`
    /// and remove the inner slice without rippling surrounding clips.
    pub fn silence_selection_in_clips(&mut self, clips: &[ClipId], a: i64, b: i64) -> Result<usize, MtError> {
        if a < 0 || b <= a {
            return err("make a time selection first");
        }
        let targets: Vec<(TrackId, ClipId, i64, i64)> = clips
            .iter()
            .filter_map(|id| {
                let (t, c) = self.session.find_clip(*id)?;
                (c.start < b && c.end() > a).then_some((t, c.id, c.start, c.end()))
            })
            .collect();
        let mut count = 0;
        for (track, id, start, end) in targets {
            let mid = if start < a { self.split_clip(track, id, a)? } else { id };
            if end > b {
                self.split_clip(track, mid, b)?;
            }
            self.delete_clip(mid)?;
            count += 1;
        }
        Ok(count)
    }
}
