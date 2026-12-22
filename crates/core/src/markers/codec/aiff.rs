//! AIFF marker chunk codec (`MARK`).

use std::collections::HashMap;

use super::pad_even;
use crate::markers::names::Namer;
use crate::markers::{Marker, Markers};

/// AIFF stores markers in one `MARK` chunk: a big-endian count, then per marker an id, a frame
/// position and a Pascal string. It has no ranges, so a range is written as two markers: its
/// start named `[<name>` and its end named `]<name>` (same name, later position). On reading,
/// a `[` marker and the next `]` marker with the same name make one range named `<name>`; any
/// marker not part of such a pair is a point with its name as it is. A point whose own name
/// begins with `[` or `]` would be read back as half of a pair, which is the one limit of the
/// convention. A description and a colour have no place in the chunk and are not saved.
impl Markers {
    /// The `MARK` chunk with its 8-byte header and pad byte; empty when there are no markers.
    /// Positions past 32 bits are left out.
    pub fn to_aiff_mark(&self) -> Vec<u8> {
        fn pstring(out: &mut Vec<u8>, text: &str) {
            let mut n = text.len().min(255);
            while !text.is_char_boundary(n) {
                n -= 1;
            }
            out.push(n as u8);
            out.extend_from_slice(&text.as_bytes()[..n]);
            if (n + 1) & 1 == 1 {
                out.push(0);
            }
        }
        let mut entries: Vec<(u32, String)> = Vec::new();
        for m in self.list.iter().filter(|m| m.end <= u64::from(u32::MAX)) {
            if m.is_point() {
                entries.push((m.start as u32, m.name.clone()));
            } else {
                entries.push((m.start as u32, format!("[{}", m.name)));
                entries.push((m.end as u32, format!("]{}", m.name)));
            }
        }
        entries.truncate(i16::MAX as usize);
        if entries.is_empty() {
            return Vec::new();
        }
        let mut body = (entries.len() as u16).to_be_bytes().to_vec();
        for (i, (pos, name)) in entries.iter().enumerate() {
            body.extend_from_slice(&((i + 1) as i16).to_be_bytes());
            body.extend_from_slice(&pos.to_be_bytes());
            pstring(&mut body, name);
        }
        let mut out = b"MARK".to_vec();
        out.extend_from_slice(&(body.len() as u32).to_be_bytes());
        out.extend_from_slice(&body);
        pad_even(&mut out);
        out
    }

    /// Markers from the body of an AIFF `MARK` chunk (see the convention above). Anything
    /// malformed is skipped; positions are held to `frames`.
    pub fn from_aiff_mark(body: &[u8], frames: u64) -> Markers {
        let be16 = |at: usize| Some(u16::from_be_bytes(body.get(at..at + 2)?.try_into().ok()?));
        let be32 = |at: usize| Some(u32::from_be_bytes(body.get(at..at + 4)?.try_into().ok()?));
        let count = be16(0).unwrap_or(0) as usize;
        let mut raw: Vec<(u64, String)> = Vec::new();
        let mut at = 2usize;
        for _ in 0..count {
            let (Some(_id), Some(pos), Some(&n)) = (be16(at), be32(at + 2), body.get(at + 6)) else { break };
            let Some(text) = body.get(at + 7..at + 7 + n as usize) else { break };
            raw.push((u64::from(pos).min(frames), String::from_utf8_lossy(text).trim().to_string()));
            at += 7 + n as usize + ((n as usize + 1) & 1);
        }
        // The range ends by name, in file order: (index, position).
        let mut ends: HashMap<&str, Vec<(usize, u64)>> = HashMap::new();
        for (j, (pos, name)) in raw.iter().enumerate() {
            if let Some(base) = name.strip_prefix(']') {
                ends.entry(base).or_default().push((j, *pos));
            }
        }
        let mut used = vec![false; raw.len()];
        let mut items: Vec<(String, u64, u64)> = Vec::new();
        for i in 0..raw.len() {
            if used[i] {
                continue;
            }
            let (start, name) = &raw[i];
            if let Some(base) = name.strip_prefix('[')
                && let Some(list) = ends.get_mut(base)
                && let Some(k) = list.iter().position(|&(j, end)| j > i && end >= *start)
            {
                let (j, end) = list.remove(k);
                used[i] = true;
                used[j] = true;
                items.push((base.to_string(), *start, end));
            }
        }
        for (i, (pos, name)) in raw.iter().enumerate() {
            if !used[i] {
                items.push((name.clone(), *pos, *pos));
            }
        }
        let mut out = Markers::new();
        let mut namer = Namer::default();
        for (name, start, end) in items {
            let name = namer.name((!name.is_empty()).then_some(name));
            out.list.push(Marker { id: out.next_id, name, start, end, description: String::new(), color: 0 });
            out.next_id += 1;
        }
        out.list.sort_by_key(|m| (m.start, m.id));
        out
    }
}
