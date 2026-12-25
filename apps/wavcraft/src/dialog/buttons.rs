//! The one button row: at the right, the confirming button first and Cancel last. The button that
//! Enter presses is filled.

use egui::{Align, Button, Id, Layout, RichText, Stroke, Ui, vec2};
use wavcraft_core::i18n::tr;

use super::enter::enter_withheld;
use super::escape::on_top;
use crate::theme;

/// Whether the widget `id` has the keyboard, as egui asks when Enter comes (`Response::has_focus`
/// also wants the window in front).
pub(crate) fn has_keyboard(ui: &Ui, id: Id) -> bool {
    ui.ctx().memory(|m| m.has_focus(id))
}

/// Which button of a row was pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Press {
    Confirm,
    Cancel,
    /// A button between the two, by its place among them.
    Other(usize),
}

/// The buttons of one row; each is left out unless named.
#[derive(Default)]
pub(crate) struct Buttons {
    confirm: Option<(String, bool)>,
    others: Vec<String>,
    cancel: Option<String>,
    enter: bool,
}

impl Buttons {
    /// OK and Cancel.
    pub fn ok_cancel() -> Self {
        Self::default().confirm(tr("button.ok")).cancel(tr("button.cancel"))
    }

    /// Save, Don't Save and Cancel: the unsaved-changes prompts.
    pub fn unsaved() -> Self {
        Self::default().confirm(tr("button.save")).other(tr("button.dont_save")).cancel(tr("button.cancel"))
    }

    /// Draw the row on its own line: `true` for the confirming button, `false` for Cancel.
    pub fn answer(self, ui: &mut Ui) -> Option<bool> {
        self.show(ui).map(|p| p == Press::Confirm)
    }

    /// The confirming button.
    pub fn confirm(mut self, text: String) -> Self {
        self.confirm = Some((text, true));
        self
    }

    /// The confirming button, greyed unless `enabled`.
    pub fn confirm_when(mut self, text: String, enabled: bool) -> Self {
        self.confirm = Some((text, enabled));
        self
    }

    /// One more button, after the confirming one.
    pub fn other(mut self, text: String) -> Self {
        self.others.push(text);
        self
    }

    /// The button the close box and Esc stand for.
    pub fn cancel(mut self, text: String) -> Self {
        self.cancel = Some(text);
        self
    }

    /// The dialog's own Enter presses the confirming button now, so it is marked. Never set this
    /// otherwise. A button of the row with the keyboard takes Enter whatever is said here, and the
    /// mark follows it; while Enter goes elsewhere (`enter_is_elsewhere`) nothing is filled.
    pub fn enter(mut self, presses: bool) -> Self {
        self.enter = presses;
        self
    }

    /// Draw the row on a line of its own.
    pub fn show(self, ui: &mut Ui) -> Option<Press> {
        ui.horizontal(|ui| self.end(ui)).inner
    }

    /// Draw the buttons at the right of the line under way.
    pub fn end(self, ui: &mut Ui) -> Option<Press> {
        let withheld = enter_withheld(ui.ctx());
        let free = self.enter && on_top(ui.ctx(), ui.layer_id());
        let min = vec2(theme::metrics().dialog_button_width, 0.0);
        let mut pressed = None;
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            // Whether Enter presses another button of the row.
            let mut taken = false;
            // Right to left: the last button goes in first.
            if let Some(text) = self.cancel {
                let button = ui.add(Button::new(text).min_size(min));
                taken |= has_keyboard(ui, button.id);
                if button.clicked() {
                    pressed = Some(Press::Cancel);
                }
            }
            for (i, text) in self.others.into_iter().enumerate().rev() {
                let button = ui.add(Button::new(text).min_size(min));
                taken |= has_keyboard(ui, button.id);
                if button.clicked() {
                    pressed = Some(Press::Other(i));
                }
            }
            if let Some((text, enabled)) = self.confirm {
                // The id the button is about to get.
                let focused = has_keyboard(ui, ui.next_auto_id());
                let marked = !withheld && (focused || (free && !taken));
                let button = if marked && enabled {
                    let v = ui.visuals();
                    let ink = RichText::new(text).color(v.selection.stroke.color);
                    Button::new(ink).fill(v.selection.bg_fill).stroke(Stroke::new(1.0, v.hyperlink_color))
                } else {
                    Button::new(text)
                };
                if ui.add_enabled(enabled, button.min_size(min)).clicked() {
                    pressed = Some(Press::Confirm);
                }
            }
        });
        pressed
    }
}
