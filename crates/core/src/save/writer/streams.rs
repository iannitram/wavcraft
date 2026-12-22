//! Container stream dispatch for WAV, AIFF, FLAC, Vorbis, MP3, Wave64, CAF, and AU.

use std::fs::File;
use std::io::{self, BufWriter, Write};

use crate::doc::{ChunkInfo, DocState};
use crate::save::api::Hooks;
use crate::save::flac::write_flac_stream;
use crate::save::formats::{AiffKind, Container, Part, SampleType, SaveFormat};
use crate::save::headers::{write_aiff_header, write_au_header, write_caf_header, write_w64_header};
use crate::save::mp3::write_mp3_stream;
use crate::save::pcm::{invalid, write_pcm};
use crate::save::tags;
use crate::save::vorbis::write_vorbis_stream;

use super::wav::write_wav_stream;

/// Stream the document into `file` in `format`; durable (synced) before it returns. Returns the
/// file and, for a WAV, the chunk table it now holds (empty for AIFF, FLAC and Vorbis).
pub(super) fn write_stream(
    doc: &DocState,
    file: File,
    format: SaveFormat,
    ty: SampleType,
    part: &Part,
    progress: &mut dyn FnMut(f64),
    hooks: Hooks,
) -> io::Result<(File, Vec<ChunkInfo>)> {
    if format == SaveFormat::Vorbis {
        return write_vorbis_stream(doc, file, part, progress, hooks).map(|file| (file, Vec::new()));
    }
    if format == SaveFormat::Mp3 {
        return write_mp3_stream(doc, file, part, progress, hooks).map(|file| (file, Vec::new()));
    }
    if let Some(container) = hooks.plain {
        // Wave64, CAF and AU have no RIFF chunk table: nothing is recorded for a later copy.
        return write_plain(doc, file, container, ty, part, progress, hooks).map(|file| (file, Vec::new()));
    }
    let frames = part.frames.end - part.frames.start;
    let channels = part.channels.len();
    let mut out = BufWriter::with_capacity(1 << 20, file);
    let mut table = Vec::new();
    match format {
        SaveFormat::Wav => {
            table = write_wav_stream(&mut out, doc, ty, part, progress, hooks)?;
        }
        SaveFormat::Aiff => {
            let ch16 = i16::try_from(channels).map_err(|_| invalid("too many channels for AIFF"))?;
            // f100 (A184): the markers go after the audio as one `MARK` chunk, for a whole-document
            // save with metadata on (A262 off drops markers with the rest).
            let whole = part.frames.start == 0 && part.frames.end == doc.len_frames() && part.channels.iter().copied().eq(0..doc.channel_count());
            let marks = if whole && hooks.metadata { doc.markers().to_aiff_mark() } else { Vec::new() };
            let mut kept = if whole && hooks.metadata { tags::aiff_chunks(doc) } else { None };
            let extra = marks.len() as u64 + kept.as_ref().map_or(0, tags::Kept::len);
            let data_len = write_aiff_header(&mut out, ch16, doc.sample_rate(), ty, frames, hooks.aiff, extra)?;
            // Big-endian, except little-endian integers (`sowt`); float is always `fl32`.
            let big = !(hooks.aiff == AiffKind::AifcSowt && ty != SampleType::Float32);
            write_pcm(&mut out, doc, ty, part, progress, hooks, big)?;
            if data_len & 1 == 1 {
                out.write_all(&[0])?;
            }
            out.write_all(&marks)?;
            if let Some(kept) = &mut kept {
                kept.copy_to(&mut out)?;
            }
        }
        SaveFormat::Flac => {
            write_flac_stream(&mut out, doc, ty, part, progress, hooks)?;
        }
        SaveFormat::Vorbis => return Err(invalid("Vorbis has its own writer")),
        SaveFormat::Mp3 => return Err(invalid("MP3 has its own writer")),
    }
    let file = out.into_inner().map_err(|e| e.into_error())?;
    file.sync_all()?;
    Ok((file, table))
}

/// Wave64, CAF or AU: the header, then the samples of `part` (big-endian for CAF and AU), padded
/// as the container asks, durable before it returns.
fn write_plain(
    doc: &DocState,
    file: File,
    container: Container,
    ty: SampleType,
    part: &Part,
    progress: &mut dyn FnMut(f64),
    hooks: Hooks,
) -> io::Result<File> {
    let frames = part.frames.end - part.frames.start;
    let channels = u16::try_from(part.channels.len()).map_err(|_| invalid("too many channels"))?;
    let rate = doc.sample_rate();
    let mut out = BufWriter::with_capacity(1 << 20, file);
    let data_len = match container {
        Container::W64 => write_w64_header(&mut out, channels, rate, ty, frames)?,
        Container::Caf => write_caf_header(&mut out, channels, rate, ty, frames)?,
        Container::Au => write_au_header(&mut out, channels, rate, ty, frames)?,
        Container::Wav => return Err(invalid("WAV has its own writer")),
    };
    write_pcm(&mut out, doc, ty, part, progress, hooks, container.big_endian())?;
    // Wave64 pads its data to a multiple of 8 bytes; CAF and AU do not pad.
    let pad = match container {
        Container::W64 => (8 - data_len % 8) % 8,
        _ => 0,
    };
    out.write_all(&[0u8; 8][..pad as usize])?;
    let file = out.into_inner().map_err(|e| e.into_error())?;
    file.sync_all()?;
    Ok(file)
}
