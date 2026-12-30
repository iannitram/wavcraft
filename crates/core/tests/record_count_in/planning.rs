//! Tests for count-in pre-roll lengths, click timing, meters, and rounding.

use super::*;

#[test]
fn the_default_setting_is_no_count_in() {
    let s = RecordCountIn::default();
    assert_eq!((s.bars, s.on_record), (0, false));
    let p = plan_record_count_in(&track(120.0, 4, 4, 44_100), &s, 5_000).unwrap();
    assert_eq!(p, RecordPlan { pre_roll_frames: 0, record_from: 5_000, clicks: vec![] });
}

#[test]
fn one_bar_of_four_four_at_120_is_four_clicks_and_the_pre_roll_is_one_bar() {
    let p = plan_record_count_in(&track(120.0, 4, 4, 44_100), &on(1), 0).unwrap();
    assert_eq!(p.pre_roll_frames, 88_200);
    assert_eq!(p.record_from, 88_200);
    assert_eq!(frames(&p), [0, 22_050, 44_100, 66_150]);
    assert_eq!(accents(&p), [true, false, false, false]);
    assert_eq!(p.clicks.iter().map(|c| c.beat).collect::<Vec<_>>(), [0, 1, 2, 3]);
}

#[test]
fn two_bars_accent_the_first_beat_of_each_bar() {
    let p = plan_record_count_in(&track(120.0, 4, 4, 44_100), &on(2), 0).unwrap();
    assert_eq!(p.pre_roll_frames, 176_400);
    assert_eq!(p.clicks.len(), 8);
    assert_eq!(accents(&p), [true, false, false, false, true, false, false, false]);
    assert_eq!(p.clicks[7].frame, 154_350);
}

#[test]
fn the_start_moves_the_recording_and_the_clicks_but_not_the_pre_roll() {
    let t = track(120.0, 4, 4, 44_100);
    let p = plan_record_count_in(&t, &on(1), 1_000).unwrap();
    assert_eq!(p.pre_roll_frames, 88_200);
    assert_eq!(p.record_from, 89_200);
    assert_eq!(frames(&p), [1_000, 23_050, 45_100, 67_150]);
    assert_eq!(p.clicks[0].beat, 0);
    assert!(p.clicks[0].accent);
}

#[test]
fn three_four_at_90_and_six_eight_at_120_follow_their_meters() {
    let p = plan_record_count_in(&track(90.0, 3, 4, 48_000), &on(1), 0).unwrap();
    assert_eq!(p.pre_roll_frames, 96_000);
    assert_eq!(frames(&p), [0, 32_000, 64_000]);
    assert_eq!(accents(&p), [true, false, false]);
    let p = plan_record_count_in(&track(120.0, 6, 8, 48_000), &on(1), 0).unwrap();
    assert_eq!(p.pre_roll_frames, 72_000);
    assert_eq!(frames(&p), [0, 12_000, 24_000, 36_000, 48_000, 60_000]);
    assert_eq!(accents(&p), [true, false, false, false, false, false]);
    let p = plan_record_count_in(&track(100.0, 5, 4, 44_100), &on(1), 0).unwrap();
    assert_eq!(p.pre_roll_frames, 132_300);
    assert_eq!(frames(&p), [0, 26_460, 52_920, 79_380, 105_840]);
}

#[test]
fn fractional_beats_use_the_click_tracks_rounding() {
    let t = track(93.0, 4, 4, 44_100);
    let p = plan_record_count_in(&t, &on(1), 0).unwrap();
    assert_eq!(p.pre_roll_frames, 113_806);
    assert_eq!(frames(&p), [0, 28_452, 56_903, 85_355]);
    assert_eq!(plan_record_count_in(&t, &on(2), 0).unwrap().pre_roll_frames, 227_613);
    assert_eq!(plan_record_count_in(&t, &on(3), 0).unwrap().pre_roll_frames, 341_419);
    let p = plan_record_count_in(&t, &on(3), 0).unwrap();
    assert_eq!(p.clicks.len(), 12);
    assert_eq!(p.clicks[11].frame, 312_968);
}

#[test]
fn the_plan_matches_the_click_tracks_own_clicks() {
    for (bpm, n, d, rate, bars, start) in [(93.0, 4, 4, 44_100, 2, 777), (90.0, 3, 4, 48_000, 3, 0), (120.0, 6, 8, 48_000, 1, 123_456)] {
        let t = track(bpm, n, d, rate);
        let p = plan_record_count_in(&t, &on(bars), start).unwrap();
        let want: Vec<Click> = t.clicks(0, t.bars_frames(bars)).into_iter().map(|c| Click { frame: c.frame + start, ..c }).collect();
        assert_eq!(p.clicks, want);
        assert_eq!(p.pre_roll_frames, t.bars_frames(bars));
        assert_eq!(p.record_from, start + t.bars_frames(bars));
    }
}

#[test]
fn every_click_sits_between_the_start_and_the_recording() {
    let p = plan_record_count_in(&track(93.0, 4, 4, 44_100), &on(3), 40_000).unwrap();
    assert!(p.clicks.iter().all(|c| c.frame >= 40_000 && c.frame < p.record_from));
    assert_eq!(p.record_from, 40_000 + p.pre_roll_frames);
}

#[test]
fn the_flag_off_or_zero_bars_means_no_count_in() {
    let t = track(120.0, 4, 4, 44_100);
    let off = RecordCountIn { bars: 2, on_record: false };
    let p = plan_record_count_in(&t, &off, 9_000).unwrap();
    assert_eq!(p, RecordPlan { pre_roll_frames: 0, record_from: 9_000, clicks: vec![] });
    assert_eq!(pre_roll_frames(&t, &off), Ok(0));
    let zero = RecordCountIn { bars: 0, on_record: true };
    let p = plan_record_count_in(&t, &zero, 9_000).unwrap();
    assert_eq!(p, RecordPlan { pre_roll_frames: 0, record_from: 9_000, clicks: vec![] });
    assert_eq!(pre_roll_frames(&t, &zero), Ok(0));
}

#[test]
fn pre_roll_frames_is_the_bars_in_frames() {
    let t = track(120.0, 4, 4, 44_100);
    assert_eq!(pre_roll_frames(&t, &on(1)), Ok(88_200));
    assert_eq!(pre_roll_frames(&t, &on(2)), Ok(176_400));
    assert_eq!(pre_roll_frames(&t, &on(16)), Ok(1_411_200));
}

#[test]
fn a_valid_plan_is_the_same_each_time() {
    let t = track(93.0, 4, 4, 44_100);
    assert_eq!(plan_record_count_in(&t, &on(2), 321), plan_record_count_in(&t, &on(2), 321));
}
