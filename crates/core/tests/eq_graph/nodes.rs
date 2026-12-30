//! Node dragging, hit-testing, and zero-size view tests for EQ graph.

use super::*;

#[test]
fn node_drag_follows_the_pixel_and_clamps_to_the_view() {
    let v = view();
    let (freq, gain) = node_drag(&v, 400.0, 75.0);
    near(freq, 632.4555, 0.07);
    near(gain, 9.0, 1e-3);
    let (freq, gain) = node_drag(&v, -50.0, -50.0);
    near(freq, 20.0, 1e-3);
    near(gain, 18.0, 1e-3);
    let (freq, gain) = node_drag(&v, 5000.0, 5000.0);
    near(freq, 20000.0, 1e-1);
    near(gain, -18.0, 1e-3);
}

#[test]
fn nearest_node_picks_the_closest_node() {
    let v = view();
    // Click (0, 200): 200 px from the top-left node, 100 px from the bottom-left node.
    assert_eq!(nearest_node(&v, &[TOP_LEFT, BOTTOM_LEFT, RIGHT_MIDDLE], 0.0, 200.0, 250.0), Some(1));
    assert_eq!(nearest_node(&v, &[BOTTOM_LEFT, TOP_LEFT, RIGHT_MIDDLE], 0.0, 200.0, 250.0), Some(0));
    // Click (790, 140): 14.1 px from the right-middle node.
    assert_eq!(nearest_node(&v, &[TOP_LEFT, BOTTOM_LEFT, RIGHT_MIDDLE], 790.0, 140.0, 20.0), Some(2));
}

#[test]
fn nearest_node_first_node_wins_a_tie() {
    let v = view();
    assert_eq!(nearest_node(&v, &[TOP_LEFT, TOP_LEFT, BOTTOM_LEFT], 0.0, 0.0, 10.0), Some(0));
}

#[test]
fn nearest_node_is_none_outside_the_radius() {
    let v = view();
    assert_eq!(nearest_node(&v, &[TOP_LEFT, BOTTOM_LEFT, RIGHT_MIDDLE], 400.0, 150.0, 100.0), None);
    assert_eq!(nearest_node(&v, &[], 0.0, 0.0, 100.0), None);
}

#[test]
fn nearest_node_radius_edge_is_inclusive() {
    let v = view();
    // Click (3, 4) is exactly 5 px from the top-left node at (0, 0).
    assert_eq!(nearest_node(&v, &[TOP_LEFT], 3.0, 4.0, 5.0), Some(0));
    assert_eq!(nearest_node(&v, &[TOP_LEFT], 3.0, 4.0, 4.9), None);
    assert_eq!(nearest_node(&v, &[TOP_LEFT], 0.0, 0.0, 0.0), Some(0));
}

#[test]
fn nearest_node_skips_non_finite_nodes() {
    let v = view();
    // A NaN frequency would land at x = 0; the click at (0, 150) must not pick it.
    let nodes = [(f32::NAN, 0.0), (20000.0, f32::NAN), RIGHT_MIDDLE];
    assert_eq!(nearest_node(&v, &nodes, 0.0, 150.0, 1000.0), Some(2));
}

#[test]
fn nearest_node_bad_click_or_radius_is_none() {
    let v = view();
    assert_eq!(nearest_node(&v, &[TOP_LEFT], f32::NAN, 0.0, 10.0), None);
    assert_eq!(nearest_node(&v, &[TOP_LEFT], 0.0, f32::INFINITY, 10.0), None);
    assert_eq!(nearest_node(&v, &[TOP_LEFT], 0.0, 0.0, f32::NAN), None);
    assert_eq!(nearest_node(&v, &[TOP_LEFT], 0.0, 0.0, -1.0), None);
}

#[test]
fn zero_size_view_is_inert() {
    let v = GraphView { f_lo: 20.0, f_hi: 20000.0, db_range: 18.0, width_px: 0.0, height_px: 0.0 };
    near(v.x_of_freq(1000.0), 0.0, 1e-3);
    near(v.freq_at_x(100.0), 0.0, 1e-3);
    near(v.y_of_gain(6.0), 0.0, 1e-3);
    near(v.gain_at_y(100.0), 0.0, 1e-3);
    assert_eq!(node_drag(&v, 10.0, 10.0), (0.0, 0.0));
    assert_eq!(nearest_node(&v, &[TOP_LEFT], 0.0, 0.0, 100.0), None);
}
