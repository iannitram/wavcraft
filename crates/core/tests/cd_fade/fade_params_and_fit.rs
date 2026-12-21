//! Tests for `TrackFade` validation, `fade_frames`, `fade_gain`, and `check_fit`.

use wavcraft_core::cd::fade::{MAX_FADE_SECS, TrackFade, check_fit, fade_frames, fade_gain};

use super::{err_text, fade};

#[test]
fn new_accepts_the_edges_of_the_range() {
    assert_eq!(MAX_FADE_SECS, 30.0);
    assert_eq!(TrackFade::new(0.0, 0.0).unwrap(), TrackFade::NONE);
    let f = TrackFade::new(30.0, 30.0).unwrap();
    assert_eq!((f.fade_in_secs, f.fade_out_secs), (30.0, 30.0));
    let g = TrackFade::new(0.5, 29.999).unwrap();
    assert_eq!((g.fade_in_secs, g.fade_out_secs), (0.5, 29.999));
}

#[test]
fn new_refuses_out_of_range_and_names_the_fade() {
    for bad in [-0.001, 30.001, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let e = err_text(TrackFade::new(bad, 1.0));
        assert!(e.contains("fade-in") && e.contains("0 to 30 seconds"), "{bad}: {e:?}");
        let e = err_text(TrackFade::new(1.0, bad));
        assert!(e.contains("fade-out") && e.contains("0 to 30 seconds"), "{bad}: {e:?}");
    }
    let e = err_text(TrackFade::new(31.0, -1.0));
    assert!(e.contains("fade-in") && !e.contains("fade-out"), "the fade-in is checked first: {e:?}");
}

#[test]
fn none_is_the_default_and_is_none_looks_at_both_lengths() {
    assert_eq!(TrackFade::default(), TrackFade::NONE);
    assert!(TrackFade::NONE.is_none());
    assert!(fade(0.0, 0.0).is_none());
    assert!(!fade(0.001, 0.0).is_none());
    assert!(!fade(0.0, 0.001).is_none());
    assert!(!fade(2.0, 3.0).is_none());
}

#[test]
fn fade_frames_rounds_to_the_nearest_frame_at_the_rate() {
    assert_eq!(fade_frames(1.0, 44_100), 44_100);
    assert_eq!(fade_frames(1.0, 48_000), 48_000);
    assert_eq!(fade_frames(0.5, 1000), 500);
    assert_eq!(fade_frames(2.5, 48_000), 120_000);
    assert_eq!(fade_frames(0.0004, 1000), 0, "0.4 frame rounds down");
    assert_eq!(fade_frames(0.0006, 1000), 1, "0.6 frame rounds up");
    assert_eq!(fade_frames(0.0, 44_100), 0);
}

#[test]
fn fade_gain_is_linear_from_zero_and_never_above_one() {
    let want = [0.0, 0.25, 0.5, 0.75, 1.0];
    for (i, w) in want.iter().enumerate() {
        assert_eq!(fade_gain(i as u64, 4), *w, "frame {i} of 4");
    }
    assert_eq!(fade_gain(9, 4), 1.0, "past the end of the fade");
    assert_eq!(fade_gain(0, 0), 1.0, "a fade of 0 frames is full gain");
    assert_eq!(fade_gain(5, 0), 1.0);
    assert_eq!(fade_gain(1, 1), 1.0);
    assert_eq!(fade_gain(0, 1), 0.0);
}

#[test]
fn check_fit_allows_up_to_half_the_track_and_no_more() {
    // 1000 frames at 1000 Hz: half is 500 frames. Test at n-1, n and n+1.
    for (secs, ok) in [(0.499, true), (0.5, true), (0.501, false)] {
        let (i, o) = (check_fit(&fade(secs, 0.0), 1000, 1000), check_fit(&fade(0.0, secs), 1000, 1000));
        assert_eq!((i.is_ok(), o.is_ok()), (ok, ok), "{secs} s");
        if !ok {
            let (ei, eo) = (err_text(i), err_text(o));
            assert!(ei.contains("fade-in") && ei.contains("longer than half"), "{ei:?}");
            assert!(eo.contains("fade-out") && eo.contains("longer than half"), "{eo:?}");
        }
    }
    assert!(check_fit(&fade(0.5, 0.5), 1000, 1000).is_ok(), "both at half");
    // An odd length rounds the half down: 1001 frames -> 500.
    assert!(check_fit(&fade(0.5, 0.5), 1001, 1000).is_ok());
    assert!(check_fit(&fade(0.501, 0.0), 1001, 1000).is_err());
    assert!(check_fit(&fade(0.0, 0.501), 1001, 1000).is_err());
    // Tiny and empty tracks.
    assert!(check_fit(&TrackFade::NONE, 0, 1000).is_ok());
    assert!(check_fit(&fade(0.001, 0.0), 1, 1000).is_err(), "one frame of fade needs two frames of track");
    assert!(check_fit(&fade(0.001, 0.0), 2, 1000).is_ok());
    assert!(check_fit(&fade(0.0, 0.001), 1, 1000).is_err());
    // Both too long: the fade-in is reported.
    let e = err_text(check_fit(&fade(0.9, 0.9), 1000, 1000));
    assert!(e.contains("fade-in"), "{e:?}");
}

#[test]
fn check_fit_refuses_a_zero_rate() {
    for f in [TrackFade::NONE, fade(0.1, 0.1)] {
        let e = err_text(check_fit(&f, 1000, 0));
        assert!(e.contains("sample rate must be above 0"), "{e:?}");
    }
}
