//! Workbench tab, toggle, view icon, and record button widgets.

use crate::app::*;

/// Borderless workbench panel tab with crisp bottom accent underline when active (no heavy block fill).
pub(in crate::app) fn workbench_tab(ui: &mut egui::Ui, active: bool, label: &str) -> egui::Response {
    let m = theme::metrics();
    let fg = if active { theme::pal().text_strong } else { theme::pal().text_dim };
    let resp = ui.add(egui::Button::new(egui::RichText::new(label).color(fg)).frame(false));
    if active {
        let r = resp.rect;
        ui.painter().line_segment([pos2(r.left(), r.bottom()), pos2(r.right(), r.bottom())], Stroke::new(m.space_xs, theme::pal().accent));
    }
    resp
}

/// Recessed dark workbench toolbar toggle with accent-colored text and subtle inset border when active.
pub(in crate::app) fn workbench_toggle(ui: &mut egui::Ui, active: bool, label: &str, hover: &str) -> egui::Response {
    let m = theme::metrics();
    let fg = if active { theme::pal().accent } else { theme::pal().text_dim };
    let fill = if active { theme::pal().well } else { ui.visuals().panel_fill };
    let stroke = if active { Stroke::new(m.line_width, theme::pal().divider) } else { Stroke::NONE };
    ui.add(egui::Button::new(egui::RichText::new(label).color(fg)).fill(fill).stroke(stroke)).on_hover_text(hover)
}

/// The icon on a Waveform / Multitrack view button.
#[derive(Clone, Copy)]
pub(in crate::app) enum ViewIcon {
    Waveform,
    Multitrack,
}

/// The Waveform / Multitrack view buttons, drawn as Audition's: an icon and a label, the chosen view
/// in the accent colour on a dark well, the other dimmed.
pub(in crate::app) fn view_toggle(ui: &mut egui::Ui, active: bool, icon: ViewIcon, label: &str, hover: &str) -> egui::Response {
    let m = theme::metrics();
    let fg = if active { theme::pal().accent } else { theme::pal().text_dim };
    let font = egui::TextStyle::Button.resolve(ui.style());
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, fg);
    // The icon is sized from the control height, so it scales with the UI.
    let (icon_w, icon_h) = (m.control_height * 0.8, m.control_height * 0.5);
    let pad = m.space_s;
    let size = vec2(pad + icon_w + m.space_xs + galley.size().x + pad, m.control_height.max(galley.size().y + m.space_s));
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let p = ui.painter();
    if active {
        p.rect_filled(rect, m.space_xs, theme::pal().well);
        p.rect_stroke(rect, m.space_xs, Stroke::new(m.line_width, theme::pal().divider), egui::StrokeKind::Inside);
    } else if resp.hovered() {
        p.rect_filled(rect, m.space_xs, theme::pal().button_off);
    }
    let ic = Rect::from_center_size(pos2(rect.left() + pad + icon_w * 0.5, rect.center().y), vec2(icon_w, icon_h));
    let stroke = Stroke::new(1.2, fg);
    p.rect_stroke(ic, 1.5, stroke, egui::StrokeKind::Inside);
    match icon {
        ViewIcon::Waveform => {
            let pts: Vec<Pos2> = [0.0, 0.18, 0.3, 0.42, 0.55, 0.68, 0.8, 1.0]
                .iter()
                .zip([0.0f32, -0.25, 0.3, -0.38, 0.38, -0.2, 0.15, 0.0])
                .map(|(t, a)| pos2(ic.left() + 2.0 + t * (ic.width() - 4.0), ic.center().y + a * ic.height()))
                .collect();
            p.add(egui::Shape::line(pts, stroke));
        }
        ViewIcon::Multitrack => {
            for (row, len) in [(0.3, 0.75), (0.5, 0.5), (0.7, 0.9)] {
                let y = ic.top() + row * ic.height();
                p.line_segment([pos2(ic.left() + 2.0, y), pos2(ic.left() + 2.0 + len * (ic.width() - 4.0), y)], stroke);
            }
        }
    }
    p.galley(pos2(ic.right() + m.space_xs, rect.center().y - galley.size().y * 0.5), galley, fg);
    resp.on_hover_text(hover)
}

/// Solid circular red record button painted directly so it never falls back to a missing glyph.
pub(in crate::app) fn workbench_record_button(ui: &mut egui::Ui, recording: bool, hover: &str) -> egui::Response {
    let m = theme::metrics();
    let side = m.control_height;
    let (rect, resp) = ui.allocate_exact_size(vec2(side, side), Sense::click());
    let p = ui.painter();
    if recording {
        p.rect_filled(rect, m.space_xs, theme::pal().well);
        p.rect_stroke(rect, m.space_xs, Stroke::new(m.line_width, theme::pal().alert), egui::StrokeKind::Inside);
    } else if resp.hovered() {
        p.rect_filled(rect, m.space_xs, theme::pal().button_off);
    }
    let radius = (side * 0.34).max(m.space_s);
    p.circle_filled(rect.center(), radius, theme::pal().alert);
    resp.on_hover_text(hover)
}
