//! Format, container, sample type, and option types for saving documents.

mod container;
mod format;
mod kept;
mod options;
mod sample;

pub use self::container::{AiffKind, Container, FileKind};
pub use self::format::{SaveFormat, VORBIS_DEFAULT_QUALITY, VORBIS_QUALITY_RANGE};
pub use self::kept::KeptType;
pub use self::options::{ApplyFn, ExtraChunk, Part, SaveError, SaveOptions, Slice, Transform};
pub use self::sample::SampleType;
