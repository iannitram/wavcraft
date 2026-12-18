//! Standard WAV channel layout definitions and mask conversions.

/// Enum representing channel layouts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelLayout {
    Unspecified,
    Mono,
    Stereo,
    Quad,
    Surround51,
    Surround51Side,
    Surround71,
    Custom(u32),
}

/// Converts a channel mask to a channel layout.
pub fn layout_from_mask(mask: u32) -> ChannelLayout {
    match mask {
        0x0 => ChannelLayout::Unspecified,
        0x4 => ChannelLayout::Mono,
        0x3 => ChannelLayout::Stereo,
        0x33 => ChannelLayout::Quad,
        0x3F => ChannelLayout::Surround51,
        0x60F => ChannelLayout::Surround51Side,
        0x63F => ChannelLayout::Surround71,
        _ => ChannelLayout::Custom(mask),
    }
}

/// Converts a channel layout to a channel mask.
pub fn mask_from_layout(layout: ChannelLayout) -> u32 {
    match layout {
        ChannelLayout::Unspecified => 0,
        ChannelLayout::Mono => 0x4,
        ChannelLayout::Stereo => 0x3,
        ChannelLayout::Quad => 0x33,
        ChannelLayout::Surround51 => 0x3F,
        ChannelLayout::Surround51Side => 0x60F,
        ChannelLayout::Surround71 => 0x63F,
        ChannelLayout::Custom(mask) => mask,
    }
}
