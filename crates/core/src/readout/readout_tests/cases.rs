//! Additional readout frequency axis, pointer mapping, and text formatting tests.

use super::*;

#[test]
fn partial_log_readout_follows_the_axis_across_the_knee() {
    let l = layout(false, true, 2);
    let p = SpectrogramParams { log_freq: true, partial_log: true, min_hz: 0.0, max_hz: 24_000.0, ..SpectrogramParams::default() };
    let axis = crate::freq_axis::FreqAxis::from_params(&p).clamped(48_000);
    for hz in [0.0, 500.0, 1_000.0, 8_000.0, 24_000.0] {
        for channel in 0..2 {
            // Each 300 px lane's picture has a 1 px inset at both ends.
            let y = 321.0 + channel as f32 * 300.0 - axis.fraction_of_hz(hz) * 298.0;
            let Pane::Spectrum { channel: found, hz: actual } = l.locate(5.0, y, &p, 48_000) else { panic!("missing spectral lane") };
            assert_eq!(found, channel);
            assert!((actual - hz).abs() < 0.1, "{actual} vs {hz}");
        }
    }
}

#[test]
fn hz_at_agrees_with_the_picture_rows() {
    for log_freq in [true, false] {
        for partial_log in [false, true] {
            let p = SpectrogramParams { log_freq, partial_log, ..SpectrogramParams::default() };
            for row in [0usize, 10, 128, 256] {
                let t = 1.0 - row as f32 / 256.0;
                let (a, b) = (p.hz_at(t, 44_100), p.row_edge_hz(row, 256, 44_100));
                assert!((a - b).abs() <= b * 1e-4, "row {row}: {a} vs {b}");
            }
        }
    }
}

#[test]
fn the_frame_under_the_pointer_follows_the_view_and_stays_in_the_file() {
    let l = layout(true, false, 1);
    let p = SpectrogramParams::default();
    let view = Viewport { start: 1000.0, frames_per_px: 10.0 };
    let r = Readout::at(&l, &view, &p, 48_000, 50_000, 100.0, 300.0).unwrap();
    assert_eq!(r.frame, 2000);
    let r = Readout::at(&l, &view, &p, 48_000, 1500, 100.0, 300.0).unwrap();
    assert_eq!(r.frame, 1500, "past the end clamps");
    assert!(Readout::at(&l, &view, &p, 48_000, 1500, 1500.0, 300.0).is_none());
    let r = Readout::at(&l, &Viewport { start: 0.0, frames_per_px: 48.0 }, &p, 48_000, 480_000, 500.0, 100.0).unwrap();
    assert_eq!(format_time(r.frame, 48_000), "0:00.500");
}

#[test]
fn levels_in_dbfs() {
    assert_eq!(dbfs_text(1.0), "0.00 dBFS");
    assert_eq!(dbfs_text(-0.5), "-6.02 dBFS");
    assert_eq!(dbfs_text(0.0), "-inf dBFS");
    assert_eq!(dbfs(f32::NAN), None);
    assert_eq!(hz_text(440.0), "440 Hz");
    assert_eq!(hz_text(1500.0), "1.50 kHz");
}

#[test]
fn the_readout_line_names_time_channel_level_and_frequency() {
    let w = Readout { frame: 24_000, pane: Pane::Wave { channel: Some(1), amplitude: 0.5 } };
    assert_eq!(w.text(48_000, Some(0.25)), "0:00.500  ch 2  +0.5000 (-6.02 dBFS)  sample +0.250000");
    let s = Readout { frame: 0, pane: Pane::Spectrum { channel: 0, hz: 1500.0 } };
    assert_eq!(s.text(48_000, None), "0:00.000  ch 1  1.50 kHz");
    assert_eq!(Readout { frame: 48_000, pane: Pane::Ruler }.text(48_000, None), "0:01.000");
}

#[test]
fn durations() {
    assert_eq!(duration_text(350), "350 ms");
    assert_eq!(duration_text(2100), "2.1 s");
    assert_eq!(duration_text(65_000), "1 min 5 s");
}
