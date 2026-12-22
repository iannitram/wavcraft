//! Element start-tag, attribute, and namespace-scope parsing for XMP XML documents.

use std::collections::HashSet;
use std::sync::Arc;

use super::cursor::{MAX_ATTRIBUTES, MAX_DEPTH, MAX_ELEMENTS, MAX_URI, Parser};
use super::{Attr, El, Scope, decode};
use crate::xmp::NS_XML;

impl<'a> Parser<'a> {
    /// Parse one XML element, its attributes, namespace declarations, and child content within depth/count limits.
    pub(super) fn element(&mut self, depth: usize, scope: &Arc<Scope>) -> Result<El, String> {
        if depth > MAX_DEPTH {
            return self.err("elements nested too deeply");
        }
        self.count += 1;
        if self.count > MAX_ELEMENTS {
            return self.err("too many elements");
        }
        let start = self.i;
        self.i += 1; // '<'
        let qname = self.name()?;
        let mut attrs: Vec<Attr> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        let (open_end, self_closing);
        loop {
            let ws_start = self.i;
            self.skip_ws();
            match self.b.get(self.i) {
                None => return self.err("unterminated tag"),
                Some(b'>') => {
                    self.i += 1;
                    (open_end, self_closing) = (self.i, false);
                    break;
                }
                Some(b'/') if self.b.get(self.i + 1) == Some(&b'>') => {
                    self.i += 2;
                    (open_end, self_closing) = (self.i, true);
                    break;
                }
                _ => {}
            }
            if self.i == ws_start {
                return self.err("a space is expected between attributes");
            }
            let aname = self.name()?;
            self.skip_ws();
            if self.b.get(self.i) != Some(&b'=') {
                return self.err("an attribute needs =");
            }
            self.i += 1;
            self.skip_ws();
            let quote = match self.b.get(self.i) {
                Some(q @ (b'"' | b'\'')) => *q,
                _ => return self.err("an attribute value needs quotes"),
            };
            self.i += 1;
            let vstart = self.i;
            while self.b.get(self.i).is_some_and(|c| *c != quote) {
                if self.b[self.i] == b'<' {
                    return self.err("< in an attribute value");
                }
                self.i += 1;
            }
            if self.i >= self.b.len() {
                return self.err("unterminated attribute value");
            }
            let inner = vstart..self.i;
            self.i += 1;
            if !seen.insert(aname.clone()) {
                return self.err("a repeated attribute");
            }
            self.attrs += 1;
            if self.attrs > MAX_ATTRIBUTES {
                return self.err("too many attributes");
            }
            let value = decode(&self.s[inner.clone()]).map_err(|e| format!("{e} (at byte {vstart})"))?;
            attrs.push(Attr { qname: aname, uri: String::new(), local: String::new(), full: ws_start..self.i, inner, quote, value });
        }
        let mut declared = Vec::new();
        for a in &attrs {
            let prefix = if a.qname == "xmlns" { Some("") } else { a.qname.strip_prefix("xmlns:") };
            let Some(prefix) = prefix else { continue };
            if a.value.len() > MAX_URI {
                return self.err("a namespace URI is too long");
            }
            declared.push((prefix.to_string(), a.value.clone()));
        }
        let scope = Scope::nested(scope, declared);
        let (prefix, local) = qname.split_once(':').map_or(("", qname.as_str()), |(p, l)| (p, l));
        let uri = match scope.lookup(prefix) {
            Some(u) => u.to_string(),
            None if prefix.is_empty() => String::new(),
            None => return self.err(&format!("the prefix {prefix} is not declared")),
        };
        let local = local.to_string();
        for a in &mut attrs {
            if a.qname == "xmlns" || a.qname.starts_with("xmlns:") {
                continue;
            }
            match a.qname.split_once(':') {
                Some(("xml", l)) => (a.uri, a.local) = (NS_XML.to_string(), l.to_string()),
                Some((p, l)) => match scope.lookup(p) {
                    Some(u) => (a.uri, a.local) = (u.to_string(), l.to_string()),
                    None => return Err(format!("the prefix {p} is not declared (at byte {start})")),
                },
                None => a.local = a.qname.clone(),
            }
        }
        let mut el = El { qname, uri, local, attrs, open: start..open_end, close: None, kids: Vec::new(), scope: scope.clone() };
        if !self_closing {
            self.content(&mut el, depth, &scope)?;
        }
        Ok(el)
    }
}
