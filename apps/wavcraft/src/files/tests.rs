//! Tests for the Files panel view model: sorting, filtering, and header cycling.

pub(super) use super::*;

mod expand;

/// Build a test file row with default metadata.
pub(super) fn row(doc: usize, name: &str, frames: u64, rate: u32, channels: usize, path: &str) -> Row {
    Row {
        doc,
        name: name.into(),
        unsaved: false,
        frames,
        rate,
        channels,
        bits: "16".into(),
        format: "Wav".into(),
        path: path.into(),
        title: String::new(),
        size: 0,
        imported: false,
        mask: u64::MAX,
    }
}

/// Three fixture rows with distinct names, durations, sample rates, and channels.
pub(super) fn three() -> Vec<Row> {
    vec![
        row(0, "b.wav", 48_000, 48_000, 2, "/x/b.wav"),
        row(1, "A.wav", 44_100 * 3, 44_100, 1, "/y/A.wav"),
        row(2, "c.wav", 96_000, 48_000, 2, "/x/c.wav"),
    ]
}

/// Return the arranged document indices for `rows` under `v`.
pub(super) fn docs(v: &View, rows: &[Row]) -> Vec<usize> {
    v.arrange(rows).iter().map(|r| r.doc).collect()
}

#[test]
fn no_sort_keeps_the_order_opened() {
    assert_eq!(docs(&View::default(), &three()), [0, 1, 2]);
}

#[test]
fn sorts_by_name_ignoring_case_and_reverses() {
    let mut v = View { sort: Some((Col::Name, true)), ..View::default() };
    assert_eq!(docs(&v, &three()), [1, 0, 2]);
    v.sort = Some((Col::Name, false));
    assert_eq!(docs(&v, &three()), [2, 0, 1]);
}

#[test]
fn duration_compares_time_not_frames() {
    // 44.1k*3 frames is 3 s; 96000 at 48k is 2 s; 48000 at 48k is 1 s.
    let v = View { sort: Some((Col::Duration, true)), ..View::default() };
    assert_eq!(docs(&v, &three()), [0, 2, 1]);
}

#[test]
fn ties_keep_the_order_opened() {
    let v = View { sort: Some((Col::Channels, false)), ..View::default() };
    assert_eq!(docs(&v, &three()), [0, 2, 1]);
}

#[test]
fn bits_sort_by_number_not_text() {
    let mut rows = three();
    rows[0].bits = "24".into();
    rows[1].bits = "8".into();
    rows[2].bits = "32f".into();
    let v = View { sort: Some((Col::Bits, true)), ..View::default() };
    assert_eq!(docs(&v, &rows), [1, 0, 2]);
}

#[test]
fn the_filter_matches_name_path_or_format_in_any_case() {
    let mut v = View { filter: "A.W".into(), ..View::default() };
    assert_eq!(docs(&v, &three()), [1]);
    v.filter = "/x/".into();
    assert_eq!(docs(&v, &three()), [0, 2]);
    v.filter = "  WAV ".into();
    assert_eq!(docs(&v, &three()), [0, 1, 2]);
    v.filter = "nothing".into();
    assert!(docs(&v, &three()).is_empty());
}

#[test]
fn header_clicks_cycle_ascending_descending_none() {
    let mut v = View::default();
    v.click_header(Col::Rate);
    assert_eq!(v.sort, Some((Col::Rate, true)));
    v.click_header(Col::Rate);
    assert_eq!(v.sort, Some((Col::Rate, false)));
    v.click_header(Col::Rate);
    assert_eq!(v.sort, None);
    v.click_header(Col::Rate);
    v.click_header(Col::Name);
    assert_eq!(v.sort_text(), "name:asc");
}

#[test]
fn column_names_parse() {
    assert_eq!(Col::parse("Duration"), Some(Col::Duration));
    assert_eq!(Col::parse("nope"), None);
    assert!(Col::ALL.iter().all(|c| Col::parse(c.key()) == Some(*c)));
}
