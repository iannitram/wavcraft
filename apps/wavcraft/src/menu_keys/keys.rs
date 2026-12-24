//! The keys of an open menu. A row is opened or run by asking egui to click it (the request a
//! screen reader makes), so it does what a click on it does.

use egui::{Context, Event, Id, Key, Popup};

use super::input::{click, hide_pointer, reveal, take};
use super::{State, state_id, with};

/// How many frames a newly opened menu has to show a row before the highlight is given up.
const WAIT: u8 = 4;

/// Before anything reads the input: move the highlight and take the menu's keys away from the rest.
pub fn before_draw(ctx: &Context) {
    let Some(mut s) = ctx.data(|d| d.get_temp::<State>(state_id())) else { return };
    if !Popup::is_any_open(ctx) || s.levels.is_empty() {
        return;
    }
    // A moving mouse takes over: one highlight at a time.
    if ctx.input(|i| i.events.iter().any(|e| matches!(e, Event::PointerMoved(_) | Event::PointerButton { .. })))
        && let Some(row) = s.row.take()
    {
        ctx.memory_mut(|m| m.surrender_focus(row));
    }
    enter_pending(ctx, &mut s);
    for key in take(ctx) {
        if !press(ctx, &mut s, key) {
            break;
        }
    }
    // Once, for the row the keys ended on.
    if let Some(row) = s.reveal.take() {
        reveal(ctx, row);
    }
    with(ctx, |stored| *stored = s);
}

/// Give a newly opened menu its highlight once its rows are drawn.
fn enter_pending(ctx: &Context, s: &mut State) {
    let Some((layer, left)) = s.enter.take() else { return };
    match s.levels.iter().find(|l| l.layer.id == layer).and_then(|l| l.rows.first()) {
        Some(row) => highlight(ctx, s, row.id),
        None if left > 0 => {
            s.enter = Some((layer, left - 1));
            ctx.request_repaint();
        }
        None => {}
    }
}

/// Act on one key; `false` when the menus changed and later keys would act on stale rows.
fn press(ctx: &Context, s: &mut State, key: Key) -> bool {
    let at = place(ctx, s);
    hide_pointer(ctx, &s.levels);
    let deepest = s.levels.len() - 1;
    let (level, index) = at.unwrap_or((deepest, usize::MAX));
    let row = s.levels[level].rows.get(index).copied();
    match key {
        Key::ArrowUp | Key::ArrowDown => {
            let n = s.levels[level].rows.len();
            if n == 0 {
                return true;
            }
            if level < deepest {
                click(ctx, s.levels[level + 1].opener);
            }
            let to = match (key == Key::ArrowDown, row) {
                (true, Some(_)) => (index + 1) % n,
                (true, None) => 0,
                (false, Some(_)) => (index + n - 1) % n,
                (false, None) => n - 1,
            };
            highlight(ctx, s, s.levels[level].rows[to].id);
            level == deepest
        }
        Key::ArrowRight => {
            match row.filter(|r| r.submenu) {
                Some(row) => open(ctx, s, level, row.id),
                None => neighbour(ctx, s, 1),
            }
            false
        }
        Key::ArrowLeft => {
            if deepest > 0 {
                close(ctx, s, deepest);
            } else {
                neighbour(ctx, s, -1);
            }
            false
        }
        Key::Enter | Key::Space => {
            match row {
                Some(row) if row.submenu => open(ctx, s, level, row.id),
                Some(row) => {
                    click(ctx, row.id);
                    s.ran = true;
                }
                None => return true,
            }
            false
        }
        Key::Escape => {
            if deepest > 0 {
                close(ctx, s, deepest);
            } else {
                Popup::close_all(ctx);
                if let Some(row) = s.row.take() {
                    ctx.memory_mut(|m| m.surrender_focus(row));
                }
                s.levels.clear();
            }
            false
        }
        _ => true,
    }
}

/// The level and row the keys start from: the highlighted row, else the row under the pointer.
fn place(ctx: &Context, s: &State) -> Option<(usize, usize)> {
    let find = |wanted: &dyn Fn(&super::levels::Row) -> bool| {
        s.levels.iter().enumerate().rev().find_map(|(l, level)| level.rows.iter().position(wanted).map(|r| (l, r)))
    };
    let pointer = ctx.pointer_hover_pos();
    s.row.and_then(|id| find(&|r| r.id == id)).or_else(|| pointer.and_then(|p| find(&|r| r.rect.contains(p))))
}

/// Highlight a row and bring it into view.
fn highlight(ctx: &Context, s: &mut State, row: Id) {
    ctx.memory_mut(|m| m.request_focus(row));
    (s.row, s.reveal) = (Some(row), Some(row));
    ctx.request_repaint();
}

/// Open the submenu of `row` (in `level`) and go to its first row.
fn open(ctx: &Context, s: &mut State, level: usize, row: Id) {
    highlight(ctx, s, row);
    if s.levels.get(level + 1).is_none_or(|child| child.opener != row) {
        click(ctx, row);
    }
    s.enter = Some((row.with("submenu"), WAIT));
}

/// Close the submenu at `level` and highlight the row that opened it.
fn close(ctx: &Context, s: &mut State, level: usize) {
    let opener = s.levels[level].opener;
    click(ctx, opener);
    highlight(ctx, s, opener);
}

/// Open the menu `step` places along the bar, when the open menu is one of the bar's.
fn neighbour(ctx: &Context, s: &mut State, step: isize) {
    let Some(at) = s.levels.first().and_then(|root| s.bar.iter().position(|b| *b == root.opener)) else { return };
    let next = s.bar[(at as isize + step).rem_euclid(s.bar.len() as isize) as usize];
    click(ctx, next);
    (s.row, s.enter) = (None, Some((next.with("popup"), WAIT)));
    ctx.request_repaint();
}
