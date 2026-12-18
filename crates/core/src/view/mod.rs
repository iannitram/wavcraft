//! Zoom and scroll arithmetic, selections and time formatting. All positions are in frames.

mod amplitude;
mod selection;
mod spectral;
mod sync;
mod time_format;
mod viewport;

pub use amplitude::{AmpScale, AmpZoom, Tick};
pub use selection::{CHANNEL_STRIP, Edge, GRAB_PX, Selection, channels_for_drag, channels_text, mask_after_drag, select_to_end, select_to_start};
pub use spectral::{Band, DEFAULT_FEATHER_HZ, DEFAULT_FEATHER_MS, LassoSelection, SpectralSelection, fraction_of_hz, hz_at_fraction};
pub use sync::{DocView, SyncOptions, carry_over, convert_frame};
pub use time_format::{TimeFormat, format_time};
pub use viewport::{NavPart, Viewport, ZOOM_SLOTS, ZoomPresets, nav_hit};
