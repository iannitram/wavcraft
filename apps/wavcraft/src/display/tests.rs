use super::*;

#[test]
fn one_column_per_physical_pixel() {
    assert_eq!(physical_columns(800.0, 1.0), 800);
    assert_eq!(physical_columns(800.0, 2.0), 1600);
    assert_eq!(physical_columns(801.4, 1.5), 1202);
    assert_eq!(physical_columns(0.0, 2.0), 1, "never zero columns");
    assert_eq!(physical_columns(100.0, f32::NAN), 100, "a bad scale counts as 1");
    assert_eq!(physical_columns(100.0, 0.0), 100);
}

#[test]
fn columns_sit_on_pixel_centres_and_tile_the_width() {
    // Scale 1: the old maths (left + i + 0.5).
    assert_eq!(column_x(10.0, 0, 1.0), 10.5);
    assert_eq!(column_x(10.0, 3, 1.0), 13.5);
    // Scale 2: columns are half a point apart, centres on quarter points.
    assert_eq!(column_x(10.0, 0, 2.0), 10.25);
    assert_eq!(column_x(10.0, 1, 2.0), 10.75);
    // A left edge between physical pixels snaps to a pixel before counting.
    assert_eq!(column_x(10.3, 0, 2.0), 10.25, "10.3 pt is 20.6 px, which snaps down to 20 px");
    // The last column of a lane ends inside the lane.
    for ppp in [1.0f32, 1.5, 2.0, 3.0] {
        let (left, width) = (7.0f32, 640.0f32);
        let n = physical_columns(width, ppp);
        let last = column_x(left, n - 1, ppp);
        assert!(last > left && last <= left + width, "ppp {ppp}: {last}");
        // The left edge snaps by under a pixel, so the last centre is within a pixel of the right edge.
        assert!((last - (left + width - 0.5 / ppp)).abs() <= 1.0 / ppp + 1e-3, "ppp {ppp}: {last}");
    }
}

#[test]
fn a_hairline_is_one_physical_pixel() {
    assert_eq!(hairline(1.0), 1.0);
    assert_eq!(hairline(2.0), 0.5);
    assert!((hairline(1.5) * 1.5 - 1.0).abs() < 1e-6);
    assert_eq!(hairline(-3.0), 1.0);
}

const MAIN: PxRect = PxRect { x: 0, y: 0, w: 1920, h: 1080 };
const SIDE: PxRect = PxRect { x: 1920, y: 0, w: 1280, h: 1024 };

#[test]
fn a_window_on_a_monitor_is_left_alone() {
    let w = PxRect::new(100, 100, 1280, 720);
    assert_eq!(clamp_to_monitors(w, &[MAIN], 0), w);
    let on_side = PxRect::new(2000, 50, 900, 600);
    assert_eq!(clamp_to_monitors(on_side, &[MAIN, SIDE], 0), on_side);
    // Mostly hanging off the edge but with the title bar reachable.
    let hanging = PxRect::new(1700, 900, 1280, 720);
    assert_eq!(clamp_to_monitors(hanging, &[MAIN], 0), hanging);
}

#[test]
fn a_window_on_an_unplugged_monitor_comes_back_centred_on_the_primary() {
    let gone = PxRect::new(2000, 50, 900, 600);
    assert_eq!(clamp_to_monitors(gone, &[MAIN], 0), PxRect::new(510, 240, 900, 600));
    let far = PxRect::new(-30000, -30000, 900, 600);
    assert_eq!(clamp_to_monitors(far, &[MAIN, SIDE], 0), PxRect::new(510, 240, 900, 600));
    // The primary need not be the first or at the origin.
    assert_eq!(clamp_to_monitors(far, &[MAIN, SIDE], 1), PxRect::new(1920 + 190, 212, 900, 600));
    // Just touching a monitor's edge is not on screen.
    let touching = PxRect::new(1920, 0, 900, 600);
    assert_eq!(clamp_to_monitors(touching, &[MAIN], 0), PxRect::new(510, 240, 900, 600));
}

#[test]
fn a_window_too_big_for_the_primary_is_shrunk_to_it() {
    let big = PxRect::new(5000, 5000, 4000, 3000);
    assert_eq!(clamp_to_monitors(big, &[MAIN], 0), MAIN);
    // A tiny monitor list entry never gives a zero size.
    let tiny = PxRect::new(0, 0, 0, 0);
    let got = clamp_to_monitors(PxRect::new(9000, 9000, 500, 500), &[tiny], 0);
    assert!(got.w >= 1 && got.h >= 1);
}

#[test]
fn no_monitor_list_changes_nothing_and_a_bad_primary_index_uses_the_first() {
    let w = PxRect::new(-5000, 0, 800, 600);
    assert_eq!(clamp_to_monitors(w, &[], 0), w);
    assert_eq!(clamp_to_monitors(w, &[MAIN], 7), PxRect::new(560, 240, 800, 600));
}

#[test]
fn a_small_window_counts_as_on_screen_when_all_of_it_is() {
    let small = PxRect::new(10, 10, 80, 30);
    assert!(is_on_screen(&small, &[MAIN]));
    assert!(!is_on_screen(&small, &[SIDE]));
}

#[test]
fn the_saved_rectangle_round_trips_and_bad_text_is_refused() {
    let r = PxRect::new(-30000, 25, 900, 600);
    assert_eq!(PxRect::parse(&r.to_text()), Some(r));
    assert_eq!(PxRect::parse(" 1, 2, 3, 4 \n"), Some(PxRect::new(1, 2, 3, 4)));
    for bad in ["", "1,2,3", "1,2,3,4,5", "a,b,c,d", "0,0,0,10", "0,0,10,-1", "0,0,200000,10"] {
        assert_eq!(PxRect::parse(bad), None, "{bad:?}");
    }
}
