//! XML escaping, property/namespace validation, and byte-splice helpers for XMP edits.

use std::ops::Range;

/// Escape `&`, `<`, and `>` for safe insertion into XML element text.
pub(super) fn escape_text(v: &str) -> String {
    v.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Escape XML text and the enclosing quote character (`quote`) for safe insertion into an attribute value.
pub(super) fn escape_attr(v: &str, quote: u8) -> String {
    let e = escape_text(v);
    if quote == b'"' { e.replace('"', "&quot;") } else { e.replace('\'', "&apos;") }
}

/// Reject disallowed XML control characters and non-characters (`U+FFFE`/`U+FFFF`) in property values.
pub(super) fn check_value(v: &str) -> Result<(), String> {
    match v.chars().find(|c| (*c < ' ' && !matches!(c, '\t' | '\n' | '\r')) || matches!(c, '\u{fffe}' | '\u{ffff}')) {
        Some(c) => Err(format!("a value cannot hold the control character U+{:04X}", c as u32)),
        None => Ok(()),
    }
}

/// Validate that `name` is a legal ASCII XML local property name.
pub(in crate::xmp) fn check_name(name: &str) -> Result<(), String> {
    let mut ch = name.chars();
    let ok = ch.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_') && ch.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'));
    if ok { Ok(()) } else { Err(format!("{name:?} is not a property name")) }
}

/// Validate that `uri` is non-empty and free of whitespace, control characters, and XML delimiters.
pub(in crate::xmp) fn check_uri(uri: &str) -> Result<(), String> {
    if uri.is_empty() || uri.chars().any(|c| c.is_whitespace() || c.is_control() || matches!(c, '<' | '>' | '"' | '\'' | '&')) {
        return Err(format!("{uri:?} is not a namespace URI or a prefix of this packet"));
    }
    Ok(())
}

/// Splices applied from the back so that the earlier ranges stay valid.
pub(super) fn apply(raw: &str, mut splices: Vec<(Range<usize>, String)>) -> String {
    splices.sort_by_key(|a| std::cmp::Reverse(a.0.start));
    let mut out = raw.to_string();
    for (r, text) in splices {
        out.replace_range(r, &text);
    }
    out
}

/// Build the qualified `li` tag name matching the namespace prefix of `cont_name` (e.g. `rdf:li`).
pub(super) fn li_name(cont_name: &str) -> String {
    cont_name.split_once(':').map_or("li".to_string(), |(p, _)| format!("{p}:li"))
}

/// Format a semicolon-separated `value` string as a sequence of escaped `li` elements.
pub(super) fn list_items(li: &str, value: &str) -> String {
    value.split(';').map(str::trim).filter(|v| !v.is_empty()).map(|v| format!("<{li}>{}</{li}>", escape_text(v))).collect()
}

/// Build a splice replacing an array container's inner items, expanding a self-closing container if needed.
pub(super) fn replace_container(cont: &Range<usize>, inner: &Option<Range<usize>>, name: &str, items: &str) -> Vec<(Range<usize>, String)> {
    match inner {
        Some(i) => vec![(i.clone(), items.to_string())],
        None => vec![(cont.clone(), format!("<{name}>{items}</{name}>"))],
    }
}
