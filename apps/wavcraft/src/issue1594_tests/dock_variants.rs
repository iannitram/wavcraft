//! Handheld 1280 x 800 and document-open right-dock clipping assertions for #1594.

use super::*;

#[test]
fn right_dock_not_clipped_at_1280x800_handheld_window() {
    let scratch = Scratch::new("800p");
    let mut app = a_window(&scratch);

    let (right_zone, tabs, shapes) = layout_frame(&mut app, 1280.0, 800.0);

    let left_edge = right_zone.left();
    let right_edge = right_zone.right();

    assert!(right_zone.width() > 240.0, "right zone width should expand to fit content, got {}", right_zone.width());

    for (id, rect) in &tabs {
        assert!(rect.left() >= left_edge - 0.5, "tab {id} rect {:?} clipped by right panel left edge {left_edge}", rect);
        assert!(rect.right() <= right_edge + 0.5, "tab {id} rect {:?} past right edge {right_edge}", rect);
    }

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

#[test]
fn right_dock_not_clipped_with_document_open() {
    let scratch = Scratch::new("doc-open");
    let mut app = a_window(&scratch);

    let ctx = app.ctx.clone();
    let state = newdoc::empty(&app.new_doc_options(), 44_100, 1, SampleFormat::Int16).expect("an empty document");
    app.add_document(state, &ctx);

    let (right_zone, tabs, shapes) = layout_frame(&mut app, 1280.0, 720.0);

    let left_edge = right_zone.left();
    let right_edge = right_zone.right();

    for (id, rect) in &tabs {
        assert!(rect.left() >= left_edge - 0.5, "tab {id} rect {:?} clipped by right panel left edge {left_edge}", rect);
        assert!(rect.right() <= right_edge + 0.5, "tab {id} rect {:?} past right edge {right_edge}", rect);
    }

    let buttons = ["Power", "▶ Preview", "Apply", "Save rack", "Load rack", "Delete rack"];
    for btn in buttons {
        let matching: Vec<Rect> = shapes.iter().filter(|(t, _)| t == btn).map(|(_, r)| *r).collect();
        assert!(!matching.is_empty(), "button {btn} should be rendered in right dock");
        for r in matching {
            assert!(r.left() >= left_edge - 0.5, "button '{btn}' rect {:?} clipped by panel left edge {left_edge}", r);
        }
    }
}
