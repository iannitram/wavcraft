//! Unit tests for Amplify gain conversion and channel linking.

use super::*;

#[test]
fn db_to_linear_at_zero_and_bounds() {
    assert!((db_to_linear(0.0) - 1.0).abs() < 1e-12);
    assert!((db_to_linear(20.0) - 10.0).abs() < 1e-12);
    assert!((db_to_linear(MAX_GAIN_DB) - 100.0).abs() < 1e-10);
    assert!((db_to_linear(-20.0) - 0.1).abs() < 1e-12);
    assert!((db_to_linear(-40.0) - 0.01).abs() < 1e-12);
    assert!((db_to_linear(MIN_GAIN_DB) - 0.0001).abs() < 1e-15);
}

#[test]
fn db_to_linear_matches_formula_within_thousandth_db() {
    for (db, expected) in [(-6.0, 0.5011872336272722), (6.0, 1.9952623149688795), (-12.0, 0.251188643150958), (12.0, 3.9810717055349722)] {
        let got = db_to_linear(db);
        assert!((got - expected).abs() < 1e-12, "db={db}: got {got}, expected {expected}");
        let round_trip_db = 20.0 * got.log10();
        assert!((round_trip_db - db).abs() <= 0.001, "db={db}: round_trip_db={round_trip_db}");
    }
}

#[test]
fn gains_linked_apply_shared_db_to_every_channel() {
    let g = amplify_gains(6.0, 0.0, true, &[0, 1]);
    assert_eq!(g.len(), 2);
    assert!((g[0] - 1.9952623149688795).abs() < 1e-12);
    assert!((g[1] - 1.9952623149688795).abs() < 1e-12);

    let g_right = amplify_gains(0.0, -20.0, true, &[0, 1]);
    assert_eq!(g_right.len(), 2);
    assert!((g_right[0] - 0.1).abs() < 1e-12);
    assert!((g_right[1] - 0.1).abs() < 1e-12);

    let g_both_nonzero = amplify_gains(-20.0, 20.0, true, &[0, 1]);
    assert_eq!(g_both_nonzero.len(), 2);
    assert!((g_both_nonzero[0] - 0.1).abs() < 1e-12);
    assert!((g_both_nonzero[1] - 0.1).abs() < 1e-12);

    let g_single = amplify_gains(20.0, 0.0, true, &[1]);
    assert_eq!(g_single.len(), 1);
    assert!((g_single[0] - 10.0).abs() < 1e-12);
}

#[test]
fn gains_unlinked_use_left_for_channel_zero_and_right_for_others() {
    let g = amplify_gains(-20.0, 20.0, false, &[0, 1]);
    assert_eq!(g.len(), 2);
    assert!((g[0] - 0.1).abs() < 1e-12);
    assert!((g[1] - 10.0).abs() < 1e-12);

    let g_left_only = amplify_gains(-20.0, 20.0, false, &[0]);
    assert_eq!(g_left_only.len(), 1);
    assert!((g_left_only[0] - 0.1).abs() < 1e-12);

    let g_right_only = amplify_gains(-20.0, 20.0, false, &[1]);
    assert_eq!(g_right_only.len(), 1);
    assert!((g_right_only[0] - 10.0).abs() < 1e-12);
}

#[test]
fn gains_for_empty_channel_list() {
    assert!(amplify_gains(6.0, -6.0, true, &[]).is_empty());
    assert!(amplify_gains(6.0, -6.0, false, &[]).is_empty());
}
