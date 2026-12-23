//! Counting a compressed file's frames by decoding them, for callers that must know the length
//! before decoding the file whole: the length in its header can be false.

use std::fs::File;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

use soundcraft_audio_io::{AudioInfo, FileFormat, SampleFormat};
use symphonia::core::codecs::{self as sc, DecoderOptions};
use symphonia::core::errors::Error;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

use super::check_container;
use super::guard::check_packet_frames;

/// The frames the compressed file at `path` (probed as `info`) really decodes to, holding one
/// packet at a time and stopping once they pass `max_samples` (frames times channels). 0 for
/// uncompressed audio, whose header is the length read, and for a file this decoder cannot read.
pub(crate) fn counted_frames(path: &Path, info: &AudioInfo, max_samples: u64) -> u64 {
    if matches!(info.format, FileFormat::Wav | FileFormat::Aiff) && info.sample_format != SampleFormat::Compressed {
        return 0;
    }
    let max_frames = max_samples / u64::from(info.channels.max(1));
    let mut frames = 0;
    // A decoder that gives up, or panics, leaves the count so far.
    let _ = catch_unwind(AssertUnwindSafe(|| count(path, max_frames, &mut frames)));
    frames
}

/// Add the frames of `path`'s first audio track to `frames` until the end or past `max_frames`.
fn count(path: &Path, max_frames: u64, frames: &mut u64) -> Option<()> {
    let file = File::open(path).ok()?;
    check_container(&file, file.metadata().ok()?.len()).ok()?;
    let mss = MediaSourceStream::new(Box::new(file), MediaSourceStreamOptions::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let probed = symphonia::default::get_probe().format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default()).ok()?;
    let mut reader = probed.format;
    let track = reader.tracks().iter().find(|t| t.codec_params.codec != sc::CODEC_TYPE_NULL)?;
    let (track_id, params) = (track.id, track.codec_params.clone());
    check_packet_frames(&params).ok()?;
    let mut decoder = symphonia::default::get_codecs().make(&params, &DecoderOptions::default()).ok()?;
    while *frames <= max_frames {
        let packet = reader.next_packet().ok()?;
        if packet.track_id() != track_id {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(decoded) => *frames = frames.saturating_add(decoded.frames() as u64),
            Err(Error::DecodeError(_)) => {}
            Err(_) => return None,
        }
    }
    Some(())
}
