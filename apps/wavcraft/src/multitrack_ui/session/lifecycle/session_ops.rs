//! Session opening, creation, and default-session bootstrap helpers on `MtView`.

use wavcraft_core::multitrack::soundcraft_model::{BitDepthSetting, ChannelFormat, TrackKind};
use wavcraft_core::multitrack::{MtError, Multitrack, bit_depth_from_bits};

use super::super::super::state::{MAX_ROW_H, MIN_ROW_H, MtView};

impl MtView {
    /// Open a session file (`.wcsession` or `.sesx`); missing media opens offline and is reported in `message`.
    pub fn open_session(&mut self, path: &std::path::Path) -> Result<usize, MtError> {
        if self.recorder.is_some() {
            let why = MtError("recording: stop it first (SREC stop) so the takes are placed, then open a session".into());
            self.message = Some(why.to_string());
            return Err(why);
        }
        match Multitrack::open_from(path) {
            Ok((mt, offline)) => {
                self.track_heights.clear();
                for t in &mt.session.tracks {
                    if matches!(t.kind, TrackKind::Audio | TrackKind::Aux) {
                        self.track_heights.insert(t.id, t.height.points().clamp(MIN_ROW_H, MAX_ROW_H));
                    }
                }
                let end_s = mt.end_seconds();
                self.mt = Some(mt);
                self.mark_saved();
                self.session_gen = self.session_gen.wrapping_add(1);
                self.transport.stop();
                self.selected = None;
                self.sel_clip = None;
                self.sel_clips.clear();
                self.rename = None;
                self.peak_cache.clear();
                self.clip_drag = None;
                self.clip_trim = None;
                self.scroll_x = 0.0;
                if end_s > 1.0 && self.last_lane_width > 100.0 {
                    self.px_per_sec = ((self.last_lane_width - 24.0) / (end_s as f32 * 1.05)).clamp(4.0, 120.0);
                }
                self.show = true;
                self.message = (!offline.is_empty()).then(|| format!("Opened with {} file(s) offline: {}", offline.len(), offline.join("; ")));
                Ok(offline.len())
            }
            Err(e) => {
                self.message = Some(format!("Could not open the session: {e}"));
                Err(e)
            }
        }
    }

    /// Create a new empty Multitrack session with the requested master channel format.
    pub(in super::super::super) fn create_with_master(
        &mut self,
        name: &str,
        rate: u32,
        depth: BitDepthSetting,
        master: ChannelFormat,
    ) -> Result<(), MtError> {
        if self.recorder.is_some() {
            return Err(MtError("recording: stop it first (SREC stop) so the takes are placed, then start a new session".into()));
        }
        self.mt = Some(Multitrack::new_with_master(name, rate, depth, master)?);
        self.session_gen = self.session_gen.wrapping_add(1);
        self.transport.stop();
        self.selected = None;
        self.sel_clips.clear();
        self.rename = None;
        self.peak_cache.clear();
        self.clip_drag = None;
        self.scroll_x = 0.0;
        self.show = true;
        self.mark_saved();
        Ok(())
    }

    /// Make sure a Multitrack session exists (creating a ready 48 kHz 32-bit float session with 6
    /// tracks when none is open) so clicking the Multitrack tab lands directly on a usable timeline.
    pub fn ensure_session(&mut self) {
        if self.mt.is_some() {
            return;
        }
        self.sessions_made += 1;
        let name = format!("Untitled Session {}", self.sessions_made);
        let depth = bit_depth_from_bits(32).unwrap_or_default();
        if self.create_with_master(&name, 48_000, depth, ChannelFormat::Stereo).is_ok()
            && let Some(mt) = &mut self.mt
        {
            for i in 1..=6 {
                let _ = mt.add_track(Some(&format!("Track {i}")), 2);
            }
            self.selected = mt.track_ids().first().copied();
        }
        self.mark_saved();
    }
}
