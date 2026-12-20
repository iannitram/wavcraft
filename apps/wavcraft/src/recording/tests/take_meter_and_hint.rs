//! Tests for silent-take permission hints and take meter peak/clip latching.

use std::time::{Duration, Instant};

use wavcraft_core::record::RecFormat;

use super::{Active, Recording, Source};

#[test]
fn a_silent_take_raises_the_hint_once() {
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
