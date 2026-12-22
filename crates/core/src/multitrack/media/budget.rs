//! What opening a session may load: the total size of the media it holds in memory.

use std::path::Path;

use soundcraft_model::ChannelFormat;

use super::convert::read_audio_file_checked;
use super::{MAX_IMPORT_SAMPLES, fit_channels, resample_model_buffer};
use crate::multitrack::{ModelBuffer, MtError, err};

/// The most samples (frames times channels) all the media of one opened session may hold in RAM:
/// 1 GiB of `f32`, four clips of the largest size.
pub const MAX_SESSION_MEDIA_SAMPLES: u64 = 4 * MAX_IMPORT_SAMPLES;

/// The room left for a session's media while it is opened.
pub(crate) struct MediaBudget {
    limit: u64,
    left: u64,
}

impl MediaBudget {
    /// A budget of `limit` samples.
    pub(crate) fn new(limit: u64) -> MediaBudget {
        MediaBudget { limit, left: limit }
    }

    /// Refuse, naming the file, `samples` that no longer fit.
    fn room(&self, samples: u64, path: &Path) -> Result<(), MtError> {
        if samples <= self.left {
            return Ok(());
        }
        err(format!(
            "{} does not fit: the session's media may hold {} samples in memory and {} are left; this file needs {samples}",
            path.display(),
            self.limit,
            self.left
        ))
    }

    /// Read `path` for a session at `rate` Hz, fitted to `want` channels when given. Its size is
    /// worked out from the header and checked before the audio is decoded. Nothing is charged
    /// until [`MediaBudget::keep`].
    pub(crate) fn read(&self, path: &Path, rate: u32, want: Option<ChannelFormat>) -> Result<ModelBuffer, MtError> {
        let audio = read_audio_file_checked(path, |info| {
            let channels = want.map_or(u64::from(info.channels), |f| f.channels() as u64);
            let frames = (u128::from(info.frames) * u128::from(rate)).div_ceil(u128::from(info.sample_rate.max(1)));
            self.room(u64::try_from(frames).unwrap_or(u64::MAX).saturating_mul(channels), path)
        })?;
        let audio = resample_model_buffer(audio, rate)?;
        let audio = match want {
            Some(f) if audio.num_channels() != f.channels() => fit_channels(audio, f)?,
            _ => audio,
        };
        // A compressed file's header need not give its length, so look again at what came out.
        self.room(samples(&audio), path)?;
        Ok(audio)
    }

    /// Charge audio that stays in memory.
    pub(crate) fn keep(&mut self, audio: &ModelBuffer) {
        self.left = self.left.saturating_sub(samples(audio));
    }
}

/// Frames times channels.
fn samples(audio: &ModelBuffer) -> u64 {
    audio.frames() as u64 * audio.num_channels() as u64
}
