use std::ops::Range;
use std::sync::Arc;

use crate::diagnostics::silence::{SilenceError, SilenceParams};
use crate::diagnostics::{declick, declip};
use crate::doc::edit::{self, ChannelMask, Clip, Crossfades, EditError, PasteAt};
use crate::doc::history::History;
use crate::effects::{self, EffectParams, FadeCurve, FadeDir};
use crate::snap::{self, SnapSettings};

use super::catalog::{ActionId, action, clipboard_index, repeatable, snap_flag_value, toggle_snap};
use super::zero_crossing::{Toward, ZERO_CROSSING_REACH_MS, zero_crossing};

/// What a run did, for the window to follow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// The document changed: views and the player must read the new state.
    pub doc_changed: bool,
    /// The selection after the action (`start == end` is just the cursor).
    pub selection: Range<u64>,
    /// A message for the status bar.
    pub message: Option<String>,
}

/// What [`Editor::delete_silence`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SilenceDone {
    pub outcome: Outcome,
    /// Stretches shortened.
    pub stretches: usize,
    /// Frames removed in all.
    pub removed_frames: u64,
}

/// One open document's editing state: its history, the active channels and the clipboard.
pub struct Editor {
    pub history: History,
    /// The channels edits act on (Up / Down pick one, as in Audition).
    pub channels: ChannelMask,
    /// The five internal clipboards (Set Current Clipboard); each holds a clip until replaced.
    pub clipboards: [Option<Clip>; CLIPBOARDS],
    /// Which clipboard Cut, Copy and Paste use (0 to 4; the menu says 1 to 5).
    pub current_clipboard: usize,
    pub crossfades: Crossfades,
    /// What Repeat Last Command runs again (None until a repeatable command has run).
    pub last: Option<Repeat>,
    /// The numbers Amplify and Normalize use.
    pub params: EffectParams,
    /// Snapping (f09, f49): the master switch and what it pulls to.
    pub snap: SnapSettings,
}

/// How many internal clipboards there are.
pub const CLIPBOARDS: usize = 5;

/// A command Repeat Last Command can run again, with its settings.
#[derive(Debug, Clone, PartialEq)]
pub enum Repeat {
    /// An action from the table, on the selection at the time of the repeat.
    Action(ActionId),
    /// Insert › Silence of this many frames, at the cursor.
    InsertSilence(u64),
    /// A registered effect (its index in [`effects::all`]) with the settings it last ran with.
    Effect(u16, Vec<f64>),
    /// DeClipper with `[threshold_db, min_run]`.
    DeClip(Vec<f64>),
    /// DeClicker with `[sensitivity, max_width_ms]`.
    DeClick(Vec<f64>),
    /// Automatic Click Remover with `[threshold, complexity]`.
    AutoClick(Vec<f64>),
}

/// What [`ActionId::RepeatLastDialog`] (`F2` / `Ctrl+R`) opens or runs for the remembered command.
#[derive(Debug, Clone, PartialEq)]
pub enum RepeatDialog {
    /// No repeatable command has run yet, or it cannot run with the current selection.
    Unavailable,
    /// Reopen the effect dialog for effect `index` in [`effects::all`] pre-filled with these settings.
    Effect(u16, Vec<f64>),
    /// Reopen the Insert › Silence dialog pre-filled with this many frames.
    InsertSilence(u64),
    /// The last command has no dialog (a parameterless effect or a repeatable edit action): run [`ActionId::RepeatLast`] directly.
    RunNow,
}

impl Editor {
    pub fn new(history: History) -> Editor {
        Editor {
            history,
            channels: ChannelMask::ALL,
            clipboards: Default::default(),
            current_clipboard: 0,
            crossfades: Crossfades::default(),
            last: None,
            params: EffectParams::default(),
            snap: SnapSettings::default(),
        }
    }

    pub(super) fn len(&self) -> u64 {
        self.history.current().len_frames()
    }

    pub(super) fn channel_count(&self) -> usize {
        self.history.current().channel_count()
    }

