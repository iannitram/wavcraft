use wavcraft_core::loudness::Loudness;
use wavcraft_core::match_loudness::{MATCH_TO, MatchTo};

use super::model::{EMPTY, MatchUi, match_to_choices, match_to_name, result_rows};

fn loud(integrated_lufs: f64, range_lu: f64, true_peak_dbtp: f64) -> Loudness {
    Loudness { frames: 48000, integrated_lufs, range_lu, true_peak_dbtp, ..EMPTY }
}

#[test]
fn g3_result_rows_show_before_and_after() {
    let before = loud(-23.0, 6.0, -5.0);
    let after = loud(-16.0, 6.0, -1.0);
    let rows = result_rows(&before, &after);
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].label, "Integrated loudness");
    assert_eq!(rows[0].before, "-23.0 LUFS");
    assert_eq!(rows[0].after, "-16.0 LUFS");
    assert_eq!(rows[1].before, "6.0 LU");
    assert_eq!(rows[1].after, "6.0 LU");
    assert_eq!(rows[2].before, "-5.0 dBTP");
    assert_eq!(rows[2].after, "-1.0 dBTP");
}

#[test]
fn g3_result_rows_show_na_for_silence() {
    let after = loud(-16.0, 6.0, -1.0);
    let rows = result_rows(&EMPTY, &after);
    assert_eq!(rows[0].before, "n/a");
    assert_eq!(rows[2].before, "n/a");
    assert_eq!(rows[0].after, "-16.0 LUFS");
}

#[test]
fn g3_panel_offers_three_match_to_choices() {
    assert_eq!(match_to_choices(), vec!["ITU-R BS.1770-3 Loudness", "EBU R128 Loudness", "True Peak Amplitude"]);
    assert_eq!(MatchUi::new().target.match_to, MatchTo::Bs1770);
    assert_eq!(MATCH_TO[0].1, MatchTo::Bs1770);
    // The combo's shown text is each choice's own name, so it changes with the choice (a fixed label would fail here).
    for (name, m) in MATCH_TO.iter() {
        assert_eq!(match_to_name(*m), *name);
    }
}
