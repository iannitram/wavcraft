//! Unified [`Metadata`] container, panel/CLI field accessors, validation, and line escaping.

use std::fmt::Write as _;

use crate::xmp::{self, Xmp};

use super::bext::{Bext, InfoTags};

/// What the app reads, shows and writes of a file's metadata.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Metadata {
    pub bext: Option<Bext>,
    pub info: InfoTags,
    /// An INFO tag was changed: the save writes the `LIST`/`INFO` chunk fresh; until then it is
    /// copied through byte for byte.
    pub info_edited: bool,
    /// The `iXML` chunk body as the file had it (trailing zeros included), if any.
    pub ixml: Option<Vec<u8>>,
    /// One name per channel (empty = none): from iXML `TRACK_LIST`, else the channel-mask labels.
    pub chnames: Vec<String>,
    /// A channel name was changed: the save rewrites the names in the iXML (the rest of it
    /// byte for byte); until then the chunk is copied through.
    pub chnames_edited: bool,
    /// The XMP packet of the `_PMX` chunk, when it was read.
    pub xmp: Option<Xmp>,
    /// Why the `_PMX` chunk could not be read: it is then copied through unchanged and not edited.
    pub xmp_problem: Option<String>,
    /// An XMP property was changed: the save writes the `_PMX` chunk fresh.
    pub xmp_edited: bool,
}

/// The fields `META get|set` and the panel know, in the panel's order.
pub const FIELDS: [&str; 14] = [
    "description",
    "originator",
    "originator_reference",
    "origination_date",
    "origination_time",
    "time_reference",
    "coding_history",
    "title",
    "artist",
    "comment",
    "date",
    "genre",
    "copyright",
    "software",
];

/// The RIFF INFO tag a field name stands for: the friendly names above, or `INFO.XXXX` for any
/// four-character tag.
fn info_id(field: &str) -> Option<[u8; 4]> {
    match field {
        "title" => Some(*b"INAM"),
        "artist" => Some(*b"IART"),
        "comment" => Some(*b"ICMT"),
        "date" => Some(*b"ICRD"),
        "genre" => Some(*b"IGNR"),
        "copyright" => Some(*b"ICOP"),
        "software" => Some(*b"ISFT"),
        _ => {
            let id: [u8; 4] = field.strip_prefix("INFO.")?.as_bytes().try_into().ok()?;
            id.iter().all(|c| c.is_ascii_alphanumeric() || *c == b' ').then_some(id)
        }
    }
}

/// `chname.N` (N counts from 1) to a channel index.
fn chname_index(field: &str) -> Option<usize> {
    field.strip_prefix("chname.")?.parse::<usize>().ok()?.checked_sub(1)
}

/// `\r` and `\n` as the two characters `\r`, `\n` (one line for the control channel).
pub fn escape_lines(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\r' => out.push_str("\\r"),
            '\n' => out.push_str("\\n"),
            '\\' => out.push_str("\\\\"),
            c => out.push(c),
        }
    }
    out
}

/// The inverse of [`escape_lines`].
pub fn unescape_lines(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('r') => out.push('\r'),
            Some('n') => out.push('\n'),
            Some('\\') => out.push('\\'),
            Some(o) => {
                out.push('\\');
                out.push(o);
            }
            None => out.push('\\'),
        }
    }
    out
}

impl Metadata {
    /// The value of `field` (see [`FIELDS`]); empty when the file has none. `None` for a name
    /// that is not a field.
    pub fn get(&self, field: &str) -> Option<String> {
        if let Some(ch) = chname_index(field) {
            return self.chnames.get(ch).cloned();
        }
        if let Some(key) = self.xmp_key(field) {
            let (ns, name) = key.ok()?;
            return Some(self.xmp.as_ref().and_then(|x| x.get(&ns, &name)).unwrap_or_default());
        }
        if let Some(id) = info_id(field) {
            return Some(self.info.get(id).unwrap_or_default());
        }
        let b = self.bext.as_ref();
        Some(
            match field {
                "description" => b.map(|b| b.description.clone()),
                "originator" => b.map(|b| b.originator.clone()),
                "originator_reference" => b.map(|b| b.originator_reference.clone()),
                "origination_date" => b.map(|b| b.origination_date.clone()),
                "origination_time" => b.map(|b| b.origination_time.clone()),
                "time_reference" => b.map(|b| b.time_reference.to_string()),
                "coding_history" => b.map(|b| b.coding_history.clone()),
                _ => return None,
            }
            .unwrap_or_default(),
        )
    }

