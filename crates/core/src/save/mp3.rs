//! MP3 streaming save pipeline (A3.4, A3.5, A3.13).

use std::fs::File;
use std::io::{self, Seek, SeekFrom, Write};

use craft_mp3::{Encoder as Mp3Encoder, EncoderConfig};

use crate::doc::DocState;
use crate::mp3_options::mp3_target_rate;
use crate::resample::{Quality as ResampleQuality, Resampler};
use crate::store::BLOCK_FRAMES;

use super::{Hooks, Part, cancelled, invalid, stream_samples};

/// Mutable output state shared across MP3 encoding blocks.
struct Mp3Sink<'a> {
    enc: &'a mut Mp3Encoder,
    mp3_buf: &'a mut Vec<u8>,
    out: &'a mut File,
    total_written: &'a mut u64,
}

impl Mp3Sink<'_> {
    /// Flush any encoded bytes in `mp3_buf` directly to `out`, keeping `mp3_buf` capacity O(1).
    fn flush(&mut self) -> io::Result<()> {
        if !self.mp3_buf.is_empty() {
            self.out.write_all(self.mp3_buf)?;
            *self.total_written += self.mp3_buf.len() as u64;
            self.mp3_buf.clear();
        }
        Ok(())
    }

    /// Encode `bufs` (`n` frames, optionally mixed to mono) into `mp3_buf` and flush it directly to
    /// `out`, keeping `mp3_buf` capacity O(1) across blocks.
    fn encode_and_flush(&mut self, bufs: &[Vec<f32>], n: usize, mix_down: bool, mixed: &mut [f32]) -> io::Result<()> {
        if mix_down {
            let mono = mix_stereo_to_mono(bufs, n, mixed)?;
            let block: [&[f32]; 1] = [mono];
            self.enc.encode_planar(&block, self.mp3_buf);
        } else {
            let block: Vec<&[f32]> = bufs.iter().map(|b| &b[..n]).collect();
            self.enc.encode_planar(&block, self.mp3_buf);
        }
        self.flush()
    }
}

/// Resampling parameters for a non-MP3-rate document.
struct ResampleMp3Spec {
    in_rate: u32,
    out_rate: u32,
    mix_down: bool,
}

/// Mix stereo `bufs` (`n` frames) into `mixed[..n]` as `(L + R) * 0.5`.
fn mix_stereo_to_mono<'a>(bufs: &[Vec<f32>], n: usize, mixed: &'a mut [f32]) -> io::Result<&'a [f32]> {
    let (Some(left), Some(right)) = (bufs.first(), bufs.get(1)) else {
        return Err(invalid("MP3 mixdown needs two channels"));
    };
    let out = mixed.get_mut(..n).ok_or_else(|| invalid("MP3 mixdown block is too long"))?;
    for ((m, l), r) in out.iter_mut().zip(left.iter()).zip(right.iter()) {
        *m = (l + r) * 0.5;
    }
    Ok(&mixed[..n])
}

/// Resample `src[..win_len]` into `dst[..n_out]` for output frames starting at `out_at`.
fn resample_block(resampler: &Resampler, src: &[f32], win_lo: u64, out_at: u64, dst: &mut [f32]) {
    for (i, sample) in dst.iter_mut().enumerate() {
        let x = resampler.doc_position(0.0, out_at + i as u64) - win_lo as f64;
        *sample = resampler.sample_at(src, x);
    }
}

