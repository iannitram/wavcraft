//! Audio file import, channel fitting, resampling, and source audio access for [`Multitrack`].

use std::path::Path;
use std::sync::Arc;

use soundcraft_model::{ChannelFormat, Clip, ClipId, Source, SourceAudio, SourceId, TrackId};

use super::{ModelBuffer, MtError, Multitrack, SourceChange, err};
use crate::Document;

/// The most samples (frames times channels) one imported clip may hold in RAM: 256 MiB of `f32`.
pub const MAX_IMPORT_SAMPLES: u64 = 64 * 1024 * 1024;
/// The largest file read for an import (it is decoded whole): 256 MiB.
pub const MAX_IMPORT_FILE_BYTES: u64 = 256 * 1024 * 1024;

/// How a clip's audio is fitted to a track of `track` channels, or why it cannot be.
///
/// The documented rule: the same count goes in as it is; one channel into two is duplicated
/// (left and right alike); two channels into one are averaged (the mean, so the sum cannot clip
/// beyond the inputs' own peak). Anything else, including every mapping to or from 5.1 other than
/// 6 into 6, is refused: there is no honest default for it. The audio is converted once, on
/// import; the clip's source then holds the track's channel count.
pub fn fit_channels(audio: ModelBuffer, track: ChannelFormat) -> Result<ModelBuffer, MtError> {
    let (have, want) = (audio.num_channels(), track.channels());
    if have == want {
        return Ok(audio);
    }
    match (have, want) {
        (1, 2) => {
            let mut channels = audio.channels;
            let copy = channels[0].clone();
            channels.push(copy);
            Ok(ModelBuffer { sample_rate: audio.sample_rate, channels })
        }
        (2, 1) => {
            let mono: Vec<f32> = audio.channels[0].iter().zip(&audio.channels[1]).map(|(l, r)| (l + r) * 0.5).collect();
            Ok(ModelBuffer { sample_rate: audio.sample_rate, channels: vec![mono] })
        }
        _ => err(format!(
            "a {have}-channel clip does not fit a {} track ({want} channels); only mono into stereo (duplicated) and stereo into mono (averaged) are converted",
            track.label()
        )),
    }
}

/// Convert `audio` to `target_rate` Hz using the windowed-sinc resampler when rates differ.
pub(crate) fn resample_model_buffer(audio: ModelBuffer, target_rate: u32) -> Result<ModelBuffer, MtError> {
    if audio.sample_rate == 0 || target_rate == 0 {
        return err("sample rate must be greater than zero");
    }
    if audio.sample_rate == target_rate {
        return Ok(audio);
    }
    let in_frames = audio.frames();
    let resampler = crate::resample::Resampler::new(audio.sample_rate, target_rate, crate::resample::Quality::High);
    let out_frames_u64 = resampler.out_frames(0.0, in_frames as f64);
    let out_samples = out_frames_u64.saturating_mul(audio.num_channels() as u64);
    if out_samples > MAX_IMPORT_SAMPLES {
        return err(format!(
            "the resampled audio is too long to hold in memory as a clip ({out_samples} samples; the limit is {MAX_IMPORT_SAMPLES}); long files wait for the disk-backed sources (issue #302)"
        ));
    }
    let out_frames = usize::try_from(out_frames_u64).map_err(|_| MtError("resampled clip length overflows".to_string()))?;
    let mut channels = Vec::with_capacity(audio.channels.len());
    for ch in &audio.channels {
        let mut out = vec![0.0f32; out_frames];
        resampler.render(ch, 0.0, 0, &mut out);
        channels.push(out);
    }
    Ok(ModelBuffer { sample_rate: target_rate, channels })
}

