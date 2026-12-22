//! Which file the document is, in the journal: the one last saved to, not the one first opened.

use std::path::{Path, PathBuf};

use super::{Extra, Recovered, Snapshot};
use crate::save::KeptType;

/// The [`Extra`] with the path of the document's file (empty: it has none yet).
const PATH_KEY: &str = "file-path";
/// The [`Extra`] with the sample type that file was last saved with.
const TYPE_KEY: &str = "file-type";
/// The version of both.
const VERSION: u32 = 1;

/// The document's file, as the journal has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocFile {
    pub path: PathBuf,
    pub kept: Option<KeptType>,
}

/// The path recorded in one step's extras.
pub(super) fn path_in<'a>(mut extras: impl Iterator<Item = &'a Extra>) -> Option<PathBuf> {
    extras.find(|x| x.key == PATH_KEY && x.version == VERSION).map(|x| PathBuf::from(&x.data))
}

impl Snapshot {
    /// The same snapshot with the document's file recorded at its current step.
    pub fn with_file(mut self, path: &Path, kept: Option<KeptType>) -> Snapshot {
        self.extras.resize(self.steps.len(), Vec::new());
        if let Some(list) = self.extras.get_mut(self.cursor) {
            list.retain(|x| x.key != PATH_KEY && x.key != TYPE_KEY);
            list.push(Extra { key: PATH_KEY.to_string(), version: VERSION, data: path.to_string_lossy().into_owned() });
            if let Some(kept) = kept {
                list.push(Extra { key: TYPE_KEY.to_string(), version: VERSION, data: kept.to_text() });
            }
        }
        self
    }
}

impl Recovered {
    /// The document's file. `None` for a journal written before this was recorded: then the file
    /// first opened (the source's path) is known, but not whether the document was saved elsewhere.
    pub fn file(&self) -> Option<DocFile> {
        let extras = self.extras.get(self.cursor)?;
        let path = path_in(extras.iter())?;
        let kept = extras.iter().find(|x| x.key == TYPE_KEY && x.version == VERSION).and_then(|x| KeptType::from_text(&x.data));
        Some(DocFile { path, kept })
    }
}
