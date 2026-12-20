//! Broadcast Wave `bext` chunk and `LIST`/`INFO` tag parsing and serialization.

/// Size of the fixed part of `bext` (EBU Tech 3285): description 256, originator 32, reference
/// 32, date 10, time 8, time reference 8, then version, UMID, loudness and reserved bytes.
pub const BEXT_FIXED: usize = 602;
/// Where the time reference starts in the chunk.
const TIME_REF_AT: usize = 338;
/// Where the bytes the app does not edit start (the version field).
const TAIL_AT: usize = 346;
/// A `bext` or `INFO` chunk bigger than this is left alone (copied through, not parsed).
pub const MAX_META_BYTES: u64 = 1 << 20;

/// The fields of the Broadcast Wave `bext` chunk.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Bext {
    pub description: String,
    pub originator: String,
    pub originator_reference: String,
    /// `yyyy-mm-dd`.
    pub origination_date: String,
    /// `hh:mm:ss`.
    pub origination_time: String,
    /// Samples since midnight of the first sample.
    pub time_reference: u64,
    /// Bytes 346 to 602 of the chunk (version, UMID, loudness, reserved), as read; may be short
    /// in an old file.
    pub tail: Vec<u8>,
    /// The coding history: lines ending in CR LF.
    pub coding_history: String,
}

/// The tags of a `LIST`/`INFO` chunk, in file order. Values are the raw bytes without the
/// terminating zero.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InfoTags(pub Vec<([u8; 4], Vec<u8>)>);

fn le_u32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

fn fixed_str(b: &[u8]) -> String {
    let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(b.get(..end).unwrap_or_default()).trim_end().to_string()
}

impl Bext {
    /// Parse a `bext` chunk body. `None` when it is shorter than the fixed fields up to the
    /// time reference.
    pub fn parse(c: &[u8]) -> Option<Bext> {
        if c.len() < TAIL_AT {
            return None;
        }
        let (lo, hi) = (u64::from(le_u32(c, TIME_REF_AT)?), u64::from(le_u32(c, TIME_REF_AT + 4)?));
        let tail_end = c.len().min(BEXT_FIXED);
        let history = c.get(BEXT_FIXED..).unwrap_or_default();
        let end = history.iter().position(|&b| b == 0).unwrap_or(history.len());
        Some(Bext {
            description: fixed_str(c.get(0..256)?),
            originator: fixed_str(c.get(256..288)?),
            originator_reference: fixed_str(c.get(288..320)?),
            origination_date: fixed_str(c.get(320..330)?),
            origination_time: fixed_str(c.get(330..338)?),
            time_reference: (hi << 32) | lo,
            tail: c.get(TAIL_AT..tail_end)?.to_vec(),
            coding_history: String::from_utf8_lossy(history.get(..end).unwrap_or_default()).into_owned(),
        })
    }

    /// The chunk body, with `time_reference` and `history` as given (a save passes its own).
    pub fn to_bytes(&self, time_reference: u64, history: &str) -> Vec<u8> {
        fn put(out: &mut Vec<u8>, s: &str, width: usize) {
            let b = s.as_bytes();
            let n = b.len().min(width);
            out.extend_from_slice(&b[..n]);
            out.resize(out.len() + (width - n), 0);
        }
        let mut out = Vec::with_capacity(BEXT_FIXED + history.len());
        put(&mut out, &self.description, 256);
        put(&mut out, &self.originator, 32);
        put(&mut out, &self.originator_reference, 32);
        put(&mut out, &self.origination_date, 10);
        put(&mut out, &self.origination_time, 8);
        out.extend_from_slice(&time_reference.to_le_bytes());
        out.extend_from_slice(&self.tail);
        if !history.is_empty() {
            out.resize(BEXT_FIXED, 0);
        }
        out.extend_from_slice(history.as_bytes());
        out
    }

    /// `history` with `line` added: each line ends in CR LF, and a history that lacks the
    /// final one gets it first.
    pub fn with_history_line(history: &str, line: &str) -> String {
        let mut h = history.to_string();
        if !h.is_empty() && !h.ends_with('\n') {
            h.push_str("\r\n");
        }
        h.push_str(line);
        h.push_str("\r\n");
        h
    }
}

impl InfoTags {
    /// Parse a `LIST` chunk body that starts with `INFO`; `None` for any other list.
    pub fn parse(body: &[u8]) -> Option<InfoTags> {
        if body.get(0..4)? != b"INFO" {
            return None;
        }
        let mut tags = Vec::new();
        let mut at = 4usize;
        while let (Some(id), Some(size)) = (body.get(at..at + 4), le_u32(body, at + 4)) {
            let start = at + 8;
            let end = start.saturating_add(size as usize).min(body.len());
            let (Some(raw), Ok(id)) = (body.get(start..end), <[u8; 4]>::try_from(id)) else { break };
            let mut value = raw.to_vec();
            while value.last() == Some(&0) {
                value.pop();
            }
            tags.push((id, value));
            at = start.saturating_add(size as usize).saturating_add(size as usize & 1);
        }
        Some(InfoTags(tags))
    }

    /// The `LIST` chunk body (`INFO`, then each tag with its zero and pad byte).
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = b"INFO".to_vec();
        for (id, value) in &self.0 {
            let len = value.len() + 1;
            out.extend_from_slice(id);
            out.extend_from_slice(&(len as u32).to_le_bytes());
            out.extend_from_slice(value);
            out.push(0);
            if len & 1 == 1 {
                out.push(0);
            }
        }
        out
    }

    pub(super) fn get(&self, id: [u8; 4]) -> Option<String> {
        self.0.iter().find(|(i, _)| *i == id).map(|(_, v)| String::from_utf8_lossy(v).into_owned())
    }

    pub(super) fn set(&mut self, id: [u8; 4], value: &str) {
        if value.is_empty() {
            self.0.retain(|(i, _)| *i != id);
        } else if let Some(entry) = self.0.iter_mut().find(|(i, _)| *i == id) {
            entry.1 = value.as_bytes().to_vec();
        } else {
            self.0.push((id, value.as_bytes().to_vec()));
        }
    }
}
