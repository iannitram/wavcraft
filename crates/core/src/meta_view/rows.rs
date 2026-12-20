//! Panel rows and case-insensitive text filtering over metadata properties.

use crate::meta::Metadata;
use crate::xmp;

/// One line of the panel: a field the panel knows or an XMP property of the packet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The name `META get` takes: a panel name, or `xmp:<ns>:<prop>` for another property.
    pub key: String,
    pub label: String,
    pub value: String,
}

/// Every row: the file fields, the known XMP fields, then each other XMP property of the packet.
pub fn rows(meta: &Metadata) -> Vec<Row> {
    let mut out = Vec::new();
    for key in Metadata::panel_fields() {
        let label = xmp::FIELDS.iter().find(|f| f.name == key).map_or_else(|| key.replace('_', " "), |f| f.label.to_string());
        out.push(Row { key: key.to_string(), label, value: meta.get(key).unwrap_or_default() });
    }
    if let Some(x) = &meta.xmp {
        for p in x.properties() {
            if xmp::FIELDS.iter().any(|f| f.ns == p.ns && f.prop == p.name) {
                continue;
            }
            out.push(Row { key: format!("xmp:{}:{}", p.ns, p.name), label: format!("{} ({})", p.name, p.ns), value: p.value });
        }
    }
    out
}

/// The rows whose name, label or value contains `needle` (case does not matter). An empty
/// `needle` keeps every row.
pub fn filter_rows(rows: Vec<Row>, needle: &str) -> Vec<Row> {
    let n = needle.trim().to_lowercase();
    if n.is_empty() {
        return rows;
    }
    rows.into_iter()
        .filter(|r| r.key.to_lowercase().contains(&n) || r.label.to_lowercase().contains(&n) || r.value.to_lowercase().contains(&n))
        .collect()
}
