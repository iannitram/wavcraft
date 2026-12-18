//! Synthetic audio file generators for the test kit.

use std::f64::consts::TAU;
use std::io;
use std::path::{Path, PathBuf};

use soundcraft_audio_io::{AudioBuffer, BitDepth, EncodeOptions, FileFormat};

use crate::kit::{
    CLICKS, CLICKS_TXT, HUGE, HUGE_FRAMES, LONG, LR, PINK, RAMP, SPEECH_CLEAN, SPEECH_SNR10, SPEECH_SNR20, SPEECH_TXT, TONE, TONE_AIFF, TONE_FLAC,
    TONES, TONES_TXT,
};
use crate::rng::Rng;
use crate::wav::{Encoding, invalid, sine, write_wav};

/// 10 s of 1 kHz at -20 dBFS peak (amplitude 0.1), 48 kHz stereo 16-bit, plus AIFF and FLAC copies.
pub(crate) fn tone(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let wav = write_wav(&dir.join(TONE), 2, 48_000, Encoding::Int16, 10 * 48_000, |n, out| {
        let v = 0.1 * sine(1_000, n, 48_000);
        out.extend([v, v]);
    })?;
    // The copies hold the WAV's own samples, read back through the decoder WavCraft uses.
    let bytes = std::fs::read(&wav)?;
    let (_, audio) = soundcraft_audio_io::decode(&bytes, Some("wav")).map_err(|e| invalid(&e.to_string()))?;
    let mut paths = vec![wav];
    for (name, format) in [(TONE_AIFF, FileFormat::Aiff), (TONE_FLAC, FileFormat::Flac)] {
        let opts = EncodeOptions { format, bit_depth: BitDepth::Int16, dither: false, bwf: None };
        let encoded = soundcraft_audio_io::encode(&audio, &opts).map_err(|e| invalid(&e.to_string()))?;
        let path = dir.join(name);
        std::fs::write(&path, encoded)?;
        paths.push(path);
    }
    Ok(paths)
}

/// The level of `x` as RMS in dBFS (a full-scale square wave reads 0).
pub fn rms_dbfs(x: &[f64]) -> f64 {
    let power = x.iter().map(|v| v * v).sum::<f64>() / x.len().max(1) as f64;
    10.0 * power.max(1e-30).log10()
}

/// 60 s of pink noise at -30 dBFS RMS, 48 kHz mono 24-bit. Voss-McCartney: 16 rows of white
/// noise, row `k` redrawn every `2^k` samples, summed with one fresh white value per sample.
pub(crate) fn pink(dir: &Path, seed: u64) -> io::Result<PathBuf> {
    let frames = 60 * 48_000usize;
    let mut rng = Rng::new(seed, PINK);
    let mut rows = [0.0f64; 16];
    for r in rows.iter_mut() {
        *r = rng.signed();
    }
    let mut x: Vec<f64> = (0..frames)
        .map(|n| {
            if n > 0 {
                let k = (n.trailing_zeros() as usize).min(rows.len() - 1);
                if let Some(r) = rows.get_mut(k) {
                    *r = rng.signed();
                }
            }
            rows.iter().sum::<f64>() + rng.signed()
        })
        .collect();
    let mean = x.iter().sum::<f64>() / frames as f64;
    x.iter_mut().for_each(|v| *v -= mean);
    let gain = 10f64.powf((-30.0 - rms_dbfs(&x)) / 20.0);
    write_wav(&dir.join(PINK), 1, 48_000, Encoding::Int24, frames as u64, |n, out| out.push(x.get(n as usize).copied().unwrap_or(0.0) * gain))
}

/// 30 s, 440 Hz on the left and 660 Hz on the right, each at -6 dBFS peak, 48 kHz 32-bit float.
pub(crate) fn left_right(dir: &Path) -> io::Result<PathBuf> {
    write_wav(&dir.join(LR), 2, 48_000, Encoding::Float32, 30 * 48_000, |n, out| {
        out.extend([0.5 * sine(440, n, 48_000), 0.5 * sine(660, n, 48_000)]);
    })
}

