//! Unit tests for SESX 1.9 XML multitrack session import and export.

use std::path::PathBuf;

use soundcraft_audio_io::{AudioBuffer, BitDepth, EncodeOptions};
use soundcraft_model::time::Range;
use soundcraft_model::{FadeShape, Route, TrackKind};

use super::convert::pan_model_to_sesx;
use super::test_fixture::demo_sesx_xml;
use super::*;
use crate::multitrack::Multitrack;

/// Create a unique temporary directory for an SESX test run.
fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("wavcraft-sesx-{tag}-{}-{}", std::process::id(), crate::random::hex(4).unwrap_or_default()));
    std::fs::create_dir_all(&d).unwrap_or_else(|e| panic!("{e}"));
    d.canonicalize().unwrap_or(d)
}

/// Write a sine-wave test WAV file at `path`.
fn write_tone_wav(path: &Path, rate: u32, secs: f32, channels: usize, hz: f32) {
    let n = (rate as f32 * secs) as usize;
    let buf = AudioBuffer {
        sample_rate: rate,
        channels: (0..channels).map(|_| (0..n).map(|i| (std::f32::consts::TAU * hz * i as f32 / rate as f32).sin() * 0.4).collect()).collect(),
    };
    let bytes = soundcraft_audio_io::encode(&buf, &EncodeOptions { bit_depth: BitDepth::Float32, ..EncodeOptions::default() })
        .unwrap_or_else(|e| panic!("{e}"));
    std::fs::create_dir_all(path.parent().unwrap_or(Path::new("."))).unwrap_or_else(|e| panic!("{e}"));
    std::fs::write(path, bytes).unwrap_or_else(|e| panic!("{e}"));
}

/// Verify SESX open handles bus routing, resampling, fades, markers, and round-trips edits.
#[test]
fn opens_sesx_with_bus_routing_resampling_fades_markers_and_round_trips_edits() {
    let root = scratch("full");
    // Write a 44.1 kHz stereo WAV and a 48 kHz mono WAV inside the session folder.
    write_tone_wav(&root.join("Imported Files/lead_44k.wav"), 44_100, 1.0, 2, 440.0);
    write_tone_wav(&root.join("Imported Files/kick_48k.wav"), 48_000, 0.5, 1, 110.0);

    let sesx_xml = demo_sesx_xml();
    let sesx_path = root.join("DemoSong.sesx");
    std::fs::write(&sesx_path, &sesx_xml).unwrap_or_else(|e| panic!("{e}"));

    // Open via Multitrack::open_from (auto-dispatches .sesx).
    let (mut mt, msgs) = Multitrack::open_from(&sesx_path).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(mt.name(), "DemoSong");
    assert_eq!(mt.rate(), 48_000);
    assert_eq!(mt.session.edit.playhead, 12_000);
    assert_eq!(mt.session.edit.selection, Range::new(12_000, 16_800));
    assert_eq!(mt.tempo_bpm(), 140.0);
    assert_eq!(mt.session.markers.len(), 1);
    assert_eq!(mt.session.markers[0].name, "Chorus");
    assert_eq!(mt.session.markers[0].start, 48_000);
    // Only the truly missing file is offline; the 44.1 kHz file resampled to 48 kHz and mono kick fit to stereo.
    assert_eq!(msgs.len(), 1, "{msgs:?}");
    assert!(msgs[0].contains("does_not_exist.wav"), "{msgs:?}");

    let vox = mt.session.track_by_name("Vocals").unwrap_or_else(|| panic!("missing Vocals"));
    assert!((vox.mixer.volume_db + 6.0).abs() < 0.05, "{}", vox.mixer.volume_db);
    assert!((pan_model_to_sesx(&vox.mixer.pan) + 25.0).abs() < 0.05);
    assert!(matches!(vox.mixer.output, Route::Bus(_)));
    assert_eq!(vox.clips().len(), 1);
    let c0 = &vox.clips()[0];
    assert_eq!((c0.start, c0.length, c0.source_offset(), c0.time_locked), (24_000, 48_000, 4_800, true));
    assert!((c0.gain_db - 3.0).abs() < 0.05, "{}", c0.gain_db);
    assert_eq!((c0.fade_in.len, c0.fade_in.shape), (2_400, FadeShape::SCurve));
    assert_eq!((c0.fade_out.len, c0.fade_out.shape), (4_000, FadeShape::Linear));

    let drums = mt.session.track_by_name("Drums").unwrap_or_else(|| panic!("missing Drums"));
    assert!(drums.mixer.mute && drums.mixer.solo);
    assert_eq!(drums.clips().len(), 2);

    let bus = mt.session.track_by_name("Vox Bus").unwrap_or_else(|| panic!("missing Vox Bus"));
    assert_eq!(bus.kind, TrackKind::Aux);
    assert!((bus.mixer.volume_db + 3.0).abs() < 0.05, "{}", bus.mixer.volume_db);

    let master = mt.session.master().unwrap_or_else(|| panic!("missing master"));
    assert!((master.mixer.volume_db + 1.0).abs() < 0.05, "{}", master.mixer.volume_db);

    // Edit the session naturally: move the vocal clip, change track volume, unmute drums, save back to .sesx.
    let vox_id = vox.id;
    let drums_id = drums.id;
    mt.set_volume_db(vox_id, -2.5).unwrap_or_else(|e| panic!("{e}"));
    mt.set_mute(drums_id, false).unwrap_or_else(|e| panic!("{e}"));
    if let Some(c) = mt.session.track_mut(vox_id).and_then(|t| t.playlist_mut()).and_then(|p| p.clips.first_mut()) {
        c.start = 36_000;
        c.gain_db = -1.5;
    }
    let saved_path = root.join("DemoSong_edited.sesx");
    mt.save_to(&saved_path).unwrap_or_else(|e| panic!("{e}"));

    // Verify passthrough XML blocks survived verbatim in the saved .sesx!
    let saved_text = std::fs::read_to_string(&saved_path).unwrap_or_else(|e| panic!("{e}"));
    assert!(saved_text.contains("CustomEQ"), "track effectsRack must be preserved");
    assert!(saved_text.contains("ClipComp"), "clip effectsRack must be preserved");
    assert!(saved_text.contains("Default Output"), "audioDevice must be preserved");

    // Reopen the saved .sesx and verify every edit persisted cleanly!
    let (reopened, msgs2) = Multitrack::open_from(&saved_path).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(msgs2.len(), 1);
    let vox2 = reopened.session.track_by_name("Vocals").unwrap_or_else(|| panic!("missing Vocals"));
    assert!((vox2.mixer.volume_db + 2.5).abs() < 0.05);
    assert!(matches!(vox2.mixer.output, Route::Bus(_)), "bus route must survive save");
    assert_eq!(vox2.clips()[0].start, 36_000);
    assert!((vox2.clips()[0].gain_db + 1.5).abs() < 0.05);
    let drums2 = reopened.session.track_by_name("Drums").unwrap_or_else(|| panic!("missing Drums"));
    assert!(!drums2.mixer.mute);
    assert_eq!(reopened.session.markers.len(), 1);

    let _ = std::fs::remove_dir_all(&root);
}
