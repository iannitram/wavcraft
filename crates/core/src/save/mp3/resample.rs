//! Resampled MP3 streaming helper for non-MP3-rate documents.

use std::io;

use crate::doc::DocState;
use crate::resample::{Quality as ResampleQuality, Resampler};
use crate::store::BLOCK_FRAMES;

use super::super::{Hooks, Part, cancelled, invalid};
use super::{Mp3Sink, ResampleMp3Spec, mix_stereo_to_mono};

/// Resample `src[..win_len]` into `dst[..n_out]` for output frames starting at `out_at`.
fn resample_block(resampler: &Resampler, src: &[f32], win_lo: u64, out_at: u64, dst: &mut [f32]) {
    for (i, sample) in dst.iter_mut().enumerate() {
        let x = resampler.doc_position(0.0, out_at + i as u64) - win_lo as f64;
        *sample = resampler.sample_at(src, x);
    }
}

/// Stream `part` through [`Resampler`] (`Quality::High`) in bounded blocks and feed `sink`.
pub(super) fn stream_resampled_mp3(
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
