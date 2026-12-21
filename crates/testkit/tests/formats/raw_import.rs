//! Headerless raw PCM/float import and invalid-setting rejection tests.

use std::sync::atomic::AtomicBool;

use wavcraft_core::doc::DocState;
use wavcraft_core::io::{OpenError, RawEncoding, RawSpec, open_raw};

use super::{TempDir, opts};

#[test]
fn raw_import_reads_known_bytes() {
    let t = TempDir::new("raw");
    let root = t.0.join("sessions");
    let spec = |encoding, big_endian, channels, offset| RawSpec { sample_rate: 22_050, channels, encoding, big_endian, offset };
    let run = |bytes: &[u8], s: RawSpec| -> DocState {
        let path = t.0.join("raw.bin");
        std::fs::write(&path, bytes).unwrap();
        open_raw(&path, &s, &opts(&root), &mut |_| {}, &AtomicBool::new(false)).unwrap()
    };
    let vals = |d: &DocState| d.to_audio_buffer().unwrap().channels;

    // 16-bit little-endian stereo after a 4-byte header: frames (L,R) = (0x4000,-0x4000), (0x7FFF,-0x8000).
    let mut b = vec![9, 9, 9, 9];
    for v in [0x4000i16, -0x4000, 0x7FFF, -0x8000] {
        b.extend(v.to_le_bytes());
    }
    let d = run(&b, spec(RawEncoding::S16, false, 2, 4));
    assert_eq!((d.sample_rate(), d.channel_count(), d.len_frames()), (22_050, 2, 2));
    let v = vals(&d);
    assert_eq!(v[0], vec![0.5, 32767.0 / 32768.0]);
    assert_eq!(v[1], vec![-0.5, -1.0]);

    // Same samples big-endian.
    let mut b = Vec::new();
    for v in [0x4000i16, 0x7FFF] {
        b.extend(v.to_be_bytes());
    }
    assert_eq!(vals(&run(&b, spec(RawEncoding::S16, true, 1, 0)))[0], vec![0.5, 32767.0 / 32768.0]);

    // 8-bit unsigned and signed.
    assert_eq!(vals(&run(&[0x80, 0xC0, 0x00], spec(RawEncoding::U8, false, 1, 0)))[0], vec![0.0, 0.5, -1.0]);
    assert_eq!(vals(&run(&[0x00, 0x40, 0x80], spec(RawEncoding::S8, false, 1, 0)))[0], vec![0.0, 0.5, -1.0]);

    // 24-bit little-endian: 0x400000 is a quarter... of 2^23 = 0.5.
    assert_eq!(vals(&run(&[0x00, 0x00, 0x40, 0x00, 0x00, 0xC0], spec(RawEncoding::S24, false, 1, 0)))[0], vec![0.5, -0.5]);

    // 32-bit integer big-endian.
    assert_eq!(vals(&run(&0x4000_0000i32.to_be_bytes(), spec(RawEncoding::S32, true, 1, 0)))[0], vec![0.5]);

    // 32- and 64-bit float, both orders.
    assert_eq!(vals(&run(&0.25f32.to_le_bytes(), spec(RawEncoding::F32, false, 1, 0)))[0], vec![0.25]);
    assert_eq!(vals(&run(&(-0.75f32).to_be_bytes(), spec(RawEncoding::F32, true, 1, 0)))[0], vec![-0.75]);
    assert_eq!(vals(&run(&0.125f64.to_le_bytes(), spec(RawEncoding::F64, false, 1, 0)))[0], vec![0.125]);
    assert_eq!(vals(&run(&0.5f64.to_be_bytes(), spec(RawEncoding::F64, true, 1, 0)))[0], vec![0.5]);

    // A trailing partial frame is dropped with a warning.
    let d = run(&[0, 0x40, 0, 0x40, 7], spec(RawEncoding::S16, false, 2, 0));
    assert_eq!(d.len_frames(), 1);
    assert!(!d.source().warnings.is_empty());
}

#[test]
fn raw_import_refuses_bad_settings() {
    let t = TempDir::new("rawbad");
    let root = t.0.join("sessions");
    let path = t.0.join("raw.bin");
    std::fs::write(&path, [0u8; 64]).unwrap();
    let try_open = |rate, channels, offset| {
        let s = RawSpec { sample_rate: rate, channels, encoding: RawEncoding::S16, big_endian: false, offset };
        open_raw(&path, &s, &opts(&root), &mut |_| {}, &AtomicBool::new(false))
    };
    assert!(try_open(0, 1, 0).is_err());
    assert!(try_open(10_000_001, 1, 0).is_err());
    assert!(try_open(48_000, 0, 0).is_err());
    assert!(try_open(48_000, 33, 0).is_err());
    assert!(try_open(48_000, 1, 65).is_err(), "offset past the end");
    assert_eq!(try_open(48_000, 1, 64).err(), Some(OpenError::Empty), "nothing after the offset");
    assert!(try_open(10_000_000, 32, 0).is_ok());
}