    /// Whether `id` can run with `selection` (the menu greys it out otherwise).
    pub fn enabled(&self, id: ActionId, selection: &Range<u64>) -> bool {
        let has_sel = selection.start < selection.end;
        match id {
            ActionId::Undo => self.history.can_undo(),
            ActionId::Redo => self.history.can_redo(),
            // With no selection, Cut and Copy take the whole file (Audition).
            ActionId::Cut | ActionId::Copy => self.len() > 0,
            ActionId::Paste | ActionId::PasteToNew => self.clipboard().is_some(),
            ActionId::CopyToNew => self.len() > 0,
            ActionId::CloseAll | ActionId::SaveAll => true,
            ActionId::Clipboard1 | ActionId::Clipboard2 | ActionId::Clipboard3 | ActionId::Clipboard4 | ActionId::Clipboard5 => true,
            ActionId::Delete | ActionId::Silence | ActionId::Crop | ActionId::CaptureNoisePrint => has_sel,
            ActionId::SelectAll => self.len() > 0,
            ActionId::DeselectAll | ActionId::ClearTimeSelection => has_sel,
            ActionId::LeftChannel | ActionId::RightChannel | ActionId::BothChannels => self.channel_count() >= 2,
            ActionId::SelectCurrentView => self.len() > 0,
            ActionId::SelectToStart => self.len() > 0 && selection.start > 0,
            ActionId::SelectToEnd => self.len() > 0 && selection.end < self.len(),
            ActionId::InsertSilence | ActionId::InsertFile | ActionId::CursorToStart | ActionId::CursorToEnd => true,
            ActionId::MeterInputToggle | ActionId::MeterInputArm | ActionId::MicCheck => true,
            ActionId::TimeDecimal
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
            | ActionId::SnapMarkersToggle => true,
            ActionId::ConvertSampleType | ActionId::InterpretSampleRate => self.len() > 0,
            ActionId::ToggleChannel(n) => usize::from(n) < self.channel_count(),
            ActionId::StatsShow | ActionId::StatsGotoPeak | ActionId::StatsNextClip | ActionId::StatsPrevClip => self.len() > 0,
            ActionId::EpisodeCheck
            | ActionId::CheckNext
            | ActionId::CheckPrev
            | ActionId::TranscriptRun
            | ActionId::TranscriptFind
            | ActionId::TranscriptFindNext
            | ActionId::TranscriptFindPrev
            | ActionId::TranscriptExportText
            | ActionId::TranscriptExportSrt => self.len() > 0,
            ActionId::PlayheadPrev | ActionId::PlayheadNext => self.len() > 0,
            ActionId::MarkerAdd => self.len() > 0,
            ActionId::MarkerNext => self.history.current().markers().next_after(selection.start).is_some(),
            ActionId::MarkerPrev => self.history.current().markers().prev_before(selection.start).is_some(),
            ActionId::MarkerDelete => !self.history.current().markers().touched(selection).is_empty(),
            ActionId::MarkerToRange => has_sel && !self.history.current().markers().touched_kind(selection, true).is_empty(),
            ActionId::MarkerToPoint => !self.history.current().markers().touched_kind(selection, false).is_empty(),
            ActionId::ExtractChannels => self.channel_count() >= 2 && self.len() > 0,
            ActionId::ExportRanges => !crate::export::exportable_ranges(self.history.current(), None).is_empty(),
            ActionId::GotoTime | ActionId::SetIn | ActionId::SetOut | ActionId::ZoomIn | ActionId::ZoomOut | ActionId::ZoomOutFull => self.len() > 0,
            ActionId::ZoomAmpIn | ActionId::ZoomAmpOut | ActionId::ZoomAmpReset | ActionId::ChannelsLayered | ActionId::ChannelsStacked => {
                self.len() > 0
            }
            ActionId::ZoomInAtIn | ActionId::ZoomInAtOut => self.len() > 0,
            ActionId::ZoomPreset1 | ActionId::ZoomPreset2 | ActionId::ZoomPreset3 | ActionId::ZoomPreset4 | ActionId::ZoomPreset5 => self.len() > 0,
            ActionId::ToolSelect
            | ActionId::ToolHand
            | ActionId::ToolZoom
            | ActionId::ToolMarquee
            | ActionId::ToolLasso
            | ActionId::ToggleMatchPanel
            | ActionId::WindowMaximizePanel => true,
            ActionId::SpectralResolutionUp
            | ActionId::SpectralResolutionDown
            | ActionId::SpectralScaleMoreLog
            | ActionId::SpectralScaleMoreLinear
            | ActionId::SpectralScaleFullLog
            | ActionId::SpectralScaleFullLinear
            | ActionId::ViewSpectralToggle => true,
            ActionId::ZoomToSelection => has_sel,
            ActionId::Play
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
            | ActionId::ShuttleForward => true,
            ActionId::ZeroInward
            | ActionId::ZeroOutward
            | ActionId::ZeroLeftToLeft
            | ActionId::ZeroLeftToRight
            | ActionId::ZeroRightToLeft
            | ActionId::ZeroRightToRight => has_sel,
            // An effect takes the selection, or the whole file when there is none.
            ActionId::Effect(_) | ActionId::DeleteSilence | ActionId::DeClip | ActionId::DeClick | ActionId::AutoClick => self.len() > 0,
            // Like Copy: with no selection the one-shot effects take the whole file.
            ActionId::Reverse
            | ActionId::Amplify
            | ActionId::Normalize
            | ActionId::FadeInLinear
            | ActionId::FadeInCosine
            | ActionId::FadeOutLinear
            | ActionId::FadeOutCosine => self.len() > 0,
            ActionId::ViewSyncSelection | ActionId::ViewSyncZoom | ActionId::ViewSyncPlayhead => true,
            // The face switch needs no file: it changes the interface, not the document.
            ActionId::ViewFaceStudio | ActionId::ViewFacePodcast => true,
            ActionId::RepeatLast | ActionId::RepeatLastDialog => match self.last {
                Some(Repeat::Action(last)) => self.enabled(last, selection),
                Some(Repeat::InsertSilence(_) | Repeat::Effect(..) | Repeat::DeClip(_) | Repeat::DeClick(_) | Repeat::AutoClick(_)) => self.len() > 0,
                None => false,
            },
        }
    }

