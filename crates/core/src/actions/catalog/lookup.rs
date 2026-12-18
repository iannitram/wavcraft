use super::effects::all_actions;
use super::table::TABLE;
use super::types::{Action, ActionId, edit};

/// The Zoom to Time actions, slot 1 first (f69).
pub const ZOOM_PRESET_ACTIONS: [ActionId; 5] =
    [ActionId::ZoomPreset1, ActionId::ZoomPreset2, ActionId::ZoomPreset3, ActionId::ZoomPreset4, ActionId::ZoomPreset5];

/// The 0-based Zoom to Time slot an action recalls, if it is one of them.
pub fn zoom_preset_slot(id: ActionId) -> Option<usize> {
    ZOOM_PRESET_ACTIONS.iter().position(|a| *a == id)
}

/// The row every `channel.toggle.<n>` action shares (the channel number is in the id).
const CHANNEL_ROW: Action = edit(ActionId::ToggleChannel(0), "channel.toggle", "Toggle Channel");

/// The table row for `id`.
pub fn action(id: ActionId) -> &'static Action {
    if matches!(id, ActionId::ToggleChannel(_)) {
        return &CHANNEL_ROW;
    }
    all_actions().find(|a| a.id == id).unwrap_or(&TABLE[0])
}

/// The action the control channel calls `name` (table rows only; see [`id_by_name`]).
pub fn by_name(name: &str) -> Option<&'static Action> {
    // The zoom actions also answer to a `view.zoom.*` name (the zoom panel's buttons).
    let name = match name {
        "view.zoom.in" => "view.zoomIn",
        "view.zoom.out" => "view.zoomOut",
        "view.zoom.selection" => "view.zoomToSelection",
        "view.zoom.full" => "view.zoomOutFull",
        n => n,
    };
    // `select.*` also names the two rows that live in the Edit group.
    let name = match name {
        "select.all" => "edit.selectAll",
        "select.none" => "edit.deselectAll",
        n => n,
    };
    all_actions().find(|a| a.name == name)
}

/// The id the control channel's `name` stands for: a table row, or `channel.toggle.<n>`.
pub fn id_by_name(name: &str) -> Option<ActionId> {
    if let Some(n) = name.strip_prefix("channel.toggle.") {
        return n.parse::<u8>().ok().filter(|&n| n < 64).map(ActionId::ToggleChannel);
    }
    by_name(name).map(|a| a.id)
}

/// The clipboard (0 to 4) a Set Current Clipboard action picks.
pub fn clipboard_index(id: ActionId) -> Option<usize> {
    match id {
        ActionId::Clipboard1 => Some(0),
        ActionId::Clipboard2 => Some(1),
        ActionId::Clipboard3 => Some(2),
        ActionId::Clipboard4 => Some(3),
        ActionId::Clipboard5 => Some(4),
        _ => None,
    }
}

/// Whether Repeat Last Command may run `id` again. Delete is not repeatable (Audition), nor are
/// Undo/Redo, the clipboard's Cut and Copy, selection moves and the view.
pub(in crate::actions) fn repeatable(id: ActionId) -> bool {
    matches!(
        id,
        ActionId::Silence
            | ActionId::Paste
            | ActionId::Crop
            | ActionId::ZeroInward
            | ActionId::ZeroOutward
            | ActionId::ZeroLeftToLeft
            | ActionId::ZeroLeftToRight
            | ActionId::ZeroRightToLeft
            | ActionId::ZeroRightToRight
            | ActionId::Reverse
            | ActionId::Amplify
            | ActionId::Normalize
            | ActionId::FadeInLinear
            | ActionId::FadeInCosine
            | ActionId::FadeOutLinear
            | ActionId::FadeOutCosine
    )
}
