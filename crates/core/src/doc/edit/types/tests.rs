use super::ChannelMask;

#[test]
fn all_covers_every_channel_past_sixty_four() {
    for n in [65, 100] {
        assert!(ChannelMask::ALL.contains(64), "{n} channels");
        assert!(ChannelMask::ALL.contains(n - 1), "{n} channels");
        assert!(ChannelMask::ALL.covers_all(n), "{n} channels");
        assert_eq!(ChannelMask::ALL.active(n), (0..n).collect::<Vec<_>>(), "{n} channels");
        assert_eq!(ChannelMask::ALL.within(n), ChannelMask::ALL, "{n} channels");
    }
    assert!(ChannelMask::ALL.contains(0));
    assert_eq!(ChannelMask::ALL.within(3).active(3), (0..3).collect::<Vec<_>>());
}

#[test]
fn without_on_all_cannot_drop_a_channel_past_sixty_three() {
    assert_eq!(ChannelMask::ALL.without(70), ChannelMask::ALL);
    assert!(ChannelMask::ALL.without(70).contains(64));
    assert!(!ChannelMask::ALL.without(0).contains(0));
    assert!(ChannelMask::ALL.without(0).contains(1));
    assert!(ChannelMask::ALL.without(0).contains(64), "channels past 63 stay when one below 64 is removed");
    assert_eq!(ChannelMask::ALL.without(0).without(0), ChannelMask::ALL.without(0));
}
