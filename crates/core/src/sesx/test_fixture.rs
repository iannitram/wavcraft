//! XML fixture for SESX round-trip unit tests.

use super::{COMP_FADER, COMP_MUTE, COMP_PANNER};

/// Build a representative SESX 1.9 XML document with bus routing, fades, racks, and XMP markers.
pub(super) fn demo_sesx_xml() -> String {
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
    sesx_xml
}
