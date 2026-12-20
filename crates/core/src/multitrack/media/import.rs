//! Clip import operations (`add_clip_buffer`, `add_clip_file`, `add_clip_document`) on [`Multitrack`].

use std::path::Path;
use std::sync::Arc;

use soundcraft_model::{Clip, ClipId, Source, SourceAudio, SourceId, TrackId};

use super::{MAX_IMPORT_SAMPLES, fit_channels, read_audio_file, resample_model_buffer};
use crate::Document;
use crate::multitrack::{ModelBuffer, MtError, Multitrack, err};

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
}
