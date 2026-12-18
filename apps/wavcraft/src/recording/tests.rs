use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use wavcraft_core::doc::rec_edit::{RecMode, RecTarget};
use wavcraft_core::record::{MonitorRing, RecFormat};
use wavcraft_core::take_readout::TakeStats;

use super::monitor::NullSink;
use super::status::{clock, sample_clips, status_numbers};
use super::{StartOpts, mic_blocked_hint, open_error_text, parse_start_args, record_dir_from};

#[test]
fn the_recordings_folder_is_env_then_preference_then_default() {
    assert_eq!(record_dir_from(Some("/e".into()), Some(Path::new("/p")), Some("/d".into())), Ok(PathBuf::from("/e")));
    assert_eq!(record_dir_from(None, Some(Path::new("/p")), Some("/d".into())), Ok(PathBuf::from("/p")));
    assert_eq!(record_dir_from(None, None, Some("/d".into())), Ok(PathBuf::from("/d")));
    assert!(record_dir_from(None, None, None).is_err());
}

#[test]
fn a_timed_start_reports_how_late_it_was() {
    let mut r = super::Recording::default();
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
    let mut r = super::Recording::default();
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

#[test]
fn a_silent_take_raises_the_hint_once() {
    use super::{Active, Recording, Source};
    use std::sync::Arc;
    use wavcraft_core::record::{FakeInput, FakeSpec, Recorder, Ring, create_take};

    let dir = std::env::temp_dir().join(format!("wavcraft-silent-take-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let fmt = RecFormat::default();
    let ring = Ring::new(96_000, fmt.channels);
    let recorder = Recorder::start(create_take(&dir, fmt, 0).unwrap(), ring.clone()).unwrap();
    // The fake input is only there to be the take's source; it writes into a spare queue that
    // nothing reads, so the take's own queue holds exactly the zeros fed below.
    let spec = FakeSpec::parse(Some("sine:440")).unwrap().unwrap();
    let spare = Ring::new(fmt.rate as usize, fmt.channels);
    let fake = FakeInput::spawn(spec, fmt, Arc::clone(&spare)).unwrap();
    let mut rec = Recording {
        active: Some(Active {
            monitor: None,
            recorder,
            source: Source::Fake(fake),
            ring: ring.clone(),
            lost: Arc::new(crate::rec_input::Lost::new()),
            dir: dir.clone(),
            device: "silent test input".to_string(),
            free: None,
            free_at: Instant::now(),
            peak: 0.0,
            clipped: false,
            top_peak: 0.0,
            hint_shown: false,
            max_frames: None,
            resumes: Vec::new(),
            logged_dropped: 0,
            warn_at: Instant::now(),
        }),
        ..Default::default()
    };
    assert_eq!(ring.push(&vec![0.0; 96_000]), 96_000);
    let t = Instant::now();
    while rec.active.as_ref().is_some_and(|a| a.recorder.status().frames < 96_000) && t.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(rec.refresh().is_none(), "a silent input is not an error");
    assert!(rec.take_hint("linux").is_none(), "the hint is for macOS only");
    let hint = rec.take_hint("macos").expect("the hint");
    assert!(hint.contains("Privacy & Security"), "{hint}");
    assert!(rec.take_hint("macos").is_none(), "the hint is given once per take");
    let _ = rec.stop();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_take_meter_follows_the_input_and_latches_clip() {
    use super::{Active, Recording, Source};
    use std::sync::Arc;
    use wavcraft_core::record::{FakeInput, FakeSpec, Recorder, Ring, create_take};

    assert!(Recording::default().meter().is_none(), "no take, no meter");
    let dir = std::env::temp_dir().join(format!("wavcraft-take-meter-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let fmt = RecFormat::default();
    // The take's ring is fed only by this test; the fake input is the take's source and writes
    // into a spare queue that nothing reads.
    let ring = Ring::new(96_000, fmt.channels);
    let recorder = Recorder::start(create_take(&dir, fmt, 0).unwrap(), ring.clone()).unwrap();
    let spec = FakeSpec::parse(Some("sine:440")).unwrap().unwrap();
    let spare = Ring::new(fmt.rate as usize, fmt.channels);
    let fake = FakeInput::spawn(spec, fmt, Arc::clone(&spare)).unwrap();
    let mut rec = Recording {
        active: Some(Active {
            monitor: None,
            recorder,
            source: Source::Fake(fake),
            ring: ring.clone(),
            lost: Arc::new(crate::rec_input::Lost::new()),
            dir: dir.clone(),
            device: "meter test input".to_string(),
            free: None,
            free_at: Instant::now(),
            peak: 0.0,
            clipped: false,
            top_peak: 0.0,
            hint_shown: false,
            max_frames: None,
            resumes: Vec::new(),
            logged_dropped: 0,
            warn_at: Instant::now(),
        }),
        ..Default::default()
    };
    assert_eq!(rec.meter(), Some((0.0, false)), "before any audio");
    assert_eq!(ring.push(&[0.5; 480]), 480);
    rec.refresh();
    assert_eq!(rec.meter(), Some((0.5, false)));
    assert_eq!(ring.push(&[1.0]), 1);
    rec.refresh();
    assert_eq!(rec.meter(), Some((1.0, true)), "full scale clips");
    for _ in 0..2 {
        rec.refresh();
    }
    assert!(rec.meter().is_some_and(|(_, clip)| clip), "the clip flag stays latched with no new audio");
    let _ = rec.stop();
    assert!(rec.meter().is_none(), "no take, no meter");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_clock_reads_minutes_then_hours() {
    assert_eq!(clock(0), "0:00");
    assert_eq!(clock(65), "1:05");
    assert_eq!(clock(3723), "1:02:03");
}

#[test]
fn the_status_numbers_come_from_the_take_readout() {
    let stats =
        TakeStats { frames: 3_120_000, rate: 48_000, channels: 1, bits: 24, file_bytes: 9_360_044, free_bytes: Some(86_400_000), dropped_frames: 0 };
    let n = status_numbers(&stats);
    let text = format!("{}{} · {} · {} left on disk", n.warn, n.elapsed, n.size, n.left);
    assert!(text.contains("1:05"), "{text}");
    assert!(text.contains("10:00 left on disk"), "{text}");
    assert!(text.contains("9.4 MB"), "{text}");
    assert!(!text.contains("DROPPED"), "{text}");

    let n = status_numbers(&TakeStats { dropped_frames: 480, ..stats });
    let text = format!("{}{} · {} · {} left on disk", n.warn, n.elapsed, n.size, n.left);
    assert!(text.contains("DROPPED 480 frames (10 ms)"), "{text}");

    let n = status_numbers(&TakeStats { free_bytes: None, ..stats });
    assert_eq!(n.left, "?");
}

#[test]
fn a_lost_input_stops_the_take_and_keeps_its_frames() {
    use super::{Active, Recording, Source};
    use crate::rec_input::Lost;
    use std::sync::Arc;
    use wavcraft_core::record::{FakeInput, FakeSpec, Recorder, Ring, create_take};

    let dir = std::env::temp_dir().join(format!("wavcraft-input-lost-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let fmt = RecFormat::default();
    let ring = Ring::new(fmt.rate as usize * 2, fmt.channels);
    let spec = FakeSpec::parse(Some("sine:440")).unwrap().unwrap();
    let recorder = Recorder::start(create_take(&dir, fmt, 0).unwrap(), ring.clone()).unwrap();
    let fake = FakeInput::spawn(spec, fmt, ring.clone()).unwrap();
    let lost = Arc::new(Lost::new());
    let mut rec = Recording {
        active: Some(Active {
            monitor: None,
            recorder,
            source: Source::Fake(fake),
            ring,
            lost: lost.clone(),
            dir: dir.clone(),
            device: "fake sine 440 Hz".to_string(),
            free: None,
            free_at: Instant::now(),
            peak: 0.0,
            clipped: false,
            top_peak: 0.0,
            hint_shown: false,
            max_frames: None,
            resumes: Vec::new(),
            logged_dropped: 0,
            warn_at: Instant::now(),
        }),
        ..Default::default()
    };
    let t = Instant::now();
    while rec.active.as_ref().is_some_and(|a| a.recorder.status().frames < 4_800) && t.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(rec.refresh().is_none(), "a working input keeps the take going");
    assert!(lost.set("input device unplugged").is_ok());
    assert_eq!(rec.refresh().as_deref(), Some("input device unplugged"));
    let take = rec.stop().expect("the take");
    assert!(take.error.is_none(), "{:?}", take.error);
    assert!(take.frames >= 4_800, "{} frames kept", take.frames);
    // The header is final: its data chunk holds exactly the frames the take kept.
    let file = std::fs::read(&take.path).unwrap();
    let at = file.windows(4).position(|w| w == b"data").expect("a data chunk") + 4;
    let data = u32::from_le_bytes(file[at..at + 4].try_into().unwrap());
    assert_eq!(u64::from(data), take.frames * u64::from(fmt.channels) * u64::from(fmt.bits / 8));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn b4_9_clip_threshold_agrees_across_levels_input_meter_recording_and_stats() {
    use wavcraft_core::input_meter::InputTap;
    use wavcraft_core::levels::Levels;
    use wavcraft_core::stats::{CLIP_LEVEL, ChannelScan};

    for (sample, want_clip) in [(0.9989_f32, false), (0.9995_f32, false), (0.99995_f32, true), (1.0_f32, true)] {
        // stats: two consecutive samples at `sample` form a clip run iff >= CLIP_LEVEL.
        let mut scan = ChannelScan::new(0, 48);
        scan.add(&[sample, sample, 0.0]);
        let stats_clipped = scan.finish().clipped_samples > 0;

        // levels: single peak update.
        let mut levels = Levels::new();
        levels.update([sample, 0.0], 0.02);
        let levels_clipped = levels.reading(0).clipped;

        // input_meter: feed sample.
        let tap = InputTap::default();
        tap.feed([sample].into_iter(), 1);
        let input_clipped = tap.stats().clips > 0;

        // recording: peak clip check.
        let rec_clipped = sample_clips(sample);

        assert_eq!(
            (stats_clipped, levels_clipped, input_clipped, rec_clipped),
            (want_clip, want_clip, want_clip, want_clip),
            "disagreement at sample={sample} (CLIP_LEVEL={CLIP_LEVEL})"
        );
    }
}