/// Where the clicks go in a file of `frames` frames: the edges, both sides of the waveform
/// peaks' block and level boundaries and of a second, then 40 places chosen by the seed.
/// Sorted, no repeats. The values alternate +0.5 and -0.5 of full scale (16384 and -16384).
pub fn click_positions(seed: u64, frames: u64) -> Vec<(u64, i32)> {
    let mut rng = Rng::new(seed, CLICKS);
    let mut at: Vec<u64> =
        vec![0, 1, 31, 32, 33, 127, 128, 1_023, 1_024, 44_099, 44_100, 44_101, frames / 2, frames.saturating_sub(2), frames.saturating_sub(1)];
    at.extend((0..40).map(|_| rng.below(frames)));
    at.retain(|f| *f < frames);
    at.sort_unstable();
    at.dedup();
    at.iter().enumerate().map(|(i, &f)| (f, if i % 2 == 0 { 16_384 } else { -16_384 })).collect()
}

/// 60 s of digital silence with one-sample clicks, 44.1 kHz mono 16-bit, and a sidecar listing them.
pub(crate) fn clicks(dir: &Path, seed: u64) -> io::Result<Vec<PathBuf>> {
    let frames = 60 * 44_100u64;
    let positions = click_positions(seed, frames);
    let mut next = positions.iter().peekable();
    let wav = write_wav(&dir.join(CLICKS), 1, 44_100, Encoding::Int16, frames, |n, out| {
        let value = match next.peek() {
            Some((at, value)) if *at == n => {
                next.next();
                f64::from(*value) / 32_768.0
            }
            _ => 0.0,
        };
        out.push(value);
    })?;
    let mut text = format!("# {CLICKS}: one-sample clicks in silence, 44100 Hz mono 16-bit, {frames} frames\n# frame value\n");
    for (at, value) in &positions {
        text.push_str(&format!("{at} {value}\n"));
    }
    let txt = dir.join(CLICKS_TXT);
    std::fs::write(&txt, text)?;
    Ok(vec![wav, txt])
}

/// The value sample `n` of the ramp file holds: `(n mod 65536) - 32768`.
pub fn ramp_value(n: u64) -> i32 {
    (n % 65_536) as i32 - 32_768
}

/// 10 s where sample `n` holds the 16-bit value `(n mod 65536) - 32768`, 48 kHz mono.
pub(crate) fn ramp(dir: &Path) -> io::Result<PathBuf> {
    write_wav(&dir.join(RAMP), 1, 48_000, Encoding::Int16, 10 * 48_000, |n, out| out.push(f64::from(ramp_value(n)) / 32_768.0))
}

/// The tones in the 10-minute file: (start in seconds, length in seconds, Hz).
pub const TONE_LIST: [(f64, f64, u32); 4] = [(60.0, 0.05, 3_000), (180.0, 1.0, 1_000), (300.0, 5.0, 500), (420.0, 20.0, 6_000)];

/// 10 minutes of quiet hiss (about -65 dBFS RMS) holding four tones of 50 ms to 20 s at -6 dBFS
/// peak, each with 1 ms fades, 48 kHz mono 16-bit, and a sidecar listing them. The spectrogram's
/// "nothing lost when zoomed out" check, by eye.
pub(crate) fn tones(dir: &Path, seed: u64) -> io::Result<Vec<PathBuf>> {
    let rate = 48_000u32;
    let mut rng = Rng::new(seed, TONES);
    let spans: Vec<(u64, u64, u32)> =
        TONE_LIST.iter().map(|(start, len, hz)| ((start * f64::from(rate)) as u64, (len * f64::from(rate)) as u64, *hz)).collect();
    let fade = u64::from(rate) / 1_000;
    let wav = write_wav(&dir.join(TONES), 1, rate, Encoding::Int16, 600 * u64::from(rate), |n, out| {
        let mut v = rng.signed() * 0.001;
        for (start, len, hz) in &spans {
            if n >= *start && n < start + len {
                let k = (n - start).min(start + len - 1 - n);
                let ramp = if k < fade { 0.5 - 0.5 * (std::f64::consts::PI * k as f64 / fade as f64).cos() } else { 1.0 };
                v += 0.5 * ramp * sine(*hz, n - start, rate);
            }
        }
        out.push(v);
    })?;
    let mut text = format!("# {TONES}: tones in -65 dBFS hiss, 48000 Hz mono 16-bit\n# start_s length_s hz\n");
    for (start, len, hz) in TONE_LIST {
        text.push_str(&format!("{start} {len} {hz}\n"));
    }
    let txt = dir.join(TONES_TXT);
    std::fs::write(&txt, text)?;
    Ok(vec![wav, txt])
}