    /// Set `field` to `value`. Setting a `bext` field on a file without one gives it a `bext`.
    /// Errors name what is wrong; nothing changes then.
    pub fn set(&mut self, field: &str, value: &str) -> Result<(), String> {
        if let Some(ch) = chname_index(field) {
            if value.contains(['\0', '\r', '\n']) {
                return Err("a channel name is one line".to_string());
            }
            let n = self.chnames.len();
            let slot = self.chnames.get_mut(ch).ok_or_else(|| format!("no channel {} (the file has {n})", ch + 1))?;
            *slot = value.trim().to_string();
            self.chnames_edited = true;
            return Ok(());
        }
        if let Some(key) = self.xmp_key(field) {
            let (ns, name) = key?;
            if let Some(why) = &self.xmp_problem {
                return Err(format!("the file's XMP packet could not be read ({why}); it is kept as it is"));
            }
            let mut x = self.xmp.clone().unwrap_or_else(Xmp::empty);
            if x.set(&ns, &name, value)? {
                self.xmp = Some(x);
                self.xmp_edited = true;
            }
            return Ok(());
        }
        if let Some(id) = info_id(field) {
            if value.contains('\0') {
                return Err(format!("{field} cannot hold a zero byte"));
            }
            self.info.set(id, value);
            self.info_edited = true;
            return Ok(());
        }
        if !FIELDS.contains(&field) {
            return Err(format!("no metadata field {field:?}; the fields are {}", FIELDS.join(", ")));
        }
        let limit = |max: usize| -> Result<(), String> {
            if !value.is_ascii() {
                return Err(format!("{field} takes ASCII text only"));
            }
            if value.len() > max {
                return Err(format!("{field} takes at most {max} characters"));
            }
            Ok(())
        };
        let mut b = self.bext.clone().unwrap_or_default();
        match field {
            "description" => {
                limit(256)?;
                b.description = value.to_string();
            }
            "originator" => {
                limit(32)?;
                b.originator = value.to_string();
            }
            "originator_reference" => {
                limit(32)?;
                b.originator_reference = value.to_string();
            }
            "origination_date" => {
                if !value.is_empty() && !is_pattern(value, b"dddd-dd-dd") {
                    return Err("origination_date is yyyy-mm-dd".to_string());
                }
                b.origination_date = value.to_string();
            }
            "origination_time" => {
                if !value.is_empty() && !is_pattern(value, b"dd:dd:dd") {
                    return Err("origination_time is hh:mm:ss".to_string());
                }
                b.origination_time = value.to_string();
            }
            "time_reference" => b.time_reference = value.trim().parse().map_err(|_| "time_reference is a whole number of samples".to_string())?,
            _ => {
                if !value.is_ascii() {
                    return Err("coding_history takes ASCII text only".to_string());
                }
                b.coding_history = value.to_string();
            }
        }
        self.bext = Some(b);
        Ok(())
    }

    /// The field names the panel shows: [`FIELDS`], then `chname.N` for each channel.
    pub fn keys(&self) -> Vec<String> {
        FIELDS.iter().map(|f| f.to_string()).chain((1..=self.chnames.len()).map(|n| format!("chname.{n}"))).collect()
    }

    /// `Some` for an XMP field: a panel name (`xmp_title`, see [`xmp::FIELDS`]) or `xmp:<ns>:<prop>`
    /// where `<ns>` is a namespace URI or a prefix of the packet. The inner result is the
    /// namespace and property, or why the key is no good.
    fn xmp_key(&self, field: &str) -> Option<Result<(String, String), String>> {
        if let Some(f) = xmp::FIELDS.iter().find(|f| f.name == field) {
            return Some(Ok((f.ns.to_string(), f.prop.to_string())));
        }
        let key = field.strip_prefix("xmp:")?;
        let resolver = self.xmp.clone().unwrap_or_else(Xmp::empty);
        Some(resolver.split_key(key))
    }

    /// Every field the panel shows, in order: the file fields, then the XMP ones.
    pub fn panel_fields() -> Vec<&'static str> {
        FIELDS.iter().copied().chain(xmp::FIELDS.iter().map(|f| f.name)).collect()
    }

    /// `name=value` lines for every field, for the control channel's `META get`.
    pub fn summary(&self) -> String {
        let mut s = String::new();
        for f in self.keys() {
            let _ = write!(s, "{}{f}={}", if s.is_empty() { "" } else { " " }, escape_lines(&self.get(&f).unwrap_or_default()).replace(' ', "_"));
        }
        s
    }
}

fn is_pattern(s: &str, pattern: &[u8]) -> bool {
    s.len() == pattern.len() && s.bytes().zip(pattern).all(|(c, p)| if *p == b'd' { c.is_ascii_digit() } else { c == *p })
}
