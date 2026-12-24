//! Menu/toolbar command types and right-click context menus.

use wavcraft_core::actions::{self, ActionId};
use wavcraft_core::shortcuts::Command;

use crate::app::Tool;

/// What an entry does when chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cmd {
    /// A row of the action table (run with `WaveApp::run_action`).
    Action(ActionId),
    /// File › Open… (a file dialog: not available from the control channel).
    Open,
    /// File › Save (writes the file in place when it can; asks where only for a non-WAV source).
    Save,
    /// Play the selection, or stop.
    PlayStop,
    /// Make this the active tool.
    Tool(Tool),
}

/// One menu or toolbar entry. `Sep` is a separator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    Sep,
    Item(Item),
}

/// A named command with its label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Item {
    pub name: &'static str,
    pub label: &'static str,
    pub cmd: Cmd,
}

impl Item {
    /// The command a key would run for this entry; a tool button has none here.
    pub fn command(self) -> Option<Command> {
        match self.cmd {
            Cmd::Action(id) => Some(Command::Action(id)),
            Cmd::Open => Some(Command::Open),
            Cmd::Save => Some(Command::Save),
            Cmd::PlayStop => Some(Command::PlayStop),
            Cmd::Tool(_) => None,
        }
    }
}

pub(super) const fn app(name: &'static str, label: &'static str, cmd: Cmd) -> Entry {
    Entry::Item(Item { name, label, cmd })
}

/// The table row for `id` as an entry: its name and menu text are the table's.
pub(super) fn act(id: ActionId) -> Entry {
    let a = actions::action(id);
    Entry::Item(Item { name: a.name, label: a.menu, cmd: Cmd::Action(id) })
}

/// Which context menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    Editor,
    Ruler,
    History,
}

impl Menu {
    pub fn by_name(name: &str) -> Option<Menu> {
        match name {
            "editor" => Some(Menu::Editor),
            "ruler" => Some(Menu::Ruler),
            "history" => Some(Menu::History),
            _ => None,
        }
    }

    /// The entries, top to bottom. The ruler has no time-format entries (the View menu's Time
    /// Display is the place for it); its snapping entries are the View menu's (f49).
    pub fn entries(self) -> Vec<Entry> {
        match self {
            Menu::Editor => vec![
                act(ActionId::Cut),
                act(ActionId::Copy),
                act(ActionId::Paste),
                act(ActionId::Delete),
                act(ActionId::Silence),
                act(ActionId::Crop),
                Entry::Sep,
                act(ActionId::SelectAll),
                act(ActionId::DeselectAll),
                Entry::Sep,
                act(ActionId::ZoomToSelection),
                act(ActionId::ZoomOutFull),
            ],
            Menu::Ruler => vec![
                act(ActionId::ZoomIn),
                act(ActionId::ZoomOut),
                act(ActionId::ZoomToSelection),
                act(ActionId::ZoomOutFull),
                Entry::Sep,
                act(ActionId::SnapToggle),
                act(ActionId::SnapZeroToggle),
                act(ActionId::SnapRulerCoarseToggle),
                act(ActionId::SnapRulerFineToggle),
                act(ActionId::SnapEdgesToggle),
                act(ActionId::SnapMarkersToggle),
            ],
            Menu::History => vec![act(ActionId::Undo), act(ActionId::Redo)],
        }
    }
}

/// Find a menu entry by its control name.
pub fn menu_item(menu: Menu, name: &str) -> Option<Item> {
    menu.entries().into_iter().find_map(|e| match e {
        Entry::Item(i) if i.name == name => Some(i),
        _ => None,
    })
}
