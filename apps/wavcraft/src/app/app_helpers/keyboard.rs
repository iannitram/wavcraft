//! Path splitting, record-now chord, tool labels, and command key matching.

use crate::app::*;

/// The paths of a control line: tab-separated when there is a tab, else by spaces.
pub(in crate::app) fn split_paths(s: &str) -> Vec<PathBuf> {
    let parts: Vec<&str> = if s.contains('\t') { s.split('\t').collect() } else { s.split_whitespace().collect() };
    parts.into_iter().map(str::trim).filter(|p| !p.is_empty()).map(PathBuf::from).collect()
}

/// Consume Shift+Space events, returning true only for the first press (not repeat).
/// This is used to ensure quick_record() is called exactly once per fresh press.
pub(in crate::app) fn consume_record_now(ctx: &egui::Context) -> bool {
    ctx.input_mut(|i| {
        // Check if there's a fresh Shift+Space press (pressed: true, repeat: false)
        let fresh_press = i.events.iter().any(|e| {
            matches!(e, egui::Event::Key { key: Key::Space, pressed: true, repeat: false, modifiers, .. }
                    if modifiers.shift && !modifiers.ctrl && !modifiers.alt && !modifiers.command)
        });

        // Consume ALL Shift+Space events (including repeats) to prevent them from being processed elsewhere
        i.consume_key(egui::Modifiers::SHIFT, Key::Space);

        fresh_press
    })
}

/// The tools bar's labels in its order: each tool's name, with its key from the keymap in brackets
/// when it has one.
pub(in crate::app) fn tool_labels(keymap: &Keymap, mac: bool) -> Vec<(Tool, String)> {
    let tools = [
        (Tool::Select, ActionId::ToolSelect, "Time Selection"),
        (Tool::Hand, ActionId::ToolHand, "Hand"),
        (Tool::Zoom, ActionId::ToolZoom, "Zoom"),
        (Tool::Marquee, ActionId::ToolMarquee, "Marquee"),
        (Tool::Lasso, ActionId::ToolLasso, "Lasso"),
    ];
    tools
        .iter()
        .map(|&(tool, id, name)| {
            let keys = keymap.menu_text(Command::Action(id), mac);
            (tool, if keys.is_empty() { name.to_string() } else { format!("{name} ({keys})") })
        })
        .collect()
}

/// The commands whose chords were pressed this frame. Chords with more modifiers are taken first,
/// so Cmd+Shift+Z (Redo) is not read as Cmd+Z (Undo).
pub(in crate::app) fn pressed_commands(ctx: &egui::Context, keymap: &Keymap, in_float: bool) -> Vec<Command> {
    pressed_commands_with_focus(ctx, keymap, in_float, false)
}

/// Collect triggered commands with explicit focus flags.
pub(in crate::app) fn pressed_commands_with_focus(ctx: &egui::Context, keymap: &Keymap, in_float: bool, in_float_other: bool) -> Vec<Command> {
    // A text field being edited owns the keyboard: Space types a space, and Backspace, Delete and
    // Cmd+Z edit the text, not the audio (#368, #434). Cmd+S and Cmd+O keep working. `in_float` is
    // a text field focused in a floated panel's own viewport, which this window cannot see.
    let typing = in_float || ctx.text_edit_focused();
    // A focused button, checkbox or slider is not typing: Space still plays (and is consumed here,
    // so the widget never reads it as a click), but its other keys stay held back as before (#1081).
    let other_focus = !typing && (in_float_other || ctx.egui_wants_keyboard_input());
    command_key_pass(ctx, keymap, typing, other_focus, false)
}

/// Read only Space-to-Play/Stop in the float's own frame, before its widgets.
pub(in crate::app) fn float_space_commands(ctx: &egui::Context, keymap: &Keymap) -> Vec<Command> {
    let typing = ctx.text_edit_focused();
    command_key_pass(ctx, keymap, typing, !typing && ctx.egui_wants_keyboard_input(), true)
}
