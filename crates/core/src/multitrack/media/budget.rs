//! What opening a session may load: the total size of the media it holds in memory.

use std::path::Path;

use soundcraft_model::ChannelFormat;

use super::convert::read_audio_file_checked;
use super::rate::check_upsampling;
use super::{MAX_IMPORT_SAMPLES, fit_channels, resample_model_buffer};
use crate::multitrack::{ModelBuffer, MtError, err};

/// The most samples (frames times channels) all the media of one opened session may hold in RAM:
/// 4 GiB of `f32`, sixteen clips of the largest size, about three hours of 48 kHz stereo.
pub const MAX_SESSION_MEDIA_SAMPLES: u64 = 16 * MAX_IMPORT_SAMPLES;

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
    /// worked out from the header and checked before anything is decoded, then again from the
    /// counted length and charged before the audio is decoded. The charge
    /// stays even when the caller then discards the audio, so the budget bounds the work of an
    /// open (decoding and resampling) as well as what it keeps.
    pub(crate) fn read(&mut self, path: &Path, rate: u32, want: Option<ChannelFormat>) -> Result<ModelBuffer, MtError> {
        let mut charged = 0;
        let audio = read_audio_file_checked(path, |info, counted| {
            check_upsampling(info.sample_rate, rate).map_err(|e| MtError(format!("{}: {e}", path.display())))?;
            let channels = want.map_or(u64::from(info.channels), |f| f.channels() as u64);
            let frames = (u128::from(info.frames) * u128::from(rate)).div_ceil(u128::from(info.sample_rate.max(1)));
            let need = u64::try_from(frames).unwrap_or(u64::MAX).saturating_mul(channels);
            if !counted {
                return self.room(need, path);
            }
            self.charge(need, path)?;
            charged = need;
            Ok(())
        })?;
        let audio = resample_model_buffer(audio, rate)?;
        let audio = match want {
            Some(f) if audio.num_channels() != f.channels() => fit_channels(audio, f)?,
            _ => audio,
        };
        // Settle the difference between what the header promised and what came out.
        let got = samples(&audio);
        match got.checked_sub(charged) {
            Some(more) => self.charge(more, path)?,
            None => self.left = self.left.saturating_add(charged - got),
        }
        Ok(audio)
    }

    /// Take `samples` from the room left, or refuse, naming the file.
    fn charge(&mut self, samples: u64, path: &Path) -> Result<(), MtError> {
        self.room(samples, path)?;
        self.left -= samples;
        Ok(())
    }
}

/// Frames times channels.
fn samples(audio: &ModelBuffer) -> u64 {
    audio.frames() as u64 * audio.num_channels() as u64
}
