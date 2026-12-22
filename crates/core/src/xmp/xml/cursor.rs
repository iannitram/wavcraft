//! Low-level byte cursor, token scanning, and element content loop for XMP XML parsing.

use std::sync::Arc;

use super::{El, Kid, Scope, decode, is_ws};

pub(super) const MAX_DEPTH: usize = 48;
pub(super) const MAX_ELEMENTS: usize = 20_000;
/// The most attributes (namespace declarations included) in a whole packet.
pub(super) const MAX_ATTRIBUTES: usize = 20_000;
/// The longest namespace URI, in bytes: every element and attribute in the namespace keeps a copy.
pub(super) const MAX_URI: usize = 1024;

pub(super) struct Parser<'a> {
    pub(super) s: &'a str,
    pub(super) b: &'a [u8],
    pub(super) i: usize,
    pub(super) count: usize,
    /// Attributes read so far.
    pub(super) attrs: usize,
}

impl<'a> Parser<'a> {
    /// Return a parse error annotated with the current byte offset in the XMP packet.
    pub(super) fn err<T>(&self, what: &str) -> Result<T, String> {
        Err(format!("{what} (at byte {})", self.i))
    }

    /// Advance the parser cursor past any XML whitespace bytes.
    pub(super) fn skip_ws(&mut self) {
        while self.b.get(self.i).is_some_and(|c| is_ws(*c)) {
            self.i += 1;
        }
    }

    /// Return `true` if the remaining unparsed bytes start with the literal prefix `p`.
    pub(super) fn starts(&self, p: &str) -> bool {
        self.b.get(self.i..).is_some_and(|r| r.starts_with(p.as_bytes()))
    }

    /// Advance past the next occurrence of delimiter `end`, or fail with an unterminated `what` error.
    pub(super) fn skip_until(&mut self, end: &str, what: &str) -> Result<(), String> {
        match self.s.get(self.i..).and_then(|r| r.find(end)) {
            Some(n) => {
                self.i += n + end.len();
                Ok(())
            }
            None => self.err(&format!("unterminated {what}")),
        }
    }

    /// Skip comments, processing instructions, and white space outside the root element.
    pub(super) fn misc(&mut self) -> Result<(), String> {
        loop {
            while self.b.get(self.i).is_some_and(|c| is_ws(*c) || *c == 0) {
                self.i += 1;
            }
            if self.starts("<!--") {
                self.skip_until("-->", "comment")?;
            } else if self.starts("<?") {
                self.skip_until("?>", "processing instruction")?;
            } else if self.starts("<!") {
                return self.err("a DOCTYPE or declaration is refused");
            } else {
                return Ok(());
            }
        }
    }

    /// Parse an XML qualified name (element or attribute name) at the current cursor position.
    pub(super) fn name(&mut self) -> Result<String, String> {
        let start = self.i;
        while self.b.get(self.i).is_some_and(|c| !is_ws(*c) && !matches!(c, b'/' | b'>' | b'=' | b'<' | b'"' | b'\'' | b'&')) {
            self.i += 1;
        }
        if self.i == start {
            return self.err("a name is expected");
        }
        Ok(self.s[start..self.i].to_string())
    }

    /// Parse child elements, text, comments, CDATA, and PIs until the matching closing tag of `el`.
    pub(super) fn content(&mut self, el: &mut El, depth: usize, scope: &Arc<Scope>) -> Result<(), String> {
        loop {
            if self.i >= self.b.len() {
                return self.err(&format!("<{}> is not closed", el.qname));
            }
            if self.starts("</") {
                let cstart = self.i;
                self.i += 2;
                let n = self.name()?;
                if n != el.qname {
                    return self.err(&format!("</{n}> does not close <{}>", el.qname));
                }
                self.skip_ws();
                if self.b.get(self.i) != Some(&b'>') {
                    return self.err("an end tag needs >");
                }
                self.i += 1;
                el.close = Some(cstart..self.i);
                return Ok(());
            } else if self.starts("<!--") {
                self.skip_until("-->", "comment")?;
                el.kids.push(Kid::Other);
            } else if self.starts("<![CDATA[") {
                self.skip_until("]]>", "CDATA section")?;
                el.kids.push(Kid::Other);
            } else if self.starts("<?") {
                self.skip_until("?>", "processing instruction")?;
                el.kids.push(Kid::Other);
            } else if self.starts("<!") {
                return self.err("a DOCTYPE or declaration is refused");
            } else if self.b[self.i] == b'<' {
                let child = self.element(depth + 1, scope)?;
                el.kids.push(Kid::El(child));
            } else {
                let start = self.i;
                while self.b.get(self.i).is_some_and(|c| *c != b'<') {
                    self.i += 1;
                }
                decode(&self.s[start..self.i]).map_err(|e| format!("{e} (at byte {start})"))?;
                el.kids.push(Kid::Text(start..self.i));
            }
        }
    }
}
