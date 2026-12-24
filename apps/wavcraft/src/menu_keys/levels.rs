//! What is open, read from the frame just drawn: the menus, their rows in order, and which rows
//! open a submenu. The highlighted row gets an edge here.

use egui::containers::menu::SubMenuButton;
use egui::{Context, Id, LayerId, Order, Popup, Rect, Shape, Stroke, StrokeKind};

use super::with;
use crate::theme;

/// An enabled row of an open menu.
#[derive(Clone, Copy)]
pub(super) struct Row {
    pub id: Id,
    /// It opens a submenu.
    pub submenu: bool,
    pub rect: Rect,
}

/// An open menu: its layer, the button or row that opened it and its rows.
#[derive(Clone)]
pub(super) struct Level {
    pub layer: LayerId,
    pub opener: Id,
    pub rows: Vec<Row>,
}

/// After everything is drawn: note the open menus, outline the highlighted row and close the menus
/// if a row was run from the keyboard.
pub fn after_draw(ctx: &Context) {
    let levels = open_levels(ctx);
    let focus = ctx.memory(|m| m.focused());
    let (row, ran, stays) = with(ctx, |s| (s.row, std::mem::take(&mut s.ran), s.stays));
    let shown = row.filter(|_| row == focus);
    if let Some((layer, r)) = levels.iter().find_map(|l| l.rows.iter().find(|r| Some(r.id) == shown).map(|r| (l.layer, r))) {
        let clip = ctx.read_response(r.id).map_or(r.rect, |x| x.interact_rect);
        let stroke = Stroke::new(theme::metrics().line_width * 2.0, theme::pal().accent);
        ctx.layer_painter(layer).with_clip_rect(clip).rect_stroke(r.rect, 0.0, stroke, StrokeKind::Inside);
    }
    let closes = ran && levels.first().is_none_or(|l| stays != Some(l.layer.id));
    if closes {
        Popup::close_all(ctx);
        ctx.request_repaint();
    }
    // A closed menu gives the keyboard back.
    if (closes || levels.is_empty())
        && let Some(row) = row
    {
        ctx.memory_mut(|m| m.surrender_focus(row));
        with(ctx, |s| (s.row, s.reveal, s.enter) = (None, None, None));
    }
    with(ctx, |s| s.levels = if closes { Vec::new() } else { levels });
}

/// The open menus of the frame just drawn, the root first.
fn open_levels(ctx: &Context) -> Vec<Level> {
    if !Popup::is_any_open(ctx) {
        return Vec::new();
    }
    let widgets = ctx.viewport(|v| v.this_pass.widgets.layers().flat_map(|(_, w)| w.to_vec()).collect::<Vec<_>>());
    let layer_of = |id: Id| LayerId::new(Order::Foreground, id);
    let drawn = |layer: LayerId| widgets.iter().any(|w| w.layer_id == layer);
    let root = widgets.iter().find_map(|w| {
        let id = w.id.with("popup");
        (Popup::is_id_open(ctx, id) && drawn(layer_of(id))).then(|| (w.id, layer_of(id)))
    });
    let mut levels: Vec<Level> = Vec::new();
    let mut next = root;
    while let Some((opener, layer)) = next.take() {
        let arrows = arrows(ctx, layer);
        let rows: Vec<Row> = ctx.viewport(|v| {
            v.this_pass
                .widgets
                .get_layer(layer)
                // A row is clicked and never dragged: that leaves out labels, scroll bars and number fields.
                .filter(|w| w.enabled && w.sense.senses_click() && !w.sense.senses_drag())
                .filter(|w| w.id != layer.id.with("move") && w.id != layer.id && w.rect.is_positive())
                .map(|w| Row { id: w.id, submenu: arrows.iter().any(|a| w.rect.contains(*a)), rect: w.rect })
                .collect()
        });
        next = widgets.iter().filter(|w| w.layer_id == layer).find_map(|w| {
            let child = layer_of(w.id.with("submenu"));
            drawn(child).then_some((w.id, child))
        });
        levels.push(Level { layer, opener, rows });
    }
    levels
}

/// Where a submenu's arrow is drawn in `layer`.
fn arrows(ctx: &Context, layer: LayerId) -> Vec<egui::Pos2> {
    fn walk(shape: &Shape, out: &mut Vec<egui::Pos2>) {
        match shape {
            Shape::Text(t) if t.galley.text() == SubMenuButton::RIGHT_ARROW => out.push(t.galley.rect.translate(t.pos.to_vec2()).center()),
            Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    ctx.graphics(|g| g.get(layer).into_iter().flat_map(|l| l.all_entries()).for_each(|s| walk(&s.shape, &mut out)));
    out
}
