use crate::actions::{self, ActionId};

/// What a chord runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Command {
    /// A row of the action table (`actions::TABLE`).
    Action(ActionId),
    /// File › Open… (a file dialog).
    Open,
    /// File › Save.
    Save,
    /// File › Save As….
    SaveAs,
    /// File › Close: the front document (Ctrl+W).
    Close,
    /// Start or stop playback.
    PlayStop,
    /// Window › Workspace: switch to the `n`th workspace, 1 to 9, in the order the menu lists
    /// them (f96).
    Workspace(u8),
    /// Process › Noise Reduction…: open its dialog; it does not run the effect.
    NoiseReductionDialog,
}

/// Names and menu text of `Command::Workspace(1..=9)`.
const WORKSPACE_NAMES: [&str; 9] = [
    "workspace.switch.1",
    "workspace.switch.2",
    "workspace.switch.3",
    "workspace.switch.4",
    "workspace.switch.5",
    "workspace.switch.6",
    "workspace.switch.7",
    "workspace.switch.8",
    "workspace.switch.9",
];
const WORKSPACE_LABELS: [&str; 9] = [
    "Switch to Workspace 1",
    "Switch to Workspace 2",
    "Switch to Workspace 3",
    "Switch to Workspace 4",
    "Switch to Workspace 5",
    "Switch to Workspace 6",
    "Switch to Workspace 7",
    "Switch to Workspace 8",
    "Switch to Workspace 9",
];

impl Command {
    /// The control channel's name for it: the action's own name, or `file.open` and so on.
    pub fn name(self) -> &'static str {
        match self {
            Command::Action(id) => actions::action(id).name,
            Command::Open => "file.open",
            Command::Save => "file.save",
            Command::SaveAs => "file.saveAs",
            Command::Close => "file.close",
            Command::PlayStop => "transport.playStop",
            Command::Workspace(n) => WORKSPACE_NAMES[usize::from(n.clamp(1, 9)) - 1],
            Command::NoiseReductionDialog => "nr.open_dialog",
        }
    }

    /// Every command that can have a chord: the window commands, then the action table (f46).
    pub fn all() -> Vec<Command> {
        let mut v = vec![Command::Open, Command::Save, Command::SaveAs, Command::Close, Command::PlayStop];
        v.extend((1..=9).map(Command::Workspace));
        v.push(Command::NoiseReductionDialog);
        v.extend(actions::TABLE.iter().map(|a| Command::Action(a.id)));
        v
    }

    /// The command with this control-channel name.
    pub fn from_name(name: &str) -> Option<Command> {
        Command::all().into_iter().find(|c| c.name() == name)
    }

    /// What a list of commands shows for it: the menu text.
    pub fn label(self) -> &'static str {
        match self {
            Command::Action(id) => actions::action(id).menu,
            Command::Open => "Open…",
            Command::Save => "Save",
            Command::SaveAs => "Save As…",
            Command::Close => "Close",
            Command::PlayStop => "Play/Stop",
            Command::Workspace(n) => WORKSPACE_LABELS[usize::from(n.clamp(1, 9)) - 1],
            Command::NoiseReductionDialog => "Noise Reduction…",
        }
    }
}
