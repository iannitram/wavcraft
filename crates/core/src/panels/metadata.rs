//! Metadata display fields shown by file-listing panels.

/// A metadata field a file-listing panel can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetadataField {
    Name,
    Duration,
    SampleRate,
    Channels,
    Format,
    Size,
    Modified,
}

impl MetadataField {
    pub const ALL: &'static [MetadataField] = &[
        MetadataField::Name,
        MetadataField::Duration,
        MetadataField::SampleRate,
        MetadataField::Channels,
        MetadataField::Format,
        MetadataField::Size,
        MetadataField::Modified,
    ];
    /// What the settings file and control commands call it.
    pub fn id(self) -> &'static str {
        match self {
            MetadataField::Name => "name",
            MetadataField::Duration => "duration",
            MetadataField::SampleRate => "rate",
            MetadataField::Channels => "channels",
            MetadataField::Format => "format",
            MetadataField::Size => "size",
            MetadataField::Modified => "modified",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            MetadataField::Name => "File name",
            MetadataField::Duration => "Duration",
            MetadataField::SampleRate => "Sample rate",
            MetadataField::Channels => "Channels",
            MetadataField::Format => "Format",
            MetadataField::Size => "File size",
            MetadataField::Modified => "Date modified",
        }
    }
    pub fn from_id(id: &str) -> Option<MetadataField> {
        MetadataField::ALL.iter().copied().find(|f| f.id() == id.trim())
    }
}

/// Which metadata fields file-listing panels show (the Metadata Display dialog), in
/// `MetadataField::ALL` order. Kept in the settings file as `metadata_fields`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetadataDisplay {
    fields: Vec<MetadataField>,
}

impl Default for MetadataDisplay {
    fn default() -> Self {
        MetadataDisplay { fields: vec![MetadataField::Name, MetadataField::Duration, MetadataField::SampleRate, MetadataField::Channels] }
    }
}

impl MetadataDisplay {
    /// From saved ids; `None` (never saved) gives the defaults, unknown ids are ignored.
    pub fn from_ids<S: AsRef<str>>(ids: Option<&[S]>) -> MetadataDisplay {
        match ids {
            None => MetadataDisplay::default(),
            Some(ids) => {
                MetadataDisplay { fields: MetadataField::ALL.iter().copied().filter(|f| ids.iter().any(|i| i.as_ref().trim() == f.id())).collect() }
            }
        }
    }
    pub fn ids(&self) -> Vec<String> {
        self.fields.iter().map(|f| f.id().to_string()).collect()
    }
    pub fn shows(&self, f: MetadataField) -> bool {
        self.fields.contains(&f)
    }
    pub fn set(&mut self, f: MetadataField, on: bool) {
        self.fields.retain(|x| *x != f);
        if on {
            self.fields.push(f);
            self.fields.sort_by_key(|x| MetadataField::ALL.iter().position(|a| a == x));
        }
    }
    /// `name,duration` (what the control channel reports).
    pub fn report(&self) -> String {
        if self.fields.is_empty() { "none".to_string() } else { self.ids().join(",") }
    }
}
