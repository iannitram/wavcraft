//! The Video preferences (the "Video" page of the Preferences dialog): whether a timecode is drawn
//! over the picture, which corner it sits in, how big it is, and whether scrubbing shows the spot
//! frame. They live in the same `settings.txt` as [`Settings`](super::Settings), as four more
//! `key = value` lines; [`Settings`](super::Settings) ignores keys it doesn't know, and
//! [`VideoPrefs::serialize`] keeps every line that is not one of its own keys. A missing or bad
//! value is never an error on load: that preference keeps its default.

mod io;

pub const KEY_OVERLAY_TIMECODE: &str = "video_overlay_timecode";
pub const KEY_OVERLAY_CORNER: &str = "video_overlay_corner";
pub const KEY_OVERLAY_SIZE: &str = "video_overlay_size";
pub const KEY_SPOT_FRAME_ON_SCRUB: &str = "video_spot_frame_on_scrub";

/// Every Video preference key, in the order the file lists them.
pub const KEYS: [&str; 4] = [KEY_OVERLAY_TIMECODE, KEY_OVERLAY_CORNER, KEY_OVERLAY_SIZE, KEY_SPOT_FRAME_ON_SCRUB];

/// The overlay text height range, in percent of the picture height.
pub const MIN_OVERLAY_SIZE: u8 = 2;
pub const MAX_OVERLAY_SIZE: u8 = 20;
pub const DEFAULT_OVERLAY_SIZE: u8 = 5;

/// The comment line [`VideoPrefs::to_text`] writes above the four keys.
pub const COMMENT: &str =
    "# video_*: Video preferences (timecode overlay on or off, its corner, its size as a percent of the picture height, spot frame while scrubbing).";

/// The picture corner the timecode overlay sits in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OverlayCorner {
    TopLeft,
    TopRight,
    #[default]
    BottomLeft,
    BottomRight,
}

impl OverlayCorner {
    /// The word written in the settings file: `top-left`, `top-right`, `bottom-left` or `bottom-right`.
    pub fn as_str(self) -> &'static str {
        match self {
            OverlayCorner::TopLeft => "top-left",
            OverlayCorner::TopRight => "top-right",
            OverlayCorner::BottomLeft => "bottom-left",
            OverlayCorner::BottomRight => "bottom-right",
        }
    }

    /// The corner a word names (any letter case, surrounding spaces ignored); anything else is `None`.
    pub fn from_text(text: &str) -> Option<OverlayCorner> {
        match text.trim().to_ascii_lowercase().as_str() {
            "top-left" => Some(OverlayCorner::TopLeft),
            "top-right" => Some(OverlayCorner::TopRight),
            "bottom-left" => Some(OverlayCorner::BottomLeft),
            "bottom-right" => Some(OverlayCorner::BottomRight),
            _ => None,
        }
    }
}

/// The Video preferences. The fields are private so every value was checked: change them only
/// through [`VideoPrefs::set`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoPrefs {
    overlay_timecode: bool,
    overlay_corner: OverlayCorner,
    overlay_size: u8,
    spot_frame_on_scrub: bool,
}

impl Default for VideoPrefs {
    /// Returns the default Video preferences.
    fn default() -> Self {
        VideoPrefs {
            overlay_timecode: false,
            overlay_corner: OverlayCorner::BottomLeft,
            overlay_size: DEFAULT_OVERLAY_SIZE,
            spot_frame_on_scrub: true,
        }
    }
}

impl VideoPrefs {
    /// Whether the timecode is drawn over the picture.
    pub fn overlay_timecode(&self) -> bool {
        self.overlay_timecode
    }

    /// The corner the timecode sits in.
    pub fn overlay_corner(&self) -> OverlayCorner {
        self.overlay_corner
    }

    /// The timecode text height, in percent of the picture height.
    pub fn overlay_size_percent(&self) -> u8 {
        self.overlay_size
    }

    /// Whether scrubbing shows the spot frame.
    pub fn spot_frame_on_scrub(&self) -> bool {
        self.spot_frame_on_scrub
    }
}
