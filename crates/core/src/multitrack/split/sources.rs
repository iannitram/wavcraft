use std::sync::Arc;

use soundcraft_audio_io::AudioBuffer as ModelBuffer;
use soundcraft_model::{Source, SourceAudio, SourceId, Track};

use super::super::{MtError, Multitrack, err};

/// Verifies that every audio clip across all playlists of `track` has two-channel audio loaded in memory.
pub(super) fn check_clip_audio(mt: &Multitrack, track: &Track) -> Result<(), MtError> {
    for playlist in &track.playlists {
        for clip in &playlist.clips {
            if clip.is_audio() {
                let Some(src) = clip.source() else { continue };
                match mt.session.pool.get(src) {
                    Some(audio) if audio.buffer.channels.len() == 2 => {}
                    _ => return err(format!("the audio of clip {:?} is not available as two channels", clip.name)),
                }
            }
        }
    }
    Ok(())
}

impl Multitrack {
    /// Creates one-channel sources `"<name> L"` and `"<name> R"` from two-channel source `src`.
    /// Returns `(left_id, right_id)` after registering both sources and their audio buffers in `self.session`.
    pub(super) fn mono_sources(&mut self, src: SourceId) -> Result<(SourceId, SourceId), MtError> {
        let Some(info) = self.session.source(src).cloned() else { return err("no such source") };
        let Some(audio) = self.session.pool.get(src).cloned() else { return err("the audio of a clip is not in memory") };
        if audio.buffer.channels.len() != 2 {
            return err("the audio of a clip is not two channels");
        }

        let left_id = SourceId(self.session.alloc());
        let right_id = SourceId(self.session.alloc());
        let name_l = format!("{} L", info.name);
        let name_r = format!("{} R", info.name);

        let source_l = Source {
            id: left_id,
            name: name_l.clone(),
            path: format!("{name_l}.wav"),
            channels: 1,
            frames: info.frames,
            sample_rate: info.sample_rate,
            format: soundcraft_audio_io::FileFormat::Wav,
            time_reference: info.time_reference,
            unsaved: true,
        };
        let source_r = Source {
            id: right_id,
            name: name_r.clone(),
            path: format!("{name_r}.wav"),
            channels: 1,
            frames: info.frames,
            sample_rate: info.sample_rate,
            format: soundcraft_audio_io::FileFormat::Wav,
            time_reference: info.time_reference,
            unsaved: true,
        };

        self.session.sources.push(source_l);
        self.session.sources.push(source_r);

        let buffer_l = ModelBuffer { sample_rate: audio.buffer.sample_rate, channels: vec![audio.buffer.channels[0].clone()] };
        let buffer_r = ModelBuffer { sample_rate: audio.buffer.sample_rate, channels: vec![audio.buffer.channels[1].clone()] };

        self.session.pool.insert(left_id, Arc::new(SourceAudio::new(buffer_l)));
        self.session.pool.insert(right_id, Arc::new(SourceAudio::new(buffer_r)));

        Ok((left_id, right_id))
    }
}
