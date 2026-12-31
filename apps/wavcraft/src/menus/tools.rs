//! Tools panel entries and the toolbar under the menu bar.

use wavcraft_core::actions::ActionId;

use crate::app::Tool;

use super::commands::{Cmd, Entry, Item, act, app};

/// A tool in the Tools panel: `tool` is `None` for the ones not built yet. The tools themselves
/// are `app::Tool` (the tools bar and the editor's gestures use the same value).
pub struct ToolEntry {
    pub name: &'static str,
    pub label: &'static str,
    pub tool: Option<Tool>,
    pub hint: &'static str,
}

pub const TOOLS: &[ToolEntry] = &[
    ToolEntry { name: "tool.timeSelection", label: "Time Selection", tool: Some(Tool::Select), hint: "Drag to select, click to place the cursor" },
    ToolEntry { name: "tool.hand", label: "Hand", tool: Some(Tool::Hand), hint: "Drag to scroll through time" },
    ToolEntry { name: "tool.zoom", label: "Zoom", tool: Some(Tool::Zoom), hint: "Click to zoom in, Alt+click to zoom out" },
    ToolEntry {
        name: "tool.marquee",
        label: "Marquee Selection",
        tool: Some(Tool::Marquee),
        hint: "Drag a time x frequency rectangle on the spectral display",
    },
    ToolEntry { name: "tool.lasso", label: "Lasso Selection", tool: Some(Tool::Lasso), hint: "Drag a free-form outline on the spectral display" },
    ToolEntry { name: "tool.paintbrush", label: "Paintbrush Selection", tool: None, hint: "Not available yet" },
    ToolEntry { name: "tool.spotHealing", label: "Spot Healing", tool: None, hint: "Not available yet" },
];

/// The toolbar under the menu bar: file, history, transport, zoom, then the tool buttons.
pub fn toolbar() -> Vec<Entry> {
    let mut v = vec![
        app("file.open", "Open", Cmd::Open),
        app("file.save", "Save", Cmd::Save),
        Entry::Sep,
        act(ActionId::Undo),
        act(ActionId::Redo),
        Entry::Sep,
        app("transport.playStop", "Play/Stop", Cmd::PlayStop),
        Entry::Sep,
        act(ActionId::ZoomIn),
        act(ActionId::ZoomOut),
        act(ActionId::ZoomToSelection),
        act(ActionId::ZoomOutFull),
        Entry::Sep,
        act(ActionId::EpisodeCheck),
        Entry::Sep,
        act(ActionId::SnapToggle),
        act(ActionId::ViewSpectralToggle),
        Entry::Sep,
    ];
    v.extend(TOOLS.iter().filter_map(|t| t.tool.map(|tool| app(t.name, t.label, Cmd::Tool(tool)))));
    v
}

/// The buttons the toolbar draws: the tools stand in the tools bar under it, Play is on the menu
/// bar beside Record, and the Podcast face has no spectral display to toggle. No separator leads,
/// trails or stands twice.
pub fn toolbar_buttons(podcast: bool) -> Vec<Entry> {
    let drawn = |e: &Entry| match e {
        Entry::Sep => true,
        Entry::Item(i) => !(matches!(i.cmd, Cmd::Tool(_) | Cmd::PlayStop) || (podcast && i.name == "view.spectral.toggle")),
    };
    let mut out: Vec<Entry> = Vec::new();
    for e in toolbar().into_iter().filter(drawn) {
        if e != Entry::Sep || out.last().is_some_and(|last| *last != Entry::Sep) {
            out.push(e);
        }
    }
    if out.last() == Some(&Entry::Sep) {
        out.pop();
    }
    out
}

/// The short text on a toolbar button (the label is its tooltip).
pub fn glyph(item: &Item) -> &'static str {
    match item.name {
        "file.open" => "Open",
        "file.save" => "Save",
        "edit.undo" => "Undo",
        "edit.redo" => "Redo",
        "transport.playStop" => "Play/Stop",
        "view.zoomIn" => "Zoom +",
        "view.zoomOut" => "Zoom -",
        "view.zoomToSelection" => "To Sel.",
        "view.zoomOutFull" => "Fit",
        "check.run" => "Check",
        "view.snap.toggle" => "Snap",
        "view.spectral.toggle" => "Spectral",
        "tool.timeSelection" => "Time",
        "tool.hand" => "Hand",
        "tool.zoom" => "Zoom",
        _ => item.label,
    }
}

/// Find a toolbar entry by its control name.
pub fn toolbar_item(name: &str) -> Option<Item> {
    toolbar().into_iter().find_map(|e| match e {
        Entry::Item(i) if i.name == name => Some(i),
        _ => None,
    })
}
