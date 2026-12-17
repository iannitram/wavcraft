use super::{Marker, Markers};

const CUE_ENTRY: usize = 24;
const MAX_WAV_MARKERS: usize = 100_000;

fn le32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn pad_even(out: &mut Vec<u8>) {
    if out.len() & 1 == 1 {
        out.push(0);
    }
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
        let mut names: Vec<(u32, String)> = Vec::new();
        let mut lens: Vec<(u32, u64)> = Vec::new();
        let mut notes: Vec<(u32, String)> = Vec::new();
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
                            names.push((id, String::from_utf8_lossy(text).trim().to_string()));
                        }
                    }
                    b"note" => {
                        if let Some(id) = le32(chunk, 0) {
                            let text = chunk[4..].split(|&b| b == 0).next().unwrap_or(&[]);
                            notes.push((id, String::from_utf8_lossy(text).to_string()));
                        }
                    }
                    b"ltxt" => {
                        if let (Some(id), Some(len)) = (le32(chunk, 0), le32(chunk, 4)) {
                            lens.push((id, u64::from(len)));
                        }
                    }
                    _ => {}
                }
                pos = body.saturating_add(size as usize).saturating_add(size as usize & 1);
            }
        }
        let mut out = Markers::new();
        let mut items = Vec::new();
        for (id, start) in points {
            let end = lens.iter().find(|(i, _)| *i == id).map_or(start, |&(_, l)| (start + l).min(frames));
            let name = names.iter().find(|(i, n)| *i == id && !n.is_empty()).map(|(_, n)| n.clone());
            let desc = notes.iter().find(|(i, _)| *i == id).map(|(_, n)| n.clone()).unwrap_or_default();
            items.push((name, start, end, desc));
        }
        for (name, start, end, description) in items {
            let name = name.unwrap_or_else(|| out.default_name());
            out.list.push(Marker { id: out.next_id, name, start, end, description, color: 0 });
            out.next_id += 1;
        }
        out.list.sort_by_key(|m| (m.start, m.id));
        out
    }
}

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
        let mut used = vec![false; raw.len()];
        let mut items: Vec<(String, u64, u64)> = Vec::new();
        for i in 0..raw.len() {
            if used[i] {
                continue;
            }
            let (start, name) = &raw[i];
            if let Some(base) = name.strip_prefix('[')
                && let Some(j) = (i + 1..raw.len()).find(|&j| !used[j] && raw[j].0 >= *start && raw[j].1.strip_prefix(']') == Some(base))
            {
                used[i] = true;
                used[j] = true;
                items.push((base.to_string(), *start, raw[j].0));
            }
        }
        for (i, (pos, name)) in raw.iter().enumerate() {
            if !used[i] {
                items.push((name.clone(), *pos, *pos));
            }
        }
        let mut out = Markers::new();
        for (name, start, end) in items {
            let name = if name.is_empty() { out.default_name() } else { name };
            out.list.push(Marker { id: out.next_id, name, start, end, description: String::new(), color: 0 });
            out.next_id += 1;
        }
        out.list.sort_by_key(|m| (m.start, m.id));
        out
    }
}
