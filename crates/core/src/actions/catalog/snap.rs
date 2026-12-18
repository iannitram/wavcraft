use super::types::ActionId;
use crate::snap::SnapSettings;

/// The snapping switch `id` flips, if it is one of the snapping actions.
pub fn snap_flag(snap: &mut SnapSettings, id: ActionId) -> Option<&mut bool> {
    match id {
        ActionId::SnapToggle => Some(&mut snap.enabled),
        ActionId::SnapZeroToggle => Some(&mut snap.zero_crossings),
        ActionId::SnapRulerCoarseToggle => Some(&mut snap.ruler_coarse),
        ActionId::SnapRulerFineToggle => Some(&mut snap.ruler_fine),
        ActionId::SnapEdgesToggle => Some(&mut snap.edges),
        ActionId::SnapMarkersToggle => Some(&mut snap.markers),
        _ => None,
    }
}

/// Whether the snapping switch `id` stands for is on (`None` for any other action).
pub fn snap_flag_value(snap: &SnapSettings, id: ActionId) -> Option<bool> {
    snap_flag(&mut { *snap }, id).map(|f| *f)
}

/// Flip a snapping switch; the status-bar message says which and how it is now.
pub fn toggle_snap(snap: &mut SnapSettings, id: ActionId) -> Option<String> {
    let flag = snap_flag(snap, id)?;
    *flag = !*flag;
    let on = *flag;
    let what = match id {
        ActionId::SnapToggle => "Snapping",
        ActionId::SnapZeroToggle => "Snap to zero crossings",
        ActionId::SnapRulerCoarseToggle => "Snap to ruler (coarse)",
        ActionId::SnapRulerFineToggle => "Snap to ruler (fine)",
        ActionId::SnapMarkersToggle => "Snap to markers",
        _ => "Snap to selection edges and cursor",
    };
    Some(format!("{what} {}", if on { "on" } else { "off" }))
}
