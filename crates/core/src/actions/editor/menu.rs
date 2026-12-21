//! Menu enablement rules for editor actions given the current document state and selection.

use std::ops::Range;

use super::super::catalog::ActionId;
use super::{Editor, Repeat};

mod label;

impl Editor {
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
}
