//! Speech-plus-noise SNR mixture generator for the test kit.

use std::io;
use std::path::{Path, PathBuf};

use soundcraft_audio_io::AudioBuffer;

use crate::kit::{SPEECH_CLEAN, SPEECH_SNR10, SPEECH_SNR20, SPEECH_TXT};
use crate::wav::{Encoding, invalid, write_wav};

/// Mix a clean speech file with a noise file at 10 dB and 20 dB SNR, and write the clean
/// reference beside them (all 32-bit float, so nothing clips). SNR is over the whole files: the
/// speech file's mean power (gaps included) over the noise's. The noise loops if it is shorter;
/// a stereo noise file feeds its channels in turn to the speech's. Both must have the same rate.
pub(crate) fn speech_plus_noise(dir: &Path, speech: &Path, noise: &Path) -> io::Result<Vec<PathBuf>> {
    let read = |path: &Path| -> io::Result<AudioBuffer> {
        let bytes = std::fs::read(path)?;
        let ext = path.extension().and_then(|e| e.to_str());
        let (_, audio) = soundcraft_audio_io::decode(&bytes, ext).map_err(|e| invalid(&format!("{}: {e}", path.display())))?;
        Ok(audio)
    };
    let (speech_audio, noise_audio) = (read(speech)?, read(noise)?);
    if speech_audio.sample_rate != noise_audio.sample_rate {
        return Err(invalid(&format!("speech is {} Hz but noise is {} Hz", speech_audio.sample_rate, noise_audio.sample_rate)));
    }
    let (frames, channels) = (speech_audio.frames(), speech_audio.num_channels());
    let noise_frames = noise_audio.frames();
    if frames == 0 || channels == 0 || noise_frames == 0 || noise_audio.num_channels() == 0 {
        return Err(invalid("speech or noise holds no audio"));
    }
    let noise_at = |ch: usize, n: usize| -> f64 {
        let src = noise_audio.channels.get(ch % noise_audio.num_channels()).map_or(&[][..], |v| v.as_slice());
        f64::from(src.get(n % noise_frames).copied().unwrap_or(0.0))
    };
    let speech_at = |ch: usize, n: usize| -> f64 { f64::from(speech_audio.channels.get(ch).and_then(|c| c.get(n)).copied().unwrap_or(0.0)) };
    let power =
        |f: &dyn Fn(usize, usize) -> f64| (0..channels).flat_map(|ch| (0..frames).map(move |n| (ch, n))).map(|(ch, n)| f(ch, n).powi(2)).sum::<f64>();
    let (ps, pn) = (power(&speech_at), power(&noise_at));
    if pn <= 0.0 || ps <= 0.0 {
        return Err(invalid("speech or noise is silent"));
    }
    let rate = speech_audio.sample_rate;
    let ch16 = u16::try_from(channels).map_err(|_| invalid("too many channels"))?;
    let mut written = Vec::new();
    let mut notes = format!("# speech: {}\n# noise: {}\n# snr_db noise_gain file\n", speech.display(), noise.display());
    for (name, gain) in [(SPEECH_CLEAN, 0.0), (SPEECH_SNR10, (ps / (pn * 10.0)).sqrt()), (SPEECH_SNR20, (ps / (pn * 100.0)).sqrt())] {
        let path = write_wav(&dir.join(name), ch16, rate, Encoding::Float32, frames as u64, |n, out| {
            let n = n as usize;
            out.extend((0..channels).map(|ch| speech_at(ch, n) + gain * noise_at(ch, n)));
        })?;
        if gain > 0.0 {
            let snr = 10.0 * (ps / (pn * gain * gain)).log10();
            notes.push_str(&format!("{snr:.1} {gain:.6} {name}\n"));
        }
        written.push(path);
    }
    let txt = dir.join(SPEECH_TXT);
    std::fs::write(&txt, notes)?;
    written.push(txt);
    Ok(written)
}
