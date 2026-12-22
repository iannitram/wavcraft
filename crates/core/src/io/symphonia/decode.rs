//! Probing and packet-by-packet decoding of audio streams via symphonia.

mod stream;

use std::sync::atomic::AtomicU64;

use soundcraft_audio_io::FileFormat;
use symphonia::core::codecs::{self as sc, Decoder, DecoderOptions};
use symphonia::core::formats::{FormatOptions, FormatReader};
use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

use super::super::{Builder, Job, OpenError, SourceSamples, check_channel_count, check_rate, malformed, store_encoding, unsupported};
use super::codec::{format_from_codec, sample_format_of, sym_err};
use super::guard::check_packet_frames;
use super::source::CountingFile;
use crate::doc::SourceFormat;
use crate::space::frames_from_file_size;
use crate::store::{Encoding, Store};

/// Probed Symphonia reader, active track decoder, and frame/encoding metadata ready for packet streaming.
struct StreamSetup {
    reader: Box<dyn FormatReader>,
    decoder: Box<dyn Decoder>,
    track_id: u32,
    is_flac: bool,
    expected_frames: u64,
    estimated: bool,
    encoding: Encoding,
}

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
    let reader = probed.format;
    let Some(track) = reader.tracks().iter().find(|t| t.codec_params.codec != sc::CODEC_TYPE_NULL) else {
        // MOV/MP4 files list tracks whose codec symphonia does not know (AC-3, video...).
        return Err(if reader.tracks().is_empty() {
            unsupported("no decodable audio track")
        } else {
            unsupported("this file has no audio track in a codec WavCraft can read; the audio codec is not supported")
        });
    };
    let track_id = track.id;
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
    check_packet_frames(&params)?;
    let decoder = symphonia::default::get_codecs().make(&params, &DecoderOptions::default()).map_err(sym_err)?;
    // The decoder's frame count when the container gives one (FLAC, most MP3s, M4A), else a
    // guess from the file's size. An unknown channel count is taken as stereo.
    let (expected_frames, estimated) = match params.n_frames {
        Some(n) if n > 0 => (n, false),
        _ => (frames_from_file_size(job.file_len, src.sample_rate), true),
    };
    let is_flac = params.codec == sc::CODEC_TYPE_FLAC;
    let encoding = store_encoding(SourceSamples::Decoded { flac: is_flac, sample_format: src.sample_format });
    job.check_space(store, expected_frames, params.channels.map_or(2, |c| c.count()).max(1), encoding, estimated)?;
    let setup = StreamSetup { reader, decoder, track_id, is_flac, expected_frames, estimated, encoding };
    stream::decode_packets(setup, pos, job, store, src)
}
