//! The Metadata panel's field names and the headings that group them.

use wavcraft_core::i18n::{tr, tr_args};
use wavcraft_core::meta_view::Row;

/// The group a field belongs to, as its heading: the file's own information, XMP or channel names.
pub(crate) fn group(key: &str) -> String {
    if key.starts_with("chname.") {
        tr("metadata.channel_names")
    } else if key.starts_with("xmp_") {
        tr("metadata.xmp")
    } else {
        tr("metadata.file_information")
    }
}

/// The name shown beside field `key`: its display label from `rows`, in sentence case.
pub(crate) fn label(rows: &[Row], key: &str) -> String {
    if let Some(n) = key.strip_prefix("chname.") {
        return tr_args("metadata.channel_name", &[n]);
    }
    let label = rows.iter().find(|r| r.key == key).map_or_else(|| key.replace('_', " "), |r| r.label.clone());
    let mut chars = label.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}
