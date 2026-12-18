//! Core save pipeline and container stream writers (WAV, AIFF, FLAC, Wave64, CAF, AU).

use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::Path;

use crate::doc::{ChunkInfo, DocState};
use crate::mp3_options::mp3_check;

use super::api::Hooks;
use super::chunks::{Item, plan_chunks, plan_extra};
use super::flac::write_flac_stream;
use super::formats::{AiffKind, Container, Part, SampleType, SaveError, SaveFormat};
use super::headers::{WavHeaderSpec, write_aiff_header, write_au_header, write_caf_header, write_header, write_w64_header};
use super::mp3::write_mp3_stream;
use super::pcm::{cancelled, invalid, write_pcm};
use super::temp::{TempFile, remove_leftover_temps};
use super::vorbis::write_vorbis_stream;

pub(super) fn save_inner(
    doc: &DocState,
    target: &Path,
    format: SaveFormat,
    ty: SampleType,
    part: &Part,
    progress: &mut dyn FnMut(f64),
    hooks: Hooks,
) -> Result<(), SaveError> {
    if part.frames.start > part.frames.end || part.frames.end > doc.len_frames() || part.channels.iter().any(|&ch| ch >= doc.channel_count()) {
        return Err(SaveError::Io(io::Error::new(io::ErrorKind::InvalidInput, "invalid document part")));
    }
    let frames = part.frames.end.saturating_sub(part.frames.start);
    if frames == 0 || part.channels.is_empty() {
        return Err(SaveError::Empty);
    }
    if !format.accepts(ty) {
        return Err(SaveError::Unsupported(format!("{} cannot hold {} samples", format.name(), ty.describe())));
    }
    if format == SaveFormat::Mp3 {
        // Checked before the temporary file is made, so a refused save leaves no file behind.
        let channels = u16::try_from(part.channels.len()).unwrap_or(u16::MAX);
        mp3_check(doc.sample_rate(), channels, hooks.mp3).map_err(SaveError::Unsupported)?;
    }
    remove_leftover_temps(target);
    let tmp = TempFile::create(target, false).map_err(SaveError::Io)?;
    let TempFile { path: tmp, file } = tmp;
    // Written through the handle made by the exclusive create, never reopened by name.
    let (file, written) = match write_stream(doc, file, format, ty, part, progress, hooks) {
        Ok(done) => done,
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            if e.kind() == io::ErrorKind::Interrupted && cancelled(hooks) {
                log::info!(target: "wavcraft_core::save", "save to {} cancelled, the file is unchanged", target.display());
                return Err(SaveError::Cancelled);
            }
            log::warn!(target: "wavcraft_core::save", "save to {} failed, the file is unchanged: {e}", target.display());
            return Err(SaveError::Io(e));
        }
    };
    if let Err(e) = std::fs::rename(&tmp, target) {
        drop(file);
        // The Windows dev machine's review (2026-10-19): a failed save leaves nothing behind. The target is
        // untouched (the rename did not happen) and this save's temporary file goes too.
        let _ = std::fs::remove_file(&tmp);
        log::warn!(target: "wavcraft_core::save", "could not replace {}, the file is unchanged: {e}", target.display());
        return Err(SaveError::Io(io::Error::new(e.kind(), format!("could not replace the file ({e}); it is unchanged"))));
    }
    drop(file);
    // The file on disk now holds the chunks at new places: later saves copy from there. Only a
    // WAV has a RIFF chunk table to copy from; an AIFF or FLAC file must not be recorded.
    // A save without metadata holds none of the source's chunks, so it must not be recorded either.
    if hooks.relocate && hooks.metadata && format == SaveFormat::Wav {
        doc.source().relocated.set(target.to_path_buf(), written);
    }
    log::info!(target: "wavcraft_core::save", "saved {} frames as {} {} to {}", frames, ty.describe(), hooks.plain.map_or(format.name(), Container::describe), target.display());
    Ok(())
}

