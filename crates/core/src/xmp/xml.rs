use std::ops::Range;

use super::NS_XML;

const MAX_DEPTH: usize = 48;
const MAX_ELEMENTS: usize = 20_000;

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

struct Parser<'a> {
    s: &'a str,
    b: &'a [u8],
    i: usize,
    count: usize,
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

impl<'a> Parser<'a> {
    /// Return a parse error annotated with the current byte offset in the XMP packet.
    fn err<T>(&self, what: &str) -> Result<T, String> {
        Err(format!("{what} (at byte {})", self.i))
    }

    /// Advance the parser cursor past any XML whitespace bytes.
    fn skip_ws(&mut self) {
        while self.b.get(self.i).is_some_and(|c| is_ws(*c)) {
            self.i += 1;
        }
    }

    /// Return `true` if the remaining unparsed bytes start with the literal prefix `p`.
    fn starts(&self, p: &str) -> bool {
        self.b.get(self.i..).is_some_and(|r| r.starts_with(p.as_bytes()))
    }

    /// Advance past the next occurrence of delimiter `end`, or fail with an unterminated `what` error.
    fn skip_until(&mut self, end: &str, what: &str) -> Result<(), String> {
        match self.s.get(self.i..).and_then(|r| r.find(end)) {
            Some(n) => {
                self.i += n + end.len();
                Ok(())
            }
            None => self.err(&format!("unterminated {what}")),
        }
    }

    /// Comments, processing instructions and white space outside the root.
    fn misc(&mut self) -> Result<(), String> {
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
    fn name(&mut self) -> Result<String, String> {
        let start = self.i;
        while self.b.get(self.i).is_some_and(|c| !is_ws(*c) && !matches!(c, b'/' | b'>' | b'=' | b'<' | b'"' | b'\'' | b'&')) {
            self.i += 1;
        }
        if self.i == start {
            return self.err("a name is expected");
        }
        Ok(self.s[start..self.i].to_string())
    }

    /// Parse one XML element, its attributes, namespace declarations, and child content within depth/count limits.
    fn element(&mut self, depth: usize, scope: &mut Vec<(String, String)>) -> Result<El, String> {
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
            if attrs.iter().any(|a| a.qname == aname) {
                return self.err("a repeated attribute");
            }
            let value = decode(&self.s[inner.clone()]).map_err(|e| format!("{e} (at byte {vstart})"))?;
            attrs.push(Attr { qname: aname, uri: String::new(), local: String::new(), full: ws_start..self.i, inner, quote, value });
        }
        let pushed = scope.len();
        for a in &attrs {
            if a.qname == "xmlns" {
                scope.push((String::new(), a.value.clone()));
            } else if let Some(p) = a.qname.strip_prefix("xmlns:") {
                scope.push((p.to_string(), a.value.clone()));
            }
        }
        let (prefix, local) = qname.split_once(':').map_or(("", qname.as_str()), |(p, l)| (p, l));
        let uri = match lookup(scope, prefix) {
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
                Some((p, l)) => match lookup(scope, p) {
                    Some(u) => (a.uri, a.local) = (u.to_string(), l.to_string()),
                    None => return Err(format!("the prefix {p} is not declared (at byte {start})")),
                },
                None => a.local = a.qname.clone(),
            }
        }
        let mut el = El { qname, uri, local, attrs, open: start..open_end, close: None, kids: Vec::new(), scope: scope.clone() };
        if !self_closing {
            self.content(&mut el, depth, scope)?;
        }
        scope.truncate(pushed);
        Ok(el)
    }

    /// Parse child elements, text, comments, CDATA, and PIs until the matching closing tag of `el`.
    fn content(&mut self, el: &mut El, depth: usize, scope: &mut Vec<(String, String)>) -> Result<(), String> {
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
