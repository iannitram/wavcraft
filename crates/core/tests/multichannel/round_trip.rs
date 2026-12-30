//! Round-trip and header tests for multichannel WAV files and speaker masks.

use super::*;

#[test]
fn a_five_one_file_round_trips_sample_exact_with_its_mask() {
    let t = TempDir::new("six");
    let d = data(6, 2 * BLOCK_FRAMES + 321);
    let doc = doc_from(&t.0.join("store"), &d, Some(0x3F));
    let path = t.0.join("six.wav");
    save_wav(&doc, &path, SampleType::Int16, &mut |_| {}).unwrap();
    let back = reopen(&path, &t.0.join("sessions"));
    assert_eq!(back.channel_count(), 6);
    assert_eq!(back.source().channel_mask, Some(0x3F));
    assert_eq!(channels::labels(back.source().channel_mask, 6), ["FL", "FR", "FC", "LFE", "BL", "BR"]);
    assert_eq!(content(&back), d, "sample for sample");
    // A second generation keeps it too.
    let again = t.0.join("again.wav");
    save_wav(&back, &again, SampleType::Int16, &mut |_| {}).unwrap();
    let back2 = reopen(&again, &t.0.join("sessions2"));
    assert_eq!((content(&back2), back2.source().channel_mask), (d, Some(0x3F)));
}

#[test]
fn the_extensible_header_is_the_standard_one() {
    let t = TempDir::new("hdr");
    let doc = doc_from(&t.0.join("store"), &data(6, 100), Some(0x3F));
    let path = t.0.join("h.wav");
    save_wav(&doc, &path, SampleType::Int24, &mut |_| {}).unwrap();
    let b = std::fs::read(&path).unwrap();
    assert_eq!(&b[12..16], b"fmt ");
    let u16_at = |p: usize| u16::from_le_bytes([b[p], b[p + 1]]);
    let u32_at = |p: usize| u32::from_le_bytes([b[p], b[p + 1], b[p + 2], b[p + 3]]);
    assert_eq!((u32_at(16), u16_at(20), u16_at(22)), (40, 0xFFFE, 6));
    assert_eq!((u16_at(32), u16_at(34), u16_at(36), u16_at(38)), (6 * 3, 24, 22, 24));
    assert_eq!((u32_at(40), u16_at(44)), (0x3F, 1), "mask, then the PCM sub-format");
    assert_eq!(&b[60..64], b"data");
}

#[test]
fn thirty_two_unlabelled_channels_round_trip_and_float_too() {
    let t = TempDir::new("thirty-two");
    let d = data(32, BLOCK_FRAMES + 99);
    let doc = doc_from(&t.0.join("store"), &d, None);
    for (ty, name) in [(SampleType::Int24, "a.wav"), (SampleType::Float32, "b.wav")] {
        let path = t.0.join(name);
        save_wav(&doc, &path, ty, &mut |_| {}).unwrap();
        let back = reopen(&path, &t.0.join(format!("s-{name}")));
        assert_eq!(back.channel_count(), 32, "{ty:?}");
        assert_eq!(back.source().channel_mask, None, "{ty:?}: unlabelled stays unlabelled");
        assert_eq!(channels::labels(None, 32)[31], "32");
        assert_eq!(content(&back), d, "{ty:?}");
    }
}

#[test]
fn a_mask_that_disagrees_with_the_channel_count_gives_numbers_and_a_warning() {
    let t = TempDir::new("badmask");
    let doc = doc_from(&t.0.join("store"), &data(6, 50), Some(0x3F));
    let path = t.0.join("bad.wav");
    save_wav(&doc, &path, SampleType::Int16, &mut |_| {}).unwrap();
    // Patch dwChannelMask to name 5 speakers.
    let mut b = std::fs::read(&path).unwrap();
    b[40..44].copy_from_slice(&0x1Fu32.to_le_bytes());
    std::fs::write(&path, b).unwrap();
    let back = reopen(&path, &t.0.join("sessions"));
    assert_eq!(back.source().channel_mask, None);
    assert!(back.source().warnings.iter().any(|w| w.contains("channel mask")), "{:?}", back.source().warnings);
    assert_eq!(content(&back), data(6, 50));
}
