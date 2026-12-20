//! Unified [`Metadata`] container, panel/CLI field accessors, validation, and line escaping.

mod fields;
mod set;

use std::fmt::Write as _;

use crate::xmp::{self, Xmp};

use super::bext::{Bext, InfoTags};
use fields::{chname_index, info_id};

pub use fields::{FIELDS, escape_lines, unescape_lines};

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
