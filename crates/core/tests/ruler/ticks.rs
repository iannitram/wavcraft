//! Exact tick placement, major/minor hierarchy, and rounding-edge tests for `ruler_ticks`.

use wavcraft_core::ruler::RulerFormat::{Decimal, MinSec};

use super::{flags, labels, majors, ruler, strs, times};

#[test]
fn decimal_ruler_one_second_steps() {
    // 8 s over 1024 px with 128 px per label: the minimum step is exactly 1 s.
    let r = ruler(0.0, 8.0, 1024.0, 128.0, Decimal);
    assert_eq!(r.step, 1.0);
    assert_eq!(times(&r), vec![0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]);
    assert_eq!(majors(&r), flags("TFTFTFTFT"));
    assert_eq!(labels(&r), strs(&["0s", "1s", "2s", "3s", "4s", "5s", "6s", "7s", "8s"]));
}

#[test]
fn decimal_ruler_a_hair_more_spacing_doubles_the_step() {
    let r = ruler(0.0, 8.0, 1024.0, 129.0, Decimal);
    assert_eq!(r.step, 2.0);
    assert_eq!(times(&r), vec![0.0, 2.0, 4.0, 6.0, 8.0]);
    // The next coarser step is 5 s, so only 0 is on it.
    assert_eq!(majors(&r), flags("TFFFF"));
    assert_eq!(labels(&r), strs(&["0s", "2s", "4s", "6s", "8s"]));
}

#[test]
fn decimal_ruler_starts_on_the_first_tick_inside_the_range() {
    let r = ruler(3.0, 11.0, 1024.0, 128.0, Decimal);
    assert_eq!(times(&r), vec![3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0]);
    assert_eq!(majors(&r), flags("FTFTFTFTF"));
    assert_eq!(labels(&r), strs(&["3s", "4s", "5s", "6s", "7s", "8s", "9s", "10s", "11s"]));
    // Half-way between two ticks at each end: the first tick after the start, the last before the end.
    let r = ruler(3.5, 11.5, 1024.0, 128.0, Decimal);
    assert_eq!(times(&r), vec![4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0]);
    assert_eq!(majors(&r), flags("TFTFTFTF"));
}

#[test]
fn decimal_ruler_tenths_and_hundredths() {
    let r = ruler(0.0, 1.0, 1024.0, 128.0, Decimal);
    assert_eq!(r.step, 0.2);
    assert_eq!(times(&r), vec![0.0, 0.2, 0.4, 0.6, 0.8, 1.0]);
    assert_eq!(majors(&r), flags("TFFFFT"));
    assert_eq!(labels(&r), strs(&["0.0s", "0.2s", "0.4s", "0.6s", "0.8s", "1.0s"]));
    let r = ruler(0.0, 0.125, 1024.0, 128.0, Decimal);
    assert_eq!(r.step, 0.02);
    assert_eq!(times(&r), vec![0.0, 0.02, 0.04, 0.06, 0.08, 0.1, 0.12]);
    assert_eq!(majors(&r), flags("TFFFFTF"));
    assert_eq!(labels(&r), strs(&["0.00s", "0.02s", "0.04s", "0.06s", "0.08s", "0.10s", "0.12s"]));
}

#[test]
fn decimal_ruler_keeps_a_tick_that_sits_a_rounding_error_inside_the_range() {
    // 16.1 s * 1000 / 100 ms is 161.00000000000003: the tick at 16.1 must still be the first.
    let r = ruler(16.1, 16.5, 1024.0, 200.0, Decimal);
    assert_eq!(r.step, 0.1);
    assert_eq!(times(&r), vec![16.1, 16.2, 16.3, 16.4, 16.5]);
    assert_eq!(majors(&r), flags("FTFTF"));
    assert_eq!(labels(&r), strs(&["16.1s", "16.2s", "16.3s", "16.4s", "16.5s"]));
    // 32.3 s * 1000 / 100 ms is 322.99999999999994: the tick at 32.3 must still be the last.
    let r = ruler(32.0, 32.3, 1024.0, 200.0, Decimal);
    assert_eq!(times(&r), vec![32.0, 32.1, 32.2, 32.3]);
    assert_eq!(majors(&r), flags("TFTF"));
    assert_eq!(labels(&r), strs(&["32.0s", "32.1s", "32.2s", "32.3s"]));
}

#[test]
fn a_range_with_one_tick_has_that_tick() {
    // 0.5 s to 1.5 s with a 1 s minimum step: only 1 s is inside.
    let r = ruler(0.5, 1.5, 1024.0, 1024.0, Decimal);
    assert_eq!(r.step, 1.0);
    assert_eq!(times(&r), vec![1.0]);
    assert_eq!(majors(&r), flags("F"));
    assert_eq!(labels(&r), strs(&["1s"]));
}

#[test]
fn a_range_between_two_ticks_has_no_ticks() {
    let r = ruler(0.25, 0.75, 128.0, 256.0, Decimal);
    assert_eq!(r.step, 1.0);
    assert!(r.ticks.is_empty());
}

#[test]
fn minsec_ruler_fifteen_second_steps() {
    let r = ruler(0.0, 120.0, 1024.0, 128.0, MinSec);
    assert_eq!(r.step, 15.0);
    assert_eq!(times(&r), vec![0.0, 15.0, 30.0, 45.0, 60.0, 75.0, 90.0, 105.0, 120.0]);
    assert_eq!(majors(&r), flags("TFTFTFTFT"));
    assert_eq!(labels(&r), strs(&["0:00", "0:15", "0:30", "0:45", "1:00", "1:15", "1:30", "1:45", "2:00"]));
}

#[test]
fn minsec_ruler_fifteen_minute_steps_cross_the_hour() {
    let r = ruler(0.0, 7200.0, 1024.0, 128.0, MinSec);
    assert_eq!(r.step, 900.0);
    assert_eq!(times(&r), vec![0.0, 900.0, 1800.0, 2700.0, 3600.0, 4500.0, 5400.0, 6300.0, 7200.0]);
    assert_eq!(majors(&r), flags("TFTFTFTFT"));
    assert_eq!(labels(&r), strs(&["0:00", "15:00", "30:00", "45:00", "1:00:00", "1:15:00", "1:30:00", "1:45:00", "2:00:00"]));
}

#[test]
fn minsec_ruler_shows_milliseconds_below_a_one_second_step() {
    let r = ruler(0.0, 0.5, 1024.0, 128.0, MinSec);
    assert_eq!(r.step, 0.1);
    assert_eq!(times(&r), vec![0.0, 0.1, 0.2, 0.3, 0.4, 0.5]);
    assert_eq!(majors(&r), flags("TFTFTF"));
    assert_eq!(labels(&r), strs(&["0:00.000", "0:00.100", "0:00.200", "0:00.300", "0:00.400", "0:00.500"]));
}

#[test]
fn minsec_ruler_between_ticks_off_the_second() {
    let r = ruler(5.5, 6.5, 500.0, 60.0, MinSec);
    assert_eq!(r.step, 0.2);
    assert_eq!(times(&r), vec![5.6, 5.8, 6.0, 6.2, 6.4]);
    assert_eq!(majors(&r), flags("FFTFF"));
    assert_eq!(labels(&r), strs(&["0:05.600", "0:05.800", "0:06.000", "0:06.200", "0:06.400"]));
}
