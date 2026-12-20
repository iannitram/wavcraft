//! XML parsing and attribute helpers for SESX 1.9 sessions and embedded XMP markers.

mod attrs;
mod component;
mod session;
mod track;
mod types;
mod xmp;

pub(super) use session::parse_sesx_xml;
pub(super) use types::{RawClip, RawFile, RawSesx, RawTrack, RawTrackKind};
pub(super) use xmp::parse_xmp_markers;