/// One-pole low-pass state.
#[derive(Debug, Clone, Copy, Default)]
struct OnePole {
    y: f64,
}

impl OnePole {
    fn run(&mut self, x: f64, a: f64) -> f64 {
        self.y += a * (x - self.y);
        self.y
    }
}

/// The coefficient of a one-pole low-pass at `hz` for `rate`.
fn pole(hz: f64, rate: f64) -> f64 {
    1.0 - (-TAU * hz / rate).exp()
}

/// 3 hours, 48 kHz stereo 16-bit (about 2 GB): two "speakers" taking turns. Each turn is band-
/// limited noise (about 150 Hz to 3 kHz) shaped into syllables at 3 to 6 per second, at about
/// -20 dBFS RMS while talking, 0.4 to 4 s long, with 0.15 to 1.5 s gaps. The other channel hears
/// the talker at -20 dB, and both always carry room noise at about -65 dBFS RMS. Not speech: a
/// load with the shape of a two-person podcast, for speed and memory.
pub(crate) fn long(dir: &Path, seed: u64) -> io::Result<PathBuf> {
    let rate = 48_000.0;
    let frames = 3 * 3600 * 48_000u64;
    let mut turns = Rng::new(seed, "long-turns");
    let mut noise = [Rng::new(seed, "long-noise-l"), Rng::new(seed, "long-noise-r")];
    let mut voice = Rng::new(seed, "long-voice");
    let (low, high) = (pole(3_000.0, rate), pole(150.0, rate));
    let (mut lp, mut hp) = (OnePole::default(), OnePole::default());
    // The current turn: who talks (0, 1, or 2 for a gap), until which frame, at what syllable rate.
    let (mut talker, mut until, mut syllables) = (2usize, 0u64, 4.0f64);
    let mut phase = 0.0f64;
    write_wav(&dir.join(LONG), 2, 48_000, Encoding::Int16, frames, |n, out| {
        if n >= until {
            if talker == 2 {
                talker = turns.below(2) as usize;
                until = n + (turns.range(0.4, 4.0) * rate) as u64;
                syllables = turns.range(3.0, 6.0);
            } else {
                talker = 2;
                until = n + (turns.range(0.15, 1.5) * rate) as u64;
            }
        }
        let band = {
            let x = voice.signed();
            let l = lp.run(x, low);
            l - hp.run(l, high)
        };
        let speech = if talker < 2 {
            phase = (phase + syllables / rate).fract();
            // Syllables: a rectified sine envelope, so each one rises and falls.
            band * 0.6 * (std::f64::consts::PI * phase).sin()
        } else {
            0.0
        };
        let [nl, nr] = &mut noise;
        let (l, r) = (nl.signed() * 0.001, nr.signed() * 0.001);
        let (gl, gr) = match talker {
            0 => (1.0, 0.1),
            1 => (0.1, 1.0),
            _ => (0.0, 0.0),
        };
        out.extend([l + speech * gl, r + speech * gr]);
    })
}

/// The value the huge file's right channel holds at frame `n`, as a 24-bit integer: a counter
/// that wraps every 2^24 frames (5.8 minutes), so any frame's position can be checked.
pub fn huge_counter(n: u64) -> i32 {
    (n % (1 << 24)) as i32 - (1 << 23)
}

/// 4 h 10 min, 48 kHz stereo 24-bit, as RF64: a 440 Hz sine at -12 dBFS on the left, and the
/// frame counter [`huge_counter`] on the right. Proves files over 4 GiB (and past the old 2^30
/// sample decode limit) open.
pub(crate) fn huge(dir: &Path) -> io::Result<PathBuf> {
    let table: Vec<f64> = (0..48_000u64).map(|n| 0.25 * sine(440, n, 48_000)).collect();
    write_wav(&dir.join(HUGE), 2, 48_000, Encoding::Int24, HUGE_FRAMES, |n, out| {
        out.extend([table.get((n % 48_000) as usize).copied().unwrap_or(0.0), f64::from(huge_counter(n)) / f64::from(1u32 << 23)]);
    })
}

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