/// Stream the document into `file` in `format`; durable (synced) before it returns. Returns the
/// file and, for a WAV, the chunk table it now holds (empty for AIFF, FLAC and Vorbis).
fn write_stream(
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
            let out_channels = hooks.transform.map_or(channels, |c| c.borrow().channels);
            let ch16 = u16::try_from(out_channels).map_err(|_| invalid("too many channels for WAV"))?;
            let whole = part.frames.start == 0 && part.frames.end == doc.len_frames() && part.channels.iter().copied().eq(0..doc.channel_count());
            let (mut plan, mut source) = if whole && hooks.source_chunks { plan_chunks(doc, ty, hooks.metadata) } else { (vec![Item::Data], None) };
            if hooks.metadata {
                // A262: the caller's chunks go last, so the RIFF size and the relocation table cover them.
                plan.extend(hooks.extra.iter().map(|c| Item::Fresh { id: c.id, body: c.data.clone() }));
            }
            // More than two channels, or a speaker mask the file came with, is written as
            // WAVE_FORMAT_EXTENSIBLE with that mask (0 for an unlabelled file), so the count and
            // the labels survive a save (A134). The mask only applies when its speakers are these channels.
            let mask = crate::channels::usable_mask(doc.source().channel_mask, out_channels);
            let extensible = (out_channels > 2 || mask.is_some()).then(|| mask.unwrap_or(0));
            let spec = WavHeaderSpec {
                channels: ch16,
                sample_rate: doc.sample_rate(),
                ty,
                frames,
                extra: plan_extra(&plan),
                extensible,
                rf64_over: hooks.rf64_over,
            };
            let (data_len, mut pos) = write_header(&mut out, spec)?;
            for item in &plan {
                match item {
                    Item::Data => {
                        table.push(ChunkInfo { id: *b"data", offset: pos, size: data_len });
                        out.write_all(b"data")?;
                        out.write_all(&u32::try_from(data_len).unwrap_or(u32::MAX).to_le_bytes())?;
                        write_pcm(&mut out, doc, ty, part, progress, hooks, false)?;
                        if data_len & 1 == 1 {
                            out.write_all(&[0])?;
                        }
                        pos += 8 + data_len + (data_len & 1);
                    }
                    Item::Fresh { id, body } => {
                        table.push(ChunkInfo { id: *id, offset: pos, size: body.len() as u64 });
                        out.write_all(id)?;
                        out.write_all(&(body.len() as u32).to_le_bytes())?;
                        out.write_all(body)?;
                        if body.len() & 1 == 1 {
                            out.write_all(&[0])?;
                        }
                        pos += 8 + body.len() as u64 + (body.len() as u64 & 1);
                    }
                    Item::Copy(c) => {
                        use std::io::{Read, Seek, SeekFrom};
                        let f = source.as_mut().ok_or_else(|| io::Error::other("the source file went away"))?;
                        f.seek(SeekFrom::Start(c.offset + 8))?;
                        table.push(ChunkInfo { id: c.id, offset: pos, size: c.size });
                        out.write_all(&c.id)?;
                        out.write_all(&(c.size as u32).to_le_bytes())?;
                        let copied = io::copy(&mut f.take(c.size), &mut out)?;
                        if copied != c.size {
                            return Err(io::Error::new(
                                io::ErrorKind::UnexpectedEof,
                                format!("the {} chunk of the source file changed while saving", c.id_str()),
                            ));
                        }
                        if c.size & 1 == 1 {
                            out.write_all(&[0])?;
                        }
                        pos += 8 + c.size + (c.size & 1);
                    }
                }
            }
        }
        SaveFormat::Aiff => {
            let ch16 = i16::try_from(channels).map_err(|_| invalid("too many channels for AIFF"))?;
            // f100 (A184): the markers go after the audio as one `MARK` chunk, for a whole-document
            // save with metadata on (A262 off drops markers with the rest).
            let whole = part.frames.start == 0 && part.frames.end == doc.len_frames() && part.channels.iter().copied().eq(0..doc.channel_count());
            let marks = if whole && hooks.metadata { doc.markers().to_aiff_mark() } else { Vec::new() };
            let data_len = write_aiff_header(&mut out, ch16, doc.sample_rate(), ty, frames, hooks.aiff, marks.len() as u64)?;
            // Big-endian, except little-endian integers (`sowt`); float is always `fl32`.
            let big = !(hooks.aiff == AiffKind::AifcSowt && ty != SampleType::Float32);
            write_pcm(&mut out, doc, ty, part, progress, hooks, big)?;
            if data_len & 1 == 1 {
                out.write_all(&[0])?;
            }
            out.write_all(&marks)?;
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
