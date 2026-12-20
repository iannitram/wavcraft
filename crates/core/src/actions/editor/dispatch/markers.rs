//! Marker, selection, channel, and noise-print dispatch handlers for [`Editor`].

use std::ops::Range;
use std::sync::Arc;

use crate::actions::catalog::ActionId;
use crate::doc::DocState;
use crate::doc::edit::{ChannelMask, EditError};

use super::super::{Editor, Outcome};

impl Editor {
    /// Execute a marker, selection, channel-mask, or noise-print action, returning `None` if unmatched.
    pub(super) fn run_marker_action(&mut self, id: ActionId, doc: &DocState, sel: &Range<u64>, len: u64) -> Result<Option<Outcome>, EditError> {
        let unchanged = |selection: Range<u64>| Ok(Some(Outcome { doc_changed: false, selection, message: None }));
        match id {
            ActionId::CaptureNoisePrint => {
                let print = crate::noise::capture(doc, sel.clone())
                    .map_err(|why| EditError::Io(std::io::Error::new(std::io::ErrorKind::InvalidInput, why)))?;
                let message = format!(
                    "Noise print captured: {:.2} s, {} channel(s), {} frames averaged",
                    (sel.end - sel.start) as f64 / f64::from(doc.sample_rate().max(1)),
                    print.density.len(),
                    print.frames
                );
                crate::noise::set_current(print);
                Ok(Some(Outcome { doc_changed: false, selection: sel.clone(), message: Some(message) }))
            }
            ActionId::SelectAll => unchanged(0..len),
            ActionId::SelectToStart => unchanged(crate::view::select_to_start(sel, len)),
            ActionId::SelectToEnd => unchanged(crate::view::select_to_end(sel, len)),
            ActionId::BothChannels => {
                self.channels = ChannelMask::ALL;
                Ok(Some(Outcome { doc_changed: false, selection: sel.clone(), message: Some("Editing both channels".to_string()) }))
            }
            ActionId::DeselectAll | ActionId::ClearTimeSelection => unchanged(sel.start..sel.start),
            ActionId::CursorToStart => unchanged(0..0),
            ActionId::CursorToEnd => unchanged(len..len),
            ActionId::LeftChannel | ActionId::RightChannel => {
                let ch = usize::from(id == ActionId::RightChannel);
                self.channels =
                    if self.channels.within(doc.channel_count()) == ChannelMask::only(ch) { ChannelMask::ALL } else { ChannelMask::only(ch) };
                let msg = if self.channels == ChannelMask::ALL {
                    "Editing both channels".to_string()
                } else {
                    format!("Editing the {} channel only", ["left", "right"][ch])
                };
                Ok(Some(Outcome { doc_changed: false, selection: sel.clone(), message: Some(msg) }))
            }
            ActionId::MarkerAdd => {
                let Some(markers) = doc.markers().with_added(sel.clone(), None) else {
                    return Ok(Some(Outcome {
                        doc_changed: false,
                        selection: sel.clone(),
                        message: Some("There is a marker here already".to_string()),
                    }));
                };
                self.history.push_markers("Add Marker", Arc::new(markers));
                Ok(Some(Outcome { doc_changed: false, selection: sel.clone(), message: Some("Add Marker".to_string()) }))
            }
            ActionId::MarkerDelete => {
                let ids = doc.markers().touched(sel);
                let Some(markers) = doc.markers().without(&ids) else {
                    return Ok(Some(Outcome { doc_changed: false, selection: sel.clone(), message: Some("No marker here".to_string()) }));
                };
                self.history.push_markers("Delete Marker", Arc::new(markers));
                Ok(Some(Outcome { doc_changed: false, selection: sel.clone(), message: Some("Delete Marker".to_string()) }))
            }
            ActionId::MarkerToRange | ActionId::MarkerToPoint => {
                let to_range = id == ActionId::MarkerToRange;
                let found = doc.markers().touched_kind(sel, to_range).first().copied();
                let extent =
                    found.and_then(|i| doc.markers().iter().find(|m| m.id == i)).map(|m| if to_range { sel.clone() } else { m.start..m.start });
                let changed = found.zip(extent).and_then(|(i, r)| doc.markers().with_extent(i, r));
                let label = if to_range { "Convert Marker to Range" } else { "Convert Marker to Point" };
                let Some(markers) = changed else {
                    return Ok(Some(Outcome { doc_changed: false, selection: sel.clone(), message: Some(format!("{label} is not available now")) }));
                };
                self.history.push_markers(label, Arc::new(markers));
                Ok(Some(Outcome { doc_changed: false, selection: sel.clone(), message: Some(label.to_string()) }))
            }
            ActionId::MarkerNext | ActionId::MarkerPrev => {
                let m = doc.markers();
                let to = if id == ActionId::MarkerNext { m.next_after(sel.start) } else { m.prev_before(sel.start) };
                unchanged(to.map_or(sel.clone(), |f| f..f))
            }
            _ => Ok(None),
        }
    }
}
