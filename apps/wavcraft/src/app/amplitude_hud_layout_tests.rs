//! Tests for amplitude HUD layout placement.

use super::*;

#[test]
fn fresh_hud_rect_is_inside_editor_and_clear_of_toolbar() {
    let toolbar = Rect::from_min_max(pos2(0.0, 40.0), pos2(1280.0, 92.0));
    let editor = Rect::from_min_max(pos2(0.0, 124.0), pos2(1280.0, 680.0));
    let hud = hud_place::amplitude_hud_default_rect(editor, Some(toolbar), amplitude_hud_size());

    assert!(editor.contains_rect(hud));
    assert!(!hud.intersects(toolbar));
}
