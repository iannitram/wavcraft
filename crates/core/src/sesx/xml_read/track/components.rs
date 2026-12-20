//! Helpers mapping SESX component and audio-parameter attributes onto raw tracks and clips.

use std::collections::HashMap;

use crate::sesx::convert::{auto_mode_from_sesx, channel_format_from_sesx, sesx_env_norm_to_db};
use crate::sesx::xml_read::attrs::attr_bool;
use crate::sesx::xml_read::component::{RawComponent, apply_fader_component, apply_mute_component, apply_pan_component};
use crate::sesx::xml_read::types::{RawClip, RawTrack};

/// Populate channel format, automation mode, solo, record-arm, and monitoring flags on `track`.
pub(super) fn apply_audio_params(track: &mut RawTrack, sa: &HashMap<String, String>) {
    if let Some(ch) = sa.get("audioChannelType") {
        track.format = channel_format_from_sesx(ch);
    }
    if let Some(am) = sa.get("automationMode") {
        track.auto_mode = auto_mode_from_sesx(am);
    }
    track.solo = attr_bool(sa, "solo", false);
    track.solo_safe = attr_bool(sa, "soloSafe", false);
    track.record_arm = attr_bool(sa, "recordArmed", false);
    track.input_monitor = attr_bool(sa, "monitoring", false);
}

/// Apply a parsed `clipGain` or `clipMute` component onto `clip`.
pub(super) fn apply_clip_component(clip: &mut RawClip, comp: &RawComponent) {
    match comp.id.as_str() {
        "clipGain" => {
            let (db, kfs) = apply_fader_component(comp);
            clip.gain_db = db;
            if kfs.len() >= 2 {
                clip.gain_env = kfs.into_iter().map(|k| (k.offset.max(0), sesx_env_norm_to_db(k.value))).collect();
                clip.gain_env.sort_by_key(|(at, _)| *at);
            }
        }
        "clipMute" => {
            let (muted, _) = apply_mute_component(comp);
            clip.muted = muted;
        }
        _ => {}
    }
}

/// Apply a parsed `trackFader`, `trackMute`, or `trackPan` component onto `track`.
pub(super) fn apply_track_component(track: &mut RawTrack, comp: &RawComponent) {
    match comp.id.as_str() {
        "trackFader" => {
            let (db, kfs) = apply_fader_component(comp);
            track.volume_db = db;
            track.vol_kfs = kfs;
        }
        "trackMute" => {
            let (muted, kfs) = apply_mute_component(comp);
            track.mute = muted;
            track.mute_kfs = kfs;
        }
        "trackPan" => {
            let (pan, kfs) = apply_pan_component(comp);
            track.pan_pct = pan;
            track.pan_kfs = kfs;
        }
        _ => {}
    }
}
