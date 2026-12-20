use super::*;

#[test]
fn layout_from_mask_known_table() {
    assert_eq!(layout_from_mask(0x0), ChannelLayout::Unspecified);
    assert_eq!(layout_from_mask(0x4), ChannelLayout::Mono);
    assert_eq!(layout_from_mask(0x3), ChannelLayout::Stereo);
    assert_eq!(layout_from_mask(0x33), ChannelLayout::Quad);
    assert_eq!(layout_from_mask(0x3F), ChannelLayout::Surround51);
    assert_eq!(layout_from_mask(0x60F), ChannelLayout::Surround51Side);
    assert_eq!(layout_from_mask(0x63F), ChannelLayout::Surround71);
    assert_eq!(layout_from_mask(0x7), ChannelLayout::Custom(0x7));
    assert_eq!(layout_from_mask(0xFFFF_FFFF), ChannelLayout::Custom(0xFFFF_FFFF));
    assert_eq!(layout_from_mask(0x1), ChannelLayout::Custom(0x1));
}

#[test]
fn layout_from_mask_unknown_is_custom() {
    assert_eq!(layout_from_mask(0x7), ChannelLayout::Custom(0x7));
    assert_eq!(layout_from_mask(0x1), ChannelLayout::Custom(0x1));
    assert_eq!(layout_from_mask(0x3FFFF), ChannelLayout::Custom(0x3FFFF));
}

#[test]
fn mask_from_layout_table() {
    assert_eq!(mask_from_layout(ChannelLayout::Unspecified), 0);
    assert_eq!(mask_from_layout(ChannelLayout::Mono), 0x4);
    assert_eq!(mask_from_layout(ChannelLayout::Stereo), 0x3);
    assert_eq!(mask_from_layout(ChannelLayout::Quad), 0x33);
    assert_eq!(mask_from_layout(ChannelLayout::Surround51), 0x3F);
    assert_eq!(mask_from_layout(ChannelLayout::Surround51Side), 0x60F);
    assert_eq!(mask_from_layout(ChannelLayout::Surround71), 0x63F);
    assert_eq!(mask_from_layout(ChannelLayout::Custom(0x7)), 0x7);
}

#[test]
fn layout_round_trip() {
    let layouts = [
        ChannelLayout::Unspecified,
        ChannelLayout::Mono,
        ChannelLayout::Stereo,
        ChannelLayout::Quad,
        ChannelLayout::Surround51,
        ChannelLayout::Surround51Side,
        ChannelLayout::Surround71,
    ];

    for layout in layouts {
        assert_eq!(layout_from_mask(mask_from_layout(layout)), layout);
    }
}

#[test]
fn speakers_in_bit_order_51() {
    let speakers = speakers_from_mask(0x3F);
    assert_eq!(speakers.len(), 6);
    assert_eq!(speakers[0], Speaker::FrontLeft);
    assert_eq!(speakers[1], Speaker::FrontRight);
    assert_eq!(speakers[2], Speaker::FrontCenter);
    assert_eq!(speakers[3], Speaker::LowFrequency);
    assert_eq!(speakers[4], Speaker::BackLeft);
    assert_eq!(speakers[5], Speaker::BackRight);
}

#[test]
fn speakers_in_bit_order_71() {
    let speakers = speakers_from_mask(0x63F);
    assert_eq!(speakers.len(), 8);
    assert_eq!(speakers[0], Speaker::FrontLeft);
    assert_eq!(speakers[1], Speaker::FrontRight);
    assert_eq!(speakers[2], Speaker::FrontCenter);
    assert_eq!(speakers[3], Speaker::LowFrequency);
    assert_eq!(speakers[4], Speaker::BackLeft);
    assert_eq!(speakers[5], Speaker::BackRight);
    assert_eq!(speakers[6], Speaker::SideLeft);
    assert_eq!(speakers[7], Speaker::SideRight);
}

#[test]
fn speakers_mono_and_empty() {
    let speakers = speakers_from_mask(0x4);
    assert_eq!(speakers, [Speaker::FrontCenter]);

    let speakers = speakers_from_mask(0);
    assert_eq!(speakers, []);

    let speakers = speakers_from_mask(0x3);
    assert_eq!(speakers, [Speaker::FrontLeft, Speaker::FrontRight]);
}

#[test]
fn speakers_ignore_high_bits() {
    let speakers = speakers_from_mask(0x4_0003);
    assert_eq!(speakers, [Speaker::FrontLeft, Speaker::FrontRight]);

    let speakers = speakers_from_mask(0x3FFFF);
    assert_eq!(speakers.len(), 18);
    assert_eq!(speakers[17], Speaker::TopBackRight);
}

#[test]
fn mask_from_speakers_dedups_and_ors() {
    let mask = mask_from_speakers(&[Speaker::SideRight, Speaker::FrontLeft, Speaker::FrontLeft]);
    assert_eq!(mask, 0x401);

    let mask = mask_from_speakers(&[]);
    assert_eq!(mask, 0);

    let speakers = speakers_from_mask(0x63F);
    let mask = mask_from_speakers(&speakers);
    assert_eq!(mask, 0x63F);
}

#[test]
fn speakers_mask_round_trip() {
    let mask = 0x63F;
    let speakers = speakers_from_mask(mask);
    let new_mask = mask_from_speakers(&speakers);
    assert_eq!(new_mask, mask);
}

#[test]
fn channel_count_table() {
    assert_eq!(channel_count(0), 0);
    assert_eq!(channel_count(0x4), 1);
    assert_eq!(channel_count(0x3), 2);
    assert_eq!(channel_count(0x3F), 6);
    assert_eq!(channel_count(0x63F), 8);
    assert_eq!(channel_count(0xFFFF_FFFF), 18);
}
