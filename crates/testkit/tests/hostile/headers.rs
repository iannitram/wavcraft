//! Hostile WAV header refusal and warning tests (W8b and #374).

use std::sync::atomic::AtomicBool;

use wavcraft_core::Document;
use wavcraft_core::io::MAX_SAMPLE_RATE_HZ;

use super::{Header, TempDir, assert_refused, open_bytes, opts, wav};

/// W8b: a sample rate of 0 or above `MAX_SAMPLE_RATE_HZ` is refused; the bound itself opens.
#[test]
fn hostile_sample_rates_are_refused() {
    let dir = TempDir::new("rates");
    let root = TempDir::new("rates-sessions");
    for rate in [0, MAX_SAMPLE_RATE_HZ + 1, 4_294_967_295] {
        let h = Header { rate, ..Header::good() };
        assert_refused(open_bytes(&dir, &format!("rate-{rate}.wav"), &wav(h, 4_000), &root.0), "sample rate", &format!("{rate} Hz"));
    }
    let h = Header { rate: MAX_SAMPLE_RATE_HZ, ..Header::good() };
    let doc = open_bytes(&dir, "rate-max.wav", &wav(h, 4_000), &root.0).unwrap();
    assert_eq!((doc.sample_rate(), doc.len_frames()), (MAX_SAMPLE_RATE_HZ, 1_000));
    assert!(doc.source().warnings.is_empty(), "{:?}", doc.source().warnings);
}

/// W8b: a block-align of 0, or one that disagrees with channels × bytes a sample, is refused.
#[test]
fn a_block_align_that_disagrees_with_the_format_is_refused() {
    let dir = TempDir::new("align");
    let root = TempDir::new("align-sessions");
    // Stereo 16-bit takes 4 bytes a frame.
    for block_align in [0u16, 2, 3, 8, u16::MAX] {
        let h = Header { block_align, ..Header::good() };
        assert_refused(
            open_bytes(&dir, &format!("align-{block_align}.wav"), &wav(h, 4_000), &root.0),
            "block-align",
            &format!("block-align {block_align}"),
        );
    }
    // 24-bit mono takes 3.
    let h = Header { channels: 1, bits: 24, block_align: 4, data_declared: 3_000, ..Header::good() };
    assert_refused(open_bytes(&dir, "align-24-in-4.wav", &wav(h, 3_000), &root.0), "block-align", "24-bit with block-align 4");
    let h = Header { channels: 1, bits: 24, block_align: 3, data_declared: 3_000, ..Header::good() };
    assert_eq!(open_bytes(&dir, "align-24-in-3.wav", &wav(h, 3_000), &root.0).unwrap().len_frames(), 1_000);
}

/// W8b: a sample size under 8 bits opens as the whole bytes it is stored in, with a warning;
/// 0 bits and more than 32 are refused.
#[test]
fn odd_sample_sizes_warn_or_are_refused() {
    let dir = TempDir::new("bits");
    let root = TempDir::new("bits-sessions");
    let h = Header { channels: 1, bits: 7, block_align: 1, data_declared: 1_000, ..Header::good() };
    let doc = open_bytes(&dir, "bits-7.wav", &wav(h, 1_000), &root.0).unwrap();
    assert_eq!(doc.len_frames(), 1_000);
    let warnings = &doc.source().warnings;
    assert!(warnings.len() == 1 && warnings[0].contains("7 bits per sample"), "{warnings:?}");
    // 12-bit in 2 bytes is how the format stores it: no warning.
    let h = Header { channels: 1, bits: 12, block_align: 2, data_declared: 2_000, ..Header::good() };
    let doc = open_bytes(&dir, "bits-12.wav", &wav(h, 2_000), &root.0).unwrap();
    assert!(doc.source().warnings.is_empty(), "{:?}", doc.source().warnings);
    for bits in [0u16, 33, 40] {
        let h = Header { channels: 1, bits, block_align: bits.div_ceil(8), ..Header::good() };
        assert_refused(open_bytes(&dir, &format!("bits-{bits}.wav"), &wav(h, 4_000), &root.0), "bits per sample", &format!("{bits} bits"));
    }
}

/// W8b: data shorter than the header claims (half of it, or a claim of 0xFFFFFFF0 bytes with
/// 1,000 present) opens what is there, and the warning reaches `Document::warnings`, which the
/// app shows in its status bar.
#[test]
fn data_shorter_than_its_header_opens_with_a_warning() {
    let dir = TempDir::new("short");
    let root = TempDir::new("short-sessions");
    for (name, declared, present, frames) in [("half.wav", 4_000u32, 2_000usize, 500u64), ("huge-claim.wav", 0xFFFF_FFF0, 1_000, 250)] {
        let h = Header { data_declared: declared, ..Header::good() };
        let doc = open_bytes(&dir, name, &wav(h, present), &root.0).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(doc.len_frames(), frames, "{name}");
        let warnings = &doc.source().warnings;
        assert!(warnings.len() == 1 && warnings[0].contains("shorter than its header says"), "{name}: {warnings:?}");

        let path = dir.0.join(name);
        let opened = Document::open_in(&path, &opts(&root.0), &mut |_| {}, &AtomicBool::new(false)).unwrap();
        assert_eq!(opened.warnings(), &warnings[..], "{name}");
    }
}

/// #374: a tiny WAV declaring 65,535 channels is refused with an `OpenError`, not an allocation
/// of gigabytes that aborts the process.
#[test]
fn a_huge_channel_count_is_an_open_error_not_an_abort() {
    let dir = TempDir::new("channels");
    let root = TempDir::new("channels-sessions");
    let h = Header { channels: u16::MAX, rate: 48_000, block_align: u16::MAX, bits: 8, data_declared: 65_535 };
    let result = open_bytes(&dir, "channels-65535.wav", &wav(h, 65_535), &root.0);
    assert!(result.is_err(), "a 65,535-channel WAV opened");
}
