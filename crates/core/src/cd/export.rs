//! Streaming 44.1 kHz, 16-bit stereo WAV and CUE sheet export.

use std::io::{self, BufWriter, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use super::{CD_RATE, CdError, CdLayout, CdTrack, Exported, SAMPLES_PER_FRAME};
use crate::save::{SampleType, WavHeaderSpec, quantize, write_file_with, write_header};
use crate::store::BLOCK_FRAMES;

impl CdLayout {
    /// Export `<dir>/<name>.wav` and `<dir>/<name>.cue`. `progress` gets 0 to 1; setting
    /// `cancel` stops the export with nothing left behind.
    pub fn export(&self, dir: &Path, name: &str, progress: &mut dyn FnMut(f64), cancel: &AtomicBool) -> Result<Exported, CdError> {
        let wav_name = format!("{name}.wav");
        let cue = self.cue_sheet(&wav_name)?; // validates before anything is written
        std::fs::create_dir_all(dir)?;
        let (wav_path, cue_path) = (dir.join(&wav_name), dir.join(format!("{name}.cue")));
        let total = self.total_frames();
        let timeline = self.timeline();
        write_file_with(&wav_path, false, |file| {
            let mut out = BufWriter::with_capacity(1 << 20, &mut *file);
            // write_header writes RIFF and fmt only; the data chunk header is ours to write.
            let (data_len, _) = write_header(
                &mut out,
                WavHeaderSpec {
                    channels: 2,
                    sample_rate: CD_RATE,
                    ty: SampleType::Int16,
                    frames: total * SAMPLES_PER_FRAME,
                    extra: 0,
                    extensible: None,
                    rf64_over: u64::from(u32::MAX),
                },
            )?;
            out.write_all(b"data")?;
            out.write_all(&u32::try_from(data_len).unwrap_or(u32::MAX).to_le_bytes())?;
            let mut done = 0u64;
            for (t, p) in self.tracks.iter().zip(&timeline) {
                write_silence(&mut out, (p.index01 - p.index00.unwrap_or(p.index01)) * SAMPLES_PER_FRAME)?;
                write_track(&mut out, t, p.frames * SAMPLES_PER_FRAME, cancel)?;
                done += p.index01 - p.index00.unwrap_or(p.index01) + p.frames;
                progress(done as f64 / total.max(1) as f64);
            }
            out.flush()?;
            Ok(())
        })
        .map_err(|e| CdError(e.to_string()))?;
        write_file_with(&cue_path, false, |file| file.write_all(cue.as_bytes())).map_err(|e| CdError(e.to_string()))?;
        log::info!(target: "wavcraft_core::cd", "exported a CD layout of {} tracks, {} CD frames, to {}", self.tracks.len(), total, wav_path.display());
        Ok(Exported { wav: wav_path, cue: cue_path, total_frames: total, warnings: self.warnings() })
    }
}

/// Write `samples` stereo 16-bit zero frames to `out`.
fn write_silence(out: &mut impl Write, samples: u64) -> io::Result<()> {
    let zeros = vec![0u8; 4 * BLOCK_FRAMES];
    let mut left = samples;
    while left > 0 {
        let n = left.min(BLOCK_FRAMES as u64);
        out.write_all(&zeros[..(n * 4) as usize])?;
        left -= n;
    }
    Ok(())
}

/// `total` sample frames of `t` at 44.1 kHz stereo 16-bit: the converted audio, then silence up
/// to `total`.
fn write_track(out: &mut impl Write, t: &CdTrack, total: u64, cancel: &AtomicBool) -> io::Result<()> {
    let (src, n_audio) = (&t.source, t.cd_samples());
    let (len, rate, chans) = (src.len_frames(), u64::from(src.sample_rate()), src.channel_count());
    let right = usize::from(chans > 1);
    let mut buf = [Vec::<f32>::new(), Vec::<f32>::new()];
    let mut bytes = Vec::with_capacity(BLOCK_FRAMES * 4);
    let mut j = 0u64;
    while j < n_audio {
        if cancel.load(Ordering::Relaxed) {
            return Err(io::Error::new(io::ErrorKind::Interrupted, "the export was cancelled"));
        }
        let n = (n_audio - j).min(BLOCK_FRAMES as u64);
        // Source frame for output frame k is k * rate / 44100; read what the chunk needs.
        let pos = |k: u64| (u128::from(k) * u128::from(rate)) as f64 / f64::from(CD_RATE);
        let lo = (pos(j) as u64).min(len.saturating_sub(1));
        let hi = ((pos(j + n - 1) as u64) + 2).min(len);
        let want = (hi - lo) as usize;
        for (c, b) in buf.iter_mut().enumerate() {
            b.clear();
            b.resize(want, 0.0);
            let ch = if c == 0 { 0 } else { right };
            if c == 1 && right == 0 {
                continue; // mono: the right channel is the left one
            }
            let got = src.read(ch, lo, b)?;
            if got != want {
                return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "a source gave fewer frames than it has"));
            }
        }
        bytes.clear();
        for k in j..j + n {
            let p = pos(k);
            let i0 = (p as u64).min(len - 1);
            let (frac, i1) = (if rate == u64::from(CD_RATE) { 0.0 } else { (p - i0 as f64) as f32 }, (i0 + 1).min(len - 1));
            let at = |b: &Vec<f32>, i: u64| b.get((i - lo) as usize).copied().unwrap_or(0.0);
            for c in 0..2 {
                let b = if c == 1 && right == 0 { &buf[0] } else { &buf[c] };
                let x = at(b, i0) * (1.0 - frac) + at(b, i1) * frac;
                bytes.extend_from_slice(&(quantize(x, 16) as i16).to_le_bytes());
            }
        }
        out.write_all(&bytes)?;
        j += n;
    }
    write_silence(out, total - n_audio)
}
