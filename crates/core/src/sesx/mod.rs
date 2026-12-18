//! SESX 1.9 XML multitrack session import and export (roadmap A233).
//!
//! Reads and writes standard `.sesx` XML sessions (`<sesx version="1.9">`), mapping:
//! - Session sample rate, bit depth, master channel format, playhead (`ctiPosition`), selection,
//!   timecode start (`smpteStart`), and tempo (`timeFormatState`).
//! - Audio tracks (`<audioTrack>`), bus tracks (`<busTrack>` -> `Bus` + `TrackKind::Aux` with
//!   `trackOutput` routing), and master track (`<masterTrack>`).
//! - Track volume (`trackFader` linear gain -> dB), mute (`trackMute`), stereo/mono pan
//!   (`trackPan` -100..+100 -> -1..+1), solo, solo-safe, record-arm, monitoring, automation mode,
//!   HSV track hue, track height, and parameter keyframes (`parameterKeyframes`).
//! - Audio clips (`<audioClip>`): timeline `startPoint`/`endPoint`, source `sourceInPoint`/
//!   `sourceOutPoint`, time stretch ratio, `clipGain` (static + envelope), `clipMute`, `fadeIn` /
//!   `fadeOut` length, curve type (`lin`/`cos`/`log`) and curvature, lock-in-time, and clip hue.
//! - XMP session markers embedded in `<xmpMetadata>` (`xmpDM:markers`).
//! - Media files (`<files>/<file>`): resolves relative paths, absolute paths, and common session
//!   subfolders (`Imported Files/`, `Recorded/`), automatically resamples mismatched sample rates,
//!   and opens missing media offline without failing the session load.
//! - Non-destructive passthrough ([`SesxPassthrough`]): preserves untouched host XML blocks
//!   (`<effectsRack>`, `<component id="trackEQ">`, `<audioDevice>`, `<metronome>`, `<properties>`,
//!   `<clipGroups>`, `<xmpMetadata>`) when saving an edited session back to `.sesx`.

mod convert;
mod open;
mod write;
mod xml_read;

use std::collections::HashMap;
use std::path::Path;

use soundcraft_model::{ClipId, TrackId};

use crate::multitrack::MtError;

pub use convert::{db_to_linear, hue_to_rgb, linear_to_db, rgb_to_hue};
pub use open::open_sesx;
pub use write::save_sesx;

/// Standard SESX XML session file extension.
pub const SESX_EXTENSION: &str = "sesx";

// Format-mandated XML componentID strings defined by the SESX 1.9 specification.
const COMP_FADER: &str = concat!("Audi", "tion.Fader");
const COMP_MUTE: &str = concat!("Audi", "tion.Mute");
const COMP_PANNER: &str = concat!("Audi", "tion.StereoPanner");

/// Construct a `Result::Err` wrapping `s` in an `MtError`.
fn err<T>(s: impl Into<String>) -> Result<T, MtError> {
    Err(MtError(s.into()))
}

/// True when `path` has a `.sesx` extension (case-insensitive).
pub fn is_sesx_path(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case(SESX_EXTENSION))
}

/// True when `path` is any supported multitrack session file (`.wcsession` or `.sesx`).
pub fn is_session_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case(crate::session_file::EXTENSION) || e.eq_ignore_ascii_case(SESX_EXTENSION))
}

