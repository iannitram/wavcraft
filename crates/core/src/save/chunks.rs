//! RIFF chunk planner for whole-document WAV saves.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

use crate::doc::{ChunkInfo, DocState};
use crate::meta::Bext;

use super::SampleType;

/// One chunk of the saved file after `fmt `/`fact`, in the order it is written.
pub(super) enum Item {
    /// The samples (written fresh from the document).
    Data,
    /// A chunk the app owns and writes fresh: `bext`, `LIST`/`INFO`.
    Fresh { id: [u8; 4], body: Vec<u8> },
    /// A chunk of the source file, streamed through unchanged.
    Copy(ChunkInfo),
}

/// Chunks the app writes itself or that a save makes stale, so never copied from the source:
/// the format and size chunks, padding, the peak envelope (the audio changed), and the cue list
/// and `adtl` labels (the marker code owns them).
const NOT_COPIED: [&[u8; 4]; 7] = [b"fmt ", b"fact", b"ds64", b"JUNK", b"PEAK", b"cue ", b"data"];

/// The EBU R98 coding-history line for a save.
fn coding_line(ty: SampleType, rate: u32, channels: usize) -> String {
    let mode = match channels {
        1 => "mono",
        2 => "stereo",
        _ => "multi",
    };
    format!("A=PCM,F={rate},W={},M={mode},T=WavCraft", ty.bytes() * 8)
}

/// A chunk of the source is copied only if the file still has it where the table says.
fn source_chunk_is_intact(f: &mut File, len: u64, c: &ChunkInfo) -> bool {
    let mut head = [0u8; 8];
    c.offset.checked_add(8).and_then(|b| b.checked_add(c.size)).is_some_and(|end| end <= len)
        && f.seek(SeekFrom::Start(c.offset)).is_ok()
        && f.read_exact(&mut head).is_ok()
        && head[..4] == c.id
        && u64::from(u32::from_le_bytes([head[4], head[5], head[6], head[7]])) == c.size
}

/// The chunks after `fmt `/`fact` (Roadmap A272, A265, A256): the source's chunks in their
/// original order, the app's own (`data`, `bext`, an edited `LIST`/`INFO`) written fresh in
/// their place, and the source file itself kept open to stream the rest from.
pub(super) fn plan_chunks(doc: &DocState, ty: SampleType, metadata: bool) -> (Vec<Item>, Option<File>) {
    if !metadata {
        return (vec![Item::Data], None);
    }
    let src = doc.source();
    let meta = &src.meta;
    let (path, chunks) = src.relocated.get().unwrap_or_else(|| (src.path.clone(), src.chunks.clone()));
    let usable = src.format == soundcraft_audio_io::FileFormat::Wav && !path.as_os_str().is_empty();
    let mut file = if usable { File::open(&path).ok() } else { None };
    let len = file.as_ref().and_then(|f| f.metadata().ok()).map_or(0, |m| m.len());
    let bext = meta.bext.as_ref().map(|b| {
        let history = Bext::with_history_line(&b.coding_history, &coding_line(ty, doc.sample_rate(), doc.channel_count()));
        Item::Fresh { id: *b"bext", body: b.to_bytes(b.time_reference.saturating_add(doc.start_shift()), &history) }
    });
    let info = (!meta.info.0.is_empty()).then(|| Item::Fresh { id: *b"LIST", body: meta.info.to_bytes() });
    let has_ixml_chunk = chunks.iter().any(|c| c.id == *b"iXML");
    let mut ixml = (meta.chnames_edited && (meta.ixml.is_some() || !has_ixml_chunk))
        .then(|| Item::Fresh { id: *b"iXML", body: crate::meta::ixml_with_names(meta.ixml.as_deref(), &meta.chnames) });
    // f62: the XMP packet is always written from the model (it keeps the text it read, so an
    // unedited one comes back byte for byte): the saved file may hold an edit an undone step does not.
    let mut xmp = if meta.xmp_problem.is_none() { meta.xmp.as_ref().map(|x| Item::Fresh { id: *b"_PMX", body: x.to_bytes() }) } else { None };
    let (mut have_xmp, drop_xmp) = (false, meta.xmp.is_none() && meta.xmp_problem.is_none());
    let (mut bext, mut info) = (bext, info);
    let mut plan = Vec::new();
    let (mut have_data, mut have_info) = (false, false);
    for c in &chunks {
        let Some(f) = file.as_mut() else { break };
        if c.id == *b"data" {
            if !have_data {
                plan.push(Item::Data);
                have_data = true;
            }
            continue;
        }
        if NOT_COPIED.contains(&&c.id) {
            continue;
        }
        if !source_chunk_is_intact(f, len, c) {
            log::warn!(target: "wavcraft_core::save", "the {} chunk is no longer in the source file where it was; it is not kept", c.id_str());
            continue;
        }
        if c.id == *b"bext" && meta.bext.is_some() {
            plan.extend(bext.take());
        } else if c.id == *b"iXML" && meta.ixml.is_some() {
            if meta.chnames_edited {
                plan.extend(ixml.take());
            } else {
                plan.push(Item::Copy(c.clone()));
            }
        } else if c.id == *b"LIST" && is_list(f, c, b"INFO") {
            if meta.info_edited {
                if !have_info {
                    plan.extend(info.take());
                }
            } else {
                plan.push(Item::Copy(c.clone()));
            }
            have_info = true;
        } else if c.id == *b"_PMX" && drop_xmp {
            // The step has no packet (an earlier save added one): none is kept.
        } else if c.id == *b"_PMX" && !have_xmp && xmp.is_some() {
            // The packet takes the place of the first `_PMX`; a later one is copied through.
            plan.extend(xmp.take());
            have_xmp = true;
        } else if c.id == *b"LIST" && is_list(f, c, b"adtl") {
            // The marker code owns the labels with the cue list.
        } else {
            plan.push(Item::Copy(c.clone()));
        }
    }
    if let Some(b) = bext.take() {
        plan.insert(0, b);
    }
    if !have_data {
        plan.push(Item::Data);
    }
    if !have_info {
        plan.extend(info.take());
    }
    plan.extend(ixml.take());
    plan.extend(xmp.take());
    // Markers (A183): the cue list and its `adtl` labels, written fresh after everything else.
    if let Some((cue, adtl)) = doc.markers().to_wav_bodies() {
        plan.push(Item::Fresh { id: *b"cue ", body: cue });
        plan.push(Item::Fresh { id: *b"LIST", body: adtl });
    }
    (plan, file)
}

/// The bytes of every chunk after the `data` chunk's header, pads included: the part of the
/// RIFF size the header writer cannot know by itself.
pub(super) fn plan_extra(plan: &[Item]) -> u64 {
    plan.iter()
        .map(|i| match i {
            Item::Data => 0,
            Item::Fresh { body, .. } => 8 + body.len() as u64 + (body.len() as u64 & 1),
            Item::Copy(c) => 8 + c.size + (c.size & 1),
        })
        .sum()
}

/// Whether the `LIST` chunk `c` has the form type `form`.
fn is_list(f: &mut File, c: &ChunkInfo, form: &[u8; 4]) -> bool {
    let mut t = [0u8; 4];
    c.size >= 4 && f.seek(SeekFrom::Start(c.offset + 8)).is_ok() && f.read_exact(&mut t).is_ok() && &t == form
}
