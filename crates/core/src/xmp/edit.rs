use std::ops::Range;

use super::xml::lookup;
use super::{ArrKind, Form, Prop, Xmp, kind_for, preferred_prefix};

/// Escape `&`, `<`, and `>` for safe insertion into XML element text.
fn escape_text(v: &str) -> String {
    v.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Escape XML text and the enclosing quote character (`quote`) for safe insertion into an attribute value.
fn escape_attr(v: &str, quote: u8) -> String {
    let e = escape_text(v);
    if quote == b'"' { e.replace('"', "&quot;") } else { e.replace('\'', "&apos;") }
}

/// Reject disallowed XML control characters and non-characters (`U+FFFE`/`U+FFFF`) in property values.
fn check_value(v: &str) -> Result<(), String> {
    match v.chars().find(|c| (*c < ' ' && !matches!(c, '\t' | '\n' | '\r')) || matches!(c, '\u{fffe}' | '\u{ffff}')) {
        Some(c) => Err(format!("a value cannot hold the control character U+{:04X}", c as u32)),
        None => Ok(()),
    }
}

/// Validate that `name` is a legal ASCII XML local property name.
pub(super) fn check_name(name: &str) -> Result<(), String> {
    let mut ch = name.chars();
    let ok = ch.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_') && ch.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'));
    if ok { Ok(()) } else { Err(format!("{name:?} is not a property name")) }
}

/// Validate that `uri` is non-empty and free of whitespace, control characters, and XML delimiters.
pub(super) fn check_uri(uri: &str) -> Result<(), String> {
    if uri.is_empty() || uri.chars().any(|c| c.is_whitespace() || c.is_control() || matches!(c, '<' | '>' | '"' | '\'' | '&')) {
        return Err(format!("{uri:?} is not a namespace URI or a prefix of this packet"));
    }
    Ok(())
}

/// Splices applied from the back so that the earlier ranges stay valid.
fn apply(raw: &str, mut splices: Vec<(Range<usize>, String)>) -> String {
    splices.sort_by_key(|a| std::cmp::Reverse(a.0.start));
    let mut out = raw.to_string();
    for (r, text) in splices {
        out.replace_range(r, &text);
    }
    out
}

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
    fn splices_existing(&self, p: &Prop, value: &str) -> Result<Vec<(Range<usize>, String)>, String> {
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
    fn splices_new(&self, ns: &str, name: &str, value: &str) -> Result<Vec<(Range<usize>, String)>, String> {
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

/// Build the qualified `li` tag name matching the namespace prefix of `cont_name` (e.g. `rdf:li`).
fn li_name(cont_name: &str) -> String {
    cont_name.split_once(':').map_or("li".to_string(), |(p, _)| format!("{p}:li"))
}

/// Format a semicolon-separated `value` string as a sequence of escaped `li` elements.
fn list_items(li: &str, value: &str) -> String {
    value.split(';').map(str::trim).filter(|v| !v.is_empty()).map(|v| format!("<{li}>{}</{li}>", escape_text(v))).collect()
}

/// Build a splice replacing an array container's inner items, expanding a self-closing container if needed.
fn replace_container(cont: &Range<usize>, inner: &Option<Range<usize>>, name: &str, items: &str) -> Vec<(Range<usize>, String)> {
    match inner {
        Some(i) => vec![(i.clone(), items.to_string())],
        None => vec![(cont.clone(), format!("<{name}>{items}</{name}>"))],
    }
}
