use crate::spectrogram::SpectrogramParams;
use crate::view::{Viewport, format_time};

use super::*;

fn layout(wave: bool, spectrum: bool, channels: usize) -> EditorLayout {
    EditorLayout {
        width: 1000.0,
        height: 622.0,
        ruler_height: 22.0,
        show_waveform: wave,
        show_spectrum: spectrum,
        channels,
        split_fraction: 0.5,
        layered: false,
        amp_zoom: 1.0,
    }
}

#[test]
fn the_ruler_and_the_edges() {
    let l = layout(true, false, 2);
    let p = SpectrogramParams::default();
    assert_eq!(l.locate(10.0, 5.0, &p, 48_000), Pane::Ruler);
    assert_eq!(l.locate(-1.0, 100.0, &p, 48_000), Pane::Outside);
    assert_eq!(l.locate(1000.0, 100.0, &p, 48_000), Pane::Outside);
    assert_eq!(l.locate(f32::NAN, 100.0, &p, 48_000), Pane::Outside);
    assert_eq!(layout(false, false, 2).locate(10.0, 100.0, &p, 48_000), Pane::Outside);
}

#[test]
fn waveform_amplitude_is_plus_minus_one_at_the_edges_and_zero_in_the_middle() {
    // Two lanes of 300 px under the ruler: lane 0 is 22..322, centre 172, half 148.
    let l = layout(true, false, 2);
    let p = SpectrogramParams::default();
    let amp = |y| match l.locate(0.0, y, &p, 48_000) {
        Pane::Wave { channel, amplitude } => (channel.unwrap(), amplitude),
        other => panic!("{other:?}"),
    };
    assert_eq!(amp(172.0), (0, 0.0));
    assert_eq!(amp(24.0), (0, 1.0));
    assert!((amp(172.0 + 74.0).1 + 0.5).abs() < 1e-6);
    assert_eq!(amp(22.5).1, 1.0, "inside the margin clamps to full scale");
    // Lane 1: 322..622, centre 472.
    assert_eq!(amp(472.0), (1, 0.0));
    assert_eq!(amp(621.0), (1, -1.0));
}

#[test]
fn spectral_lanes_sit_under_the_waveform_and_map_height_to_frequency() {
    let l = layout(true, true, 1);
    let p = SpectrogramParams { log_freq: false, min_hz: 0.0, max_hz: 24_000.0, ..SpectrogramParams::default() };
    let (lo, hi) = p.range_hz(48_000);
    // Body 22..622: waveform 22..322, spectral 322..622, picture 323..621.
    assert!(matches!(l.locate(5.0, 321.0, &p, 48_000), Pane::Wave { .. }));
    let at = |y| match l.locate(5.0, y, &p, 48_000) {
        Pane::Spectrum { hz, .. } => hz,
        other => panic!("{other:?}"),
    };
    assert!((at(323.0) - hi).abs() < 1.0, "top of the picture is the highest frequency");
    assert!((at(621.0) - lo).abs() < 1.0);
    assert!((at(472.0) - (lo + hi) / 2.0).abs() < 100.0);
    // The log axis: halfway up is the geometric mean.
    let log = SpectrogramParams { log_freq: true, ..p };
    let mid = match l.locate(5.0, 472.0, &log, 48_000) {
        Pane::Spectrum { hz, .. } => hz,
        other => panic!("{other:?}"),
    };
    let (lo, hi) = log.range_hz(48_000);
    assert!((mid - (lo * hi).sqrt()).abs() / mid < 0.02, "{mid}");
}

#[test]
fn split_thirty_percent_uses_the_painted_boundary_and_picture_insets() {
    let l = EditorLayout { split_fraction: 0.3, ..layout(true, true, 2) };
    let p = SpectrogramParams { log_freq: false, min_hz: 0.0, max_hz: 24_000.0, ..SpectrogramParams::default() };
    // Waveform 22..202, lanes 90 px; spectral 202..622, lanes 210 px.
    assert!(matches!(l.locate(5.0, 201.5, &p, 48_000), Pane::Wave { channel: Some(1), .. }));
    assert_eq!(l.locate(5.0, 202.0, &p, 48_000), Pane::Spectrum { channel: 0, hz: 24_000.0 });
    assert_eq!(l.locate(5.0, 203.0, &p, 48_000), Pane::Spectrum { channel: 0, hz: 24_000.0 });
    assert_eq!(l.locate(5.0, 307.0, &p, 48_000), Pane::Spectrum { channel: 0, hz: 12_000.0 });
    assert_eq!(l.locate(5.0, 411.0, &p, 48_000), Pane::Spectrum { channel: 0, hz: 0.0 });
    assert_eq!(l.locate(5.0, 413.0, &p, 48_000), Pane::Spectrum { channel: 1, hz: 24_000.0 });
}

#[test]
fn layered_waveforms_share_one_lane_and_zoom_two_halves_the_readout_level() {
    let l = EditorLayout { split_fraction: 0.3, layered: true, amp_zoom: 2.0, ..layout(true, true, 2) };
    let p = SpectrogramParams::default();
    // One waveform lane 22..202, centre 112, drawable half 88.
    for (y, amplitude) in [(24.0, 0.5), (68.0, 0.25), (112.0, 0.0), (156.0, -0.25), (200.0, -0.5), (201.0, -0.5)] {
        let pane = l.locate(5.0, y, &p, 48_000);
        assert_eq!(pane, Pane::Wave { channel: None, amplitude });
        let r = Readout { frame: 0, pane };
        assert_eq!(r.channel(), None);
        assert!(r.text(48_000, None).contains("all channels"));
    }
    let r = Readout { frame: 0, pane: l.locate(5.0, 24.0, &p, 48_000) };
    assert_eq!(r.text(48_000, None), "0:00.000  all channels  +0.5000 (-6.02 dBFS)");
    // Layered applies only to the waveform, as in the painter.
    assert!(matches!(l.locate(5.0, 500.0, &p, 48_000), Pane::Spectrum { channel: 1, .. }));
    let mono = EditorLayout { channels: 1, ..l };
    assert_eq!(mono.locate(5.0, 24.0, &p, 48_000), Pane::Wave { channel: Some(0), amplitude: 0.5 });
    let stacked = EditorLayout { layered: false, ..l };
    assert_eq!(stacked.locate(5.0, 24.0, &p, 48_000), Pane::Wave { channel: Some(0), amplitude: 0.5 });
    assert_eq!(stacked.locate(5.0, 114.0, &p, 48_000), Pane::Wave { channel: Some(1), amplitude: 0.5 });
}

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
