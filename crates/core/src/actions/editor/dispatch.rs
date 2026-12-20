use std::ops::Range;
use std::sync::Arc;

use crate::diagnostics::silence::{SilenceError, SilenceParams};
use crate::diagnostics::{declick, declip};
use crate::doc::edit::{self, ChannelMask, EditError, PasteAt};
use crate::effects::{self, FadeCurve, FadeDir};

use super::super::catalog::{ActionId, action, clipboard_index, repeatable, toggle_snap};
use super::{Editor, Outcome, Repeat};

impl Editor {
    /// Run `id` on `selection`. A disabled action does nothing and says why.
    pub fn run(&mut self, id: ActionId, selection: Range<u64>) -> Result<Outcome, EditError> {
        self.run_with(id, selection, None)
    }

    pub(in crate::actions) fn run_with(&mut self, id: ActionId, selection: Range<u64>, params: Option<Vec<f64>>) -> Result<Outcome, EditError> {
        let len = self.len();
        let sel = selection.start.min(len)..selection.end.min(len);
        let unchanged = |selection: Range<u64>| Ok(Outcome { doc_changed: false, selection, message: None });
        if !self.enabled(id, &sel) {
            return Ok(Outcome { doc_changed: false, selection: sel, message: Some(format!("{} is not available now", action(id).menu)) });
        }
        if repeatable(id) {
            self.last = Some(Repeat::Action(id));
        }
        match id {
            ActionId::RepeatLast => return self.repeat(sel),
            ActionId::SnapToggle
            | ActionId::SnapZeroToggle
            | ActionId::SnapRulerCoarseToggle
            | ActionId::SnapRulerFineToggle
            | ActionId::SnapEdgesToggle
            | ActionId::SnapMarkersToggle => {
                return Ok(Outcome { doc_changed: false, selection: sel, message: toggle_snap(&mut self.snap, id) });
            }
            ActionId::ToggleChannel(n) => return Ok(self.toggle_channel(usize::from(n), sel)),
            ActionId::DeleteSilence => {
                return match self.delete_silence(sel.clone(), &SilenceParams::default()) {
                    Ok(done) => Ok(done.outcome),
                    Err(SilenceError::Edit(e)) => Err(e),
                    // A refusal changes nothing and says why.
                    Err(why) => Ok(Outcome { doc_changed: false, selection: sel, message: Some(format!("Delete Silence: {why}")) }),
                };
            }
            ActionId::ZeroInward
            | ActionId::ZeroOutward
            | ActionId::ZeroLeftToLeft
            | ActionId::ZeroLeftToRight
            | ActionId::ZeroRightToLeft
            | ActionId::ZeroRightToRight => return self.zero_crossings(id, sel),
            _ => {}
        }
        let doc = self.history.current().clone();
        let (xf, channels) = (self.crossfades, self.channels.within(doc.channel_count()));
        let whole_if_empty = |r: &Range<u64>| if r.start < r.end { r.clone() } else { 0..len };
        let edit = match id {
            ActionId::Undo | ActionId::Redo => {
                let moved = if id == ActionId::Undo { self.history.undo() } else { self.history.redo() };
                let new_len = self.len();
                let selection = sel.start.min(new_len)..sel.end.min(new_len);
                return Ok(Outcome { doc_changed: moved.is_some(), selection, message: None });
            }
            ActionId::Copy => {
                let clip = edit::copy(&doc, whole_if_empty(&sel), channels)?;
                self.set_clipboard(clip);
                return unchanged(sel);
            }
            ActionId::Cut => {
                let range = whole_if_empty(&sel);
                let (e, clip) = edit::cut(&doc, range.clone(), channels, xf)?;
                self.set_clipboard(clip);
                let at = if e.state.len_frames() < len { range.start..range.start } else { range };
                (e, at)
            }
            ActionId::Paste => {
                let Some(clip) = self.clipboard().cloned() else { return unchanged(sel) };
                let at = if sel.start < sel.end { PasteAt::Replace(sel.clone()) } else { PasteAt::Insert(sel.start) };
                let e = edit::paste(&doc, at, &clip, channels, xf)?;
                // The pasted audio ends up selected.
                let pasted = clip.len_frames();
                (e, sel.start..sel.start + pasted)
            }
            ActionId::Clipboard1 | ActionId::Clipboard2 | ActionId::Clipboard3 | ActionId::Clipboard4 | ActionId::Clipboard5 => {
                self.current_clipboard = clipboard_index(id).unwrap_or(0);
                let msg = format!("Clipboard {} is current", self.current_clipboard + 1);
                return Ok(Outcome { doc_changed: false, selection: sel, message: Some(msg) });
            }
            ActionId::Delete => {
                let e = edit::delete(&doc, sel.clone(), channels, xf)?;
                let at = if e.state.len_frames() < len { sel.start..sel.start } else { sel.clone() };
                (e, at)
            }
            ActionId::Silence => (edit::silence(&doc, sel.clone(), channels, xf)?, sel.clone()),
            ActionId::Crop => {
                let e = edit::crop(&doc, sel.clone(), channels, xf)?;
                let new_len = e.state.len_frames();
                let at = if new_len < len { 0..new_len } else { sel.clone() };
                (e, at)
            }
            ActionId::Effect(i) => {
                let Some(effect) = effects::all().get(usize::from(i)) else { return unchanged(sel) };
                let cancel = std::sync::atomic::AtomicBool::new(false);
                let params = params.unwrap_or_else(|| effects::Params::defaults(*effect));
                let e = effects::apply(*effect, &params, &doc, sel.clone(), channels, xf, &cancel)?;
                self.last = Some(Repeat::Effect(i, params));
                (e, sel.clone())
            }
            ActionId::DeClip => {
                let defaults = declip::Params::default();
                let v = params.unwrap_or_else(|| vec![defaults.threshold_db, f64::from(defaults.min_run)]);
                let min_run = match v.get(1) {
                    Some(m) if m.fract() == 0.0 && *m >= 0.0 && *m <= f64::from(u32::MAX) => *m as u32,
                    _ => return Err(EditError::Io(std::io::Error::new(std::io::ErrorKind::InvalidInput, "min_run must be a whole number"))),
                };
                let p = declip::Params { threshold_db: v.first().copied().unwrap_or(f64::NAN), min_run };
                let cancel = std::sync::atomic::AtomicBool::new(false);
                let r = declip::declip(&doc, sel.clone(), channels, &p, xf, &cancel)?;
                self.last = Some(Repeat::DeClip(v));
                (r.edit, sel.clone())
            }
            ActionId::DeClick => {
                let d = declick::Params::default();
                let v = params.unwrap_or_else(|| vec![d.sensitivity, d.max_width_ms]);
                let p = declick::Params::from_list(&v);
                let cancel = std::sync::atomic::AtomicBool::new(false);
                let r = declick::declick(&doc, sel.clone(), channels, &p, xf, &cancel)?;
                self.last = Some(Repeat::DeClick(v));
                (r.edit, sel.clone())
            }
            ActionId::AutoClick => {
                let d = declick::AutoParams::default();
                let v = params.unwrap_or_else(|| vec![d.threshold, d.complexity]);
                let p = declick::AutoParams::from_list(&v);
                let cancel = std::sync::atomic::AtomicBool::new(false);
                let r = declick::auto_click_remove(&doc, sel.clone(), channels, &p, xf, &cancel)?;
                self.last = Some(Repeat::AutoClick(v));
                (r.edit, sel.clone())
            }
            ActionId::Reverse
            | ActionId::Amplify
            | ActionId::Normalize
            | ActionId::FadeInLinear
            | ActionId::FadeInCosine
            | ActionId::FadeOutLinear
            | ActionId::FadeOutCosine => {
                let range = whole_if_empty(&sel);
                let e = match id {
                    ActionId::Reverse => effects::reverse(&doc, range, channels, xf)?,
                    ActionId::Amplify => effects::amplify(&doc, range, channels, self.params.amplify_db, xf)?,
                    ActionId::Normalize => effects::normalize(&doc, range, channels, self.params.normalize_db, xf)?,
                    ActionId::FadeInLinear => effects::fade(&doc, range, channels, FadeDir::In, FadeCurve::Linear, xf)?,
                    ActionId::FadeInCosine => effects::fade(&doc, range, channels, FadeDir::In, FadeCurve::RaisedCosine, xf)?,
                    ActionId::FadeOutLinear => effects::fade(&doc, range, channels, FadeDir::Out, FadeCurve::Linear, xf)?,
                    _ => effects::fade(&doc, range, channels, FadeDir::Out, FadeCurve::RaisedCosine, xf)?,
                };
                (e, sel.clone())
            }
            ActionId::CaptureNoisePrint => {
                let print = crate::noise::capture(&doc, sel.clone()).map_err(|why| EditError::Io(std::io::Error::new(std::io::ErrorKind::InvalidInput, why)))?;
                let message = format!(
                    "Noise print captured: {:.2} s, {} channel(s), {} frames averaged",
                    (sel.end - sel.start) as f64 / f64::from(doc.sample_rate().max(1)),
                    print.density.len(),
                    print.frames
                );
                crate::noise::set_current(print);
                return Ok(Outcome { doc_changed: false, selection: sel, message: Some(message) });
            }
            ActionId::SelectAll => return unchanged(0..len),
            ActionId::SelectToStart => return unchanged(crate::view::select_to_start(&sel, len)),
            ActionId::SelectToEnd => return unchanged(crate::view::select_to_end(&sel, len)),
            ActionId::BothChannels => {
                self.channels = ChannelMask::ALL;
                return Ok(Outcome { doc_changed: false, selection: sel, message: Some("Editing both channels".to_string()) });
            }
            ActionId::DeselectAll | ActionId::ClearTimeSelection => return unchanged(sel.start..sel.start),
            ActionId::CursorToStart => return unchanged(0..0),
            ActionId::CursorToEnd => return unchanged(len..len),
            ActionId::MarkerAdd => {
                // A selection makes a range marker; otherwise a point at the cursor.
                let Some(markers) = doc.markers().with_added(sel.clone(), None) else {
                    return Ok(Outcome { doc_changed: false, selection: sel, message: Some("There is a marker here already".to_string()) });
                };
                self.history.push_markers("Add Marker", Arc::new(markers));
                // Markers draw over the same audio: the views need no rebuild.
                return Ok(Outcome { doc_changed: false, selection: sel, message: Some("Add Marker".to_string()) });
            }
            ActionId::MarkerDelete => {
                let ids = doc.markers().touched(&sel);
                let Some(markers) = doc.markers().without(&ids) else { return Ok(Outcome { doc_changed: false, selection: sel, message: Some("No marker here".to_string()) }) };
                self.history.push_markers("Delete Marker", Arc::new(markers));
                return Ok(Outcome { doc_changed: false, selection: sel, message: Some("Delete Marker".to_string()) });
            }
            ActionId::MarkerToRange | ActionId::MarkerToPoint => {
                let to_range = id == ActionId::MarkerToRange;
                let found = doc.markers().touched_kind(&sel, to_range).first().copied();
                let extent = found.and_then(|i| doc.markers().iter().find(|m| m.id == i)).map(|m| if to_range { sel.clone() } else { m.start..m.start });
                let changed = found.zip(extent).and_then(|(i, r)| doc.markers().with_extent(i, r));
                let label = if to_range { "Convert Marker to Range" } else { "Convert Marker to Point" };
                let Some(markers) = changed else { return Ok(Outcome { doc_changed: false, selection: sel, message: Some(format!("{label} is not available now")) }) };
                self.history.push_markers(label, Arc::new(markers));
                return Ok(Outcome { doc_changed: false, selection: sel, message: Some(label.to_string()) });
            }
            ActionId::MarkerNext | ActionId::MarkerPrev => {
                let m = doc.markers();
                let to = if id == ActionId::MarkerNext { m.next_after(sel.start) } else { m.prev_before(sel.start) };
                return unchanged(to.map_or(sel.clone(), |f| f..f));
            }
            ActionId::CopyToNew
            | ActionId::PasteToNew
            | ActionId::CloseAll
            | ActionId::SaveAll
            | ActionId::InsertSilence
            | ActionId::InsertFile
            | ActionId::SelectCurrentView
            | ActionId::SetIn
            | ActionId::SetOut
            | ActionId::ZoomIn
            | ActionId::ZoomOut
            | ActionId::ZoomToSelection
            | ActionId::ZoomOutFull
            | ActionId::ViewSyncSelection
            | ActionId::ViewSyncZoom
            | ActionId::ViewSyncPlayhead
            | ActionId::ViewFaceStudio
            | ActionId::ViewFacePodcast
            | ActionId::PlayheadPrev
            | ActionId::PlayheadNext
            | ActionId::ExtractChannels
            | ActionId::ExportRanges
            | ActionId::ToolSelect
            | ActionId::ToolHand
            | ActionId::ToolZoom
            | ActionId::ToolMarquee
            | ActionId::ToolLasso
            | ActionId::TimeDecimal
            | ActionId::TimeCompact
            | ActionId::TimeSamples
            | ActionId::TimeSmpte24
            | ActionId::TimeSmpte25
            | ActionId::TimeSmpte2997Df
            | ActionId::TimeSmpte2997Ndf
            | ActionId::TimeSmpte30
            | ActionId::TimeSmpte5994
            | ActionId::TimeCustom
            | ActionId::TimeCd75
            | ActionId::TimeBarsBeats
            | ActionId::EditTempo
            | ActionId::SnapFrames
            | ActionId::SnapToggle
            | ActionId::SnapZeroToggle
            | ActionId::SnapRulerCoarseToggle
            | ActionId::SnapRulerFineToggle
            | ActionId::SnapEdgesToggle
            | ActionId::SnapMarkersToggle
            | ActionId::ConvertSampleType
            | ActionId::InterpretSampleRate
            | ActionId::ToggleChannel(_)
            | ActionId::GotoTime
            // Repeat, Delete Silence and the zero-crossing adjusts returned above.
            | ActionId::DeleteSilence
            | ActionId::Play
            | ActionId::Pause
            | ActionId::Stop
            | ActionId::ToggleLoop
            | ActionId::ToggleSkipSelection
            | ActionId::ToggleReturnOnStop
            | ActionId::ToggleAutoScroll
            | ActionId::FollowPage
            | ActionId::FollowCenter
            | ActionId::Rewind
            | ActionId::FastForward
            | ActionId::ToggleRoll
            | ActionId::ShuttleBack
            | ActionId::ShuttleStop
            | ActionId::ShuttleForward
            | ActionId::ZoomAmpIn
            | ActionId::ZoomAmpOut
            | ActionId::ZoomAmpReset
            | ActionId::ZoomInAtIn
            | ActionId::ZoomInAtOut
            | ActionId::ZoomPreset1
            | ActionId::ZoomPreset2
            | ActionId::ZoomPreset3
            | ActionId::ZoomPreset4
            | ActionId::ZoomPreset5
            | ActionId::SpectralResolutionUp
            | ActionId::SpectralResolutionDown
            | ActionId::SpectralScaleMoreLog
            | ActionId::SpectralScaleMoreLinear
            | ActionId::SpectralScaleFullLog
            | ActionId::SpectralScaleFullLinear
            | ActionId::ViewSpectralToggle
            | ActionId::ChannelsLayered
            | ActionId::ChannelsStacked
            // Repeat and the zero-crossing adjusts returned above.
            | ActionId::RepeatLastDialog
            | ActionId::MeterInputToggle
            | ActionId::MeterInputArm
            | ActionId::MicCheck
            | ActionId::RepeatLast
            | ActionId::StatsShow
            | ActionId::StatsGotoPeak
            | ActionId::StatsNextClip
            | ActionId::StatsPrevClip
            | ActionId::EpisodeCheck
            | ActionId::CheckNext
            | ActionId::CheckPrev
            | ActionId::TranscriptRun
            | ActionId::TranscriptFind
            | ActionId::TranscriptFindNext
            | ActionId::TranscriptFindPrev
            | ActionId::TranscriptExportText
            | ActionId::TranscriptExportSrt
            | ActionId::ToggleMatchPanel
            | ActionId::WindowMaximizePanel
            | ActionId::ZeroInward
            | ActionId::ZeroOutward
            | ActionId::ZeroLeftToLeft
            | ActionId::ZeroLeftToRight
            | ActionId::ZeroRightToLeft
            | ActionId::ZeroRightToRight => return unchanged(sel),
            ActionId::LeftChannel | ActionId::RightChannel => {
                let ch = usize::from(id == ActionId::RightChannel);
                self.channels =
                    if self.channels.within(doc.channel_count()) == ChannelMask::only(ch) { ChannelMask::ALL } else { ChannelMask::only(ch) };
                let msg = if self.channels == ChannelMask::ALL {
                    "Editing both channels".to_string()
                } else {
                    format!("Editing the {} channel only", ["left", "right"][ch])
                };
                return Ok(Outcome { doc_changed: false, selection: sel, message: Some(msg) });
            }
        };
        let (edit, selection) = edit;
        let changed = !edit.is_noop();
        let label = edit.label.clone();
        self.history.push_edit(edit);
        let new_len = self.len();
        Ok(Outcome { doc_changed: changed, selection: selection.start.min(new_len)..selection.end.min(new_len), message: changed.then_some(label) })
    }
}
