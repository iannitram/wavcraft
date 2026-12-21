//! Packet-by-packet Symphonia decode loop, mid-stream reset handling, and plane flushing.

use std::io;
use std::sync::atomic::{AtomicU64, Ordering};

use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{self as sc, DecoderOptions};
use symphonia::core::errors::Error as SymError;

use super::super::super::{Builder, Job, OpenError, malformed, unsupported};
use super::super::codec::sym_err;
use super::StreamSetup;
use crate::doc::SourceFormat;
use crate::store::Store;

/// Decode packets from an initialized Symphonia reader/decoder into store blocks, handling resets and damaged packets.
pub(super) fn decode_packets(
    setup: StreamSetup,
    pos: &AtomicU64,
    job: &mut Job<'_>,
    store: &Store,
    src: &mut SourceFormat,
) -> Result<Builder, OpenError> {
    let StreamSetup { mut reader, mut decoder, mut track_id, is_flac, expected_frames, estimated, encoding } = setup;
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
    if is_flac && !estimated && frames < expected_frames {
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
