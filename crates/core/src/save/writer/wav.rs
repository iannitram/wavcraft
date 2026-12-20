//! RIFF/RF64 WAV chunk planning, streaming PCM write, and chunk relocation table builder.

use std::fs::File;
use std::io::{self, BufWriter, Read, Seek, SeekFrom, Write};

use crate::doc::{ChunkInfo, DocState};
use crate::save::api::Hooks;
use crate::save::chunks::{Item, plan_chunks, plan_extra};
use crate::save::formats::{Part, SampleType};
use crate::save::headers::{WavHeaderSpec, write_header};
use crate::save::pcm::{invalid, write_pcm};

/// Write a WAV/RF64 stream into `out`, returning the resulting RIFF chunk relocation table.
pub(super) fn write_wav_stream(
    out: &mut BufWriter<File>,
    doc: &DocState,
    ty: SampleType,
    part: &Part,
    progress: &mut dyn FnMut(f64),
    hooks: Hooks,
) -> io::Result<Vec<ChunkInfo>> {
    let frames = part.frames.end - part.frames.start;
    let channels = part.channels.len();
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
    let (data_len, mut pos) = write_header(out, spec)?;
    let mut table = Vec::new();
    for item in &plan {
        match item {
            Item::Data => {
                table.push(ChunkInfo { id: *b"data", offset: pos, size: data_len });
                out.write_all(b"data")?;
                out.write_all(&u32::try_from(data_len).unwrap_or(u32::MAX).to_le_bytes())?;
                write_pcm(out, doc, ty, part, progress, hooks, false)?;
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
                let f = source.as_mut().ok_or_else(|| io::Error::other("the source file went away"))?;
                f.seek(SeekFrom::Start(c.offset + 8))?;
                table.push(ChunkInfo { id: c.id, offset: pos, size: c.size });
                out.write_all(&c.id)?;
                out.write_all(&(c.size as u32).to_le_bytes())?;
                let copied = io::copy(&mut f.take(c.size), out)?;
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
    Ok(table)
}
