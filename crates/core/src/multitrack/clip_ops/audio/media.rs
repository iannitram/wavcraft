//! Clip media relinking, silence insertion, typed markers, and destructive Effects Rack application.

use std::path::Path;

use soundcraft_model::{ChannelFormat, ClipContent, ClipId, MarkerKind, SourceId, TrackId};

use crate::multitrack::{MAX_IMPORT_SAMPLES, ModelBuffer, MtError, Multitrack, err, fit_channels, read_audio_file, resample_model_buffer};
use crate::rack::{RackConfig, RackProcessor};

impl Multitrack {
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
