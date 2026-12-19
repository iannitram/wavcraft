use std::path::PathBuf;
use std::time::Duration;

use wavcraft_core::doc::edit::MixMode;

use super::{Dialog, parse};

#[test]
fn parses_the_control_line() {
    let r = parse("mode=overlap copied=100 existing=50,25 loops=2 invert=1 fade=5 file=/tmp/a b.wav").unwrap();
    assert_eq!(r.opts.mode, MixMode::Overlap);
    assert_eq!(r.opts.existing_pct, vec![50.0, 25.0]);
    assert_eq!(r.opts.loops, 2);
    assert!(r.opts.invert);
    assert_eq!(r.opts.crossfade, Duration::from_millis(5));
    assert_eq!(r.file, Some(PathBuf::from("/tmp/a b.wav")));
    assert_eq!(parse("mode=insert").unwrap().file, None);
}

#[test]
fn refuses_nonsense() {
    assert!(parse("mode=blend").is_err());
    assert!(parse("loops=0").is_err());
    assert!(parse("copied=-3").is_err());
    assert!(parse("speed=2").is_err());
    assert!(parse("file=").is_err());
}

#[test]
fn the_dialog_makes_a_request() {
    let mut d = Dialog::new();
    d.mode = MixMode::Modulate;
    d.loops = "3".into();
    let r = d.request().unwrap();
    assert_eq!((r.opts.mode, r.opts.loops, r.file), (MixMode::Modulate, 3, None));
    d.from_file = true;
    assert!(d.request().is_err(), "a file source needs a path");
    d.loops = "0".into();
    d.from_file = false;
    assert!(d.request().is_err());
}
