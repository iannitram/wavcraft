//! Audio file decoding, channel fitting, and sample-rate conversion for multitrack clips.

use std::path::Path;

use soundcraft_model::ChannelFormat;

use super::rate::check_upsampling;
use super::{MAX_IMPORT_FILE_BYTES, MAX_IMPORT_SAMPLES};
use crate::io::MAX_SAMPLE_RATE_HZ;
use crate::multitrack::{ModelBuffer, MtError, err};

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
    check_upsampling(audio.sample_rate, target_rate)?;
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
    read_audio_file_checked(path, |_, _| Ok(()))
}

/// [`read_audio_file`], asking `fits` about the file before decoding it: first with the length
/// the header declares (`false`), and only if that passes, with the counted length (`true`), as a
/// compressed file may understate it.
pub(super) fn read_audio_file_checked(
    path: &Path,
    mut fits: impl FnMut(&soundcraft_audio_io::AudioInfo, bool) -> Result<(), MtError>,
) -> Result<ModelBuffer, MtError> {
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
    let mut info = soundcraft_audio_io::probe(&bytes, ext).map_err(|e| MtError(format!("cannot decode {}: {e}", path.display())))?;
    let length = |info: &soundcraft_audio_io::AudioInfo| {
        if info.frames.saturating_mul(u64::from(info.channels)) <= MAX_IMPORT_SAMPLES {
            return Ok(());
        }
        err(format!("{} is too long to hold in memory as a clip; long files wait for the disk-backed sources (issue #302)", path.display()))
    };
    length(&info)?;
    if info.sample_rate == 0 || info.sample_rate > MAX_SAMPLE_RATE_HZ {
        let (name, hz) = (path.display(), info.sample_rate);
        return err(format!("{name} declares a sample rate of {hz} Hz; WavCraft opens 1 to {MAX_SAMPLE_RATE_HZ} Hz"));
    }
    fits(&info, false)?;
    // The counting pass decodes the file, so it comes only after the header has passed.
    info.frames = info.frames.max(crate::io::counted_frames(path, &info, MAX_IMPORT_SAMPLES));
    length(&info)?;
    fits(&info, true)?;
    let (_, audio) = soundcraft_audio_io::decode(&bytes, ext).map_err(|e| MtError(format!("cannot decode {}: {e}", path.display())))?;
    drop(bytes);
    Ok(audio)
}
