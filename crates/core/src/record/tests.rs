use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::*;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wavcraft-record-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// (channels, rate, bits, data size from the header) read straight from the bytes.
fn header_of(path: &Path) -> (u16, u32, u16, u32, u64) {
    let b = std::fs::read(path).unwrap();
    assert_eq!(&b[0..4], b"RIFF");
    assert_eq!(&b[8..16], b"WAVEfmt ");
    assert_eq!(&b[36..40], b"data");
    let u16at = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]);
    let u32at = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    assert_eq!(u32at(4), 36 + u32at(40), "RIFF size matches the data size");
    (u16at(22), u32at(24), u16at(34), u32at(40), b.len() as u64)
}

#[test]
fn take_names_are_utc_dates_and_never_collide() {
    assert_eq!(take_stem(0), "Take 1970-01-01 00.00.00");
    assert_eq!(take_stem(1_792_505_002), "Take 2026-10-20 14.03.22");
    assert_eq!(take_stem(951_782_400 + 86_399), "Take 2000-02-29 23.59.59");
    let dir = scratch("names");
    let a = create_take(&dir, RecFormat::default(), 1_792_505_002).unwrap();
    let b = create_take(&dir, RecFormat::default(), 1_792_505_002).unwrap();
    assert_ne!(a.path(), b.path());
    assert!(b.path().to_string_lossy().ends_with("Take 2026-10-20 14.03.22 (2).wav"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_take_is_never_overwritten() {
    let dir = scratch("exclusive");
    let path = dir.join("x.wav");
    std::fs::write(&path, b"precious").unwrap();
    assert!(TakeWriter::create(&path, RecFormat::default()).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), b"precious");
    let _ = std::fs::remove_dir_all(&dir);
}

/// C022: the header is valid from the moment the file exists, and after each update it
/// covers everything written; a copy of the file taken then (what a kill leaves) reads whole.
#[test]
fn the_header_is_valid_at_every_moment() {
    let dir = scratch("header");
    let fmt = RecFormat { rate: 48_000, channels: 2, bits: 24, inputs: 0 };
    let mut w = create_take(&dir, fmt, 5).unwrap();
    assert_eq!(header_of(w.path()), (2, 48_000, 24, 0, 44), "valid and empty at once");
    w.write_frames(&vec![0.25; 2 * 1000]).unwrap();
    // Before an update the header still says 0: valid, but short.
    assert_eq!(header_of(w.path()).3, 0);
    w.update_header().unwrap();
    assert_eq!(header_of(w.path()), (2, 48_000, 24, 6_000, 44 + 6_000));
    // More data after the update: a kill now leaves the file longer than its header says,
    // and the header still describes a whole number of frames.
    w.write_frames(&vec![0.25; 2 * 500]).unwrap();
    let killed = dir.join("killed.wav");
    std::fs::copy(w.path(), &killed).unwrap();
    let (_, _, _, data, len) = header_of(&killed);
    assert_eq!(data, 6_000);
    assert_eq!(len, 44 + 9_000);
    assert_eq!(u64::from(data) % fmt.block_align(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn samples_are_converted_at_each_depth() {
    for (bits, width) in [(16u16, 2usize), (24, 3), (32, 4)] {
        let dir = scratch(&format!("depth{bits}"));
        let mut w = create_take(&dir, RecFormat { rate: 48_000, channels: 1, bits, inputs: 0 }, 1).unwrap();
        w.write_frames(&[1.0, -1.0, 0.5, 0.0, 2.0, f32::NAN]).unwrap();
        w.update_header().unwrap();
        let b = std::fs::read(w.path()).unwrap();
        let d = &b[44..];
        assert_eq!(d.len(), 6 * width);
        let at = |i: usize| -> f64 {
            let s = &d[i * width..(i + 1) * width];
            match bits {
                16 => f64::from(i16::from_le_bytes([s[0], s[1]])) / 32767.0,
                24 => f64::from(i32::from_le_bytes([0, s[0], s[1], s[2]]) >> 8) / 8_388_607.0,
                _ => f64::from(f32::from_le_bytes([s[0], s[1], s[2], s[3]])),
            }
        };
        let tol = if bits == 32 { 0.0 } else { 1e-4 };
        let want = if bits == 32 { [1.0, -1.0, 0.5, 0.0, 2.0, 0.0] } else { [1.0, -1.0, 0.5, 0.0, 1.0, 0.0] };
        for (i, w) in want.iter().enumerate() {
            assert!((at(i) - w).abs() <= tol, "{bits}-bit sample {i}: {} vs {w}", at(i));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_paused_take_holds_only_what_was_recorded() {
    let dir = scratch("paused");
    let fmt = RecFormat { rate: 48_000, channels: 1, bits: 16, inputs: 0 };
    let ring = Ring::new(48_000, 1);
    let rec = Recorder::start(create_take(&dir, fmt, 11).unwrap(), ring.clone()).unwrap();
    ring.push(&[0.5; 4_800]);
    ring.set_paused(true);
    ring.push(&[0.5; 9_600]);
    ring.set_paused(false);
    let resume_at = ring.accepted_frames();
    ring.push(&[0.5; 2_400]);
    let take = rec.stop();
    assert_eq!((take.frames, take.dropped_frames, resume_at), (7_200, 0, 4_800));
    assert_eq!(header_of(&take.path).3, 14_400);
    let _ = std::fs::remove_dir_all(&dir);
}

/// C035: a writer that falls behind a small ring loses frames, counts them, and the take
/// is still a readable WAV holding exactly the frames that were kept.
#[test]
fn an_overflow_is_counted_and_the_take_stays_readable() {
    let dir = scratch("overflow");
    let fmt = RecFormat { rate: 48_000, channels: 1, bits: 16, inputs: 0 };
    let ring = Ring::new(1_000, 1);
    let rec = Recorder::start_stalled(create_take(&dir, fmt, 12).unwrap(), ring.clone(), Duration::from_secs(1)).unwrap();
    for _ in 0..10 {
        ring.push(&[0.5; 480]);
    }
    crate::mtrecord::wait_until("the writer to drain the ring after its stall", Duration::from_secs(20), || rec.status().frames >= 1_000);
    ring.push(&[0.5; 480]);
    let take = rec.stop();
    assert_eq!(take.dropped_frames, 4_800 - 1_000);
    assert_eq!(take.frames + take.dropped_frames, 5_280);
    assert_eq!(u64::from(header_of(&take.path).3), take.frames * 2);
    assert_eq!(take.error, None);
    let _ = std::fs::remove_dir_all(&dir);
}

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
