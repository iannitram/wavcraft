//! Default 1280 x 720 right-dock clipping assertions for #1594.

use super::*;

#[test]
fn right_dock_not_clipped_at_default_1280x720_window() {
    let scratch = Scratch::new("720p");
    let mut app = a_window(&scratch);

    let (right_zone, tabs, shapes) = layout_frame(&mut app, 1280.0, 720.0);

    // The editor retains at least EDITOR_MIN width.
    let left_zone_width = app.zone_rects.iter().find(|(z, _)| *z == DockSide::Left).map(|(_, r)| r.width()).unwrap_or(0.0);
    let editor_width = 1280.0 - left_zone_width - right_zone.width();
    assert!(editor_width >= EDITOR_MIN.0, "editor width {editor_width} should be at least EDITOR_MIN {}", EDITOR_MIN.0);

    // Right dock took the width it needed (larger than the legacy 240.0 default).
    assert!(right_zone.width() > 240.0, "right zone width should expand to fit content, got {}", right_zone.width());

    let left_edge = right_zone.left();
    let right_edge = right_zone.right();

    // Check all registered tab rects: none clipped by panel's left edge or past window/panel right.
    assert!(!tabs.is_empty(), "expected right zone tabs");
    for (id, rect) in &tabs {
        assert!(rect.left() >= left_edge - 0.5, "tab {id} rect {:?} clipped by right panel left edge {left_edge}", rect);
        assert!(rect.right() <= right_edge + 0.5, "tab {id} rect {:?} past right edge {right_edge}", rect);
    }

    // Check rendered tab label text shapes.
    let tab_labels = ["Effects Rack", "History", "Playlist", "Match Loudness", "Episode Check", "Transcript"];
    for label in tab_labels {
        let matching: Vec<Rect> = shapes.iter().filter(|(t, _)| t == label).map(|(_, r)| *r).collect();
        assert!(!matching.is_empty(), "tab label {label} should be rendered");
        for r in matching {
            assert!(r.left() >= left_edge - 0.5, "tab label '{label}' rect {:?} clipped by panel left edge {left_edge}", r);
            assert!(r.right() <= right_edge + 0.5, "tab label '{label}' rect {:?} past panel right edge {right_edge}", r);
        }
    }

    // Check Effects Rack buttons (the ones reported clipped: Apply, Save rack, etc.).
    let buttons = ["Power", "▶ Preview", "Apply", "Save rack", "Load rack", "Delete rack"];
    for btn in buttons {
        let matching: Vec<Rect> = shapes.iter().filter(|(t, _)| t == btn).map(|(_, r)| *r).collect();
        assert!(!matching.is_empty(), "button {btn} should be rendered in right dock");
        for r in matching {
            assert!(r.left() >= left_edge - 0.5, "button '{btn}' rect {:?} clipped by panel left edge {left_edge}", r);
            assert!(r.right() <= right_edge + 0.5, "button '{btn}' rect {:?} past panel right edge {right_edge}", r);
        }
    }
}
