use std::path::PathBuf;

use soundcraft_audio_io::BwfInfo;

use super::super::Extra;
use super::MAGIC;
use super::checksum::fnv1a;
use super::format::{encoding_from_name, format_from, sample_from, unesc};
use crate::doc::{ChunkInfo, SourceFormat};
use crate::markers::Marker;
use crate::store::{BlockId, BlockRef, Encoding};

/// A journal read back, not yet tied to a store.
pub(in super::super) struct Parsed {
    pub(in super::super) next_id: u64,
    pub(in super::super) sources: Vec<SourceFormat>,
    pub(in super::super) blocks: Vec<BlockRef>,
    pub(in super::super) chans: Vec<Vec<(u64, u32, u32)>>,
    pub(in super::super) steps: Vec<ParsedStep>,
    /// Per step with a `marks` line: its step index and next marker id.
    pub(in super::super) marks: Vec<(usize, u64)>,
    /// Per `mark` line: its step index and the marker.
    pub(in super::super) mark_items: Vec<(usize, Marker)>,
    pub(in super::super) extras: Vec<(usize, Extra)>,
    pub(in super::super) cursor: usize,
}

/// A step as read: label, sample rate, source index, channel indexes.
pub(in super::super) struct ParsedStep {
    pub(in super::super) label: String,
    pub(in super::super) rate: u32,
    pub(in super::super) source: usize,
    pub(in super::super) chans: Vec<usize>,
}

/// The source the `src-*` line being read belongs to (the last `source` line).
fn src_mut(sources: &mut [SourceFormat]) -> Result<&mut SourceFormat, String> {
    sources.last_mut().ok_or_else(|| "a source line before any source".to_string())
}

