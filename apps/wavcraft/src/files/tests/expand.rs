//! Tests for Files panel titles, sizes, column parsing, reveal commands, channel labels, and row expansion.

use super::*;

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
