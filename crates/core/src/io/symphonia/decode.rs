//! Probing and packet-by-packet decoding of audio streams via symphonia.

use std::io;
use std::sync::atomic::{AtomicU64, Ordering};

use soundcraft_audio_io::FileFormat;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{self as sc, DecoderOptions};
use symphonia::core::errors::Error as SymError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

use super::super::{Builder, Job, OpenError, SourceSamples, check_channel_count, check_rate, malformed, store_encoding, unsupported};
use super::codec::{format_from_codec, sample_format_of, sym_err};
use super::source::CountingFile;
use crate::doc::SourceFormat;
use crate::space::frames_from_file_size;
use crate::store::Store;

/// Probe and decode an audio stream via Symphonia packet by packet, handling mid-stream resets and damaged packets.
pub(super) fn decode_symphonia(
    source: CountingFile,
    pos: &AtomicU64,
    ext: Option<&str>,
    detected: FileFormat,
    job: &mut Job<'_>,
    store: &Store,
    src: &mut SourceFormat,
) -> Result<Builder, OpenError> {
    let mss = MediaSourceStream::new(Box::new(source), MediaSourceStreamOptions::default());
    let mut hint = Hint::new();
    if let Some(ext) = ext {
        hint.with_extension(ext.trim_start_matches('.'));
    }
    let fmt_opts = FormatOptions { enable_gapless: true, ..FormatOptions::default() };
    let probed = symphonia::default::get_probe().format(&hint, mss, &fmt_opts, &MetadataOptions::default()).map_err(sym_err)?;
    let mut reader = probed.format;
    let Some(track) = reader.tracks().iter().find(|t| t.codec_params.codec != sc::CODEC_TYPE_NULL) else {
        // MOV/MP4 files list tracks whose codec symphonia does not know (AC-3, video...).
        return Err(if reader.tracks().is_empty() {
            unsupported("no decodable audio track")
        } else {
            unsupported("this file has no audio track in a codec WavCraft can read; the audio codec is not supported")
        });
    };
    let mut track_id = track.id;
    let others = reader.tracks().iter().filter(|t| t.id != track_id && t.codec_params.codec != sc::CODEC_TYPE_NULL).count();
    if others > 0 {
        src.warnings
            .push(format!("the file has {} audio tracks; opened the first one (track {track_id}) and left the other {others} unopened", others + 1));
    }
    let params = track.codec_params.clone();
    src.sample_rate = params.sample_rate.filter(|&r| r > 0).ok_or_else(|| malformed("unknown sample rate"))?;
    check_rate(src.sample_rate, "the file")?;
    job.check_expected_rate(src.sample_rate)?;
    let channel_count = params.channels.map_or(0, |c| c.count());
    check_channel_count(&format!("{detected:?}"), channel_count)?;
    src.channels = u16::try_from(channel_count).map_err(|_| unsupported("too many channels"))?;
    src.format = format_from_codec(params.codec, detected);
    src.sample_format = sample_format_of(&params);
    let mut decoder = symphonia::default::get_codecs().make(&params, &DecoderOptions::default()).map_err(sym_err)?;
    // The decoder's frame count when the container gives one (FLAC, most MP3s, M4A), else a
    // guess from the file's size. An unknown channel count is taken as stereo.
    let (expected_frames, estimated) = match params.n_frames {
        Some(n) if n > 0 => (n, false),
        _ => (frames_from_file_size(job.file_len, src.sample_rate), true),
    };
    let encoding = store_encoding(SourceSamples::Decoded { flac: params.codec == sc::CODEC_TYPE_FLAC, sample_format: src.sample_format });
    job.check_space(store, expected_frames, params.channels.map_or(2, |c| c.count()).max(1), encoding, estimated)?;

    let mut built: Option<Builder> = None;
    let mut frames: u64 = 0;
    let mut sbuf: Option<SampleBuffer<f32>> = None;
    let (mut errors, mut last_error) = (0usize, String::new());
    loop {
        job.check(pos.load(Ordering::Relaxed))?;
        let packet = match reader.next_packet() {
            Ok(p) => p,
            Err(SymError::IoError(e)) if e.kind() == io::ErrorKind::UnexpectedEof => break,
            Err(SymError::ResetRequired) => {
                sbuf = None;
                let Some(track) = reader.tracks().iter().find(|t| t.codec_params.codec != sc::CODEC_TYPE_NULL) else {
                    break;
                };
                let new_params = track.codec_params.clone();
                let Some(sample_rate) = new_params.sample_rate.filter(|&r| r > 0) else {
                    break;
                };
                let channels = new_params.channels.map(|c| c.count()).unwrap_or(0);
                if sample_rate != src.sample_rate {
                    src.warnings.push(format!(
                        "the sample rate changed from {} to {sample_rate} mid-stream; opened the {frames} frames before that",
                        src.sample_rate
                    ));
                    break;
                }
                if channels != usize::from(src.channels) {
                    src.warnings.push(format!(
                        "the channel count changed from {} to {channels} mid-stream; opened the {frames} frames before that",
                        src.channels
                    ));
                    break;
                }
                let Ok(new_decoder) = symphonia::default::get_codecs().make(&new_params, &DecoderOptions::default()) else {
                    break;
                };
                track_id = track.id;
                decoder = new_decoder;
                continue;
            }
            Err(e) => {
                if frames == 0 {
                    return Err(sym_err(e));
                }
                src.warnings.push(format!("stopped reading after a damaged part of the file ({e}); opened the {frames} frames before it"));
                break;
            }
        };
        if packet.track_id() != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(d) => d,
            Err(SymError::DecodeError(m)) => {
                errors += 1;
                last_error = m.to_string();
                if errors > 1000 && frames == 0 {
                    return Err(malformed(format!("no decodable packets: {m}")));
                }
                continue;
            }
            Err(SymError::IoError(_)) => break,
            Err(e) => return Err(sym_err(e)),
        };
        let spec = *decoded.spec();
        let ch = spec.channels.count();
        if ch == 0 {
            continue;
        }
        if built.is_none() {
            // The decoded stream is authoritative for the channel count.
            src.channels = u16::try_from(ch).map_err(|_| unsupported("too many channels"))?;
            built = Some(Builder::new(store, ch, encoding)?);
        }
        let Some(b) = built.as_mut() else { break };
        if b.planes.len() != ch {
            src.warnings
                .push(format!("the channel count changed from {} to {ch} mid-stream; opened the {frames} frames before that", b.planes.len()));
            break;
        }
        frames += decoded.frames() as u64;
        let sb = match &mut sbuf {
            Some(sb) if sb.capacity() >= decoded.capacity() * ch => sb,
            _ => sbuf.insert(SampleBuffer::<f32>::new(decoded.capacity() as u64, spec)),
        };
        sb.copy_interleaved_ref(decoded);
        for frame in sb.samples().chunks_exact(ch) {
            for (dst, &s) in b.planes.iter_mut().zip(frame) {
                dst.push(if s.is_finite() { s } else { 0.0 });
            }
            if b.full() {
                b.flush()?;
            }
        }
    }
    if params.codec == sc::CODEC_TYPE_FLAC && !estimated && frames < expected_frames {
        src.warnings.push(format!("the file is truncated: opened the {frames} of {expected_frames} frames it should hold"));
    }
    if errors > 0 {
        src.warnings.push(format!("{errors} damaged packet(s) skipped (last: {last_error})"));
    }
    if src.channels == 0 {
        return Err(malformed("stream contains no audio"));
    }
    Ok(match built {
        Some(b) => b,
        None => Builder::new(store, usize::from(src.channels), encoding)?,
    })
}
