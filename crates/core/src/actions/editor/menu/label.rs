//! Dynamic menu item label formatting for undo, redo, snapping, repeat, and clipboards.

use crate::actions::catalog::{ActionId, action, clipboard_index, snap_flag_value};
use crate::doc::edit::ChannelMask;
use crate::effects;

use super::super::{Editor, Repeat};

impl Editor {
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
}
