//! Bitset tracking which status bar fields are visible and serializing them for settings.

use super::StatusField;

/// Which fields are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatusFields(u16);

impl Default for StatusFields {
    /// Returns the default visible status bar fields for a new install.
    fn default() -> Self {
        StatusFields(StatusField::ALL.iter().filter(|f| f.shown_by_default()).fold(0, |bits, f| bits | f.bit()))
    }
}

impl StatusFields {
    /// Returns `true` if `field` is currently shown in the status bar.
    pub fn is_shown(self, field: StatusField) -> bool {
        self.0 & field.bit() != 0
    }

    /// Shows or hides `field` in the status bar bitset without affecting other fields.
    pub fn set(&mut self, field: StatusField, shown: bool) {
        if shown {
            self.0 |= field.bit();
        } else {
            self.0 &= !field.bit();
        }
    }

    /// The shown fields in the bar's order.
    pub fn shown(self) -> Vec<StatusField> {
        StatusField::ALL.into_iter().filter(|f| self.is_shown(*f)).collect()
    }

    /// `name,format,…` for the settings file; empty when none is shown.
    pub fn to_list(self) -> String {
        self.shown().iter().map(|f| f.key()).collect::<Vec<_>>().join(",")
    }

    /// The set a settings value names; names it does not know are ignored.
    pub fn parse_list(text: &str) -> StatusFields {
        let mut fields = StatusFields(0);
        for field in text.split(',').filter_map(StatusField::parse) {
            fields.set(field, true);
        }
        fields
    }
}
