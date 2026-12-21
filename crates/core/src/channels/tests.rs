//! Tests for channel speaker labels, stereo downmix, channel colours, and layout parsing.

use super::*;

#[test]
fn labels_follow_the_mask_or_count_from_one() {
    assert_eq!(labels(Some(0x3F), 6), ["FL", "FR", "FC", "LFE", "BL", "BR"]);
    assert_eq!(labels(Some(0x63F), 8), ["FL", "FR", "FC", "LFE", "BL", "BR", "SL", "SR"]);
    assert_eq!(labels(None, 3), ["1", "2", "3"]);
    assert_eq!(labels(Some(0), 2), ["1", "2"]);
    assert_eq!(labels(Some(0x3F), 5), ["1", "2", "3", "4", "5"], "a mask that disagrees with the count is not trusted");
    assert_eq!(labels(Some(1 << 20 | 1), 2), ["FL", "Sp20"]);
}

#[test]
fn five_one_folds_to_stereo_without_clipping_and_drops_the_lfe() {
    let g = stereo_downmix(Some(0x3F), 6);
    assert_eq!(g[0][1], 0.0);
    assert_eq!(g[3], [0.0, 0.0], "LFE");
    let sums = g.iter().fold([0.0f32; 2], |s, x| [s[0] + x[0], s[1] + x[1]]);
    assert!((sums[0] - 1.0).abs() < 1e-6 && (sums[1] - 1.0).abs() < 1e-6, "{sums:?}");
    assert!(g[2][0] > 0.0 && g[2][0] == g[2][1], "centre on both sides");
    let g8 = stereo_downmix(Some(0x63F), 8);
    assert!(g8[6][0] > 0.0 && g8[6][1] == 0.0, "SL on the left");
    assert!(g8[7][1] > 0.0 && g8[7][0] == 0.0, "SR on the right");
}

#[test]
fn other_layouts_play_their_first_two_channels() {
    assert_eq!(stereo_downmix(None, 6), [[1.0, 0.0], [0.0, 1.0], [0.0; 2], [0.0; 2], [0.0; 2], [0.0; 2]]);
    assert_eq!(stereo_downmix(None, 32).iter().filter(|g| **g != [0.0, 0.0]).count(), 2);
    assert_eq!(stereo_downmix(None, 1), [[1.0, 1.0]]);
    assert_eq!(stereo_downmix(Some(3), 2), [[1.0, 0.0], [0.0, 1.0]]);
    assert!(stereo_downmix(None, 0).is_empty());
}

#[test]
fn colours_differ_for_the_first_eight_channels() {
    let mut seen = std::collections::HashSet::new();
    for ch in 0..8 {
        assert!(seen.insert(channel_color(ch)));
    }
    assert_eq!(channel_color(8), channel_color(0));
}

#[test]
fn layout_names_round_trip() {
    for l in [ChannelLayout::Stacked, ChannelLayout::Layered] {
        assert_eq!(ChannelLayout::parse(l.name()), Some(l));
    }
    assert_eq!(ChannelLayout::parse("sideways"), None);
}