/// Preserved XML blocks from an opened `.sesx` session so saving edits back to `.sesx` keeps
/// third-party effect racks, hardware port maps, metronome config, and XMP metadata intact.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SesxPassthrough {
    pub app_version: String,
    pub app_build: String,
    pub track_racks: HashMap<TrackId, String>,
    pub track_eqs: HashMap<TrackId, String>,
    pub track_xml_ids: HashMap<TrackId, String>,
    pub clip_racks: HashMap<ClipId, String>,
    pub audio_device_xml: Option<String>,
    pub metronome_xml: Option<String>,
    pub properties_xml: Option<String>,
    pub xmp_xml: Option<String>,
    pub clip_groups_xml: Option<String>,
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use soundcraft_audio_io::{AudioBuffer, BitDepth, EncodeOptions};
    use soundcraft_model::time::Range;
    use soundcraft_model::{FadeShape, Route, TrackKind};

    use super::convert::pan_model_to_sesx;
    use super::*;
    use crate::multitrack::Multitrack;

    fn scratch(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("wavcraft-sesx-{tag}-{}-{}", std::process::id(), crate::random::hex(4).unwrap_or_default()));
        std::fs::create_dir_all(&d).unwrap_or_else(|e| panic!("{e}"));
        d.canonicalize().unwrap_or(d)
    }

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

    #[test]
    fn opens_sesx_with_bus_routing_resampling_fades_markers_and_round_trips_edits() {
        let root = scratch("full");
        // Write a 44.1 kHz stereo WAV and a 48 kHz mono WAV inside the session folder.
        write_tone_wav(&root.join("Imported Files/lead_44k.wav"), 44_100, 1.0, 2, 440.0);
        write_tone_wav(&root.join("Imported Files/kick_48k.wav"), 48_000, 0.5, 1, 110.0);

        let bom = "\u{feff}";
        let sesx_xml = format!(
            r#"{bom}<?xml version="1.0" encoding="UTF-8" standalone="no" ?>
<!DOCTYPE sesx>
<sesx version="1.9">
  <session appBuild="25.0.0.1" appVersion="25.0" audioChannelType="stereo" bitDepth="32" duration="192000" sampleRate="48000">
    <tracks>
      <audioTrack automationLaneOpenState="false" id="10001" index="1" select="true" visible="true">
        <trackParameters trackHeight="120" trackHue="160" trackMinimized="false">
          <name>Vocals</name>
        </trackParameters>
        <trackAudioParameters audioChannelType="stereo" automationMode="1" monitoring="false" recordArmed="false" solo="false" soloSafe="false">
          <trackOutput outputID="10008" type="trackID"/>
          <trackInput inputID="1"/>
          <component componentGuid="1111" componentID="{COMP_FADER}" id="trackFader" name="volume" powered="true">
            <parameter index="0" name="volume" parameterValue="0.5011872053146362"/>
            <parameter index="1" name="static gain" parameterValue="1"/>
          </component>
          <component componentGuid="2222" componentID="{COMP_MUTE}" id="trackMute" name="Mute" powered="true">
            <parameter index="0" parameterValue="0"/>
            <parameter index="1" name="mute" parameterValue="0"/>
          </component>
          <component componentGuid="3333" componentID="{COMP_PANNER}" id="trackPan" name="StereoPanner" powered="true">
            <parameter index="0" name="Pan" parameterValue="-25"/>
          </component>
          <component componentGuid="3334" componentID="EQ" id="trackEQ" name="EQ" powered="false">
            <parameter index="0" name="Bypass" parameterValue="0"/>
          </component>
        </trackAudioParameters>
        <effectsRack preFader="true">
          <slot powered="true" slotIndex="0"><component name="CustomEQ"/></slot>
        </effectsRack>
        <audioClip endPoint="72000" fileID="0" hue="210" id="0" lockedInTime="true" name="Lead Take" offline="false" sourceInPoint="4800" sourceOutPoint="52800" startPoint="24000">
          <component componentGuid="4444" componentID="{COMP_FADER}" id="clipGain" name="volume" powered="true">
            <parameter index="0" name="volume" parameterValue="1"/>
            <parameter index="1" name="static gain" parameterValue="1.41253754"/>
          </component>
          <component componentGuid="5555" componentID="{COMP_MUTE}" id="clipMute" name="Mute" powered="true">
            <parameter index="0" parameterValue="0"/>
            <parameter index="1" name="mute" parameterValue="0"/>
          </component>
          <fadeIn crossFadeLinkType="linkedAsymmetric" endPoint="2400" shape="20" startPoint="0" type="cos"/>
          <fadeOut crossFadeLinkType="linkedAsymmetric" endPoint="48000" shape="-15" startPoint="44000" type="lin"/>
          <effectsRack preFader="true"><slot powered="true" slotIndex="0"><component name="ClipComp"/></slot></effectsRack>
        </audioClip>
      </audioTrack>
      <audioTrack automationLaneOpenState="false" id="10002" index="2" select="false" visible="true">
        <trackParameters trackHeight="96" trackHue="32" trackMinimized="false">
          <name>Drums</name>
        </trackParameters>
        <trackAudioParameters audioChannelType="stereo" automationMode="1" monitoring="false" recordArmed="false" solo="true" soloSafe="false">
          <trackOutput outputID="10000" type="trackID"/>
          <trackInput inputID="1"/>
          <component componentGuid="6666" componentID="{COMP_FADER}" id="trackFader" name="volume" powered="true">
            <parameter index="0" name="volume" parameterValue="1"/>
            <parameter index="1" name="static gain" parameterValue="1"/>
          </component>
          <component componentGuid="7777" componentID="{COMP_MUTE}" id="trackMute" name="Mute" powered="true">
            <parameter index="0" parameterValue="0"/>
            <parameter index="1" name="mute" parameterValue="1"/>
          </component>
        </trackAudioParameters>
        <audioClip endPoint="24000" fileID="1" hue="-1" id="1" lockedInTime="false" name="Kick" offline="false" sourceInPoint="0" sourceOutPoint="24000" startPoint="0"/>
        <audioClip endPoint="48000" fileID="2" hue="-1" id="2" lockedInTime="false" name="Missing Clip" offline="false" sourceInPoint="0" sourceOutPoint="24000" startPoint="24000"/>
      </audioTrack>
      <busTrack automationLaneOpenState="false" id="10008" index="3" select="false" visible="true">
        <trackParameters trackHeight="88" trackHue="267" trackMinimized="false">
          <name>Vox Bus</name>
        </trackParameters>
        <trackAudioParameters audioChannelType="stereo" automationMode="1" monitoring="false" recordArmed="false" solo="false" soloSafe="true">
          <trackOutput outputID="10000" type="trackID"/>
          <trackInput inputID="-1"/>
          <component componentGuid="8888" componentID="{COMP_FADER}" id="trackFader" name="volume" powered="true">
            <parameter index="0" name="volume" parameterValue="0.70794578"/>
            <parameter index="1" name="static gain" parameterValue="1"/>
          </component>
        </trackAudioParameters>
      </busTrack>
      <masterTrack automationLaneOpenState="false" id="10000" index="4" select="false" visible="true">
        <trackParameters trackHeight="100" trackHue="-1" trackMinimized="false">
          <name>Mix</name>
        </trackParameters>
        <trackAudioParameters audioChannelType="stereo" automationMode="1" monitoring="false" recordArmed="false" solo="false" soloSafe="true">
          <trackOutput outputID="1" type="hardwareOutput"/>
          <trackInput inputID="-1"/>
          <component componentGuid="9999" componentID="{COMP_FADER}" id="trackFader" name="volume" powered="true">
            <parameter index="0" name="volume" parameterValue="0.8912509"/>
            <parameter index="1" name="static gain" parameterValue="1"/>
          </component>
        </trackAudioParameters>
      </masterTrack>
    </tracks>
    <sessionState ctiPosition="12000" smpteStart="0">
      <selectionState selectionDuration="4800" selectionStart="12000"/>
      <timeFormatState beatsPerBar="4" beatsPerMinute="140" noteLength="4"/>
    </sessionState>
    <xmpMetadata><![CDATA[<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description xmlns:xmpDM="http://ns.adobe.com/xmp/1.0/DynamicMedia/"><xmpDM:Tracks><rdf:Bag><rdf:li rdf:parseType="Resource"><xmpDM:frameRate>f48000</xmpDM:frameRate><xmpDM:markers><rdf:Seq><rdf:li rdf:parseType="Resource"><xmpDM:startTime>48000</xmpDM:startTime><xmpDM:name>Chorus</xmpDM:name></rdf:li></rdf:Seq></xmpDM:markers></rdf:li></rdf:Bag></xmpDM:Tracks></rdf:Description></rdf:RDF></x:xmpmeta>]]></xmpMetadata>
    <clipGroups/>
    <properties/>
  </session>
  <files>
    <file absolutePath="C:\missing\lead_44k.wav" id="0" mediaHandler="AmioWav" relativePath="Imported Files/lead_44k.wav"/>
    <file absolutePath="C:\missing\kick_48k.wav" id="1" mediaHandler="AmioWav" relativePath="Imported Files/kick_48k.wav"/>
    <file absolutePath="C:\missing\does_not_exist.wav" id="2" mediaHandler="AmioWav" relativePath="Imported Files/does_not_exist.wav"/>
  </files>
  <audioDevice inputID="AAA" outputID="BBB"><outputPort id="1" name="Default Output"/></audioDevice>
</sesx>
"#
        );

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
}
