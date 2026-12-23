//! A menu that is cut off shows that it goes on.

use super::Win;

/// How many solid scroll bars' handles and tracks are drawn.
fn bars(win: &mut Win) -> usize {
    fn count(shape: &egui::Shape, width: f32) -> usize {
        match shape {
            egui::Shape::Rect(r) => usize::from((r.rect.width() - width).abs() < 0.5 && r.rect.height() > 2.0 * width),
            egui::Shape::Vec(v) => v.iter().map(|s| count(s, width)).sum(),
            _ => 0,
        }
    }
    let width = egui::style::ScrollStyle::solid().bar_width;
    // The pointer is away from the menu: a bar that shows only under it does not count.
    let output = win.frame(vec![egui::Event::PointerGone]);
    output.shapes.iter().map(|s| count(&s.shape, width)).sum()
}

#[test]
fn a_cut_off_view_menu_shows_a_scroll_bar() {
    let mut win = Win::with_file("ux-bar");
    win.size = egui::vec2(900.0, 360.0);
    win.draw();
    let before = bars(&mut win);
    win.click("#0 View");
    assert!(bars(&mut win) > before);
}
