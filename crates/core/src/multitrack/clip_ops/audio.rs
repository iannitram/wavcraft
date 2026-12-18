//! Clip audio processing: unique copies, bouncing/merging, silencing selections, loudness
//! matching, media relinking, silence insertion, typed markers, and destructive clip racks.

use std::path::Path;
use std::sync::Arc;

use super::super::{MAX_IMPORT_SAMPLES, ModelBuffer, MtError, Multitrack, err, fit_channels, read_audio_file, resample_model_buffer};
use crate::mixdown::{MixdownOptions, render_to_buffer};
use crate::rack::{RackConfig, RackProcessor};
use soundcraft_dsp::meter::LoudnessMeter;
use soundcraft_model::{ChannelFormat, Clip, ClipContent, ClipId, MarkerKind, Source, SourceAudio, SourceId, TrackId, TrackKind};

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

    /// Integrated loudness (ITU-R BS.1770 LUFS) of a clip over its trimmed audio window, accounting
    /// for its current `gain_db`. Returns `None` for silent or non-audio clips.
    pub fn measure_clip_lufs(&self, clip: ClipId) -> Option<f64> {
        let c = self.clip(clip)?;
        let ClipContent::Audio { source, offset } = c.content else { return None };
        let audio = self.session.pool.get(source)?;
        let chs = audio.buffer.channels.len();
        if chs == 0 || c.length <= 0 {
            return None;
        }
        let start = usize::try_from(offset.max(0)).ok()?;
        let frames = audio.frames();
        if start >= frames {
            return None;
        }
        let len = usize::try_from(c.length).unwrap_or(0).min(frames - start);
        if len == 0 {
            return None;
        }
        let gain = 10f32.powf(c.gain_db / 20.0);
        let mut meter = LoudnessMeter::new(audio.buffer.sample_rate as f32, chs);
        const CHUNK: usize = 4096;
        let mut block: Vec<Vec<f32>> = vec![vec![0.0; CHUNK]; chs];
        let mut at = 0;
        while at < len {
            let n = (len - at).min(CHUNK);
            for (ci, dst) in block.iter_mut().enumerate() {
                let src = &audio.buffer.channels[ci][start + at..start + at + n];
                for (d, &s) in dst.iter_mut().zip(src) {
                    *d = s * gain;
                }
            }
            meter.process(&block, n);
            at += n;
        }
        let lufs = f64::from(meter.integrated_lufs());
        (lufs.is_finite() && lufs > -120.0).then_some(lufs)
    }

    /// Clip > Match Clip Loudness: adjust each selected audio clip's `gain_db` so its integrated
    /// loudness matches `target_lufs`. Returns how many clips were adjusted.
    pub fn match_clips_loudness(&mut self, clips: &[ClipId], target_lufs: f64) -> Result<usize, MtError> {
        if !target_lufs.is_finite() || !(-60.0..=-1.0).contains(&target_lufs) {
            return err("target loudness must be between -60 and -1 LUFS");
        }
        let mut adjusted = 0;
        for &cid in clips {
            let Some(lufs) = self.measure_clip_lufs(cid) else { continue };
            let delta = (target_lufs - lufs) as f32;
            if let Some(c) = self.session.find_clip_mut(cid) {
                c.gain_db = (c.gain_db + delta).clamp(-60.0, 24.0);
                adjusted += 1;
            }
        }
        if adjusted == 0 {
            return err("no audible selected clips to match");
        }
        Ok(adjusted)
    }

    /// Clip > Link Media: replace `clip`'s underlying audio source with `path`, resampling and
    /// fitting channels to the track cleanly.
    pub fn relink_clip_media(&mut self, clip: ClipId, path: &Path) -> Result<SourceId, MtError> {
        let Some((tid, c)) = self.session.find_clip(clip).map(|(t, c)| (t, c.clone())) else { return err("no such clip") };
        let ClipContent::Audio { source, .. } = c.content else { return err("only audio clips can link media") };
        let format = self.session.track(tid).map_or(ChannelFormat::Stereo, |t| t.format);
        let decoded = read_audio_file(path)?;
        let resampled = resample_model_buffer(decoded, self.rate())?;
        let fitted = fit_channels(resampled, format)?;
        let new_frames = fitted.frames() as i64;
        let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("Clip").to_string();
        let abs = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        let _ = self.replace_source_audio(source, fitted)?;
        if let Some(src) = self.session.sources.iter_mut().find(|s| s.id == source) {
            src.name = name.clone();
            src.path = abs.to_string_lossy().into_owned();
        }
        if let Some(cm) = self.session.find_clip_mut(clip) {
            cm.name = name;
            if cm.length > new_frames && new_frames > 0 {
                cm.length = new_frames;
            }
        }
        Ok(source)
    }

    /// Insert > Silence: place a silent clip of `duration_secs` on `track` at `at_seconds`.
    pub fn add_silence_clip(&mut self, track: TrackId, at_seconds: f64, duration_secs: f64) -> Result<ClipId, MtError> {
        if !duration_secs.is_finite() || duration_secs <= 0.0 || duration_secs > 3600.0 {
            return err("silence duration must be between 0.01 and 3600 seconds");
        }
        let ch = self.session.track(track).map_or(2, |t| t.channels().max(1));
        let frames = (duration_secs * f64::from(self.rate())).round().max(1.0) as usize;
        if (frames as u64).saturating_mul(ch as u64) > MAX_IMPORT_SAMPLES {
            return err("requested silence exceeds clip memory limit");
        }
        let audio = ModelBuffer { sample_rate: self.rate(), channels: vec![vec![0.0; frames]; ch] };
        self.add_clip_buffer(track, "Silence", "Silence.wav", audio, at_seconds.max(0.0))
    }

    /// Marker > Add Subclip / CD Track / Cart Timer / Cue Marker: add a marker tagged with `kind`.
    pub fn add_typed_marker(&mut self, kind_tag: &str, prefix: &str, start: i64, end: i64) -> Result<usize, MtError> {
        let s0 = start.max(0);
        let s1 = end.max(s0);
        let mk = if s1 > s0 { MarkerKind::Selection } else { MarkerKind::Marker };
        let n = self.session.markers.iter().map(|m| m.number).max().unwrap_or(0) + 1;
        let name = format!("{prefix} {n}");
        let id = self.session.add_marker(&name, mk, s0, s1);
        if let Some(m) = self.session.markers.iter_mut().find(|m| m.id == id) {
            m.comments = format!("type={kind_tag}");
        }
        Ok(self.session.markers.iter().position(|m| m.id == id).map_or(0, |i| i + 1))
    }

    /// Apply a WavCraft [`RackConfig`] destructively to one audio clip. If other clips share the
    /// same source, this clip is automatically converted to a unique copy first so sibling clips
    /// stay untouched.
    pub fn apply_rack_to_clip(&mut self, clip: ClipId, config: &RackConfig) -> Result<SourceId, MtError> {
        if !config.is_active() {
            return err("the Effects Rack has nothing switched on");
        }
        let Some(c) = self.clip(clip).cloned() else { return err("no such clip") };
        let ClipContent::Audio { source: orig_src, .. } = c.content else { return err("only audio clips can take Clip Effects") };
        let shared = self.session.all_clips().filter(|x| x.source() == Some(orig_src)).count() > 1;
        let src_id = if shared { self.convert_clip_to_unique(clip)? } else { orig_src };
        let mut buf = self.source_buffer(src_id)?;
        let chs = buf.num_channels();
        let frames = buf.frames();
        if chs == 0 || frames == 0 {
            return Ok(src_id);
        }
        let mut proc = RackProcessor::new(config, chs, buf.sample_rate).map_err(MtError)?;
        const CHUNK: usize = 4096;
        let mut pos = 0;
        while pos < frames {
            let n = (frames - pos).min(CHUNK);
            let mut slices: Vec<&mut [f32]> = buf.channels.iter_mut().map(|ch| &mut ch[pos..pos + n]).collect();
            proc.process_block(&mut slices);
            pos += n;
        }
        self.replace_source_audio(src_id, buf)?;
        Ok(src_id)
    }
}
