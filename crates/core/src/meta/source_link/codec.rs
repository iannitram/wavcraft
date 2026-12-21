//! Percent-escaped `WCLINK1` tag serialization and parsing for [`SourceLink`].

use super::{SourceLink, VERSION_TAG};

impl SourceLink {
    /// The tag value for this link (see the module text).
    pub fn encode(&self) -> String {
        let mut out = format!("{VERSION_TAG};path={};name={}", pct_encode(&self.session_path), pct_encode(&self.session_name));
        if let Some(id) = &self.item_id {
            out.push_str(";id=");
            out.push_str(&pct_encode(id));
        }
        out.push_str(&format!(";at={}", self.created_at));
        out
    }

    /// The link a tag value holds; `None` for anything that is not exactly what `encode` makes
    /// (and for a link that `new` would refuse).
    pub fn parse(value: &str) -> Option<SourceLink> {
        if !value.is_ascii() {
            return None;
        }
        let mut parts = value.split(';');
        if parts.next()? != VERSION_TAG {
            return None;
        }
        let (mut path, mut name, mut id, mut at) = (None, None, None, None);
        for part in parts {
            let (key, val) = part.split_once('=')?;
            let slot = match key {
                "path" => &mut path,
                "name" => &mut name,
                "id" => &mut id,
                "at" => &mut at,
                _ => return None,
            };
            if slot.is_some() {
                return None;
            }
            *slot = Some(val);
        }
        let at = at?;
        if at.is_empty() || !at.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let at: u64 = at.parse().ok()?;
        let path = pct_decode(path?)?;
        let name = pct_decode(name?)?;
        let id = match id {
            Some(v) => Some(pct_decode(v)?),
            None => None,
        };
        SourceLink::new(&path, &name, id.as_deref(), at).ok()
    }
}

/// `s` with every byte that is not printable ASCII, and `%` and `;`, written as `%XX`.
fn pct_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if (0x20..=0x7e).contains(&b) && b != b'%' && b != b';' {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The inverse of [`pct_encode`]; `None` for a `%` not followed by two hex digits or bytes that
/// are not UTF-8.
fn pct_decode(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let b = *bytes.get(i)?;
        if b == b'%' {
            let hex = s.get(i + 1..i + 3)?;
            if !hex.bytes().all(|c| c.is_ascii_hexdigit()) {
                return None;
            }
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(b);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}
