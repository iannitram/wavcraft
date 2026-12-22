//! Default names for a whole list of markers read from a file.

use std::collections::HashSet;

/// Names markers one after another, as [`super::Markers::default_name`] would for each, without
/// looking through the list again every time: a file can hold 100,000 markers with no name.
#[derive(Default)]
pub(super) struct Namer {
    used: HashSet<String>,
    /// Every number up to this one is taken.
    last: u64,
}

impl Namer {
    /// The next marker's name: `given`, or the first "Marker 01", "Marker 02", … no earlier marker has.
    pub(super) fn name(&mut self, given: Option<String>) -> String {
        if let Some(name) = given {
            self.used.insert(name.clone());
            return name;
        }
        loop {
            self.last += 1;
            let name = super::numbered(self.last);
            if self.used.insert(name.clone()) {
                return name;
            }
        }
    }
}
