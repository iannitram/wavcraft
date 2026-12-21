//! Wave64, CAF, and AU container round-trip, padding, and truncation tests.

use wavcraft_core::SampleFormat;
use wavcraft_core::save::{Container, SampleType, save_as};

use super::{TempDir, buffer, doc_of, expected, load};

#[test]
fn every_container_and_sample_type_round_trips_sample_exact() {
    let t = TempDir::new("roundtrip");
    let buf = buffer(2, 70_000); // more than one 64 K block
    let doc = doc_of(&buf, &t.0);
    let cases = [
        (Container::W64, "w64", vec![SampleType::Int16, SampleType::Int24, SampleType::Int32, SampleType::Float32, SampleType::Float64]),
        (Container::Caf, "caf", vec![SampleType::Int16, SampleType::Int24, SampleType::Int32, SampleType::Float32, SampleType::Float64]),
        (Container::Au, "au", vec![SampleType::Int16, SampleType::Int24, SampleType::Int32, SampleType::Float32, SampleType::Float64]),
    ];
    for (container, ext, types) in cases {
        for ty in types {
            let path = t.0.join(format!("out-{ty:?}.{ext}"));
            save_as(&doc, &path, container, ty, &mut |_| {}).unwrap();
            let back = load(&path, &t.0.join("sessions")).unwrap_or_else(|e| panic!("{container:?} {ty:?}: {e}"));
            assert_eq!((back.sample_rate(), back.channel_count(), back.len_frames()), (44_100, 2, 70_000), "{container:?} {ty:?}");
            let got = back.to_audio_buffer().unwrap();
            for (c, ch) in got.channels.iter().enumerate() {
                for (n, &v) in ch.iter().enumerate() {
                    let want = expected(buf.channels[c][n], ty);
                    assert!(v.to_bits() == want.to_bits(), "{container:?} {ty:?} ch{c} frame {n}: {v} != {want}");
                }
            }
            let sf = back.source().sample_format;
            let want_sf = match ty {
                SampleType::Int16 => SampleFormat::Int16,
                SampleType::Int24 => SampleFormat::Int24,
                SampleType::Int32 => SampleFormat::Int32,
                SampleType::Float32 => SampleFormat::Float32,
                SampleType::Float64 => SampleFormat::Float64,
            };
            assert_eq!(sf, want_sf, "{container:?} {ty:?}");
            // A second pass is bit-identical (idempotent).
            let again = t.0.join(format!("again-{ty:?}.{ext}"));
            save_as(&back, &again, container, ty, &mut |_| {}).unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), std::fs::read(&again).unwrap(), "{container:?} {ty:?}: resave differs");
        }
    }
}

#[test]
fn an_odd_length_mono_wave64_is_padded_to_eight_bytes() {
    let t = TempDir::new("w64pad");
    let doc = doc_of(&buffer(1, 1001), &t.0);
    let path = t.0.join("odd.w64");
    save_as(&doc, &path, Container::W64, SampleType::Int16, &mut |_| {}).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    assert_eq!(bytes.len() % 8, 0);
    assert_eq!(u64::from_le_bytes(bytes[16..24].try_into().unwrap()), bytes.len() as u64, "the riff size is the file size");
    assert_eq!(load(&path, &t.0.join("sessions")).unwrap().len_frames(), 1001);
}

/// A Wave64, CAF and AU file cut short opens what is there (never a panic).
#[test]
fn truncated_files_open_what_is_there_or_refuse() {
    let t = TempDir::new("trunc");
    let doc = doc_of(&buffer(2, 5000), &t.0);
    for (c, ext) in [(Container::W64, "w64"), (Container::Caf, "caf"), (Container::Au, "au")] {
        let path = t.0.join(format!("full.{ext}"));
        save_as(&doc, &path, c, SampleType::Int16, &mut |_| {}).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        for cut in [10usize, 30, 60, 90, bytes.len() / 2] {
            let p = t.0.join(format!("cut{cut}.{ext}"));
            std::fs::write(&p, &bytes[..cut.min(bytes.len())]).unwrap();
            let _ = load(&p, &t.0.join("sessions")); // either result is fine; it must not panic
        }
    }
}
