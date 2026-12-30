//! Tests for count-in bar limits, rate/tempo/meter checks, overflow, and messages.

use super::*;

#[test]
fn bars_are_limited_to_sixteen_at_n_minus_1_n_and_n_plus_1() {
    assert_eq!(MAX_COUNT_IN_BARS, 16);
    let t = track(120.0, 4, 4, 44_100);
    let p = plan_record_count_in(&t, &on(15), 0).unwrap();
    assert_eq!((p.pre_roll_frames, p.clicks.len()), (1_323_000, 60));
    let p = plan_record_count_in(&t, &on(16), 0).unwrap();
    assert_eq!((p.pre_roll_frames, p.clicks.len()), (1_411_200, 64));
    assert_eq!(plan_record_count_in(&t, &on(17), 0), Err(CountInError::TooManyBars));
    assert_eq!(pre_roll_frames(&t, &on(17)), Err(CountInError::TooManyBars));
    assert_eq!(plan_record_count_in(&t, &on(u32::MAX), 0), Err(CountInError::TooManyBars));
}

#[test]
fn too_many_bars_is_refused_even_when_the_flag_is_off() {
    let t = track(120.0, 4, 4, 44_100);
    let s = RecordCountIn { bars: 17, on_record: false };
    assert_eq!(plan_record_count_in(&t, &s, 0), Err(CountInError::TooManyBars));
    assert_eq!(pre_roll_frames(&t, &s), Err(CountInError::TooManyBars));
}

#[test]
fn a_zero_rate_is_refused() {
    let t = ClickTrack { tempo: Tempo::default(), rate: 0 };
    assert_eq!(check_track(&t), Err(CountInError::BadRate));
    assert_eq!(plan_record_count_in(&t, &on(1), 0), Err(CountInError::BadRate));
    assert_eq!(plan_record_count_in(&t, &RecordCountIn::default(), 0), Err(CountInError::BadRate));
    assert_eq!(pre_roll_frames(&t, &on(1)), Err(CountInError::BadRate));
    assert_eq!(check_track(&ClickTrack { tempo: Tempo::default(), rate: 1 }), Ok(()));
}

#[test]
fn zero_nan_negative_and_infinite_tempos_are_refused() {
    for bpm in [0.0, f64::NAN, -120.0, f64::INFINITY, f64::NEG_INFINITY] {
        let t = ClickTrack { tempo: Tempo { bpm, numerator: 4, denominator: 4 }, rate: 44_100 };
        assert_eq!(check_track(&t), Err(CountInError::BadTempo), "bpm {bpm}");
        assert_eq!(plan_record_count_in(&t, &on(1), 0), Err(CountInError::BadTempo), "bpm {bpm}");
        assert_eq!(plan_record_count_in(&t, &RecordCountIn::default(), 0), Err(CountInError::BadTempo), "bpm {bpm}");
        assert_eq!(pre_roll_frames(&t, &on(1)), Err(CountInError::BadTempo), "bpm {bpm}");
    }
}

#[test]
fn the_tempo_range_is_20_to_400_at_the_edges() {
    let at = |bpm: f64| ClickTrack { tempo: Tempo { bpm, numerator: 4, denominator: 4 }, rate: 48_000 };
    assert_eq!(check_track(&at(19.999)), Err(CountInError::BadTempo));
    assert_eq!(check_track(&at(20.0)), Ok(()));
    assert_eq!(check_track(&at(400.0)), Ok(()));
    assert_eq!(check_track(&at(400.001)), Err(CountInError::BadTempo));
    assert_eq!(plan_record_count_in(&at(20.0), &on(1), 0).unwrap().pre_roll_frames, 576_000);
    assert_eq!(plan_record_count_in(&at(400.0), &on(1), 0).unwrap().pre_roll_frames, 28_800);
}

#[test]
fn a_bad_meter_is_refused_at_its_edges() {
    let with = |n: u32, d: u32| ClickTrack { tempo: Tempo { bpm: 120.0, numerator: n, denominator: d }, rate: 48_000 };
    assert_eq!(check_track(&with(0, 4)), Err(CountInError::BadTempo));
    assert_eq!(check_track(&with(1, 4)), Ok(()));
    assert_eq!(check_track(&with(32, 4)), Ok(()));
    assert_eq!(check_track(&with(33, 4)), Err(CountInError::BadTempo));
    assert_eq!(check_track(&with(4, 0)), Err(CountInError::BadTempo));
    assert_eq!(check_track(&with(4, 3)), Err(CountInError::BadTempo));
    assert_eq!(check_track(&with(4, 32)), Ok(()));
    assert_eq!(plan_record_count_in(&with(0, 4), &on(1), 0), Err(CountInError::BadTempo));
}

#[test]
fn a_bad_rate_is_reported_before_a_bad_tempo_and_a_bad_tempo_before_too_many_bars() {
    let both = ClickTrack { tempo: Tempo { bpm: 0.0, numerator: 4, denominator: 4 }, rate: 0 };
    assert_eq!(check_track(&both), Err(CountInError::BadRate));
    let t = ClickTrack { tempo: Tempo { bpm: 0.0, numerator: 4, denominator: 4 }, rate: 44_100 };
    assert_eq!(plan_record_count_in(&t, &on(99), 0), Err(CountInError::BadTempo));
}

#[test]
fn the_start_plus_the_pre_roll_must_fit_in_a_frame_number() {
    let t = track(120.0, 4, 4, 44_100);
    let max = u64::MAX;
    // pre-roll is 88,200 frames: the largest start that fits is max - 88,200.
    let p = plan_record_count_in(&t, &on(1), max - 88_200 - 1).unwrap();
    assert_eq!(p.record_from, max - 1);
    let p = plan_record_count_in(&t, &on(1), max - 88_200).unwrap();
    assert_eq!(p.record_from, max);
    assert_eq!(p.clicks[3].frame, max - 88_200 + 66_150);
    assert_eq!(plan_record_count_in(&t, &on(1), max - 88_200 + 1), Err(CountInError::Overflow));
    assert_eq!(plan_record_count_in(&t, &on(1), max), Err(CountInError::Overflow));
    // no count-in adds nothing, so even the largest start is fine.
    let p = plan_record_count_in(&t, &RecordCountIn::default(), max).unwrap();
    assert_eq!(p.record_from, max);
}

#[test]
fn the_messages_state_their_ranges() {
    assert!(CountInError::TooManyBars.to_string().contains("0 to 16"));
    assert!(CountInError::BadTempo.to_string().contains("20 to 400"));
    assert!(CountInError::BadTempo.to_string().contains("1 to 32"));
    assert!(CountInError::BadRate.to_string().contains("above 0"));
    assert!(CountInError::Overflow.to_string().contains("largest frame"));
    let all = [CountInError::BadRate, CountInError::BadTempo, CountInError::TooManyBars, CountInError::Overflow];
    for (i, a) in all.iter().enumerate() {
        for b in &all[i + 1..] {
            assert_ne!(a.to_string(), b.to_string());
        }
    }
}
