//! Minimal namespace-aware XML parser for XMP packets with entity expansion disabled.

mod cursor;
mod element;

use std::ops::Range;

use cursor::Parser;

pub(super) struct Attr {
    pub(super) qname: String,
    pub(super) uri: String,
    pub(super) local: String,
    pub(super) full: Range<usize>,
    pub(super) inner: Range<usize>,
    pub(super) quote: u8,
    pub(super) value: String,
}

pub(super) struct El {
    pub(super) qname: String,
    pub(super) uri: String,
    pub(super) local: String,
    pub(super) attrs: Vec<Attr>,
    pub(super) open: Range<usize>,
    pub(super) close: Option<Range<usize>>,
    pub(super) kids: Vec<Kid>,
    pub(super) scope: Vec<(String, String)>,
}

pub(super) enum Kid {
    El(El),
    Text(Range<usize>),
    Other,
}

/// Return `true` if `c` is an XML ASCII whitespace byte (space, tab, CR, or LF).
fn is_ws(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\r' | b'\n')
}

/// Decode the five predefined XML entities and numeric character references, rejecting custom entities.
pub(super) fn decode(t: &str) -> Result<String, String> {
    if !t.contains('&') {
        return Ok(t.to_string());
    }
    let mut out = String::with_capacity(t.len());
    let mut rest = t;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let end = after.find(';').filter(|e| *e <= 10).ok_or("an & that is not a character reference (entities are not expanded)")?;
        let name = &after[..end];
        match name {
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            n if n.starts_with('#') => {
                let num = n[1..].strip_prefix(['x', 'X']).map_or_else(|| n[1..].parse::<u32>().ok(), |h| u32::from_str_radix(h, 16).ok());
                let c = num.and_then(char::from_u32).filter(|c| *c != '\0').ok_or("a bad numeric character reference")?;
                out.push(c);
            }
            other => return Err(format!("the entity &{other}; is not expanded")),
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

/// Resolve a namespace `prefix` in the innermost active XML namespace `scope`.
pub(super) fn lookup<'s>(scope: &'s [(String, String)], prefix: &str) -> Option<&'s str> {
    scope.iter().rev().find(|(p, _)| p == prefix).map(|(_, u)| u.as_str())
}

/// Parse an XMP XML document (stripping any leading UTF-8 BOM) and verify a single root element.
pub(super) fn parse_document(s: &str) -> Result<El, String> {
    let mut p = Parser { s, b: s.as_bytes(), i: 0, count: 0 };
    if s.starts_with('\u{feff}') {
        p.i = '\u{feff}'.len_utf8();
    }
    p.misc()?;
    if p.b.get(p.i) != Some(&b'<') {
        return p.err("no XML element found");
    }
    let root = p.element(0, &mut Vec::new())?;
    p.misc()?;
    if p.i < p.b.len() {
        return p.err("content after the root element");
    }
    Ok(root)
}
