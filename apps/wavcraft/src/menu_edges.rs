//! Tick boxes and radios keep their edge in menus: egui's menu style removes every widget stroke,
//! which leaves an unticked box as a flat patch on the menu.

use egui::{Checkbox, IntoAtoms, RadioButton, Response, Stroke, Ui, Widget};

/// A tick box or radio that draws the theme's control edge where the menu style took it away.
pub struct Edged<W>(pub W);

impl<W: Widget> Widget for Edged<W> {
    /// Draw the widget with the edge, then give the menu its own style back.
    fn ui(self, ui: &mut Ui) -> Response {
        let edge = ui.ctx().global_style().visuals.widgets.inactive.bg_stroke;
        let before = ui.visuals().widgets.clone();
        let states = &mut ui.visuals_mut().widgets;
        for state in [&mut states.inactive, &mut states.hovered, &mut states.active] {
            if state.bg_stroke == Stroke::NONE {
                state.bg_stroke = edge;
            }
        }
        let response = self.0.ui(ui);
        ui.visuals_mut().widgets = before;
        response
    }
}

/// `checkbox`, `radio` and `radio_value` for the rows of a menu.
pub trait EdgedUi {
    /// A tick box with its edge.
    fn menu_checkbox<'a>(&mut self, on: &'a mut bool, text: impl IntoAtoms<'a>) -> Response;

    /// A radio with its edge.
    fn menu_radio<'a>(&mut self, chosen: bool, text: impl IntoAtoms<'a>) -> Response;

    /// A radio with its edge that sets `now` to `value` when clicked.
    fn menu_radio_value<'a, T: PartialEq>(&mut self, now: &mut T, value: T, text: impl IntoAtoms<'a>) -> Response;
}

impl EdgedUi for Ui {
    fn menu_checkbox<'a>(&mut self, on: &'a mut bool, text: impl IntoAtoms<'a>) -> Response {
        self.add(Edged(Checkbox::new(on, text)))
    }

    fn menu_radio<'a>(&mut self, chosen: bool, text: impl IntoAtoms<'a>) -> Response {
        self.add(Edged(RadioButton::new(chosen, text)))
    }

    fn menu_radio_value<'a, T: PartialEq>(&mut self, now: &mut T, value: T, text: impl IntoAtoms<'a>) -> Response {
        let mut response = self.menu_radio(*now == value, text);
        if response.clicked() && *now != value {
            *now = value;
            response.mark_changed();
        }
        response
    }
}
