//! Command dispatch entry point and session, selection, track, insert, marker, and mixdown commands.

use wavcraft_core::Document;
use wavcraft_core::mixdown::{MixdownOptions, render_to_buffer};
use wavcraft_core::multitrack::soundcraft_model::{ChannelFormat, ClipId};
use wavcraft_core::multitrack::{MAX_IMPORT_SAMPLES, ModelBuffer, Multitrack};

use super::super::MtView;
use super::dialogs::{AddTracksForm, SessionPropsForm, SilenceInsertForm};
use super::types::{MixScope, MtCmd, MtMarkerKind, MtRequest, soundcraft_range};

impl MtView {
    /// Carry out a menu command; a refusal shows on the Multitrack bar.
    pub(crate) fn run_cmd(&mut self, cmd: MtCmd, doc: Option<&Document>) {
        let edits = cmd.edits();
        if edits {
            self.checkpoint();
        }
        let result = self.run_cmd_inner(cmd, doc);
        if edits {
            self.drop_checkpoint_if_unchanged();
        }
        match result {
            Ok(()) => self.message = None,
            Err(e) => self.message = Some(e),
        }
        self.sync_live_playback();
    }

    fn run_cmd_inner(&mut self, cmd: MtCmd, doc: Option<&Document>) -> Result<(), String> {
        let sel_range = self.selection_samples();
        let sel: Vec<ClipId> = self.sel_clips.clone();
        let focus = self.sel_clip.map(|(_, c)| c).or_else(|| sel.first().copied());
        let track = self.selected;
        let view = (self.scroll_x / self.px_per_sec.max(1.0), (self.scroll_x + self.last_lane_width) / self.px_per_sec.max(1.0));
        let Some(cmd) = self.try_run_edit_cmd(cmd, &sel, focus, track, sel_range)? else {
            return Ok(());
        };
        let Some(mt) = self.mt.as_mut() else { return Err("no session is open".into()) };
        let ph = mt.session.edit.playhead;
        let rate = mt.session.sample_rate;
        let e = |e: wavcraft_core::multitrack::MtError| e.to_string();
        match cmd {
            MtCmd::SelectAll => {
                let all = mt.session.all_clips().filter(|c| mt.clip_visible(c.id)).map(|c| c.id).collect();
                self.select_clips(all);
            }
            MtCmd::DeselectAll => self.select_clips(Vec::new()),
            MtCmd::AllClipsInTrack | MtCmd::NextClipInTrack | MtCmd::ClipsToEndOfTrack => {
                let Some(t) = track.and_then(|t| mt.session.track(t)) else { return Ok(()) };
                let clips = t.clips();
                let picked: Vec<ClipId> = match cmd {
                    MtCmd::AllClipsInTrack => clips.iter().map(|c| c.id).collect(),
                    MtCmd::NextClipInTrack => {
                        let after = focus.and_then(|f| clips.iter().find(|c| c.id == f)).map_or(ph - 1, |c| c.start);
                        clips.iter().find(|c| c.start > after).or(clips.first()).map(|c| c.id).into_iter().collect()
                    }
                    _ => clips.iter().filter(|c| c.end() > ph).map(|c| c.id).collect(),
                };
                self.select_clips(picked);
            }
            MtCmd::ClipsToStartOfSession => {
                let picked = mt.session.all_clips().filter(|c| c.start < ph).map(|c| c.id).collect();
                self.select_clips(picked);
            }
            MtCmd::ClipsToEndOfSession => {
                let picked = mt.session.all_clips().filter(|c| c.end() > ph).map(|c| c.id).collect();
                self.select_clips(picked);
            }
            MtCmd::ClipsOfType(t) => {
                let picked = mt.clips_of_type(t).into_iter().map(|(_, c)| c).collect();
                self.select_clips(picked);
            }
            MtCmd::SelectViewTime => mt.set_selection(f64::from(view.0), f64::from(view.1)).map_err(e)?,
            MtCmd::SelectAllTime => mt.set_selection(0.0, mt.end_seconds()).map_err(e)?,
            MtCmd::SelectAroundClips => {
                let spans: Vec<(i64, i64)> = sel.iter().filter_map(|c| mt.clip(*c)).map(|c| (c.start, c.end())).collect();
                if let (Some(a), Some(b)) = (spans.iter().map(|s| s.0).min(), spans.iter().map(|s| s.1).max()) {
                    mt.session.edit.selection = soundcraft_range(a, b);
                }
            }
            MtCmd::ClearTimeSelection => mt.session.edit.selection = soundcraft_range(ph, ph),
            MtCmd::GroupClips => {
                mt.group_clips(&sel).map_err(e)?;
            }
            MtCmd::SuspendGroups => self.suspend_groups = !self.suspend_groups,
            MtCmd::RemoveFromGroup => {
                if let Some(c) = focus {
                    mt.remove_from_group(c);
                }
            }
            MtCmd::Ungroup => mt.ungroup_clips(&sel),
            MtCmd::AddTrack(format) => {
                mt.add_track_format(None, format).map_err(e)?;
            }
            MtCmd::AddBus(format) => {
                mt.add_bus_track(None, format).map_err(e)?;
            }
            MtCmd::AddVideoTrack => {
                mt.add_video_track(None).map_err(e)?;
            }
            MtCmd::AddTracks => self.add_tracks = Some(AddTracksForm { count: 1, format: ChannelFormat::Stereo, bus: false }),
            MtCmd::DeleteEmptyTracks => {
                mt.delete_empty_tracks();
            }
            MtCmd::DeleteSelectedTrack => {
                if let Some(t) = track {
                    mt.remove_track(t).map_err(e)?;
                    self.selected = None;
                    self.sel_clips.retain(|c| mt.clip(*c).is_some());
                }
            }
            MtCmd::DuplicateSelectedTrack => {
                if let Some(t) = track {
                    let new = mt.duplicate_track(t).map_err(e)?;
                    if let Some(h) = self.track_heights.get(&t).copied() {
                        self.track_heights.insert(new, h);
                    }
                }
            }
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
                let Some(d) = doc else { return Ok(()) };
                let Some(to) = self.target_track() else { return Err("add an audio track first".into()) };
                let Some(mt) = self.mt.as_mut() else { return Ok(()) };
                let at = mt.playhead_seconds();
                let cid = mt.add_clip_document(to, d, at).map_err(e)?;
                mt.bring_clips_to_front(&[cid]);
            }
            MtCmd::InsertOpenEntry(idx) => {
                let Some(to) = self.target_track() else { return Err("add an audio track first".into()) };
                let at = self.mt.as_ref().map_or(0.0, Multitrack::playhead_seconds);
                if let Some(entry) = self.last_open_files.get(idx).cloned() {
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
            MtCmd::AddMarker(mk) => match mk {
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
            },
            MtCmd::Mixdown(scope) | MtCmd::ExportMixdown(scope) => {
                let export = matches!(cmd, MtCmd::ExportMixdown(_));
                let (selected_only, range) = match scope {
                    MixScope::TimeSelection => (false, sel_range),
                    MixScope::SelectedClips => (true, None),
                    _ => (false, None),
                };
                self.request = Some(MtRequest::Mixdown { selected_only, range, export });
            }
            MtCmd::Bounce(scope) => {
                let (only_clips, range) = match scope {
                    MixScope::SelectedTrack => (track.and_then(|t| mt.session.track(t)).map(|t| t.clips().iter().map(|c| c.id).collect()), None),
                    MixScope::TimeSelection => (None, sel_range),
                    MixScope::SelectedClipsInTimeSelection => (Some(sel.clone()), sel_range),
                    MixScope::SelectedClips | MixScope::EntireSession => (Some(sel.clone()), None),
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
            }
            MtCmd::SessionProperties => {
                let (beats, beat_unit) = mt.time_signature();
                self.session_props = Some(SessionPropsForm { name: mt.name().to_string(), tempo: mt.tempo_bpm(), beats, beat_unit });
            }
            _ => {}
        }
        Ok(())
    }
}