/// Decode an audio file whole for a clip, under the size caps.
pub(crate) fn read_audio_file(path: &Path) -> Result<ModelBuffer, MtError> {
    let meta = std::fs::metadata(path).map_err(|e| MtError(format!("cannot read {}: {e}", path.display())))?;
    if meta.len() > MAX_IMPORT_FILE_BYTES {
        return err(format!(
            "{} is {} bytes; a clip is held in memory, so files over {MAX_IMPORT_FILE_BYTES} bytes wait for the disk-backed sources (issue #302)",
            path.display(),
            meta.len()
        ));
    }
    let bytes = std::fs::read(path).map_err(|e| MtError(format!("cannot read {}: {e}", path.display())))?;
    let ext = path.extension().and_then(|e| e.to_str());
    let info = soundcraft_audio_io::probe(&bytes, ext).map_err(|e| MtError(format!("cannot decode {}: {e}", path.display())))?;
    if info.frames.saturating_mul(u64::from(info.channels)) > MAX_IMPORT_SAMPLES {
        return err(format!("{} is too long to hold in memory as a clip; long files wait for the disk-backed sources (issue #302)", path.display()));
    }
    let (_, audio) = soundcraft_audio_io::decode(&bytes, ext).map_err(|e| MtError(format!("cannot decode {}: {e}", path.display())))?;
    drop(bytes);
    Ok(audio)
}

impl Multitrack {
    /// Put audio on a track as a clip starting `at_seconds` into the session. When the audio's
    /// sample rate differs from the session's, it is resampled to match with a windowed-sinc
    /// interpolator before placing the clip.
    pub fn add_clip_buffer(&mut self, track: TrackId, name: &str, path: &str, audio: ModelBuffer, at_seconds: f64) -> Result<ClipId, MtError> {
        let Some(format) = self.session.track(track).map(|t| t.format) else { return err("no such track") };
        if !at_seconds.is_finite() || at_seconds < 0.0 {
            return err("a clip's position is a number of seconds, 0 or more");
        }
        if audio.sample_rate == 0 {
            return err("the audio has an invalid sample rate (0 Hz)");
        }
        if audio.frames() == 0 {
            return err("the audio is empty");
        }
        let audio = resample_model_buffer(audio, self.rate())?;
        let frames = audio.frames();
        if frames == 0 {
            return err("the audio is empty");
        }
        let samples = frames as u64 * audio.num_channels() as u64;
        if samples > MAX_IMPORT_SAMPLES {
            return err(format!(
                "the audio is too long to hold in memory as a clip ({samples} samples; the limit is {MAX_IMPORT_SAMPLES}); long files wait for the disk-backed sources (issue #302)"
            ));
        }
        let audio = fit_channels(audio, format)?;
        let at = self.session.sample_rate.samples(at_seconds);
        let source = SourceId(self.session.alloc());
        let (channels, rate) = (u16::try_from(audio.num_channels()).unwrap_or(u16::MAX), audio.sample_rate);
        self.session.sources.push(Source {
            id: source,
            name: name.to_string(),
            path: path.to_string(),
            channels,
            frames: frames as u64,
            sample_rate: rate,
            format: soundcraft_audio_io::FileFormat::Wav,
            time_reference: 0,
            unsaved: false,
        });
        self.session.pool.insert(source, Arc::new(SourceAudio::new(audio)));
        let id = self.session.new_clip_id();
        let clip = Clip::audio(id, name, source, 0, at, frames as i64);
        if let Some(pl) = self.session.track_mut(track).and_then(|t| t.playlist_mut()) {
            pl.clips.push(clip);
            pl.sort();
        }
        Ok(id)
    }

    /// Import an audio file as a clip. The file is probed first (rate, length) and read whole
    /// only when it is under the caps.
    pub fn add_clip_file(&mut self, track: TrackId, path: &Path, at_seconds: f64) -> Result<ClipId, MtError> {
        let audio = read_audio_file(path)?;
        let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("Clip").to_string();
        // The source's path is the file's absolute path, so a saved session can find it again.
        let abs = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        self.add_clip_buffer(track, &name, &abs.to_string_lossy(), audio, at_seconds)
    }

    /// Put an open document on a track as a clip (its audio is copied; the document is untouched).
    pub fn add_clip_document(&mut self, track: TrackId, doc: &Document, at_seconds: f64) -> Result<ClipId, MtError> {
        let samples = doc.frames() as u64 * doc.channels() as u64;
        if samples > MAX_IMPORT_SAMPLES {
            return err("the document is too long to hold in memory as a clip; long files wait for the disk-backed sources (issue #302)");
        }
        let channels = doc.audio_buffer().map_err(|e| MtError(e.to_string()))?.channels;
        let buf = ModelBuffer { sample_rate: doc.sample_rate(), channels };
        let name = doc.name();
        self.add_clip_buffer(track, &name, &name, buf, at_seconds)
    }

