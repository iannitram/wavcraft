use super::*;

fn row(doc: usize, name: &str, frames: u64, rate: u32, channels: usize, path: &str) -> Row {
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

fn three() -> Vec<Row> {
    vec![
        row(0, "b.wav", 48_000, 48_000, 2, "/x/b.wav"),
        row(1, "A.wav", 44_100 * 3, 44_100, 1, "/y/A.wav"),
        row(2, "c.wav", 96_000, 48_000, 2, "/x/c.wav"),
    ]
}

fn docs(v: &View, rows: &[Row]) -> Vec<usize> {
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

#[test]
fn the_filter_matches_the_title_too() {
    let mut rows = three();
    rows[2].title = "Rain on a roof".into();
    let v = View { filter: "rain".into(), ..View::default() };
    assert_eq!(docs(&v, &rows), [2]);
}

#[test]
fn title_and_size_sort_and_show() {
    let mut rows = three();
    rows[0].title = "zebra".into();
    rows[1].title = "Apple".into();
    rows[0].size = 5_000_000;
    rows[1].size = 12_000;
    rows[2].size = 900_000;
    let v = View { sort: Some((Col::Title, true)), ..View::default() };
    assert_eq!(docs(&v, &rows), [2, 1, 0], "an empty title sorts first");
    let v = View { sort: Some((Col::Size, false)), ..View::default() };
    assert_eq!(docs(&v, &rows), [0, 2, 1]);
    assert_eq!(rows[0].cell(Col::Size), "5.0 MB");
    assert_eq!(rows[2].cell(Col::Title), "");
    assert_eq!(rows[1].cell(Col::Channels), "1");
}

#[test]
fn columns_parse_in_the_order_given_without_repeats() {
    assert_eq!(parse_columns("name,duration").unwrap(), [Col::Name, Col::Duration]);
    assert_eq!(parse_columns(" Size  title , size").unwrap(), [Col::Size, Col::Title]);
    assert_eq!(parse_columns("default").unwrap(), Col::DEFAULT);
    assert_eq!(parse_columns("name all").unwrap().len(), Col::ALL.len());
    assert!(parse_columns("name,colour").unwrap_err().contains("colour"));
    assert!(parse_columns(" , ").is_err());
    assert_eq!(columns_text(&[Col::Title, Col::Name]), "title,name");
    assert_eq!(View::default().columns, Col::DEFAULT);
}

#[test]
fn reveal_commands_per_system() {
    assert_eq!(reveal_command("macos", "/a/b.wav"), Some(("open".into(), vec!["-R".into(), "/a/b.wav".into()])));
    assert_eq!(reveal_command("windows", "C:\\a\\b.wav"), Some(("explorer".into(), vec!["/select,C:\\a\\b.wav".into()])));
    assert_eq!(reveal_command("linux", "/a/b.wav"), Some(("xdg-open".into(), vec!["/a".into()])));
    assert_eq!(reveal_command("macos", ""), None);
}

#[test]
fn channel_labels() {
    assert_eq!(channel_label(1, 0), "Mono");
    assert_eq!((channel_label(2, 0), channel_label(2, 1)), ("Left".to_string(), "Right".to_string()));
    assert_eq!(channel_label(6, 5), "Ch 6");
}

#[test]
fn an_expanded_file_gets_a_line_per_channel_after_it() {
    let rows = three();
    let mut v = View::default();
    assert_eq!(v.lines(&rows).len(), 3);
    v.set_expanded(&rows[0], true).unwrap();
    let lines = v.lines(&rows);
    assert_eq!(lines.len(), 5);
    assert_eq!(lines[0], Line::File(&rows[0]));
    assert_eq!(lines[1], Line::Channel { row: &rows[0], ch: 0 });
    assert_eq!(lines[2], Line::Channel { row: &rows[0], ch: 1 });
    assert_eq!(lines[3], Line::File(&rows[1]));
    v.set_expanded(&rows[1], true).unwrap();
    assert_eq!(v.lines(&rows).len(), 6, "the mono file gets one line");
    v.set_expanded(&rows[0], false).unwrap();
    assert_eq!(v.lines(&rows).len(), 4);
}

#[test]
fn expanded_state_follows_the_file_through_a_sort_and_a_filter() {
    let rows = three();
    let mut v = View::default();
    v.set_expanded(&rows[2], true).unwrap();
    v.sort = Some((Col::Name, false));
    let lines = v.lines(&rows);
    assert_eq!(lines[0], Line::File(&rows[2]));
    assert_eq!(lines[1], Line::Channel { row: &rows[2], ch: 0 });
    v.filter = "b.wav".into();
    assert_eq!(v.lines(&rows).len(), 1, "a filtered-out file shows no channels");
}

#[test]
fn an_imported_file_cannot_be_expanded() {
    let mut rows = three();
    rows[0].imported = true;
    let mut v = View::default();
    assert!(v.set_expanded(&rows[0], true).is_err());
    assert_eq!(v.lines(&rows).len(), 3);
}

#[test]
fn active_channels_come_from_the_mask() {
    let mut r = row(0, "a.wav", 1, 48_000, 2, "/a.wav");
    assert!(r.channel_active(0) && r.channel_active(1));
    r.mask = 0b10;
    assert!(!r.channel_active(0) && r.channel_active(1));
}
