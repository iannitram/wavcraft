//! AIFF variant round-trip and export preset tests.

use super::*;

#[test]
fn f87_aiff_kinds_round_trip_and_declare_their_byte_order() {
    let t = TempDir::new("kinds");
    let frames = 2 * BLOCK_FRAMES + 123;
    for ty in [SampleType::Int16, SampleType::Int24, SampleType::Int32] {
        let bits = match ty {
            SampleType::Int16 => 16,
            SampleType::Int24 => 24,
            _ => 24, // 24-bit values survive 32-bit integer in f32
        };
        let data = exact(bits, frames);
        let doc = doc_from(&t.0.join(format!("{}-store", ty.key())), &data);
        for kind in AiffKind::ALL {
            let path = t.0.join(format!("{}-{}.aiff", ty.key(), kind.key()));
            save_aiff_kind(&doc, &path, SaveFormat::Aiff, ty, kind, &mut |_| {}).unwrap();
            let raw = std::fs::read(&path).unwrap();
            let form: &[u8] = if kind == AiffKind::Aiff { b"AIFF" } else { b"AIFC" };
            assert_eq!(&raw[8..12], form, "{ty:?} {kind:?}");
            let comp: Option<&[u8]> = match kind {
                AiffKind::Aiff => None,
                AiffKind::Aifc => Some(b"NONE"),
                AiffKind::AifcSowt => Some(b"sowt"),
            };
            if let Some(c) = comp {
                assert!(raw.windows(4).any(|w| w == c), "{ty:?} {kind:?}: compression type {c:?}");
            }
            let size = u32::from_be_bytes(raw[4..8].try_into().unwrap()) as usize;
            assert_eq!(size + 8, raw.len(), "{ty:?} {kind:?}: FORM size");
            let back = reopen(&path, &t.0.join("sessions"));
            assert_eq!((back.sample_rate(), back.channel_count(), back.len_frames()), (RATE, 2, frames as u64));
            assert_eq!(content(&back), data, "{ty:?} {kind:?} round trip");
        }
    }
}

#[test]
fn f87_sowt_samples_are_little_endian_and_classic_are_big() {
    let t = TempDir::new("order");
    let doc = doc_from(&t.0.join("store"), &[vec![0.5; 4]]); // 0.5 -> 0x4000 in 16 bit
    let tail = |kind| {
        let path = t.0.join(format!("{}.aiff", kind_key(kind)));
        save_aiff_kind(&doc, &path, SaveFormat::Aiff, SampleType::Int16, kind, &mut |_| {}).unwrap();
        let raw = std::fs::read(path).unwrap();
        raw[raw.len() - 8..raw.len() - 6].to_vec()
    };
    assert_eq!(tail(AiffKind::Aiff), [0x40, 0x00]);
    assert_eq!(tail(AiffKind::Aifc), [0x40, 0x00]);
    assert_eq!(tail(AiffKind::AifcSowt), [0x00, 0x40]);
}

/// Return the serialization key for an AIFF kind.
fn kind_key(k: AiffKind) -> &'static str {
    k.key()
}

#[test]
fn f87_float_is_always_fl32_whatever_the_kind() {
    let t = TempDir::new("float");
    let data = vec![vec![0.1f32, -0.7, 1.5, 0.0]];
    let doc = doc_from(&t.0.join("store"), &data);
    for kind in AiffKind::ALL {
        let path = t.0.join(format!("{}.aiff", kind.key()));
        save_aiff_kind(&doc, &path, SaveFormat::Aiff, SampleType::Float32, kind, &mut |_| {}).unwrap();
        let raw = std::fs::read(&path).unwrap();
        assert!(raw.windows(4).any(|w| w == b"fl32"));
        assert_eq!(content(&reopen(&path, &t.0.join("s"))), data);
    }
}

#[test]
fn f87_presets_survive_a_restart() {
    let t = TempDir::new("presets");
    let path = t.0.join("cfg").join("export-presets.txt");
    let mut p = ExportPresets::default();
    p.set("Archive master", ExportChoice { format: SaveFormat::Flac, ty: SampleType::Int24, aiff: AiffKind::Aiff }).unwrap();
    p.set("Old sampler", ExportChoice { format: SaveFormat::Aiff, ty: SampleType::Int16, aiff: AiffKind::AifcSowt }).unwrap();
    p.set("Archive master", ExportChoice { format: SaveFormat::Flac, ty: SampleType::Int16, aiff: AiffKind::Aiff }).unwrap(); // replaces
    p.save(&path).unwrap();
    let back = ExportPresets::load(&path);
    assert_eq!(back, p);
    assert_eq!(back.presets.len(), 2);
    assert_eq!(back.get("Old sampler").unwrap().aiff, AiffKind::AifcSowt);
    assert_eq!(back.get("Archive master").unwrap().ty, SampleType::Int16);
    let mut back = back;
    assert!(back.remove("Old sampler"));
    assert!(!back.remove("Old sampler"));
    back.save(&path).unwrap();
    assert_eq!(ExportPresets::load(&path).presets.len(), 1);
    assert!(!path.with_extension("txt.new").exists());
}

#[test]
fn f87_presets_refuse_bad_names_and_fit_the_type_to_the_format() {
    let mut p = ExportPresets::default();
    let c = ExportChoice { format: SaveFormat::Flac, ty: SampleType::Float32, aiff: AiffKind::Aiff };
    assert!(p.set("  ", c).is_err());
    assert!(p.set("a\tb", c).is_err());
    assert!(p.set(&"x".repeat(65), c).is_err());
    p.set(" ok ", c).unwrap();
    assert_eq!(p.get("ok").unwrap().ty, SampleType::Int24, "FLAC cannot hold float");
    // A missing file is no presets; junk lines are skipped.
    assert!(ExportPresets::load(Path::new("/nonexistent/f87/presets.txt")).presets.is_empty());
    assert_eq!(ExportPresets::parse("junk\nname\twav\t24\taiff\nbad\tm4a\t24\taiff\n").presets.len(), 1);
}
