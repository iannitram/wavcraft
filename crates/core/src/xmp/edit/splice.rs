//! Byte-range splice builders for updating, removing, and inserting XMP properties.

use std::ops::Range;

use super::super::xml::lookup;
use super::super::{ArrKind, Form, Prop, Xmp, kind_for, preferred_prefix};
use super::escape::{escape_attr, escape_text, li_name, list_items, replace_container};

impl Xmp {
    /// Expand an element's byte range backward to include its leading indentation and newline for clean deletion.
    fn removal(&self, el: &Range<usize>) -> Range<usize> {
        let b = self.raw.as_bytes();
        let mut s = el.start;
        while s > 0 && matches!(b[s - 1], b' ' | b'\t') {
            s -= 1;
        }
        if s > 0 && b[s - 1] == b'\n' {
            s -= 1;
            if s > 0 && b[s - 1] == b'\r' {
                s -= 1;
            }
        }
        s..el.end
    }

    /// Compute byte-range splices to update or remove an existing property while preserving surrounding XML.
    pub(super) fn splices_existing(&self, p: &Prop, value: &str) -> Result<Vec<(Range<usize>, String)>, String> {
        let removing = value.is_empty();
        Ok(match &p.form {
            Form::Opaque { .. } => return Err(format!("{} has a structured value; it is kept as it is", p.name)),
            Form::Attr { full, inner, quote } => {
                if removing {
                    vec![(full.clone(), String::new())]
                } else {
                    vec![(inner.clone(), escape_attr(value, *quote))]
                }
            }
            Form::Text { el, inner } => {
                if removing {
                    vec![(self.removal(el), String::new())]
                } else if let Some(inner) = inner {
                    vec![(inner.clone(), escape_text(value))]
                } else {
                    let q = self.raw.get(el.start + 1..el.end - 2).unwrap_or_default().trim_end().to_string();
                    let qname = q.split(|c: char| c.is_whitespace()).next().unwrap_or_default().to_string();
                    let open = format!("<{q}>");
                    vec![(el.clone(), format!("{open}{}</{qname}>", escape_text(value)))]
                }
            }
            Form::Array { el, kind, cont, cont_inner, cont_name, items } => {
                if removing {
                    return Ok(vec![(self.removal(el), String::new())]);
                }
                let li = li_name(cont_name);
                match kind {
                    ArrKind::Alt => {
                        let at = items.iter().position(|i| i.lang.as_deref() == Some("x-default")).or(if items.is_empty() { None } else { Some(0) });
                        match at {
                            Some(n) => vec![(items[n].inner.clone(), escape_text(value))],
                            None => {
                                replace_container(cont, cont_inner, cont_name, &format!("<{li} xml:lang=\"x-default\">{}</{li}>", escape_text(value)))
                            }
                        }
                    }
                    ArrKind::Seq | ArrKind::Bag => replace_container(cont, cont_inner, cont_name, &list_items(&li, value)),
                }
            }
        })
    }

    /// Compute byte-range splices to insert a new property (and any needed `xmlns` declaration) into `rdf:Description`.
    pub(super) fn splices_new(&self, ns: &str, name: &str, value: &str) -> Result<Vec<(Range<usize>, String)>, String> {
        if value.is_empty() {
            return Ok(Vec::new());
        }
        let t = self.target.as_ref().ok_or("the packet has no rdf:Description to add a property to")?;
        // The prefix: one the packet already binds to this namespace, else a conventional one.
        let bound = t.scope.iter().rev().find(|(p, u)| !p.is_empty() && u == ns).map(|(p, _)| p.clone());
        let (prefix, declare) = match bound {
            Some(p) => (p, false),
            None => {
                let mut want = preferred_prefix(ns).map_or_else(|| "ns1".to_string(), str::to_string);
                let mut n = 1;
                while lookup(&t.scope, &want).is_some_and(|u| u != ns) {
                    n += 1;
                    want = format!("ns{n}");
                }
                (want, true)
            }
        };
        let rdf_prefix = t.qname.split_once(':').map_or("", |(p, _)| p);
        let li = if rdf_prefix.is_empty() { "li".to_string() } else { format!("{rdf_prefix}:li") };
        let cont = |k: &str| if rdf_prefix.is_empty() { k.to_string() } else { format!("{rdf_prefix}:{k}") };
        let q = format!("{prefix}:{name}");
        let el = match kind_for(ns, name) {
            Some(ArrKind::Alt) => format!("<{q}><{c}><{li} xml:lang=\"x-default\">{v}</{li}></{c}></{q}>", c = cont("Alt"), v = escape_text(value)),
            Some(k) => {
                let c = cont(if k == ArrKind::Seq { "Seq" } else { "Bag" });
                format!("<{q}><{c}>{}</{c}></{q}>", list_items(&li, value))
            }
            None => format!("<{q}>{}</{q}>", escape_text(value)),
        };
        let decl = if declare { format!(" xmlns:{prefix}=\"{ns}\"") } else { String::new() };
        let mut out = Vec::new();
        match &t.close {
            Some(close) => {
                if declare {
                    out.push((t.open.end - 1..t.open.end - 1, decl));
                }
                let b = self.raw.as_bytes();
                let mut s = close.start;
                while s > 0 && matches!(b[s - 1], b' ' | b'\t') {
                    s -= 1;
                }
                if s > 0 && b[s - 1] == b'\n' {
                    let indent = &self.raw[s..close.start];
                    out.push((s..s, format!("{indent}  {el}\n")));
                } else {
                    out.push((close.start..close.start, el));
                }
            }
            None => {
                let open = &self.raw[t.open.clone()];
                let head = open.strip_suffix("/>").ok_or("a malformed rdf:Description")?.trim_end();
                out.push((t.open.clone(), format!("{head}{decl}>{el}</{}>", t.qname)));
            }
        }
        Ok(out)
    }
}
