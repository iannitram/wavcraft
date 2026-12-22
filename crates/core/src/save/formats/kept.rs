//! The sample type and dither a document's file was last saved with.

use crate::dither::DitherSettings;
use crate::doc::SourceFormat;

use super::SampleType;

/// What the last save of a document wrote, so that a plain Save keeps the file as it is: a 16-bit
/// recording saved as 32-bit float stays float. It counts until the document's own sample type
/// changes (Convert Sample Type, or undoing it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeptType {
    ty: SampleType,
    /// The document's own type when it was saved.
    own: SampleType,
    /// The Save As dither choice, used again for the same file.
    pub dither: Option<DitherSettings>,
}

impl KeptType {
    /// A save of a document with `src` wrote `ty` samples.
    pub fn new(ty: SampleType, src: &SourceFormat, dither: Option<DitherSettings>) -> KeptType {
        KeptType { ty, own: SampleType::for_source(src), dither }
    }

    /// Whether the document still has the sample type it had when it was saved.
    fn holds(self, src: &SourceFormat) -> bool {
        self.own == SampleType::for_source(src)
    }

    /// The sample type for a save nobody named one for. To the document's own file (`in_place`),
    /// the type that file has; to another, the deeper of that and the document's own, so that a
    /// copy never loses bits unasked.
    pub fn resolve(kept: Option<KeptType>, src: &SourceFormat, in_place: bool) -> SampleType {
        let own = SampleType::for_source(src);
        match kept.filter(|k| k.holds(src)) {
            Some(k) if in_place || k.ty.depth() > own.depth() => k.ty,
            _ => own,
        }
    }

    /// The dither a save to the document's own file uses again.
    pub fn dither_for(kept: Option<KeptType>, src: &SourceFormat) -> Option<DitherSettings> {
        kept.filter(|k| k.holds(src)).and_then(|k| k.dither)
    }

    /// As text for the recovery journal: the type written and the document's own. The dither
    /// choice is not kept there.
    pub fn to_text(self) -> String {
        format!("{} {}", self.ty.key(), self.own.key())
    }

    /// The inverse of [`KeptType::to_text`]; `None` for anything else.
    pub fn from_text(text: &str) -> Option<KeptType> {
        let (ty, own) = text.split_once(' ')?;
        Some(KeptType { ty: SampleType::parse(ty)?, own: SampleType::parse(own)?, dither: None })
    }
}

#[cfg(test)]
mod tests {
    use soundcraft_audio_io::SampleFormat;

    use super::*;

    /// A source with `format` samples.
    fn source(format: SampleFormat) -> SourceFormat {
        SourceFormat { sample_format: format, ..SourceFormat::synthetic(48_000, 2) }
    }

    #[test]
    fn a_kept_type_holds_for_its_file_until_the_document_is_converted() {
        let src = source(SampleFormat::Int16);
        let up = Some(KeptType::new(SampleType::Float32, &src, None));
        assert_eq!(KeptType::resolve(None, &src, true), SampleType::Int16);
        assert_eq!(KeptType::resolve(up, &src, true), SampleType::Float32);
        assert_eq!(KeptType::resolve(up, &src, false), SampleType::Float32);
        assert_eq!(KeptType::resolve(up, &source(SampleFormat::Int24), true), SampleType::Int24, "converted since");
    }

    #[test]
    fn a_shallower_file_does_not_lower_a_save_elsewhere() {
        let src = source(SampleFormat::Float32);
        let down = Some(KeptType::new(SampleType::Int16, &src, Some(DitherSettings::default())));
        assert_eq!(KeptType::resolve(down, &src, true), SampleType::Int16);
        assert_eq!(KeptType::resolve(down, &src, false), SampleType::Float32);
        assert_eq!(KeptType::dither_for(down, &src), Some(DitherSettings::default()));
        assert_eq!(KeptType::dither_for(down, &source(SampleFormat::Int24)), None);
    }

    #[test]
    fn the_journal_text_reads_back() {
        let kept = KeptType::new(SampleType::Int24, &source(SampleFormat::Float32), None);
        assert_eq!(KeptType::from_text(&kept.to_text()), Some(kept));
        for bad in ["", "24", "24 nine", "x 16"] {
            assert_eq!(KeptType::from_text(bad), None, "{bad:?}");
        }
    }
}
