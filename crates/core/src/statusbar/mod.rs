//! The status bar's fields and which of them are shown. The set is kept in the settings file
//! (`status_fields = name,format,...`), changed from the status bar's right-click menu or the
//! control channel's `STATUSBAR show|hide <field>`.

mod field;
mod set;
mod size;

pub use field::StatusField;
pub use set::StatusFields;
pub use size::{bytes_per_sample, sample_label, uncompressed_bytes};

#[cfg(test)]
mod tests;
