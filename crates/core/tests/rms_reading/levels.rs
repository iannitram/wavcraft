//! Edge-case [`RmsMeter`] tests and stereo [`RmsLevels`] channel/reset tests.

use super::*;

#[test]
fn nan_and_infinite_samples_count_as_silence() {
    let mut m = RmsMeter::new(4);
    m.feed(&[1.0, f32::NAN, f32::INFINITY, 1.0]);
    assert!(near(m.rms_db(), -3.0103), "{}", m.rms_db());
    m.feed(&[f32::NEG_INFINITY; 4]);
    assert_eq!(m.rms_db(), FLOOR_DB);
}

#[test]
fn a_quiet_signal_reads_the_floor_not_below() {
    let mut m = RmsMeter::new(100);
    m.feed(&[0.0005; 100]);
    assert_eq!(m.rms_db(), FLOOR_DB);
}

#[test]
fn reset_and_set_window_start_over() {
    let mut m = RmsMeter::new(100);
    m.feed(&[0.5; 100]);
    m.reset();
    assert_eq!(m.rms_db(), FLOOR_DB);
    assert_eq!(m.window(), 100);
    m.feed(&[0.5; 100]);
    m.set_window(20);
    assert_eq!(m.window(), 20);
    assert_eq!(m.rms_db(), FLOOR_DB, "a new window starts silent");
    m.feed(&[0.5; 20]);
    assert!(near(m.rms_db(), -6.0206), "{}", m.rms_db());
    m.set_window(0);
    assert_eq!(m.window(), 1);
    m.set_window(usize::MAX);
    assert_eq!(m.window(), MAX_WINDOW);
}

#[test]
fn the_pair_keeps_the_channels_apart() {
    let mut l = RmsLevels::new(48_000.0, 300.0);
    assert_eq!(l.window(), 14_400);
    l.feed(0, &[0.5; 14_400]);
    assert!(near(l.reading(0).rms_db, -6.0206), "{:?}", l.reading(0));
    assert_eq!(l.reading(1).rms_db, FLOOR_DB);
    l.feed(1, &[1.0; 14_400]);
    assert!(near(l.reading(1).rms_db, 0.0), "{:?}", l.reading(1));
    assert!(near(l.reading(0).rms_db, -6.0206), "channel 0 unchanged");
}

#[test]
fn a_channel_number_past_one_means_channel_one() {
    let mut l = RmsLevels::new(48_000.0, 10.0);
    assert_eq!(l.window(), 480);
    l.feed(7, &[0.5; 480]);
    assert!(near(l.reading(1).rms_db, -6.0206));
    assert!(near(l.reading(9).rms_db, -6.0206));
    assert_eq!(l.reading(0).rms_db, FLOOR_DB);
}

#[test]
fn the_pair_sets_one_window_for_both_and_starts_over() {
    let mut l = RmsLevels::new(44_100.0, 10.0);
    assert_eq!(l.window(), 441);
    l.feed(0, &[0.5; 441]);
    l.feed(1, &[0.5; 441]);
    l.set_window_ms(20.0);
    assert_eq!(l.window(), 882, "44100 Hz keeps its own rate");
    assert_eq!(l.reading(0).rms_db, FLOOR_DB);
    assert_eq!(l.reading(1).rms_db, FLOOR_DB);
    l.feed(1, &[0.5; 882]);
    assert!(near(l.reading(1).rms_db, -6.0206));
}

#[test]
fn the_pair_resets_both_channels_and_keeps_the_window() {
    let mut l = RmsLevels::new(48_000.0, 10.0);
    l.feed(0, &[0.5; 480]);
    l.feed(1, &[0.5; 480]);
    l.reset();
    assert_eq!(l.reading(0).rms_db, FLOOR_DB);
    assert_eq!(l.reading(1).rms_db, FLOOR_DB);
    assert_eq!(l.window(), 480);
}

#[test]
fn reset_forgets_the_old_squares() {
    let mut m = RmsMeter::new(100);
    m.feed(&[0.5; 100]);
    m.reset();
    m.feed(&[0.5; 100]);
    assert!(near(m.rms_db(), -6.0206), "{}", m.rms_db());
    let mut l = RmsLevels::new(48_000.0, 10.0);
    l.feed(0, &[0.5; 480]);
    l.feed(1, &[0.5; 480]);
    l.reset();
    l.feed(0, &[0.5; 480]);
    l.feed(1, &[0.5; 480]);
    assert!(near(l.reading(0).rms_db, -6.0206));
    assert!(near(l.reading(1).rms_db, -6.0206));
}

#[test]
fn channel_two_and_up_is_channel_one_and_both_share_the_window() {
    let mut l = RmsLevels::new(1000.0, 4.0);
    assert_eq!(l.window(), 4);
    l.feed(1, &[0.5; 4]);
    assert!(near(l.reading(2).rms_db, -6.0206), "{:?}", l.reading(2));
    assert!(near(l.reading(4).rms_db, -6.0206));
    assert_eq!(l.reading(0).rms_db, FLOOR_DB);
    l.reset();
    l.feed(1, &[1.0; 4]);
    assert!(near(l.reading(1).rms_db, 0.0), "channel 1 has the same 4-sample window: {:?}", l.reading(1));
    l.feed(0, &[1.0; 4]);
    assert!(near(l.reading(0).rms_db, 0.0), "{:?}", l.reading(0));
}
