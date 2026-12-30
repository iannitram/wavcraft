//! Workbench tab enums, file drag payload, channel-map helper, and frame constants.

use crate::app::*;

/// Active internal drag from the Files panel onto a Multitrack track.
pub(in crate::app) struct FileDrag {
    pub(in crate::app) name: String,
    pub(in crate::app) path: Option<PathBuf>,
    pub(in crate::app) doc_idx: Option<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum WorkbenchLeftTop {
    Files,
    History,
    Favorites,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum WorkbenchLeftBottom {
    Markers,
    Properties,
    Rack,
    Match,
    Findings,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum WorkbenchCenterTab {
    Editor,
    Mixer,
}

/// The output choice the preferences describe.
pub(in crate::app) fn output_choice(s: &Settings) -> OutputChoice {
    OutputChoice { device: s.output_device.clone(), host: s.audio_host.clone(), buffer: s.buffer_frames }
}

/// The text of `map` with `from` (0-based) mapped to `to` (0-based; `None`: no pair). The first
/// time a map is set from the automatic layout, the file's other channels (`fill`, 0 for none)
/// keep their automatic place (channel n to output n) so setting one does not silence the rest.
pub(in crate::app) fn map_text_with(map: &ChannelMap, from: usize, to: Option<usize>, fill: usize) -> String {
    let mut next = map.clone();
    if next.is_default() {
        for c in (0..fill).filter(|c| *c != from) {
            let _ = next.set(c, c);
        }
    }
    match to {
        Some(t) => {
            let _ = next.set(from, t);
        }
        None => next.remove(from),
    }
    next.to_string()
}

/// The settings a device setup's profile keeps (their change re-keys the setup's profile).
pub(in crate::app) const HW_KEYS: [&str; 6] = ["audio_host", "output_device", "input_device", "buffer_frames", "output_map", "input_map"];

/// Frames at the start in which a held Shift means "reset the preferences".
pub(in crate::app) const SHIFT_RESET_FRAMES: u32 = 30;

/// How many frame times the FRAMETIMES verb keeps (the newest ones).
pub(in crate::app) const FRAME_TIMES_CAP: usize = 20_000;
