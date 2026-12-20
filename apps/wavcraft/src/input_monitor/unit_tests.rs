use super::*;

/// A fake input fills the tap like a device would, stops when closed, and never touches a device.
#[test]
fn a_fake_input_feeds_the_tap_until_stopped() {
    let mut m = InputMonitor::with_fake(Some("sine:440:-12"));
    assert!(m.is_fake() && !m.is_open());
    m.start(None);
    assert!(m.is_open() && m.error.is_none());
    // Wait for the fake input to fill the tap (up to 5 s), not a fixed sleep: a slow runner must not flake.
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while m.tap.stats().samples <= 4_000 && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    let s = m.tap.stats();
    assert!(s.samples > 4_000, "about 250 ms of stereo at 48 kHz: {s:?}");
    assert!((s.peak_db() - -12.0).abs() < 0.2, "{s:?}");
    m.stop();
    std::thread::sleep(Duration::from_millis(60));
    let n = m.tap.stats().samples;
    std::thread::sleep(Duration::from_millis(60));
    assert_eq!(m.tap.stats().samples, n, "closed: nothing more arrives");
    assert!(!m.stale(Some("anything")), "a fake input is never stale");
}

#[test]
fn a_bad_fake_spec_is_an_error_not_a_device() {
    let mut m = InputMonitor::with_fake(Some("banana"));
    m.start(None);
    assert!(!m.is_open() && m.error.is_some());
}
