use crate::doc::edit::ChannelMask;

/// How tall the top and bottom channel strips are, as a fraction of the editor's height.
pub const CHANNEL_STRIP: f32 = 0.25;

/// Which channels a drag that starts at `y_fraction` of the editor's height (0 is the top of the
/// waveform area, 1 the bottom) selects. With `context` on and a stereo file, the
/// top quarter selects the left channel only, the bottom quarter the right only, and the middle
/// both. Files with other channel counts, or `context` off, always select every channel.
pub fn channels_for_drag(y_fraction: f32, channels: usize, context: bool) -> ChannelMask {
    if !context || channels != 2 || !y_fraction.is_finite() {
        return ChannelMask::ALL;
    }
    if y_fraction <= CHANNEL_STRIP {
        ChannelMask::only(0)
    } else if y_fraction >= 1.0 - CHANNEL_STRIP {
        ChannelMask::only(1)
    } else {
        ChannelMask::ALL
    }
}

/// The mask after a drag that starts at `y_fraction`. A negative fraction means the drag began
/// above the waveform area (on the time ruler): that keeps the `current` mask unchanged.
pub fn mask_after_drag(y_fraction: f32, channels: usize, context: bool, current: ChannelMask) -> ChannelMask {
    if y_fraction < 0.0 { current } else { channels_for_drag(y_fraction, channels, context) }
}

/// `mask` for a `channels`-channel file as letters: `L`, `R`, `LR` for stereo, otherwise the
/// channel numbers from 1 (`1,3`); `-` for none.
pub fn channels_text(mask: ChannelMask, channels: usize) -> String {
    let active = mask.active(channels);
    match (channels, active.as_slice()) {
        (_, []) => "-".to_string(),
        (2, [0]) => "L".to_string(),
        (2, [1]) => "R".to_string(),
        (2, [0, 1]) => "LR".to_string(),
        (_, list) => list.iter().map(|c| (c + 1).to_string()).collect::<Vec<_>>().join(","),
    }
}
