//! Streamed open equivalence against `soundcraft-audio-io` across kit files, encoder layouts, and hand-crafted WAV headers.

use soundcraft_audio_io::{BitDepth, EncodeOptions, FileFormat};
use wavcraft_testkit::{KitOptions, expected, write_kit};

use super::{TempDir, awkward, same_as_audio_io, write};

/// A WAV written by hand, for layouts audio-io's encoder doesn't make (8-bit, 64-bit float,
/// extra chunks before and after the data, a fmt that is WAVE_FORMAT_EXTENSIBLE).
pub(super) fn hand_wav(tag: u16, bits: u16, channels: u16, data: &[u8], extensible: bool) -> Vec<u8> {
    hand_wav_with_mask(tag, bits, channels, data, extensible, speaker_mask(channels))
}

/// The speaker mask that names the channels of a `channels`-channel file: FC for mono, FL and FR
/// for stereo, FL, FR and FC for 3 channels (f75 keeps a mask only when its speaker count matches).
pub(super) fn speaker_mask(channels: u16) -> u32 {
    match channels {
        1 => 0x4,
        2 => 0x3,
        _ => 0x7,
    }
}

/// [`hand_wav`] with the extensible fmt's speaker mask given, for files whose mask does not match.
pub(super) fn hand_wav_with_mask(tag: u16, bits: u16, channels: u16, data: &[u8], extensible: bool, mask: u32) -> Vec<u8> {
    let mut fmt = Vec::new();
    fmt.extend((if extensible { 0xFFFEu16 } else { tag }).to_le_bytes());
    fmt.extend(channels.to_le_bytes());
    fmt.extend(48_000u32.to_le_bytes());
    let align = channels * bits.div_ceil(8);
    fmt.extend((48_000 * u32::from(align)).to_le_bytes());
    fmt.extend(align.to_le_bytes());
    fmt.extend(bits.to_le_bytes());
    if extensible {
        fmt.extend(22u16.to_le_bytes());
        fmt.extend(bits.to_le_bytes());
        fmt.extend(mask.to_le_bytes());
        fmt.extend(tag.to_le_bytes());
        fmt.extend([0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71]);
    }
    let mut body = b"WAVE".to_vec();
    let mut chunk = |id: &[u8; 4], c: &[u8]| {
        body.extend(id);
        body.extend((c.len() as u32).to_le_bytes());
        body.extend(c);
        if c.len() % 2 == 1 {
            body.push(0);
        }
    };
    chunk(b"JUNK", &[0; 28]);
    chunk(b"fmt ", &fmt);
    chunk(b"iXML", b"<x/>!");
    chunk(b"data", data);
    chunk(b"cue ", &[0; 4]);
    chunk(b"LIST", b"adtl");
    let mut out = b"RIFF".to_vec();
    out.extend((body.len() as u32).to_le_bytes());
    out.extend(body);
    out
}

