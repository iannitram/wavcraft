//! WAV marker chunk codec (`cue ` and `LIST`/`adtl`).

use std::collections::HashMap;

use super::pad_even;
use crate::markers::names::Namer;
use crate::markers::{Marker, Markers};

const CUE_ENTRY: usize = 24;
const MAX_WAV_MARKERS: usize = 100_000;

fn le32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn push_chunk(out: &mut Vec<u8>, id: &[u8; 4], body: &[u8]) {
    out.extend_from_slice(id);
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend_from_slice(body);
    pad_even(out);
}

impl Markers {
    /// The `cue ` chunk and the `LIST`/`adtl` chunk (each with its 8-byte header and pad byte),
    /// for a WAV file; empty when there are no markers. A point is a cue point with a `labl`; a
    /// range also has an `ltxt` (purpose `rgn `) with its length. Positions past 32 bits are left out.
    pub fn to_wav_chunks(&self) -> Vec<u8> {
        let mut out = Vec::new();
        if let Some((cue, adtl)) = self.to_wav_bodies() {
            push_chunk(&mut out, b"cue ", &cue);
            push_chunk(&mut out, b"LIST", &adtl);
        }
        out
    }

    /// The bodies of the `cue ` chunk and the `LIST`/`adtl` chunk (no headers); None when there
    /// is nothing to write.
    pub fn to_wav_bodies(&self) -> Option<(Vec<u8>, Vec<u8>)> {
        let kept: Vec<&Marker> = self.list.iter().filter(|m| m.end <= u64::from(u32::MAX)).take(MAX_WAV_MARKERS).collect();
        if kept.is_empty() {
            return None;
        }
        let mut cue = Vec::with_capacity(4 + kept.len() * CUE_ENTRY);
        cue.extend_from_slice(&(kept.len() as u32).to_le_bytes());
        let mut adtl = b"adtl".to_vec();
        for (i, m) in kept.iter().enumerate() {
            let id = (i + 1) as u32;
            cue.extend_from_slice(&id.to_le_bytes());
            cue.extend_from_slice(&(m.start as u32).to_le_bytes());
            cue.extend_from_slice(b"data");
            cue.extend_from_slice(&0u32.to_le_bytes());
            cue.extend_from_slice(&0u32.to_le_bytes());
            cue.extend_from_slice(&(m.start as u32).to_le_bytes());
            let mut labl = id.to_le_bytes().to_vec();
            labl.extend_from_slice(m.name.as_bytes());
            labl.push(0);
            push_chunk(&mut adtl, b"labl", &labl);
            if !m.description.is_empty() {
                let mut note = id.to_le_bytes().to_vec();
                note.extend_from_slice(m.description.as_bytes());
                note.push(0);
                push_chunk(&mut adtl, b"note", &note);
            }
            if !m.is_point() {
                let mut ltxt = id.to_le_bytes().to_vec();
                ltxt.extend_from_slice(&((m.end - m.start) as u32).to_le_bytes());
                ltxt.extend_from_slice(b"rgn ");
                ltxt.extend_from_slice(&[0u8; 8]);
                push_chunk(&mut adtl, b"ltxt", &ltxt);
            }
        }
        Some((cue, adtl))
    }

    /// Markers from a WAV file's `cue ` chunk body and its `LIST` chunk bodies (those that are
    /// `adtl` are used). Anything malformed is skipped; positions are held to `frames`.
    pub fn from_wav_chunks(cue: &[u8], lists: &[&[u8]], frames: u64) -> Markers {
        let count = le32(cue, 0).unwrap_or(0) as usize;
        let mut points: Vec<(u32, u64)> = Vec::new();
        for i in 0..count.min(MAX_WAV_MARKERS) {
            let at = 4 + i * CUE_ENTRY;
            let (Some(id), Some(off)) = (le32(cue, at), le32(cue, at + 20)) else { break };
            points.push((id, u64::from(off).min(frames)));
        }
        // By cue id; the first record of an id counts (for names, the first that is not empty).
        let mut names: HashMap<u32, String> = HashMap::new();
        let mut lens: HashMap<u32, u64> = HashMap::new();
        let mut notes: HashMap<u32, String> = HashMap::new();
        for list in lists {
            if list.get(..4) != Some(b"adtl") {
                continue;
            }
            let mut pos = 4usize;
            while let (Some(tag), Some(size)) = (list.get(pos..pos + 4), le32(list, pos + 4)) {
                let body = pos + 8;
                let Some(chunk) = list.get(body..body.saturating_add(size as usize).min(list.len())) else { break };
                match tag {
                    b"labl" => {
                        if let Some(id) = le32(chunk, 0) {
                            let text = &chunk[4..];
                            let text = text.split(|&b| b == 0).next().unwrap_or(&[]);
                            let name = String::from_utf8_lossy(text).trim().to_string();
                            if !name.is_empty() {
                                names.entry(id).or_insert(name);
                            }
                        }
                    }
                    b"note" => {
                        if let Some(id) = le32(chunk, 0) {
                            let text = chunk[4..].split(|&b| b == 0).next().unwrap_or(&[]);
                            notes.entry(id).or_insert_with(|| String::from_utf8_lossy(text).to_string());
                        }
                    }
                    b"ltxt" => {
                        if let (Some(id), Some(len)) = (le32(chunk, 0), le32(chunk, 4)) {
                            lens.entry(id).or_insert(u64::from(len));
                        }
                    }
                    _ => {}
                }
                pos = body.saturating_add(size as usize).saturating_add(size as usize & 1);
            }
        }
        let mut out = Markers::new();
        let mut namer = Namer::default();
        for (id, start) in points {
            let end = lens.get(&id).map_or(start, |l| (start + l).min(frames));
            let name = namer.name(names.get(&id).cloned());
            let description = notes.get(&id).cloned().unwrap_or_default();
            out.list.push(Marker { id: out.next_id, name, start, end, description, color: 0 });
            out.next_id += 1;
        }
        out.list.sort_by_key(|m| (m.start, m.id));
        out
    }
}
