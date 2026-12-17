//! Ogg Vorbis streaming save pipeline (f93).

use std::fmt;
use std::fs::File;
use std::io::{self, BufWriter};

use crate::doc::DocState;

use super::{Hooks, Part, invalid, stream_samples};

fn invalid_err(e: impl fmt::Display) -> io::Error {
    io::Error::other(format!("Vorbis encoder: {e}"))
}

/// The Ogg Vorbis writer: the encoder owns the buffered file while it runs and hands it back at
/// the end; blocks of 64 K frames go in as they are read from the document.
pub(super) fn write_vorbis_stream(doc: &DocState, file: File, part: &Part, progress: &mut dyn FnMut(f64), hooks: Hooks) -> io::Result<File> {
    let channels = part.channels.len();
    let rate = std::num::NonZeroU32::new(doc.sample_rate()).ok_or_else(|| invalid("sample rate 0"))?;
    let ch8 = u8::try_from(channels).ok().and_then(std::num::NonZeroU8::new).ok_or_else(|| invalid("too many channels for Vorbis (255 at most)"))?;
    let out = BufWriter::with_capacity(1 << 20, file);
    let mut builder = vorbis_rs::VorbisEncoderBuilder::new(rate, ch8, out).map_err(invalid_err)?;
    builder.bitrate_management_strategy(vorbis_rs::VorbisBitrateManagementStrategy::QualityVbr { target_quality: hooks.quality / 10.0 });
    let mut enc = builder.build().map_err(invalid_err)?;
    stream_samples(doc, part, progress, hooks, |bufs, n| {
        let block: Vec<&[f32]> = bufs.iter().map(|b| &b[..n]).collect();
        enc.encode_audio_block(&block).map_err(invalid_err)
    })?;
    let out = enc.finish().map_err(invalid_err)?;
    let file = out.into_inner().map_err(|e| e.into_error())?;
    file.sync_all()?;
    Ok(file)
}