    /// The menu text for `id`: "Undo Cut", "Redo Paste", or the plain label.
    pub fn label(&self, id: ActionId) -> String {
        let a = action(id);
        match id {
            ActionId::Undo => self.history.undo_label().map_or_else(|| a.menu.to_string(), |l| format!("Undo {l}")),
            ActionId::Redo => self.history.redo_label().map_or_else(|| a.menu.to_string(), |l| format!("Redo {l}")),
            ActionId::SnapToggle
            | ActionId::SnapZeroToggle
            | ActionId::SnapRulerCoarseToggle
            | ActionId::SnapRulerFineToggle
            | ActionId::SnapEdgesToggle
            | ActionId::SnapMarkersToggle => {
                let on = snap_flag_value(&self.snap, id).unwrap_or(false);
                format!("{} ({})", a.menu, if on { "on" } else { "off" })
            }
            ActionId::LeftChannel if self.channels == ChannelMask::only(0) => "Both Channels".to_string(),
            ActionId::RightChannel if self.channels == ChannelMask::only(1) => "Both Channels".to_string(),
            ActionId::RepeatLast | ActionId::RepeatLastDialog => match self.last {
                Some(Repeat::Action(last)) => format!("Repeat {}", action(last).menu),
                Some(Repeat::Effect(i, _)) => {
                    let name = effects::all().get(usize::from(i)).map_or("Effect", |e| e.name());
                    // "Repeat Gain" runs at once; the dialog version keeps the "…" when it has one.
                    let has_dialog = effects::all().get(usize::from(i)).is_some_and(|e| !e.parameters().is_empty());
                    if id == ActionId::RepeatLastDialog && has_dialog { format!("Repeat {name}…") } else { format!("Repeat {name}") }
                }
                Some(Repeat::DeClip(_)) => "Repeat DeClipper".to_string(),
                Some(Repeat::DeClick(_)) => "Repeat DeClicker".to_string(),
                Some(Repeat::AutoClick(_)) => "Repeat Automatic Click Remover".to_string(),
                // "Repeat Insert Silence" runs it at once; the dialog version keeps the "…".
                Some(Repeat::InsertSilence(_)) if id == ActionId::RepeatLast => "Repeat Insert Silence".to_string(),
                Some(Repeat::InsertSilence(_)) => format!("Repeat {}", action(ActionId::InsertSilence).menu),
                None => a.menu.to_string(),
            },
            ActionId::Clipboard1 | ActionId::Clipboard2 | ActionId::Clipboard3 | ActionId::Clipboard4 | ActionId::Clipboard5 => {
                // The current one is marked, and one holding a clip says so.
                let n = clipboard_index(id).unwrap_or(0);
                let mark = if n == self.current_clipboard { "\u{2713} " } else { "" };
                let full = if self.clipboards.get(n).is_some_and(Option::is_some) { " (has audio)" } else { "" };
                format!("{mark}{}{full}", a.menu)
            }
            _ => a.menu.to_string(),
        }
    }

