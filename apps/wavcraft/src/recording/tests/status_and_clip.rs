//! Tests for take clock formatting, status readout, lost input handling, and clip thresholds.

use std::time::{Duration, Instant};

use wavcraft_core::record::RecFormat;
use wavcraft_core::take_readout::TakeStats;

use super::{Active, Recording, Source, clock, sample_clips, status_numbers};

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
