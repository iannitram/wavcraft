//! Additional Frequency Analysis test cases covering noise, ranges, cancellation, windows, and export.

use super::*;

#[test]
fn white_noise_over_several_chunks_is_flat() {
    let dir = TempDir::new("noise");
    let frames = 3 * RATE as usize;
    assert!(frames > 2 * BLOCK_FRAMES, "the scan must span several chunks");
    let doc = doc_from(&dir, &[noise(frames, 7)]);
    let sp = freq::scan(&doc, 0..frames as u64, ChannelMask::ALL, 1024, FftWindow::Hann, &AtomicBool::new(false)).unwrap().unwrap();
    let hz = |bin: usize| bin as f32 * RATE as f32 / 1024.0;
    let band: Vec<f32> = (0..sp.bins()).filter(|&b| (100.0..=20_000.0).contains(&hz(b))).map(|b| sp.channels[0][b]).collect();
    let mean = band.iter().sum::<f32>() / band.len() as f32;
    for (i, v) in band.iter().enumerate() {
        assert!((v - mean).abs() <= 3.0, "bin {i}: {v} dB against a mean of {mean} dB");
    }
}

#[test]
fn a_scan_ignores_audio_outside_its_range() {
    let dir = TempDir::new("range");
    // 1 kHz in the first second, silence after; scan only the second second.
    let mut data = sine(1000.0, 1.0, RATE as usize);
    data.extend(std::iter::repeat_n(0.0, RATE as usize));
    let doc = doc_from(&dir, &[data]);
    let sp =
        freq::scan(&doc, RATE as u64 + 1000..2 * RATE as u64, ChannelMask::ALL, 4096, FftWindow::Hann, &AtomicBool::new(false)).unwrap().unwrap();
    let p = sp.peak(0, 0.0, 24_000.0).unwrap();
    assert!(p.db < -120.0, "the tone outside the range showed up: {p:?}");
    // And the converse: scanning the first second finds it.
    let sp = freq::scan(&doc, 0..RATE as u64, ChannelMask::ALL, 4096, FftWindow::Hann, &AtomicBool::new(false)).unwrap().unwrap();
    assert!((sp.peak(0, 0.0, 24_000.0).unwrap().hz - 1000.0).abs() < 12.0);
}

#[test]
fn cancel_returns_no_result() {
    let dir = TempDir::new("cancel");
    let doc = doc_from(&dir, &[noise(200_000, 3)]);
    let cancel = AtomicBool::new(true);
    assert!(freq::scan(&doc, 0..200_000, ChannelMask::ALL, 2048, FftWindow::Hann, &cancel).unwrap().is_none());
    cancel.store(false, Ordering::Relaxed);
    assert!(freq::scan(&doc, 0..200_000, ChannelMask::ALL, 2048, FftWindow::Hann, &cancel).unwrap().is_some());
}

#[test]
fn hann_leaks_much_less_than_rectangular_ten_bins_away() {
    let dir = TempDir::new("leak");
    // A tone between bins, so the rectangular window leaks widely.
    let f = (100.5) * RATE as f32 / 4096.0;
    let doc = doc_from(&dir, &[sine(f, 1.0, 20_000)]);
    let at = |w| {
        let sp = freq::spectrum_at(&doc, 10_000, ChannelMask::ALL, 4096, w).unwrap();
        sp.channels[0][100 + 10]
    };
    let (rect, hann) = (at(FftWindow::Rectangular), at(FftWindow::Hann));
    assert!(rect - hann >= 20.0, "rectangular {rect} dB, Hann {hann} dB");
    let blackman = at(FftWindow::Blackman);
    assert!(rect - blackman >= 20.0, "blackman {blackman} dB");
}

#[test]
fn channels_and_their_mean_are_reported() {
    let dir = TempDir::new("channels");
    let doc = doc_from(&dir, &[sine(1000.0, 1.0, 20_000), sine(3000.0, 0.5, 20_000)]);
    let sp = freq::spectrum_at(&doc, 10_000, ChannelMask::ALL, 2048, FftWindow::Hann).unwrap();
    assert_eq!(sp.channels.len(), 2);
    assert!((sp.peak(0, 0.0, 24_000.0).unwrap().hz - 1000.0).abs() < 24.0);
    assert!((sp.peak(1, 0.0, 24_000.0).unwrap().hz - 3000.0).abs() < 24.0);
    // The mean is of power: both tones show up in it, the louder 6 dB above the quieter.
    let m = sp.mean_peak(900.0, 1100.0).unwrap().db - sp.mean_peak(2900.0, 3100.0).unwrap().db;
    assert!((m - 6.0).abs() < 1.5, "{m}");
    // Only channel 1.
    let one = freq::spectrum_at(&doc, 10_000, ChannelMask::only(1), 2048, FftWindow::Hann).unwrap();
    assert_eq!(one.channels.len(), 1);
    assert_eq!(one.channel_ids, vec![1]);
}

#[test]
fn odd_requests_are_refused_or_padded() {
    let dir = TempDir::new("odd");
    let doc = doc_from(&dir, &[sine(1000.0, 1.0, 3000)]);
    for bad in [0, 100, 255, 1000, MAX_FFT * 2] {
        assert!(freq::spectrum_at(&doc, 0, ChannelMask::ALL, bad, FftWindow::Hann).is_err(), "{bad}");
    }
    assert!(freq::spectrum_at(&doc, 0, ChannelMask::ALL, MIN_FFT, FftWindow::Hann).is_ok());
    assert!(freq::spectrum_at(&doc, 0, ChannelMask::ALL, MAX_FFT, FftWindow::Hann).is_ok());
    // A cursor at the very start, past the end, and a range shorter than the FFT all work.
    assert!(freq::spectrum_at(&doc, 99_999, ChannelMask::ALL, 1024, FftWindow::Hann).is_ok());
    assert!(freq::scan(&doc, 0..100, ChannelMask::ALL, 1024, FftWindow::Hann, &AtomicBool::new(false)).unwrap().is_some());
    assert!(freq::scan(&doc, 5..5, ChannelMask::ALL, 1024, FftWindow::Hann, &AtomicBool::new(false)).is_err());
    assert!(freq::scan(&doc, 0..9_000_000, ChannelMask::ALL, 1024, FftWindow::Hann, &AtomicBool::new(false)).is_err());
    assert!(freq::scan(&doc, 0..100, ChannelMask::NONE, 1024, FftWindow::Hann, &AtomicBool::new(false)).is_err());
}

#[test]
fn graph_data_is_tab_separated_hz_and_db_per_channel() {
    let dir = TempDir::new("copy");
    let doc = doc_from(&dir, &[sine(1000.0, 1.0, 5000), sine(2000.0, 1.0, 5000)]);
    let sp = freq::spectrum_at(&doc, 2500, ChannelMask::ALL, 256, FftWindow::Hann).unwrap();
    let text = sp.graph_data();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "Channel 1");
    assert_eq!(lines[1], "Hz\tdB");
    assert!(lines[2].starts_with("0.0\t"), "{}", lines[2]);
    assert!(lines.contains(&"Channel 2"));
    assert!(lines.iter().filter(|l| l.contains('\t') && l.split('\t').all(|f| f.parse::<f32>().is_ok())).count() >= 2 * 129);
}
