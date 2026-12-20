//! Insert, marker, mixdown, and bounce-to-new-track commands for the Multitrack Editor.

use wavcraft_core::Document;
use wavcraft_core::mixdown::{MixdownOptions, render_to_buffer};
use wavcraft_core::multitrack::soundcraft_model::{ChannelFormat, ClipId, TrackId};
use wavcraft_core::multitrack::{MAX_IMPORT_SAMPLES, ModelBuffer, Multitrack};

use crate::multitrack_ui::MtView;
use crate::multitrack_ui::menu::dialogs::SilenceInsertForm;
use crate::multitrack_ui::menu::types::{MixScope, MtCmd, MtMarkerKind, MtRequest};

impl MtView {
    /// Handles insert, marker, mixdown, and bounce commands, returning `Ok(true)` when the command was consumed.
    pub(super) fn run_media_cmd(
        &mut self,
        cmd: &MtCmd,
        doc: Option<&Document>,
        sel: &[ClipId],
        track: Option<TrackId>,
        sel_range: Option<(i64, i64)>,
    ) -> Result<bool, String> {
        let e = |e: wavcraft_core::multitrack::MtError| e.to_string();
        match cmd {
            MtCmd::InsertSilence => {
                let Some(to) = self.target_track() else { return Err("add an audio track first".into()) };
                let at = self.mt.as_ref().map_or(0.0, Multitrack::playhead_seconds);
                self.silence_insert = Some(SilenceInsertForm { track: to, at_secs: at, duration_secs: 1.0 });
            }
            MtCmd::InsertFiles => {
                let Some(to) = self.target_track() else { return Err("add an audio track first".into()) };
                let at = self.mt.as_ref().map_or(0.0, Multitrack::playhead_seconds);
                if let Some(paths) = rfd::FileDialog::new()
                    .add_filter("Audio", &["wav", "wave", "bwf", "aif", "aiff", "flac", "mp3", "ogg", "m4a", "caf"])
                    .pick_files()
                {
                    self.checkpoint();
                    let r = self.insert_files_on_tracks_at(&paths, Some((to, at)));
                    self.drop_checkpoint_if_unchanged();
                    r?;
                }
            }
            MtCmd::InsertDocument => {
                let Some(d) = doc else { return Ok(true) };
                let Some(to) = self.target_track() else { return Err("add an audio track first".into()) };
                let Some(mt) = self.mt.as_mut() else { return Ok(true) };
                let at = mt.playhead_seconds();
                let cid = mt.add_clip_document(to, d, at).map_err(e)?;
                mt.bring_clips_to_front(&[cid]);
            }
            MtCmd::InsertOpenEntry(idx) => {
                let Some(to) = self.target_track() else { return Err("add an audio track first".into()) };
                let at = self.mt.as_ref().map_or(0.0, Multitrack::playhead_seconds);
                if let Some(entry) = self.last_open_files.get(*idx).cloned() {
                    if let Some(path) = entry.path.filter(|p| p.is_file()) {
                        self.checkpoint();
                        let r = self.insert_files_on_tracks_at(&[path], Some((to, at)));
                        self.drop_checkpoint_if_unchanged();
                        r?;
                    } else if let Some(doc_idx) = entry.doc_idx {
                        self.request = Some(MtRequest::InsertOpenDoc { doc_idx, track: to, at_secs: at });
                    }
                }
            }
            MtCmd::AddMarker(mk) => {
                let Some(mt) = self.mt.as_mut() else { return Err("no session is open".into()) };
                let ph = mt.session.edit.playhead;
                let rate = mt.session.sample_rate;
                match mk {
                    MtMarkerKind::Cue => {
                        mt.add_marker_at_playhead().map_err(e)?;
                    }
                    MtMarkerKind::Subclip => {
                        let (a, b) = sel_range.unwrap_or((ph, ph + i64::from(rate.hz())));
                        mt.add_typed_marker("subclip", "Subclip", a, b).map_err(e)?;
                    }
                    MtMarkerKind::CdTrack => {
                        let (a, b) = sel_range.unwrap_or((ph, ph));
                        mt.add_typed_marker("cd_track", "CD Track", a, b).map_err(e)?;
                    }
                    MtMarkerKind::CartTimer => {
                        let (a, b) = sel_range.unwrap_or((ph, ph));
                        mt.add_typed_marker("cart_timer", "Cart Timer", a, b).map_err(e)?;
                    }
                }
            }
            MtCmd::Mixdown(scope) | MtCmd::ExportMixdown(scope) => {
                let export = matches!(cmd, MtCmd::ExportMixdown(_));
                let (selected_only, range) = match scope {
                    MixScope::TimeSelection => (false, sel_range),
                    MixScope::SelectedClips => (true, None),
                    _ => (false, None),
                };
                self.request = Some(MtRequest::Mixdown { selected_only, range, export });
            }
            MtCmd::Bounce(scope) => self.run_bounce(*scope, sel, track, sel_range)?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Renders the requested bounce scope to a new buffer and inserts it on a freshly added track.
    fn run_bounce(&mut self, scope: MixScope, sel: &[ClipId], track: Option<TrackId>, sel_range: Option<(i64, i64)>) -> Result<(), String> {
        let Some(mt) = self.mt.as_mut() else { return Err("no session is open".into()) };
        let rate = mt.session.sample_rate;
        let e = |e: wavcraft_core::multitrack::MtError| e.to_string();
        let (only_clips, range) = match scope {
            MixScope::SelectedTrack => (track.and_then(|t| mt.session.track(t)).map(|t| t.clips().iter().map(|c| c.id).collect()), None),
            MixScope::TimeSelection => (None, sel_range),
            MixScope::SelectedClipsInTimeSelection => (Some(sel.to_vec()), sel_range),
            MixScope::SelectedClips | MixScope::EntireSession => (Some(sel.to_vec()), None),
        };
        let opts = MixdownOptions { only_clips, normalize_db: None, range, ..MixdownOptions::default() };
        let (planes, at) = render_to_buffer(&mt.session, &opts, MAX_IMPORT_SAMPLES).map_err(e)?;
        let format = match planes.len() {
            1 => ChannelFormat::Mono,
            6 => ChannelFormat::Surround51,
            _ => ChannelFormat::Stereo,
        };
        let name = match scope {
            MixScope::SelectedTrack => track.and_then(|t| mt.session.track(t)).map_or("Bounce".to_string(), |t| format!("{} Bounce", t.name)),
            _ => "Bounce".to_string(),
        };
        let new_track = mt.add_track_format(None, format).map_err(e)?;
        let audio = ModelBuffer { sample_rate: rate.hz(), channels: planes };
        let clip = mt.add_clip_buffer(new_track, &name, &format!("{name}.wav"), audio, rate.seconds(at)).map_err(e)?;
        self.selected = Some(new_track);
        self.select_clips(vec![clip]);
        Ok(())
    }
}
