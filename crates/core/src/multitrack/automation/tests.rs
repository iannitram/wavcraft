use super::*;
use soundcraft_model::BitDepthSetting;

fn one_track() -> (Multitrack, TrackId) {
    let mut mt = Multitrack::new("T", 48_000, BitDepthSetting::Int24).unwrap();
    let t = mt.add_track(Some("A"), 2).unwrap();
    (mt, t)
}

#[test]
fn points_are_added_in_time_order_and_replaced_at_the_same_time() {
    let (mut mt, t) = one_track();
    let v = AutoParam::Volume;
    assert_eq!(mt.automation_add(t, &v, 2.0, -6.0).unwrap(), 0);
    assert_eq!(mt.automation_add(t, &v, 1.0, 0.0).unwrap(), 0, "earlier lands first");
    assert_eq!(mt.automation_add(t, &v, 3.0, -12.0).unwrap(), 2);
    assert_eq!(mt.automation_add(t, &v, 2.0, -3.0).unwrap(), 1, "same time replaces");
    let pts = &mt.lane(t, &v).unwrap().points;
    assert_eq!(pts.len(), 3);
    assert_eq!(pts[1].value, -3.0);
    assert!(pts.windows(2).all(|w| w[0].at < w[1].at));
}

#[test]
fn values_are_clamped_and_bad_input_is_refused() {
    let (mut mt, t) = one_track();
    mt.automation_add(t, &AutoParam::Pan(0), 0.0, 5.0).unwrap();
    mt.automation_add(t, &AutoParam::Volume, 0.0, 99.0).unwrap();
    assert_eq!(mt.lane(t, &AutoParam::Pan(0)).unwrap().points[0].value, 1.0);
    assert_eq!(mt.lane(t, &AutoParam::Volume).unwrap().points[0].value, 12.0);
    assert!(mt.automation_add(t, &AutoParam::Volume, -1.0, 0.0).is_err());
    assert!(mt.automation_add(t, &AutoParam::Volume, f64::NAN, 0.0).is_err());
    assert!(mt.automation_add(t, &AutoParam::Volume, 1.0, f32::NAN).is_err());
    assert!(parse_param("mute").is_err());
    assert_eq!(parse_param("vol").unwrap(), AutoParam::Volume);
}

#[test]
fn a_moved_point_changes_time_and_value_and_keeps_the_order() {
    let (mut mt, t) = one_track();
    let v = AutoParam::Volume;
    for (s, x) in [(1.0, 0.0), (2.0, -6.0), (3.0, -12.0)] {
        mt.automation_add(t, &v, s, x).unwrap();
    }
    assert_eq!(mt.automation_move(t, &v, 0, 2.5, -1.0).unwrap(), 1, "now between the others");
    let pts = &mt.lane(t, &v).unwrap().points;
    assert_eq!((pts[0].at, pts[1].at, pts[1].value), (96_000, 120_000, -1.0));
    // Dropped on another point's time: that point is replaced.
    assert_eq!(mt.automation_move(t, &v, 1, 3.0, -9.0).unwrap(), 1);
    assert_eq!(mt.lane(t, &v).unwrap().points.len(), 2);
    assert!(mt.automation_move(t, &v, 7, 1.0, 0.0).is_err());
    assert!(mt.automation_move(t, &AutoParam::Pan(0), 0, 1.0, 0.0).is_err(), "no pan lane");
}

#[test]
fn a_point_is_deleted_by_index() {
    let (mut mt, t) = one_track();
    let v = AutoParam::Volume;
    for s in [1.0, 2.0, 3.0] {
        mt.automation_add(t, &v, s, -s as f32).unwrap();
    }
    mt.automation_delete(t, &v, 1).unwrap();
    let vals: Vec<f32> = mt.lane(t, &v).unwrap().points.iter().map(|p| p.value).collect();
    assert_eq!(vals, [-1.0, -3.0]);
    assert!(mt.automation_delete(t, &v, 2).is_err());
}

#[test]
fn thinning_drops_points_on_a_straight_line_and_keeps_corners() {
    let (mut mt, t) = one_track();
    let v = AutoParam::Volume;
    // A ramp with a tiny wobble, then a corner back up.
    for (s, x) in [(0.0, 0.0), (1.0, -3.01), (2.0, -6.0), (3.0, -9.02), (4.0, -12.0), (5.0, 0.0)] {
        mt.automation_add(t, &v, s, x).unwrap();
    }
    let before: Vec<f32> = (0..=50).map(|i| mt.automation_value_at(t, &v, f64::from(i) / 10.0)).collect();
    let removed = mt.automation_thin(t, &v, 0.1).unwrap();
    assert_eq!(removed, 3, "the three points on the ramp go");
    let pts = &mt.lane(t, &v).unwrap().points;
    assert_eq!(pts.iter().map(|p| p.value).collect::<Vec<_>>(), [0.0, -12.0, 0.0]);
    for (i, b) in before.iter().enumerate() {
        let a = mt.automation_value_at(t, &v, i as f64 / 10.0);
        assert!((a - b).abs() <= 0.1 + 1e-4, "curve moved by {} at {}", (a - b).abs(), i);
    }
    assert_eq!(mt.automation_thin(t, &v, 0.0).unwrap(), 0, "nothing more at zero tolerance");
    assert!(mt.automation_thin(t, &v, -1.0).is_err());
}

#[test]
fn the_value_at_a_time_interpolates_holds_and_defaults() {
    let (mut mt, t) = one_track();
    let v = AutoParam::Volume;
    assert_eq!(mt.automation_value_at(t, &v, 1.0), 0.0, "no lane: the default");
    mt.automation_add(t, &v, 1.0, -10.0).unwrap();
    mt.automation_add(t, &v, 3.0, 0.0).unwrap();
    assert_eq!(mt.automation_value_at(t, &v, 0.0), -10.0, "held before the first");
    assert_eq!(mt.automation_value_at(t, &v, 2.0), -5.0, "halfway");
    assert_eq!(mt.automation_value_at(t, &v, 2.5), -2.5);
    assert_eq!(mt.automation_value_at(t, &v, 9.0), 0.0, "held after the last");
    let p = AutoParam::Pan(0);
    mt.automation_add(t, &p, 0.0, -1.0).unwrap();
    mt.automation_add(t, &p, 4.0, 1.0).unwrap();
    assert_eq!(mt.automation_value_at(t, &p, 2.0), 0.0);
}

#[test]
fn the_json_lists_each_tracks_lanes_in_seconds() {
    let (mut mt, t) = one_track();
    mt.automation_add(t, &AutoParam::Volume, 0.5, -6.0).unwrap();
    let j = mt.automation_json();
    assert_eq!(j["A"]["volume"], serde_json::json!([[0.5, -6.0]]));
}
