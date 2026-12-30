//! Unit tests for fake input parsing, recorder draining, and multi-channel takes.

use std::fs::File;
use std::path::Path;
use std::time::{Duration, Instant};

use super::super::*;
use super::{header_of, scratch};

#[test]
fn the_fake_input_spec_takes_overflow_knobs() {
    assert_eq!(FakeSpec::parse(Some("sine:440")).unwrap(), Some(FakeSpec { tones: vec![440.0], ring_ms: None, stall_ms: 0 }));
    assert_eq!(
        FakeSpec::parse(Some("sine:220,ring=50,stall=1500")).unwrap(),
        Some(FakeSpec { tones: vec![220.0], ring_ms: Some(50), stall_ms: 1500 })
    );
    assert!(FakeSpec::parse(Some("sine:220,ring=0")).is_err());
    assert!(FakeSpec::parse(Some("sine:220,speed=1")).is_err());
    assert!(FakeSpec::parse(Some("saw:220")).is_err());
    assert_eq!(FakeSpec::parse(Some("")).unwrap(), None);
}

#[test]
fn the_recorder_drains_the_ring_and_finishes_the_header() {
    let dir = scratch("recorder");
    let fmt = RecFormat { rate: 48_000, channels: 1, bits: 16, inputs: 0 };
    let ring = Ring::new(48_000, 1);
    let rec = Recorder::start(create_take(&dir, fmt, 9).unwrap(), ring.clone()).unwrap();
    for _ in 0..10 {
        ring.push(&[0.5; 480]);
        std::thread::sleep(Duration::from_millis(3));
    }
    let take = rec.stop();
    assert_eq!((take.frames, take.dropped_frames, take.error.clone()), (4_800, 0, None));
    assert_eq!(header_of(&take.path), (1, 48_000, 16, 9_600, 44 + 9_600));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn dropping_the_recorder_still_finishes_the_take() {
    let dir = scratch("dropped");
    let ring = Ring::new(4_800, 1);
    let rec = Recorder::start(create_take(&dir, RecFormat::default(), 3).unwrap(), ring.clone()).unwrap();
    let path = rec.path().to_path_buf();
    ring.push(&[0.1; 1_000]);
    drop(rec);
    assert_eq!(header_of(&path).3, 3_000);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn fake_input_spec_parses() {
    assert_eq!(FakeSpec::parse(None), Ok(None));
    assert_eq!(FakeSpec::parse(Some("")), Ok(None));
    assert_eq!(FakeSpec::parse(Some("sine:440")), Ok(Some(FakeSpec { tones: vec![440.0], ring_ms: None, stall_ms: 0 })));
    assert!(FakeSpec::parse(Some("sine:abc")).is_err());
    assert!(FakeSpec::parse(Some("noise")).is_err());
    assert!(FakeSpec::parse(Some("sine:-5")).is_err());
}

/// The whole path without a device: fake sine -> ring -> writer thread -> file. The take
/// has about the wall-clock length and the sine's frequency, found by counting zero crossings.
#[test]
fn a_fake_sine_take_has_the_right_length_and_pitch() {
    let dir = scratch("fake");
    let fmt = RecFormat { rate: 48_000, channels: 1, bits: 24, inputs: 0 };
    // 10 s of ring leaves room for a writer stall on a busy CI runner; dropping is tested in an_overflow_is_counted_and_the_take_stays_readable.
    let ring = Ring::new(480_000, 1);
    let rec = Recorder::start(create_take(&dir, fmt, 7).unwrap(), ring.clone()).unwrap();
    let t0 = Instant::now();
    let fake = FakeInput::spawn(FakeSpec { tones: vec![440.0], ring_ms: None, stall_ms: 0 }, fmt, ring).unwrap();
    crate::mtrecord::wait_until("the take to hold at least 1 s of frames", Duration::from_secs(20), || rec.status().frames >= 48_000);
    fake.stop();
    let elapsed = t0.elapsed().as_secs_f64();
    let take = rec.stop();
    assert_eq!(take.error, None);
    assert_eq!(take.dropped_frames, 0);
    let seconds = take.frames as f64 / 48_000.0;
    assert!(seconds >= 1.0 && seconds <= elapsed + 0.05, "{seconds} s in {elapsed:.3} s");
    let (_, _, _, data, _) = header_of(&take.path);
    assert_eq!(u64::from(data), take.frames * 3);
    let bytes = std::fs::read(&take.path).unwrap();
    let samples: Vec<i32> = bytes[44..].as_chunks::<3>().0.iter().map(|s| i32::from_le_bytes([0, s[0], s[1], s[2]]) >> 8).collect();
    let crossings = samples.windows(2).filter(|p| p[0] <= 0 && p[1] > 0).count() as f64;
    let hz = crossings / seconds;
    assert!((hz - 440.0).abs() < 5.0, "{hz} Hz");
    let peak = samples.iter().map(|s| s.abs()).max().unwrap();
    assert!((3_900_000..4_300_000).contains(&peak), "peak {peak} is about half of full scale");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_fake_input_gives_each_input_its_own_tone() {
    let spec = FakeSpec::parse(Some("sine:440+660+880+1100")).unwrap().unwrap();
    assert_eq!(spec.tones, [440.0, 660.0, 880.0, 1100.0]);
    let all = RecFormat::parse_args("inputs=1,2,3,4").unwrap();
    assert_eq!(spec.tones_for(all).unwrap(), [440.0, 660.0, 880.0, 1100.0]);
    let some = RecFormat::parse_args("inputs=2,4").unwrap();
    assert_eq!(spec.tones_for(some).unwrap(), [660.0, 1100.0]);
    assert!(spec.tones_for(RecFormat::parse_args("inputs=5").unwrap()).is_err(), "the fake device has four inputs");
    let one = FakeSpec::parse(Some("sine:440")).unwrap().unwrap();
    assert_eq!(one.tones_for(all).unwrap(), [440.0; 4], "one tone plays on every input");
    assert!(FakeSpec::parse(Some("sine:440+")).is_err());
}

/// C034 + C022: a 4-channel take through the writer thread holds each channel's own tone,
/// and a copy of the file taken mid-take (what a kill leaves) is a readable 4-channel WAV.
#[test]
fn a_four_channel_take_keeps_every_tone_and_survives_a_kill() {
    let dir = scratch("four");
    let fmt = RecFormat::parse_args("rate=48000 bits=16 inputs=1,2,3,4").unwrap();
    // 10 s of ring leaves room for a writer stall on a busy CI runner; dropping is tested in an_overflow_is_counted_and_the_take_stays_readable.
    let ring = Ring::new(480_000, 4);
    let rec = Recorder::start(create_take(&dir, fmt, 8).unwrap(), ring.clone()).unwrap();
    let spec = FakeSpec::parse(Some("sine:400+800+1200+2400")).unwrap().unwrap();
    let fake = FakeInput::spawn(spec, fmt, ring).unwrap();
    // Wait until the on-disk header claims the frames the assertion below needs. The header is
    // rewritten every HEADER_INTERVAL, so seeing the count there means it was rewritten at least once.
    let data_claimed = |path: &Path| -> u32 {
        let mut h = [0u8; 44];
        match File::open(path).and_then(|mut f| std::io::Read::read_exact(&mut f, &mut h)) {
            Ok(()) => u32::from_le_bytes([h[40], h[41], h[42], h[43]]),
            Err(_) => 0,
        }
    };
    crate::mtrecord::wait_until("the take's header to claim 40000 frames", Duration::from_secs(20), || data_claimed(rec.path()) >= 4 * 2 * 40_000);
    let killed = dir.join("killed.wav");
    std::fs::copy(rec.path(), &killed).unwrap();
    let (ch, rate, bits, data, _) = header_of(&killed);
    assert_eq!((ch, rate, bits), (4, 48_000, 16));
    assert!(data >= 4 * 2 * 40_000 && u64::from(data) % fmt.block_align() == 0, "{data} data bytes, whole frames");
    fake.stop();
    let take = rec.stop();
    assert_eq!((take.error.clone(), take.dropped_frames), (None, 0));
    assert_eq!(header_of(&take.path).0, 4);
    let bytes = std::fs::read(&take.path).unwrap();
    let samples: Vec<i16> = bytes[44..].as_chunks::<2>().0.iter().map(|s| i16::from_le_bytes(*s)).collect();
    assert_eq!(samples.len() as u64, take.frames * 4);
    let seconds = take.frames as f64 / 48_000.0;
    for (k, want) in [400.0, 800.0, 1200.0, 2400.0].into_iter().enumerate() {
        let crossings = samples.chunks(4).map(|f| f[k]).collect::<Vec<_>>().windows(2).filter(|p| p[0] <= 0 && p[1] > 0).count() as f64;
        let hz = crossings / seconds;
        assert!((hz - want).abs() < want * 0.02 + 3.0, "channel {} is {hz} Hz, wanted {want}", k + 1);
    }
    let _ = std::fs::remove_dir_all(&dir);
}