    /// The clip at 1-based position `i` on `track` (its start order), and the source it plays.
    pub fn clip_source(&self, track: TrackId, i: usize) -> Result<(ClipId, SourceId), MtError> {
        let Some(t) = self.session.track(track) else { return err("no such track") };
        let Some(c) = i.checked_sub(1).and_then(|k| t.clips().get(k)) else {
            return err(format!("track {:?} has {} clip(s), not {i}", t.name, t.clips().len()));
        };
        match c.source() {
            Some(s) => Ok((c.id, s)),
            None => err("that clip has no audio source"),
        }
    }

    /// A source's audio as a plain buffer (a copy), for opening it in the Waveform editor.
    pub fn source_buffer(&self, source: SourceId) -> Result<ModelBuffer, MtError> {
        match self.session.pool.get(source) {
            Some(a) => Ok(a.buffer.clone()),
            None => err("the source's audio is not loaded"),
        }
    }

    /// The source as a 32-bit float WAV file's bytes (exact, no quantizing).
    pub fn source_wav(&self, source: SourceId) -> Result<Vec<u8>, MtError> {
        let buf = self.source_buffer(source)?;
        let opts = soundcraft_audio_io::EncodeOptions { bit_depth: soundcraft_audio_io::BitDepth::Float32, ..Default::default() };
        soundcraft_audio_io::encode(&buf, &opts).map_err(|e| MtError(format!("cannot write the source: {e}")))
    }

    /// The source's name (the clip's file stem when it was imported).
    pub fn source_name(&self, source: SourceId) -> String {
        self.session.source(source).map_or_else(|| "source".to_string(), |s| s.name.clone())
    }

    /// Swap the audio of `source` for `audio` (the Waveform editor's result) and fix the clips
    /// that play it. **Trimming rule:** every clip on the source keeps its start and its offset
    /// into the source. A clip that would now run past the new end is shortened to end where the
    /// source ends; a clip whose offset is at or past the new end has nothing left to play and is
    /// removed. A clip that fitted before is never lengthened, even if the source grew. The new
    /// audio must have the session's rate and the source's channel count.
    pub fn replace_source_audio(&mut self, source: SourceId, audio: ModelBuffer) -> Result<SourceChange, MtError> {
        let Some(old) = self.session.source(source) else { return err("no such source") };
        if audio.sample_rate != self.rate() {
            return err(format!("the edited audio is {} Hz and the session {} Hz", audio.sample_rate, self.rate()));
        }
        if audio.num_channels() != usize::from(old.channels) {
            return err(format!("the edited audio has {} channel(s), the source {}", audio.num_channels(), old.channels));
        }
        let frames = audio.frames() as i64;
        if frames == 0 {
            return err("the edited audio is empty");
        }
        let mut change = SourceChange { old_frames: old.frames, new_frames: frames as u64, trimmed: 0, removed: 0 };
        for t in &mut self.session.tracks {
            for pl in &mut t.playlists {
                pl.clips.retain_mut(|c| {
                    let soundcraft_model::ClipContent::Audio { source: s, offset } = c.content else { return true };
                    if s != source {
                        return true;
                    }
                    let room = frames - offset;
                    if room <= 0 {
                        change.removed += 1;
                        return false;
                    }
                    if c.length > room {
                        c.length = room;
                        change.trimmed += 1;
                    }
                    true
                });
            }
        }
        if let Some(src) = self.session.sources.iter_mut().find(|x| x.id == source) {
            src.frames = frames as u64;
            // The file on disk no longer holds this audio. A name that is not a file makes save write
            // the audio itself, as split_to_mono's in-memory sources do (see multitrack/split.rs).
            src.path = format!("{}.wav", src.name);
            src.unsaved = true;
        }
        self.session.pool.insert(source, Arc::new(SourceAudio::new(audio)));
        Ok(change)
    }
}
