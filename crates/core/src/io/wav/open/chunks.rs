//! RIFF / RF64 / BW64 chunk walker for WAV headers and embedded metadata.

use super::super::bytes::{le_u32, le_u64, tag};
use super::super::header::parse_bext;
use super::super::header::{Fmt, parse_fmt};
use crate::doc::{ChunkInfo, SourceFormat};
use crate::io::{Job, OpenError};

/// Parsed `fmt ` and first `data` chunk descriptors gathered while scanning a WAV file.
pub(super) struct WavChunks {
    pub(super) fmt: Option<Fmt>,
    /// `(start, length_used, length_declared, size_field_was_zero)`
    pub(super) data: Option<(u64, u64, u64, bool)>,
}

/// Walk RIFF/RF64 chunks starting at offset 12, recording metadata and returning `fmt`/`data`.
pub(super) fn walk_chunks(job: &mut Job<'_>, src: &mut SourceFormat, is_rf64: bool) -> Result<WavChunks, OpenError> {
    let file_len = job.file_len;
    let mut ds64_data: Option<u64> = None;
    let mut fmt: Option<Fmt> = None;
    let mut data: Option<(u64, u64, u64, bool)> = None;
    let mut pos: u64 = 12;
    let mut chunks = 0usize;
    loop {
        let header = job.read_at(pos, 8)?;
        let (Some(id), Some(size32)) = (tag(&header, 0), le_u32(&header, 4)) else { break };
        chunks += 1;
        if chunks > 100_000 {
            break;
        }
        let body = pos + 8;
        let remaining = file_len.saturating_sub(body);
        let mut size = u64::from(size32);
        if &id == b"data" && is_rf64 && size32 == u32::MAX {
            size = ds64_data.unwrap_or(remaining);
        }
        let declared = size;
        src.chunks.push(ChunkInfo { id, offset: pos, size: declared });
        if &id == b"data" {
            let zero = size32 == 0 && !is_rf64;
            let len = if zero { remaining } else { declared.min(remaining) };
            if data.is_none() {
                data = Some((body, len, declared, zero));
            }
            if declared > remaining {
                break;
            }
        } else {
            if declared > remaining {
                break;
            }
            match &id {
                b"fmt " => fmt = Some(parse_fmt(&job.read_at(body, declared)?)?),
                b"bext" if declared <= crate::meta::MAX_META_BYTES => {
                    let raw = job.read_at(body, declared)?;
                    src.bwf = parse_bext(&raw);
                    src.meta.bext = crate::meta::Bext::parse(&raw);
                }
                b"_PMX" if src.meta.xmp.is_none() && src.meta.xmp_problem.is_none() => {
                    let read = if declared <= crate::xmp::MAX_XMP_BYTES {
                        crate::xmp::Xmp::parse(&job.read_at(body, declared)?)
                    } else {
                        Err("the packet is larger than 4 MiB".to_string())
                    };
                    match read {
                        Ok(x) => src.meta.xmp = Some(x),
                        Err(e) => {
                            src.warnings.push(format!("the XMP packet could not be read ({e}); it is kept as it is"));
                            src.meta.xmp_problem = Some(e);
                        }
                    }
                }
                b"LIST" if declared <= crate::meta::MAX_META_BYTES && src.meta.info.0.is_empty() => {
                    if let Some(tags) = crate::meta::InfoTags::parse(&job.read_at(body, declared)?) {
                        src.meta.info = tags;
                    }
                }
                b"iXML" if declared <= crate::meta::MAX_META_BYTES => src.meta.ixml = Some(job.read_at(body, declared)?),
                b"ds64" => ds64_data = le_u64(&job.read_at(body, declared.min(64))?, 8),
                _ => {}
            }
        }
        // RIFF chunks are word-aligned (2-byte boundary), so odd-sized chunks carry a 1-byte pad.
        pos = body + declared + (declared & 1);
    }
    Ok(WavChunks { fmt, data })
}
