//! Low-level XML attribute parsing and raw outer-element capture helpers.

use std::collections::HashMap;

use quick_xml::Reader;
use quick_xml::events::BytesStart;

use crate::multitrack::MtError;

/// Collect and XML-unescape all attributes of a start/empty XML tag into a key-value map.
pub(super) fn attr_map(e: &BytesStart<'_>) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for a in e.attributes().flatten() {
        let key = String::from_utf8_lossy(a.key.as_ref()).into_owned();
        let raw = String::from_utf8_lossy(&a.value);
        let val = match quick_xml::escape::unescape(&raw) {
            Ok(u) => u.into_owned(),
            Err(_) => raw.into_owned(),
        };
        map.insert(key, val);
    }
    map
}

/// Parse attribute `k` as `i64`, falling back to `default` if missing or invalid.
pub(super) fn attr_i64(m: &HashMap<String, String>, k: &str, default: i64) -> i64 {
    m.get(k).and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or(default)
}

/// Parse attribute `k` as `i32`, falling back to `default` if missing or invalid.
pub(super) fn attr_i32(m: &HashMap<String, String>, k: &str, default: i32) -> i32 {
    m.get(k).and_then(|v| v.trim().parse::<i32>().ok()).unwrap_or(default)
}

/// Parse attribute `k` as a finite `f32`, falling back to `default` if missing, non-finite, or invalid.
pub(super) fn attr_f32(m: &HashMap<String, String>, k: &str, default: f32) -> f32 {
    m.get(k).and_then(|v| v.trim().parse::<f32>().ok()).filter(|v| v.is_finite()).unwrap_or(default)
}

/// Parse attribute `k` as a finite `f64`, falling back to `default` if missing, non-finite, or invalid.
pub(super) fn attr_f64(m: &HashMap<String, String>, k: &str, default: f64) -> f64 {
    m.get(k).and_then(|v| v.trim().parse::<f64>().ok()).filter(|v| v.is_finite()).unwrap_or(default)
}

/// Parse attribute `k` as a boolean (`true`/`1` or `false`/`0`), falling back to `default`.
pub(super) fn attr_bool(m: &HashMap<String, String>, k: &str, default: bool) -> bool {
    match m.get(k).map(|s| s.trim()) {
        Some("true") | Some("1") => true,
        Some("false") | Some("0") => false,
        _ => default,
    }
}

/// Consume an XML element to its closing tag and slice its verbatim outer XML from `text` for passthrough.
pub(super) fn capture_outer_element(
    text: &str,
    reader: &mut Reader<&[u8]>,
    start_pos: usize,
    e: &BytesStart<'_>,
    is_empty: bool,
) -> Result<String, MtError> {
    if !is_empty {
        reader.read_to_end(e.to_end().name()).map_err(|err| MtError(format!("malformed .sesx XML: {err}")))?;
    }
    let end_pos = reader.buffer_position() as usize;
    let slice = text.get(start_pos..end_pos).unwrap_or("");
    let trimmed = match slice.find('<') {
        Some(i) => slice[i..].trim_end(),
        None => slice.trim(),
    };
    Ok(trimmed.to_string())
}
