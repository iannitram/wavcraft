//! Surgical XMP property edits validated by re-parsing the updated packet.

mod escape;
mod splice;

use super::{ArrKind, Form, Xmp, kind_for};

use self::escape::{apply, check_value};
pub(super) use self::escape::{check_name, check_uri};

impl Xmp {
    /// Set a property to `value` (empty removes it). Returns whether the packet changed. Only
    /// that property's bytes change, and the result is parsed again and checked. Errors leave
    /// the packet as it was.
    pub fn set(&mut self, ns: &str, name: &str, value: &str) -> Result<bool, String> {
        check_name(name)?;
        check_uri(ns)?;
        check_value(value)?;
        let current = self.get(ns, name);
        if (!value.is_empty() && current.as_deref() == Some(value)) || (value.is_empty() && current.is_none()) {
            return Ok(false);
        }
        if self.read_only {
            return Err("the packet is marked read-only (xpacket end=\"r\")".to_string());
        }
        let splices = match self.props.iter().find(|p| p.ns == ns && p.name == name) {
            Some(p) => self.splices_existing(p, value)?,
            None => self.splices_new(ns, name, value)?,
        };
        let raw = apply(&self.raw, splices);
        let mut next = Xmp::parse(raw.as_bytes()).map_err(|e| format!("the edit would leave a packet that cannot be read ({e}); nothing changed"))?;
        let others = |x: &Xmp| -> Vec<(String, String, String)> {
            x.props.iter().filter(|p| !(p.ns == ns && p.name == name)).map(|p| (p.ns.clone(), p.name.clone(), p.value.clone())).collect()
        };
        // Re-parse invariant: verify surgical byte splices left every sibling and unknown property untouched.
        if others(&next) != others(self) {
            return Err("the edit would change another property; nothing changed".to_string());
        }
        if next.get(ns, name).unwrap_or_default() != value
            && !(matches!(kind_for(ns, name), Some(ArrKind::Seq | ArrKind::Bag)) || self.is_list(ns, name))
        {
            return Err("the edit did not take; nothing changed".to_string());
        }
        next.read_only = self.read_only;
        *self = next;
        Ok(true)
    }

    /// Return `true` if `(ns, name)` is currently stored as an `rdf:Seq` or `rdf:Bag` array property.
    fn is_list(&self, ns: &str, name: &str) -> bool {
        self.props.iter().any(|p| p.ns == ns && p.name == name && matches!(&p.form, Form::Array { kind, .. } if *kind != ArrKind::Alt))
    }
}