    /// The zero-crossing adjusts: each moved edge goes to the nearest sign change within
    /// [`ZERO_CROSSING_REACH_MS`] on its side; an edge with none there stays.
    fn zero_crossings(&self, id: ActionId, sel: Range<u64>) -> Result<Outcome, EditError> {
        let doc = self.history.current();
        let reach = u64::from(doc.sample_rate()) * ZERO_CROSSING_REACH_MS / 1000;
        let channels = self.channels.within(doc.channel_count());
        let find = |frame: u64, toward: Toward| -> Result<u64, EditError> {
            Ok(zero_crossing(doc, channels, frame, toward, reach).map_err(EditError::from)?.unwrap_or(frame))
        };
        let (start, end) = match id {
            ActionId::ZeroInward => (find(sel.start, Toward::Right)?, find(sel.end, Toward::Left)?),
            ActionId::ZeroOutward => (find(sel.start, Toward::Left)?, find(sel.end, Toward::Right)?),
            ActionId::ZeroLeftToLeft => (find(sel.start, Toward::Left)?, sel.end),
            ActionId::ZeroLeftToRight => (find(sel.start, Toward::Right)?, sel.end),
            ActionId::ZeroRightToLeft => (sel.start, find(sel.end, Toward::Left)?),
            _ => (sel.start, find(sel.end, Toward::Right)?),
        };
        // An inward adjust never turns the selection inside out.
        let (selection, message) = if start < end {
            let moved = start != sel.start || end != sel.end;
            (
                start..end,
                Some(
                    if moved { "Selection edges moved to zero crossings" } else { "No other zero crossing within 10 ms; the edges stay" }.to_string(),
                ),
            )
        } else {
            (sel, Some("No zero crossings inside the selection within 10 ms".to_string()))
        };
        Ok(Outcome { doc_changed: false, selection, message })
    }

    /// Enable or disable channel `ch` for edits and the selection. At least one channel stays
    /// enabled; the mask is `ALL` again when every channel is.
    fn toggle_channel(&mut self, ch: usize, selection: Range<u64>) -> Outcome {
        let count = self.channel_count();
        let cur = self.channels.within(count);
        let next = if cur.contains(ch) { cur.without(ch) } else { cur.with(ch) };
        let message = if next == ChannelMask::NONE {
            "At least one channel stays enabled".to_string()
        } else {
            self.channels = if next.covers_all(count) { ChannelMask::ALL } else { next };
            format!("Channel {} {}", ch + 1, if self.channels.within(count).contains(ch) { "enabled" } else { "disabled" })
        };
        Outcome { doc_changed: false, selection, message: Some(message) }
    }

    /// One flag per channel, `1` enabled and `0` not (`"10"`: only the first of two).
    pub fn enabled_flags(&self) -> String {
        let mask = self.channels.within(self.channel_count());
        (0..self.channel_count()).map(|c| if mask.contains(c) { '1' } else { '0' }).collect()
    }

    /// The snap step selection and cursor gestures call: `frame` moved to the nearest snap
    /// target within a few pixels (`frames_per_px` is the view's zoom), or unchanged when
    /// snapping is off. `targets` are the frames to snap to besides the ruler's ticks: the
    /// selection's edges and the cursor. Zero crossings use the enabled channels.
    pub fn snap(&self, frame: u64, frames_per_px: f64, targets: &[u64]) -> u64 {
        let doc = self.history.current();
        snap::snap_frame(doc, &self.snap, self.channels.within(doc.channel_count()), frames_per_px, targets, frame)
    }

    /// [`Editor::snap`] with the ruler's tick steps given as `Some((major, minor))` seconds, for a
    /// time display whose ticks are not decimal seconds (see [`snap::snap_frame_steps`]).
    pub fn snap_with(&self, frame: u64, frames_per_px: f64, targets: &[u64], steps: Option<(f64, f64)>) -> u64 {
        let doc = self.history.current();
        snap::snap_frame_steps(doc, &self.snap, self.channels.within(doc.channel_count()), frames_per_px, targets, frame, steps)
    }

    /// Run `id` on `selection`. A disabled action does nothing and says why.
    pub fn run(&mut self, id: ActionId, selection: Range<u64>) -> Result<Outcome, EditError> {
        self.run_with(id, selection, None)
    }

    pub(super) fn run_with(&mut self, id: ActionId, selection: Range<u64>, params: Option<Vec<f64>>) -> Result<Outcome, EditError> {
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
