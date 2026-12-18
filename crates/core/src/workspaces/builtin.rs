//! Built-in workspace definitions and case-insensitive name matching.

use super::snapshot::Snapshot;
use crate::panels::{DockSide, Layout, PanelSet};

/// The first built-in workspace's name: the registry's own layout, and the one a fresh install uses.
pub const DEFAULT: &str = "Default";
/// The built-in workspaces, in menu order.
pub const BUILTIN: [&str; 4] = [DEFAULT, "Editing", "Recording", "Repair"];

/// Whether `name` (any case) is a built-in workspace.
pub fn is_builtin(name: &str) -> bool {
    builtin_name(name).is_some()
}

/// A built-in workspace's own spelling.
pub fn builtin_name(name: &str) -> Option<&'static str> {
    BUILTIN.iter().copied().find(|b| same(b, name.trim()))
}

/// The layout of a built-in workspace (by its own spelling).
pub(super) fn builtin_snapshot(name: &str) -> Snapshot {
    let (mut set, mut layout) = (PanelSet::default(), Layout::default());
    let place = |layout: &mut Layout, id: &str, zone: DockSide| {
        let _ = layout.move_to(id, zone, None);
    };
    match name {
        // Editing: the edit history beside the audio on the left, the selection on the right.
        "Editing" => {
            place(&mut layout, "history", DockSide::Left);
            place(&mut layout, "selection", DockSide::Right);
        }
        // Recording: the waveform only, the history out of the way, the selection below.
        "Recording" => {
            set.set("spectral", false);
            set.set("history", false);
        }
        // Repair: the spectral display with the selection beside it; the waveform and history below.
        "Repair" => {
            set.set("waveform", false);
            place(&mut layout, "selection", DockSide::Right);
            place(&mut layout, "history", DockSide::Bottom);
        }
        _ => {}
    }
    let (tabs, sizes) = layout.encode();
    Snapshot { hidden: set.hidden_ids(), tabs, sizes }
}

pub(super) fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}
