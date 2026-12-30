//! Command key matching pass for keyboard shortcuts.

use crate::app::*;

/// Process keyboard events into triggered commands.
pub(in crate::app) fn command_key_pass(
    ctx: &egui::Context,
    keymap: &Keymap,
    typing: bool,
    other_focus: bool,
    float_space_only: bool,
) -> Vec<Command> {
    let mut rows: Vec<(Command, Shortcut)> = keymap
        .bindings()
        .iter()
        .filter(|b| !float_space_only || (b.command == Command::PlayStop && b.chord.key == "Space"))
        .map(|b| (b.command, b.chord))
        .collect();
    rows.sort_by_key(|(_, k)| std::cmp::Reverse(u8::from(k.cmd) + u8::from(k.shift) + u8::from(k.alt)));
    ctx.input_mut(|i| {
        // Alt+1 to Alt+4 and Alt+6 to Alt+8 enable or disable channels 1 to 4 and 6 to 8 (A132). Alt+5 is the Match Loudness panel (G3.4, Q11).
        let mut pressed: Vec<Command> = if typing || other_focus || float_space_only {
            Vec::new()
        } else {
            [(0u8, Key::Num1), (1, Key::Num2), (2, Key::Num3), (3, Key::Num4), (5, Key::Num6), (6, Key::Num7), (7, Key::Num8)]
                .into_iter()
                .filter_map(|(ch, key)| i.consume_key(egui::Modifiers::ALT, key).then_some(Command::Action(ActionId::ToggleChannel(ch))))
                .collect()
        };
        // Shift+8 (Add Marker, I3.3) also types "*" on a top row: the chord adds the marker, so the
        // text event below must not add a second one.
        let mut shift_8_marker = false;
        pressed.extend(rows.iter().filter_map(|(command, k)| {
            let play_stop = *command == Command::PlayStop && !typing;
            if (typing || other_focus) && !play_stop && !matches!(command, Command::Save | Command::SaveAs | Command::Open) {
                return None;
            }
            let key = Key::from_name(k.key)?;
            let mut mods = egui::Modifiers::NONE;
            if k.cmd {
                mods |= egui::Modifiers::COMMAND;
            }
            if k.shift {
                mods |= egui::Modifiers::SHIFT;
            }
            if k.alt {
                mods |= egui::Modifiers::ALT;
            }
            // Play/Stop, Close and the JKL shuttle must not act again on auto-repeat during a long press.
            let no_repeat = matches!(
                command,
                Command::PlayStop | Command::Close | Command::Action(ActionId::ShuttleBack | ActionId::ShuttleStop | ActionId::ShuttleForward)
            );
            // egui matches a pattern without Alt even while Alt is held, so Alt+J/K/L would run the shuttle.
            let shuttle = matches!(command, Command::Action(ActionId::ShuttleBack | ActionId::ShuttleStop | ActionId::ShuttleForward));
            let alt_press =
                |e: &egui::Event| matches!(e, egui::Event::Key { key: pressed, pressed: true, modifiers, .. } if *pressed == key && modifiers.alt);
            if shuttle && !k.alt && (i.modifiers.alt || i.events.iter().any(alt_press)) {
                return None;
            }
            let fresh = !no_repeat
                || i.events.iter().any(|e| matches!(e, egui::Event::Key { key: pressed, pressed: true, repeat: false, .. } if *pressed == key));
            let fired = i.consume_key(mods, key) && fresh;
            if fired && *command == Command::Action(ActionId::MarkerAdd) && k.shift && k.key == "8" {
                shift_8_marker = true;
            }
            fired.then_some(*command)
        }));
        // egui 0.36 has no key for numpad multiply, so a typed "*" adds a marker (H1.1, #1178). The
        // text event is taken here, so nothing else reads it. With a text field focused it is typed.
        if !typing && !other_focus && !float_space_only {
            i.events.retain(|e| {
                let star = matches!(e, egui::Event::Text(t) if t == "*");
                if star && !shift_8_marker {
                    pressed.push(Command::Action(ActionId::MarkerAdd));
                }
                !star
            });
        }
        pressed
    })
}
