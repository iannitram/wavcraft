use soundcraft_model::BitDepthSetting;

use super::super::{MtError, Multitrack};
use super::{MarkerRow, markers_csv, parse_markers_csv};

fn session() -> Multitrack {
    Multitrack::new("s", 48_000, BitDepthSetting::Int24).unwrap_or_else(|e| panic!("{e}"))
}

fn row(name: &str, start_s: f64, end_s: Option<f64>) -> MarkerRow {
    MarkerRow { name: name.to_string(), start_s, end_s }
}

fn names(mt: &Multitrack) -> Vec<String> {
    mt.marker_rows().into_iter().map(|r| r.name).collect()
}

fn fail(text: &str) -> Result<Vec<MarkerRow>, MtError> {
    parse_markers_csv(text)
}

fn msg(text: &str) -> String {
    fail(text).err().map(|e| e.0).unwrap_or_default()
}

#[test]
fn csv_quotes_commas_quotes_and_newlines_in_a_name() {
    let rows = [row("a,b \"c\"\nd", 1.5, None)];
    assert_eq!(markers_csv(&rows), "name,start_s,end_s\r\n\"a,b \"\"c\"\"\nd\",1.5,\r\n");
}

#[test]
fn point_marker_has_an_empty_end() {
    let rows = [row("A", 2.0, None), row("B", 1.0, Some(3.25))];
    assert_eq!(markers_csv(&rows), "name,start_s,end_s\r\nA,2,\r\nB,1,3.25\r\n");
}

#[test]
fn csv_round_trips_through_parse() {
    let rows = vec![row("Intro, \"v1\"", 0.5, None), row("Line\nbreak", 1.0, Some(2.5)), row("Verse", 2.0, Some(4.5))];
    assert_eq!(parse_markers_csv(&markers_csv(&rows)), Ok(rows));
}

#[test]
fn bad_number_names_its_line() {
    assert_eq!(msg("name,start_s,end_s\r\nA,1,\r\nB,x,\r\n"), "line 3: start_s is not a number of seconds, 0 or more");
}

#[test]
fn line_numbers_count_newlines_inside_quotes() {
    assert_eq!(msg("name,start_s,end_s\n\"a\nb\",1,\nC,-1,\n"), "line 4: start_s is not a number of seconds, 0 or more");
}

#[test]
fn empty_list_is_only_the_header() {
    assert_eq!(markers_csv(&[]), "name,start_s,end_s\r\n");
    assert_eq!(parse_markers_csv("name,start_s,end_s\r\n"), Ok(Vec::new()));
    assert!(session().marker_rows().is_empty());
}

#[test]
fn parse_accepts_lf_blank_lines_and_a_missing_final_newline() {
    assert_eq!(parse_markers_csv("name,start_s,end_s\n\nA,1,2"), Ok(vec![row("A", 1.0, Some(2.0))]));
}

#[test]
fn parse_refuses_a_bad_header_short_row_and_backwards_range() {
    assert_eq!(msg("x,y,z\n"), "line 1: expected the header name,start_s,end_s");
    assert_eq!(msg(""), "the text has no header line");
    assert_eq!(msg("name,start_s,end_s\nA,1\n"), "line 2: expected 3 fields, found 2");
    assert_eq!(msg("name,start_s,end_s\nA,5,2\n"), "line 2: a range ends after it starts");
    assert_eq!(msg("name,start_s,end_s\n,1,\n"), "line 2: the name is empty");
    assert_eq!(msg("name,start_s,end_s\nA,1,z\n"), "line 2: end_s is not a number of seconds, 0 or more");
}

#[test]
fn an_unclosed_quote_is_reported_at_its_line() {
    assert_eq!(msg("name,start_s,end_s\n\"abc,1,\n"), "line 2: a quoted name is never closed");
}

#[test]
fn marker_rows_are_in_time_order_with_point_and_range() {
    let mut mt = session();
    mt.add_marker(Some("Verse"), 2.0, Some(4.5)).unwrap_or_else(|e| panic!("{e}"));
    mt.add_marker(Some("Intro"), 0.5, None).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(mt.marker_rows(), vec![row("Intro", 0.5, None), row("Verse", 2.0, Some(4.5))]);
}

#[test]
fn import_adds_in_order() {
    let mut mt = session();
    let rows = [row("First", 1.0, None), row("Second", 1.0, None)];
    assert_eq!(mt.import_markers(&rows), Ok(2));
    assert_eq!(names(&mt), vec!["First".to_string(), "Second".to_string()]);
}

#[test]
fn import_refuses_a_bad_row_and_adds_nothing() {
    let mut mt = session();
    let rows = [row("Good", 1.0, None), row("Bad", -1.0, None)];
    assert_eq!(mt.import_markers(&rows), Err(MtError("row 2: start_s is not a number of seconds, 0 or more".to_string())));
    assert_eq!(mt.marker_count(), 0);
}

#[test]
fn import_then_export_round_trips() {
    let mut mt = session();
    let rows = vec![row("A", 1.0, None), row("B", 2.0, Some(3.0))];
    assert_eq!(mt.import_markers(&rows), Ok(2));
    assert_eq!(mt.marker_rows(), rows);
}
