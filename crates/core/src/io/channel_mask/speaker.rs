//! Individual speaker definitions and bit-mask conversion helpers.

/// Enum representing individual speakers in a channel layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Speaker {
    FrontLeft,
    FrontRight,
    FrontCenter,
    LowFrequency,
    BackLeft,
    BackRight,
    FrontLeftOfCenter,
    FrontRightOfCenter,
    BackCenter,
    SideLeft,
    SideRight,
    TopCenter,
    TopFrontLeft,
    TopFrontCenter,
    TopFrontRight,
    TopBackLeft,
    TopBackCenter,
    TopBackRight,
}

/// Converts a channel mask to a vector of speakers in ascending bit order.
///
/// Bits above 17 are ignored.
pub fn speakers_from_mask(mask: u32) -> Vec<Speaker> {
    const ALL: [Speaker; 18] = [
        Speaker::FrontLeft,
        Speaker::FrontRight,
        Speaker::FrontCenter,
        Speaker::LowFrequency,
        Speaker::BackLeft,
        Speaker::BackRight,
        Speaker::FrontLeftOfCenter,
        Speaker::FrontRightOfCenter,
        Speaker::BackCenter,
        Speaker::SideLeft,
        Speaker::SideRight,
        Speaker::TopCenter,
        Speaker::TopFrontLeft,
        Speaker::TopFrontCenter,
        Speaker::TopFrontRight,
        Speaker::TopBackLeft,
        Speaker::TopBackCenter,
        Speaker::TopBackRight,
    ];

    ALL.iter().enumerate().filter(|(i, _)| mask & (1u32 << i) != 0).map(|(_, s)| *s).collect()
}

/// Converts a slice of speakers to a channel mask by OR-ing their bits.
///
/// Duplicates are removed and order does not matter.
pub fn mask_from_speakers(speakers: &[Speaker]) -> u32 {
    let mut mask = 0u32;
    for speaker in speakers {
        mask |= match speaker {
            Speaker::FrontLeft => 1 << 0,
            Speaker::FrontRight => 1 << 1,
            Speaker::FrontCenter => 1 << 2,
            Speaker::LowFrequency => 1 << 3,
            Speaker::BackLeft => 1 << 4,
            Speaker::BackRight => 1 << 5,
            Speaker::FrontLeftOfCenter => 1 << 6,
            Speaker::FrontRightOfCenter => 1 << 7,
            Speaker::BackCenter => 1 << 8,
            Speaker::SideLeft => 1 << 9,
            Speaker::SideRight => 1 << 10,
            Speaker::TopCenter => 1 << 11,
            Speaker::TopFrontLeft => 1 << 12,
            Speaker::TopFrontCenter => 1 << 13,
            Speaker::TopFrontRight => 1 << 14,
            Speaker::TopBackLeft => 1 << 15,
            Speaker::TopBackCenter => 1 << 16,
            Speaker::TopBackRight => 1 << 17,
        };
    }
    mask
}

/// Counts the number of speakers in a channel mask.
///
/// Bits above 17 are ignored.
pub fn channel_count(mask: u32) -> u32 {
    (mask & 0x3FFFF).count_ones()
}
