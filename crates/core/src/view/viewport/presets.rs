/// How many Zoom to Time slots there are.
pub const ZOOM_SLOTS: usize = 5;
/// The shortest time a Zoom to Time slot can hold, in seconds.
const MIN_PRESET_SECS: f64 = 0.001;

/// The five Zoom to Time slots: each holds how many seconds the view should span.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZoomPresets(pub [f64; ZOOM_SLOTS]);

impl Default for ZoomPresets {
    fn default() -> ZoomPresets {
        ZoomPresets([0.1, 1.0, 5.0, 30.0, 120.0])
    }
}

impl ZoomPresets {
    /// Put `secs` in slot `slot` (0-based). Returns false, changing nothing, for a bad slot or time.
    pub fn set(&mut self, slot: usize, secs: f64) -> bool {
        if slot >= ZOOM_SLOTS || !secs.is_finite() || secs < MIN_PRESET_SECS {
            return false;
        }
        self.0[slot] = secs;
        true
    }

    /// The settings text: the five times in seconds, comma separated.
    pub fn to_text(&self) -> String {
        self.0.iter().map(|s| format!("{s}")).collect::<Vec<_>>().join(",")
    }

    /// Read [`to_text`](Self::to_text) back; a slot that is missing or unusable keeps its default.
    pub fn parse(text: &str) -> ZoomPresets {
        let mut out = ZoomPresets::default();
        for (slot, part) in text.split(',').take(ZOOM_SLOTS).enumerate() {
            if let Ok(secs) = part.trim().parse::<f64>() {
                out.set(slot, secs);
            }
        }
        out
    }
}
