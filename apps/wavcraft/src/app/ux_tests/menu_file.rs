//! The File menu's rows, their order and their groups: the audit's menus-25.

use egui::{Rect, Shape};

use super::Win;
use crate::menus::bar;
use crate::v1;

/// The drawn shapes in paint order, lists flattened.
fn flat<'a>(shape: &'a Shape, out: &mut Vec<&'a Shape>) {
    match shape {
        Shape::Vec(v) => v.iter().for_each(|s| flat(s, out)),
        s => out.push(s),
    }
}

/// The rows run in order, and each separator stands between its own two groups: none missing, doubled or extra.
#[test]
fn the_file_menu_is_grouped_and_never_doubles_a_separator() {
    let mut win = Win::with_file("ux-file-order");
    win.size = egui::vec2(1280.0, 1400.0);
    win.draw();
    win.click("#0 File");
    let output = win.frame(Vec::new());
    let mut shapes = Vec::new();
    output.shapes.iter().for_each(|s| flat(&s.shape, &mut shapes));
    let text = |label: String| -> Rect {
        let found = shapes.iter().rev().find_map(|s| match s {
            Shape::Text(t) if t.galley.text() == label => Some(t.galley.rect.translate(t.pos.to_vec2())),
            _ => None,
        });
        found.unwrap_or_else(|| panic!("no text {label:?}"))
    };
    let (open, quit) = (text(bar::OPEN.label()), text(bar::QUIT.label()));
    // The menu's own frame: what is painted before it is the window behind, whose lines do not count.
    let (start, menu) = shapes
        .iter()
        .enumerate()
        .rev()
        .find_map(|(i, s)| match s {
            Shape::Rect(r) if r.rect.contains_rect(open) && r.rect.contains_rect(quit) => Some((i, r.rect)),
            _ => None,
        })
        .expect("the menu's frame");
    let mut rules: Vec<f32> = shapes[start..]
        .iter()
        .filter_map(|s| match s {
            Shape::LineSegment { points: [a, b], .. } if a.y == b.y && menu.contains(*a) && menu.contains(*b) => Some(a.y),
            _ => None,
        })
        .collect();
    rules.sort_by(f32::total_cmp);

    // Every row, top to bottom, one list to a group; a build may not offer some of them.
    let groups: [&[bar::BarEntry]; 9] = [
        &[bar::OPEN, bar::OPEN_RECENT, bar::OPEN_APPEND, bar::NEW],
        &[bar::CLOSE, bar::CLOSE_ALL],
        &[bar::SAVE, bar::SAVE_AS, bar::SAVE_SELECTION, bar::SAVE_ALL, bar::SAMPLE_TYPE, bar::INCLUDE_METADATA],
        &[bar::IMPORT, bar::EXPORT],
        &[bar::SAVE_SESSION, bar::SAVE_SESSION_AS, bar::OPEN_SESSION],
        &[bar::RUN_SCRIPT, bar::BATCH],
        &[bar::NEW_RECORDING, bar::RECORD_NOW],
        &[bar::SESSION_FOLDER, bar::DEFAULT_SESSION_FOLDER],
        &[bar::EXPORT_SETTINGS, bar::IMPORT_SETTINGS, bar::RESTORE_DEFAULTS],
    ];
    let offered = |g: &[bar::BarEntry]| -> Vec<bar::BarEntry> { g.iter().copied().filter(|t| t.offered_in(v1::RELEASE)).collect() };
    let mut groups: Vec<Vec<bar::BarEntry>> = groups.iter().map(|g| offered(g)).collect();
    groups.retain(|g| !g.is_empty());
    groups.push(vec![bar::QUIT]);

    let rows: Vec<(String, f32)> = groups.iter().flatten().map(|t| (t.label(), text(t.label()).center().y)).collect();
    assert!(rows.windows(2).all(|w| w[0].1 < w[1].1), "rows out of order: {rows:?}");
    assert_eq!(rules.len(), groups.len() - 1, "separators at {rules:?}");
    for (y, pair) in rules.iter().zip(groups.windows(2)) {
        let (Some(above), Some(below)) = (pair[0].last(), pair[1].first()) else { continue };
        let (a, b) = (text(above.label()), text(below.label()));
        assert!(a.center().y < *y && *y < b.center().y, "no separator between {} and {}", above.label(), below.label());
    }
}
