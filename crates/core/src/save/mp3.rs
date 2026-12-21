//! MP3 streaming save pipeline (A3.4, A3.5, A3.13).

use std::fs::File;
use std::io::{self, Seek, SeekFrom, Write};

use craft_mp3::{Encoder as Mp3Encoder, EncoderConfig};

use crate::doc::DocState;
use crate::mp3_options::mp3_target_rate;
use crate::store::BLOCK_FRAMES;

use super::{Hooks, Part, invalid, stream_samples};

mod resample;
use resample::stream_resampled_mp3;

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

/// The MP3 writer (A3.4, A3.13): encodes 64 K-frame blocks (resampling non-MP3 document rates via
/// [`crate::resample::Resampler`] at [`crate::resample::Quality::High`]), writes completed frames
/// directly into `file` through a reusable O(1) buffer, and seeks back to offset 0 to patch the
/// finished Info/Xing frame on completion.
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