/// Stream `part` through [`Resampler`] (`Quality::High`) in bounded blocks and feed `sink`.
fn stream_resampled_mp3(
    doc: &DocState,
    part: &Part,
    spec: ResampleMp3Spec,
    sink: &mut Mp3Sink<'_>,
    progress: &mut dyn FnMut(f64),
    hooks: Hooks,
) -> io::Result<()> {
    let resampler = Resampler::new(spec.in_rate, spec.out_rate, ResampleQuality::High);
    let in_frames = part.frames.end.saturating_sub(part.frames.start);
    let total_out = resampler.out_frames(0.0, in_frames as f64);
    if total_out == 0 {
        return Ok(());
    }
    let out_chunk = ((BLOCK_FRAMES as f64 / resampler.ratio().max(1.0)).floor() as usize).clamp(1024, BLOCK_FRAMES);
    let hw = resampler.half_width().ceil() as i64 + 1;
    let out_channels = if spec.mix_down { 1 } else { part.channels.len() };
    let mut in_bufs: Vec<Vec<f32>> = vec![Vec::new(); part.channels.len()];
    let mut mixed_in: Vec<f32> = Vec::new();
    let mut out_bufs: Vec<Vec<f32>> = vec![vec![0.0; out_chunk]; out_channels];
    let mut out_at = 0u64;
    while out_at < total_out {
        if cancelled(hooks) {
            return Err(io::Error::new(io::ErrorKind::Interrupted, "cancelled"));
        }
        let n_out = (total_out - out_at).min(out_chunk as u64) as usize;
        let first_src = resampler.doc_position(0.0, out_at);
        let last_src = resampler.doc_position(0.0, out_at + n_out as u64 - 1);
        let win_lo = (first_src.floor() as i64 - hw).max(0) as u64;
        let win_hi = ((last_src.ceil() as i64 + hw + 1).max(0) as u64).min(in_frames).max(win_lo);
        let win_len = (win_hi - win_lo) as usize;
        for (&ch, buf) in part.channels.iter().zip(in_bufs.iter_mut()) {
            if buf.len() < win_len {
                buf.resize(win_len, 0.0);
            }
            let got = doc.read(ch, part.frames.start + win_lo, &mut buf[..win_len])?;
            if got != win_len {
                return Err(io::Error::new(io::ErrorKind::UnexpectedEof, format!("channel {ch} gave {got} of {win_len} frames at {win_lo}")));
            }
        }
        if spec.mix_down {
            if mixed_in.len() < win_len {
                mixed_in.resize(win_len, 0.0);
            }
            let mono = mix_stereo_to_mono(&in_bufs, win_len, &mut mixed_in)?;
            let out_ch = out_bufs.first_mut().ok_or_else(|| invalid("MP3 output buffer missing"))?;
            resample_block(&resampler, mono, win_lo, out_at, &mut out_ch[..n_out]);
        } else {
            for (src_buf, out_ch) in in_bufs.iter().zip(out_bufs.iter_mut()) {
                resample_block(&resampler, &src_buf[..win_len], win_lo, out_at, &mut out_ch[..n_out]);
            }
        }
        let block: Vec<&[f32]> = out_bufs.iter().map(|b| &b[..n_out]).collect();
        sink.enc.encode_planar(&block, sink.mp3_buf);
        sink.flush()?;
        out_at += n_out as u64;
        if hooks.fail_after.is_some_and(|f| win_hi >= f && out_at < total_out) {
            return Err(io::Error::other("test: the disk went away"));
        }
        progress(out_at as f64 / total_out as f64);
        if !hooks.block_delay.is_zero() {
            std::thread::sleep(hooks.block_delay);
        }
    }
    if cancelled(hooks) {
        return Err(io::Error::new(io::ErrorKind::Interrupted, "cancelled"));
    }
    Ok(())
}

/// The MP3 writer (A3.4, A3.13): encodes 64 K-frame blocks (resampling non-MP3 document rates via
/// [`Resampler`] at [`ResampleQuality::High`]), writes completed frames directly into `file`
/// through a reusable O(1) buffer, and seeks back to offset 0 to patch the finished Info/Xing
/// frame on completion.
pub(super) fn write_mp3_stream(doc: &DocState, mut file: File, part: &Part, progress: &mut dyn FnMut(f64), hooks: Hooks) -> io::Result<File> {
    let channels = u16::try_from(part.channels.len()).map_err(|_| invalid("too many channels for MP3"))?;
    let in_rate = doc.sample_rate();
    let out_rate = mp3_target_rate(in_rate).ok_or_else(|| invalid("MP3 cannot export a 0 Hz document"))?;
    // With mono set, a stereo document is mixed down to one channel (A3.5); a mono document is
    // encoded as it is.
    let mix_down = hooks.mp3.mono && channels == 2;
    let out_channels: u16 = if hooks.mp3.mono { 1 } else { channels };
    let config = EncoderConfig::new(out_rate, out_channels, hooks.mp3.bitrate_kbps);
    let mut enc = Mp3Encoder::new(config).map_err(|e| invalid(&format!("MP3 encoder: {e}")))?;
    let mut mp3_buf: Vec<u8> = Vec::with_capacity(64 * 1024);
    let mut total_written = 0u64;

    {
        let mut sink = Mp3Sink { enc: &mut enc, mp3_buf: &mut mp3_buf, out: &mut file, total_written: &mut total_written };
        if in_rate == out_rate {
            let mut mixed: Vec<f32> = if mix_down { vec![0.0; BLOCK_FRAMES] } else { Vec::new() };
            stream_samples(doc, part, progress, hooks, |bufs, n| sink.encode_and_flush(bufs, n, mix_down, &mut mixed))?;
        } else {
            let spec = ResampleMp3Spec { in_rate, out_rate, mix_down };
            stream_resampled_mp3(doc, part, spec, &mut sink, progress, hooks)?;
        }
    }

    let tag = enc.finish(&mut mp3_buf);
    if !mp3_buf.is_empty() {
        file.write_all(&mp3_buf)?;
        total_written += mp3_buf.len() as u64;
        mp3_buf.clear();
    }
    if let Some(tag) = tag {
        let head = tag.as_bytes();
        if total_written < head.len() as u64 {
            return Err(invalid("MP3 encoder gave a short stream"));
        }
        // Overwrite the placeholder Info frame at offset 0. `InfoTag::write_to` is not used
        // because it indexes a whole-stream slice; seeking in the atomic temp file keeps RAM O(1).
        file.seek(SeekFrom::Start(0))?;
        file.write_all(head)?;
    }
    file.sync_all()?;
    Ok(file)
}
