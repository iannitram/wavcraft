use super::*;

fn run(spec: &str, secs: f32) -> InputStats {
    let tap = InputTap::default();
    let mut fake = FakeInput::parse(spec).unwrap();
    for _ in 0..(secs * 100.0) as usize {
        fake.feed(&tap, 480);
    }
    tap.stats()
}

#[test]
fn a_sine_at_a_known_level_reads_its_peak_and_its_rms() {
    let s = run("sine:440:-12", 1.0);
    assert!((s.peak_db() - -12.0).abs() < 0.05, "{s:?}");
    assert!((s.average_db() - (-12.0 - 3.0103)).abs() < 0.05, "rms of a sine is 3 dB under its peak: {s:?}");
    assert_eq!(s.clips, 0);
    assert_eq!(s.verdict(), Verdict::Ok);
}

#[test]
fn verdicts_quiet_ok_clipping() {
    assert_eq!(run("sine:440:-50", 0.5).verdict(), Verdict::TooQuiet);
    assert_eq!(run("silence", 0.5).verdict(), Verdict::TooQuiet);
    assert_eq!(run("sine:440:-6", 0.5).verdict(), Verdict::Ok);
    let c = run("sine:440:6", 0.5);
    assert!(c.clips > 0 && c.verdict() == Verdict::Clipping, "{c:?}");
    assert_eq!(InputStats { peak: 0.0, rms: 0.0, samples: 0, clips: 0 }.verdict(), Verdict::TooQuiet, "nothing heard");
}

#[test]
fn the_peaks_per_channel_follow_the_meter_and_mono_shows_on_both() {
    let tap = InputTap::default();
    tap.feed([0.25f32, -0.5, 0.125, 0.0].into_iter(), 2);
    assert_eq!(tap.take_peaks(), [0.25, 0.5]);
    assert_eq!(tap.take_peaks(), [0.0, 0.0], "taking starts over");
    tap.feed([0.0f32, 0.75].into_iter(), 1);
    assert_eq!(tap.take_peaks(), [0.75, 0.75]);
    // Taking the meter's peaks leaves the run's totals alone; resetting clears them.
    assert!((tap.stats().peak - 0.75).abs() < 1e-6);
    tap.reset_stats();
    assert_eq!(tap.stats().samples, 0);
}

#[test]
fn bad_samples_are_ignored_not_propagated() {
    let tap = InputTap::default();
    tap.feed([f32::NAN, f32::INFINITY, 0.5].into_iter(), 1);
    let s = tap.stats();
    assert!((s.peak - 0.5).abs() < 1e-6 && s.rms.is_finite(), "{s:?}");
}

#[test]
fn fake_specs_parse_or_say_why_not() {
    assert!(FakeInput::parse("sine:440").is_ok());
    assert_eq!(FakeInput::parse("sine:1000:-20").unwrap().level_db, -20.0);
    assert!(FakeInput::parse("silence").is_ok());
    for bad in ["", "square:1", "sine", "sine:0", "sine:99999", "sine:440:loud"] {
        assert!(FakeInput::parse(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn the_line_reports_numbers_and_the_word() {
    assert_eq!(run("sine:440:-12", 0.5).line().split(' ').nth(3), Some("verdict=ok"));
    assert!(run("silence", 0.2).line().starts_with("peak=-inf average=-inf clips=0"));
}