/// Test 8: every kit file, and every other layout the opener reads itself, streams in bit-identical
/// to audio-io's whole-file decode.
#[test]
fn streamed_open_matches_audio_io_for_every_kit_file_and_layout() {
    let kit = TempDir::new("kit");
    let root = TempDir::new("kit-sessions");
    write_kit(&kit.0, &KitOptions::default()).unwrap();
    for e in expected(false) {
        let doc = same_as_audio_io(&kit.0.join(e.name), &root.0);
        assert_eq!((doc.channel_count(), doc.sample_rate(), doc.len_frames()), (e.channels, e.sample_rate, e.frames as u64), "{}", e.name);
        assert!(doc.source().warnings.is_empty(), "{}: {:?}", e.name, doc.source().warnings);
    }

    // Layouts audio-io's encoder writes: every depth in WAV and AIFF (AIFF float is AIFF-C
    // fl32), RF64, and a BWF bext; mono, stereo and 3 channels.
    let dir = TempDir::new("layouts");
    for channels in [1usize, 2, 3] {
        let buf = awkward(channels, 70_000);
        for (format, ext) in [(FileFormat::Wav, "wav"), (FileFormat::Aiff, "aiff")] {
            for depth in [BitDepth::Int16, BitDepth::Int24, BitDepth::Int32, BitDepth::Float32] {
                let o = EncodeOptions { format, bit_depth: depth, dither: false, bwf: None };
                let p = write(&dir.0.join(format!("x{channels}-{depth:?}.{ext}")), &soundcraft_audio_io::encode(&buf, &o).unwrap());
                same_as_audio_io(&p, &root.0);
            }
        }
        let o = EncodeOptions { format: FileFormat::Wav, bit_depth: BitDepth::Int24, dither: false, bwf: None };
        let p = write(&dir.0.join(format!("rf64-{channels}.wav")), &soundcraft_audio_io::encode_wav_rf64(&buf, &o).unwrap());
        assert!(same_as_audio_io(&p, &root.0).source().rf64);
        let o = EncodeOptions {
            bwf: Some(soundcraft_audio_io::BwfInfo { description: "take 3".into(), time_reference: 123_456_789_000, ..Default::default() }),
            ..o
        };
        let p = write(&dir.0.join(format!("bwf-{channels}.wav")), &soundcraft_audio_io::encode(&buf, &o).unwrap());
        assert_eq!(same_as_audio_io(&p, &root.0).source().bwf.as_ref().unwrap().time_reference, 123_456_789_000);
        let o = EncodeOptions { format: FileFormat::Flac, bit_depth: BitDepth::Int24, dither: false, bwf: None };
        let p = write(&dir.0.join(format!("x{channels}.flac")), &soundcraft_audio_io::encode(&buf, &o).unwrap());
        assert_eq!(same_as_audio_io(&p, &root.0).source().format, FileFormat::Flac);
    }

    // Layouts written by hand: 8-bit unsigned, 64-bit float, 20-bit in 3 bytes, extensible.
    let bytes: Vec<u8> = (0..60_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8).collect();
    let floats: Vec<u8> = (0..20_000).flat_map(|i| ((f64::from(i) / 9_999.0 - 1.0) * 1.25).to_le_bytes()).collect();
    for (name, tag, bits, channels, data, ext) in [
        ("u8.wav", 1u16, 8u16, 2u16, &bytes[..], false),
        ("u8-ext.wav", 1, 8, 1, &bytes[..], true),
        ("f64.wav", 3, 64, 2, &floats[..], false),
        ("f64-ext.wav", 3, 64, 1, &floats[..], true),
        ("i20.wav", 1, 20, 2, &bytes[..59_994], true),
        ("i16-ext.wav", 1, 16, 2, &bytes[..], true),
        ("i32-ext.wav", 1, 32, 3, &bytes[..59_988], true),
    ] {
        let p = write(&dir.0.join(name), &hand_wav(tag, bits, channels, data, ext));
        let doc = same_as_audio_io(&p, &root.0);
        // Only an extensible header carries a speaker mask (hand_wav writes one for its channel count).
        assert_eq!(doc.source().channel_mask, ext.then_some(speaker_mask(channels)), "{name}");
        // Chunks the opener skipped are recorded, and where the marker chunks are.
        let skipped: Vec<String> = doc.source().skipped_chunks().iter().map(|c| c.id_str()).collect();
        assert_eq!(skipped, ["iXML", "cue ", "LIST"], "{name}");
        let markers: Vec<String> = doc.source().marker_chunks().iter().map(|c| c.id_str()).collect();
        assert_eq!(markers, ["cue ", "LIST"], "{name}");
        let cue = doc.source().marker_chunks()[0].clone();
        let file = std::fs::read(&p).unwrap();
        assert_eq!(&file[cue.offset as usize..cue.offset as usize + 4], b"cue ");
    }
    // Every session folder made above was removed when its document dropped.
    assert_eq!(std::fs::read_dir(&root.0).unwrap().count(), 0);
}