pub(in super::super) fn decode(text: &str) -> Result<Parsed, String> {
    let sum_at = text.rfind("sum ").ok_or("no checksum line (the journal is cut short)")?;
    let (body, tail) = text.split_at(sum_at);
    if tail.trim_end().strip_prefix("sum ").map(str::trim) != Some(&format!("{:016x}", fnv1a(body.as_bytes()))) {
        return Err("the checksum does not match (the journal is damaged)".to_string());
    }
    let mut lines = body.lines();
    if lines.next() != Some(MAGIC) {
        return Err("not a journal this version reads".to_string());
    }
    let num =
        |t: Option<&str>| -> Result<u64, String> { t.ok_or("a line is too short")?.parse::<u64>().map_err(|_| "a number is wrong".to_string()) };
    let mut p = Parsed {
        next_id: 0,
        sources: Vec::new(),
        blocks: Vec::new(),
        chans: Vec::new(),
        steps: Vec::new(),
        marks: Vec::new(),
        mark_items: Vec::new(),
        extras: Vec::new(),
        cursor: usize::MAX,
    };
    for line in lines {
        let mut t = line.split_whitespace();
        match t.next() {
            Some("next-id") => p.next_id = num(t.next())?,
            Some("source") => {
                if num(t.next())? != p.sources.len() as u64 {
                    return Err("sources out of order".to_string());
                }
                let mut src = SourceFormat::synthetic(1, 1);
                src.chunks.clear();
                p.sources.push(src);
            }
            Some("src-path") => src_mut(&mut p.sources)?.path = PathBuf::from(unesc(t.next().ok_or("a line is too short")?)?),
            Some("src-format") => src_mut(&mut p.sources)?.format = format_from(t.next().unwrap_or("")),
            Some("src-sample") => src_mut(&mut p.sources)?.sample_format = sample_from(t.next().unwrap_or("")),
            Some("src-rate") => src_mut(&mut p.sources)?.sample_rate = u32::try_from(num(t.next())?).map_err(|_| "a rate is too big")?,
            Some("src-channels") => src_mut(&mut p.sources)?.channels = u16::try_from(num(t.next())?).map_err(|_| "too many channels")?,
            Some("src-rf64") => src_mut(&mut p.sources)?.rf64 = num(t.next())? != 0,
            Some("src-bwf") => {
                let mut f = || unesc(t.next().unwrap_or(""));
                let (description, originator, originator_reference, origination_date, origination_time) = (f()?, f()?, f()?, f()?, f()?);
                let time_reference = num(t.next())?;
                src_mut(&mut p.sources)?.bwf =
                    Some(BwfInfo { description, originator, originator_reference, origination_date, origination_time, time_reference });
            }
            Some("src-chunk") => {
                let hex = t.next().ok_or("a line is too short")?;
                let mut id = [0u8; 4];
                for (i, b) in id.iter_mut().enumerate() {
                    *b = u8::from_str_radix(hex.get(i * 2..i * 2 + 2).ok_or("a chunk id is wrong")?, 16).map_err(|_| "a chunk id is wrong")?;
                }
                src_mut(&mut p.sources)?.chunks.push(ChunkInfo { id, offset: num(t.next())?, size: num(t.next())? });
            }
            Some("src-warn") => src_mut(&mut p.sources)?.warnings.push(unesc(t.next().ok_or("a line is too short")?)?),
            Some("block") => p.blocks.push(BlockRef {
                id: BlockId(num(t.next())?),
                pack: u32::try_from(num(t.next())?).map_err(|_| "a pack number is too big")?,
                byte_offset: num(t.next())?,
                frames: u32::try_from(num(t.next())?).map_err(|_| "a block is too long")?,
                // A journal from before the encoding was written reads as f32, the only one then.
                encoding: match t.next() {
                    None => Encoding::F32,
                    Some(name) => encoding_from_name(name).ok_or("a block's encoding is unknown")?,
                },
            }),
            Some("chan") => {
                if num(t.next())? != p.chans.len() as u64 {
                    return Err("channels out of order".to_string());
                }
                let n = num(t.next())?;
                p.chans.push(Vec::with_capacity(usize::try_from(n.min(1 << 20)).unwrap_or(0)));
            }
            Some("p") => {
                let piece = (
                    num(t.next())?,
                    u32::try_from(num(t.next())?).map_err(|_| "a piece is too long")?,
                    u32::try_from(num(t.next())?).map_err(|_| "a piece is too long")?,
                );
                p.chans.last_mut().ok_or("a piece before any channel")?.push(piece);
            }
            Some("step") => {
                let label = unesc(t.next().ok_or("a line is too short")?)?;
                let rate = u32::try_from(num(t.next())?).map_err(|_| "a rate is too big")?;
                let source = usize::try_from(num(t.next())?).map_err(|_| "a source index is too big")?;
                let chans = t.map(|x| x.parse::<usize>().map_err(|_| "a channel index is wrong".to_string())).collect::<Result<Vec<_>, _>>()?;
                p.steps.push(ParsedStep { label, rate, source, chans });
            }
            Some("marks") => {
                let step = usize::try_from(num(t.next())?).map_err(|_| "a step index is too big")?;
                p.marks.push((step, num(t.next())?));
            }
            Some("mark") => {
                let step = usize::try_from(num(t.next())?).map_err(|_| "a step index is too big")?;
                let id = num(t.next())?;
                let start = num(t.next())?;
                let end = num(t.next())?;
                let name = unesc(t.next().ok_or("a line is too short")?)?;
                // Colour and description are not in the journal (the line format is fixed).
                p.mark_items.push((step, Marker { id, name, start, end, description: String::new(), color: 0 }));
            }
            Some("extra") => {
                let step = usize::try_from(num(t.next())?).map_err(|_| "a step index is too big")?;
                let key = unesc(t.next().ok_or("a line is too short")?)?;
                let version = u32::try_from(num(t.next())?).map_err(|_| "a version is too big")?;
                let data = unesc(t.next().ok_or("a line is too short")?)?;
                if key.is_empty() {
                    return Err("an extra record has no key".to_string());
                }
                p.extras.push((step, Extra { key, version, data }));
            }
            Some("cursor") => p.cursor = usize::try_from(num(t.next())?).map_err(|_| "the cursor is too big")?,
            Some(other) => return Err(format!("a line this version does not know: {other}")),
            None => {}
        }
    }
    if p.steps.is_empty() || p.cursor >= p.steps.len() || p.next_id == 0 || p.steps.iter().any(|s| s.rate == 0) {
        return Err("the journal is incomplete".to_string());
    }
    if p.steps.iter().any(|s| s.source >= p.sources.len()) {
        return Err("a step names a source that is not there".to_string());
    }
    if p.extras.iter().any(|(i, _)| *i >= p.steps.len()) {
        return Err("an extra record names a step that is not there".to_string());
    }
    if p.marks.iter().any(|(i, _)| *i >= p.steps.len()) || p.mark_items.iter().any(|(i, _)| *i >= p.steps.len()) {
        return Err("a marker names a step that is not there".to_string());
    }
    Ok(p)
}
