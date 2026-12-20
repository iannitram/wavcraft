//! Source audio inspection and replacement on [`Multitrack`].

use std::sync::Arc;

use soundcraft_model::{ClipId, SourceAudio, SourceId, TrackId};

use crate::multitrack::{ModelBuffer, MtError, Multitrack, SourceChange, err};

impl Multitrack {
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
