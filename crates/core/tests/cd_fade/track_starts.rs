//! Tests for `track_starts` calculation and per-track fade validation.

use wavcraft_core::cd::fade::{TrackFade, track_starts};
use wavcraft_core::cd::{CdLayout, SAMPLES_PER_FRAME};

use super::{TempDir, doc, err_text, fade};

#[test]
fn track_starts_follow_the_pauses_and_ignore_the_fades() {
    let d = TempDir::new("starts");
    let mut l = CdLayout::default();
    // 225, 76 and 75 CD frames; pauses 2 s (default), 0 and 1 s -> INDEX 01 at 150, 375, 526.
    l.add(doc(&d.0.join("a"), 44_100, 2, 132_300, 0.1), "one");
    l.add(doc(&d.0.join("b"), 44_100, 2, 44_100 + 100, 0.1), "two");
    l.add(doc(&d.0.join("c"), 44_100, 2, 44_100, 0.1), "three");
    l.set_pause(2, 1.0).unwrap();
    let want = vec![150 * SAMPLES_PER_FRAME, 375 * SAMPLES_PER_FRAME, 526 * SAMPLES_PER_FRAME];
    assert_eq!(want, vec![88_200, 220_500, 309_288]);
    assert_eq!(track_starts(&l, &[TrackFade::NONE; 3]).unwrap(), want, "no fades");
    assert_eq!(track_starts(&l, &[fade(1.0, 1.0), TrackFade::NONE, fade(0.5, 0.5)]).unwrap(), want, "fades do not move a start");
    l.set_pause(0, 0.0).unwrap();
    // Pauses now 0, 0 and 1 s: INDEX 01 at 0, 225 and 225 + 76 + 75 = 376 CD frames.
    assert_eq!(track_starts(&l, &[TrackFade::NONE; 3]).unwrap(), vec![0, 132_300, 221_088]);
}

#[test]
fn track_starts_of_an_empty_layout_is_empty() {
    assert_eq!(track_starts(&CdLayout::default(), &[]).unwrap(), Vec::<u64>::new());
    assert!(track_starts(&CdLayout::default(), &[TrackFade::NONE]).is_err());
}

#[test]
fn track_starts_needs_one_fade_per_track() {
    let d = TempDir::new("count");
    let mut l = CdLayout::default();
    l.add(doc(&d.0.join("a"), 44_100, 2, 44_100, 0.1), "one");
    l.add(doc(&d.0.join("b"), 44_100, 2, 44_100, 0.1), "two");
    let e = err_text(track_starts(&l, &[TrackFade::NONE]));
    assert!(e.contains("1 fades for 2 tracks"), "{e:?}");
    let e = err_text(track_starts(&l, &[TrackFade::NONE; 3]));
    assert!(e.contains("3 fades for 2 tracks"), "{e:?}");
    assert!(track_starts(&l, &[]).is_err());
    assert!(track_starts(&l, &[TrackFade::NONE; 2]).is_ok());
}

#[test]
fn track_starts_checks_each_fade_against_its_own_track_at_44100() {
    let d = TempDir::new("fit");
    let mut l = CdLayout::default();
    l.add(doc(&d.0.join("a"), 44_100, 2, 44_100, 0.1), "one"); // 44100 samples: half is 22050
    l.add(doc(&d.0.join("b"), 22_050, 1, 22_050, 0.1), "two"); // 1 s at 22.05 kHz is 44100 at 44.1 kHz
    l.add(doc(&d.0.join("c"), 44_100, 2, 44_100 + 100, 0.1), "three"); // 44200 samples (not padded to 45 088): half is 22100
    for i in 0..2 {
        // n-1, n, n+1 frames: 22049, 22050, 22051.
        for (secs, ok) in [(0.49997, true), (0.5, true), (0.50003, false)] {
            let mut f = [TrackFade::NONE; 3];
            f[i] = fade(secs, 0.0);
            let r = track_starts(&l, &f);
            assert_eq!(r.is_ok(), ok, "track {} fade-in {secs}", i + 1);
            if !ok {
                let e = err_text(r);
                assert!(e.contains(&format!("track {}", i + 1)) && e.contains("longer than half"), "{e:?}");
            }
            f[i] = fade(0.0, secs);
            assert_eq!(track_starts(&l, &f).is_ok(), ok, "track {} fade-out {secs}", i + 1);
        }
    }
    // The audio length counts, not the padding up to a whole CD frame.
    let mut f = [TrackFade::NONE; 3];
    f[2] = fade(0.5025, 0.0);
    let e = err_text(track_starts(&l, &f));
    assert!(e.contains("track 3") && e.contains("longer than half"), "{e:?}");
    f[2] = fade(0.5, 0.0);
    assert!(track_starts(&l, &f).is_ok());
}

#[test]
fn track_starts_refuses_an_invalid_fade_with_its_track_number() {
    let d = TempDir::new("invalid");
    let mut l = CdLayout::default();
    l.add(doc(&d.0.join("a"), 44_100, 2, 44_100, 0.1), "one");
    l.add(doc(&d.0.join("b"), 44_100, 2, 44_100 * 100, 0.1), "two");
    let long = TrackFade { fade_in_secs: 31.0, fade_out_secs: 0.0 };
    let nan = TrackFade { fade_in_secs: 0.0, fade_out_secs: f64::NAN };
    let e = err_text(track_starts(&l, &[TrackFade::NONE, long]));
    assert!(e.contains("track 2") && e.contains("fade-in"), "{e:?}");
    let e = err_text(track_starts(&l, &[nan, TrackFade::NONE]));
    assert!(e.contains("track 1") && e.contains("fade-out"), "{e:?}");
}
