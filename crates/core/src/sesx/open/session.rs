//! Base session initialization and XMP marker import for `.sesx` sessions.

use soundcraft_model::time::{Range, SampleRate, TempoMap};
use soundcraft_model::{ChannelFormat, MarkerKind, Session, TrackId, TrackKind};

use crate::sesx::xml_read::{RawSesx, parse_xmp_markers};

pub(super) fn build_base_session(session_name: String, raw: &RawSesx) -> (Session, TrackId, SampleRate) {
    let rate = SampleRate::new(raw.sample_rate).unwrap_or(SampleRate::HZ_48000);
    let master_fmt = match raw.master_format {
        ChannelFormat::Surround51 => ChannelFormat::Surround51,
        _ => ChannelFormat::Stereo,
    };

    let mut session = Session::new(session_name, rate);
    session.bit_depth = raw.bit_depth;
    session.timecode_start = raw.smpte_start;
    session.edit.playhead = raw.playhead;
    if raw.sel_dur > 0 {
        session.edit.selection = Range::new(raw.sel_start, raw.sel_start.saturating_add(raw.sel_dur));
    }
    if raw.bpm.is_finite()
        && (10.0..=1000.0).contains(&raw.bpm)
        && let Ok(tm) = TempoMap::new(raw.bpm, u32::from(raw.beats_per_bar), u32::from(raw.note_length))
    {
        session.tempo = tm;
    }
    if let Some(o) = session.outputs.first_mut() {
        o.format = master_fmt;
    }
    let master_id = session.add_track(TrackKind::Master, master_fmt, Some("Mix"));
    (session, master_id, rate)
}

pub(super) fn import_xmp_markers(session: &mut Session, xmp_xml: Option<&str>, rate_hz: u32) {
    let Some(xmp) = xmp_xml else {
        return;
    };
    for (name, start, end, comment) in parse_xmp_markers(xmp, rate_hz) {
        let kind = if end > start { MarkerKind::Selection } else { MarkerKind::Marker };
        let mid = session.add_marker(&name, kind, start, end);
        if !comment.is_empty()
            && let Some(m) = session.markers.iter_mut().find(|m| m.id == mid)
        {
            m.comments = comment;
        }
    }
}
