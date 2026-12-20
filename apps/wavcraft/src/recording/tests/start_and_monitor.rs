//! Tests for recordings folder resolution, start argument parsing, monitoring, and macOS hints.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use wavcraft_core::doc::rec_edit::{RecMode, RecTarget};
use wavcraft_core::record::{MonitorRing, RecFormat};

use super::{NullSink, Recording, StartOpts, mic_blocked_hint, open_error_text, parse_start_args, record_dir_from};

#[test]
fn the_recordings_folder_is_env_then_preference_then_default() {
    assert_eq!(record_dir_from(Some("/e".into()), Some(Path::new("/p")), Some("/d".into())), Ok(PathBuf::from("/e")));
    assert_eq!(record_dir_from(None, Some(Path::new("/p")), Some("/d".into())), Ok(PathBuf::from("/p")));
    assert_eq!(record_dir_from(None, None, Some("/d".into())), Ok(PathBuf::from("/d")));
    assert!(record_dir_from(None, None, None).is_err());
}

#[test]
fn a_timed_start_reports_how_late_it_was() {
    let mut r = Recording::default();
    assert!(r.state_fields().contains("rec_late_ms=-1"));
    r.arm(RecFormat::default(), std::time::Duration::ZERO, Some(3)).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    let (_, max) = r.due().expect("due");
    assert_eq!(max, Some(3));
    let (late, busy) = r.last_timed.unwrap();
    assert!(late >= 15 && !busy, "{late} {busy}");
    assert!(r.state_fields().contains("rec_start_busy=0"));
    assert!(r.due().is_none(), "a due take is handed out once");
}

#[test]
fn the_first_take_follows_the_mic_and_later_takes_keep_the_last_format() {
    let mut r = Recording::default();
    assert_eq!(r.start_format(Some(2)), RecFormat { rate: 48_000, channels: 2, bits: 24, inputs: 0 });
    assert_eq!(r.start_format(None).channels, 1, "no device: mono");
    r.last_fmt = Some(RecFormat { rate: 44_100, channels: 1, bits: 16, inputs: 0 });
    assert_eq!(r.start_format(Some(2)), RecFormat { rate: 44_100, channels: 1, bits: 16, inputs: 0 }, "a later take keeps the last format");
}

#[test]
fn start_arguments_split_the_timer_from_the_format() {
    let (f, o) = parse_start_args("", 1000).unwrap();
    assert_eq!((f, o), (RecFormat::default(), StartOpts::default()));
    let (f, o) = parse_start_args("ch=2 max=2 bits=16", 1000).unwrap();
    assert_eq!((f.channels, f.bits, o), (2, 16, StartOpts { max_secs: Some(2), ..StartOpts::default() }));
    assert_eq!(parse_start_args("in=5", 1000).unwrap().1.delay_secs, Some(5));
    assert_eq!(parse_start_args("at=1030", 1000).unwrap().1.delay_secs, Some(30));
    assert_eq!(parse_start_args("at=900", 1000).unwrap().1.delay_secs, Some(0), "a start time already past means now");
    assert!(parse_start_args("max=0", 0).is_err());
    assert!(parse_start_args("max=x", 0).is_err());
    assert!(parse_start_args("rate=5", 0).is_err());
}

#[test]
fn start_arguments_take_the_record_into_file_options() {
    let o = parse_start_args("mode=insert channel=L", 0).unwrap().1;
    assert_eq!((o.mode, o.target), (Some(RecMode::Insert), Some(RecTarget::Left)));
    let o = parse_start_args("mode=punch preroll=500 channel=both bits=16", 0).unwrap();
    assert_eq!((o.1.mode, o.1.target, o.1.preroll_ms, o.0.bits), (Some(RecMode::Punch), Some(RecTarget::Both), Some(500), 16));
    assert!(parse_start_args("mode=splice", 0).is_err());
    assert!(parse_start_args("mode=insert channel=C", 0).is_err());
    assert!(parse_start_args("channel=L", 0).is_err(), "a channel without a mode means nothing");
    assert!(parse_start_args("mode=insert max=2", 0).is_err());
    assert!(parse_start_args("mode=replace in=3", 0).is_err());
}

#[test]
fn start_arguments_take_monitor_on_or_off() {
    assert_eq!(parse_start_args("mode=punch monitor=1", 0).unwrap().1.monitor, Some(true));
    assert_eq!(parse_start_args("monitor=0 rate=44100", 0).unwrap().1.monitor, Some(false));
    assert_eq!(parse_start_args("", 0).unwrap().1.monitor, None);
    assert!(parse_start_args("monitor=maybe", 0).is_err());
}

#[test]
fn the_null_sink_drains_the_monitor_queue_and_stops() {
    let ring = MonitorRing::new(4800, 1);
    let sink = NullSink::spawn(ring.clone());
    ring.push(&[0.5; 1000]);
    let t = Instant::now();
    while ring.played_frames() < 1000 && t.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(ring.played_frames(), 1000);
    assert_eq!((ring.overflow_frames(), ring.underrun_frames()), (0, 0));
    drop(sink);
}

#[test]
fn a_silent_start_on_macos_explains_the_permission() {
    let hint = mic_blocked_hint("macos", 96000, 48000, 0.0).expect("a hint");
    assert!(hint.contains("Privacy & Security"), "{hint}");
    assert!(mic_blocked_hint("macos", 96000, 48000, 0.001).is_none());
    assert!(mic_blocked_hint("linux", 96000, 48000, 0.0).is_none());
    assert!(mic_blocked_hint("macos", 4800, 48000, 0.0).is_none());
    assert!(mic_blocked_hint("macos", 96000, 0, 0.0).is_none());
}

#[test]
fn an_input_open_error_on_macos_names_the_permission() {
    let text = open_error_text("macos", "no audio input device");
    assert!(text.contains("Privacy & Security"), "{text}");
    assert_eq!(open_error_text("linux", "no audio input device"), "no audio input device");
}
