//! Tests for multitrack track height presets.

use super::*;
use soundcraft_model::BitDepthSetting;

/// Builds a 48 kHz multitrack session with one mono track.
fn setup() -> Result<(Multitrack, TrackId), MtError> {
    let mut m = Multitrack::new("Demo", 48_000, BitDepthSetting::Int24)?;
    let id = m.add_track(Some("Voice"), 1)?;
    Ok((m, id))
}

#[test]
fn new_track_height_is_medium_88() -> Result<(), MtError> {
    let (m, id) = setup()?;
    assert_eq!(m.track_height(id), Ok(TrackHeight::Medium));
    assert_eq!(m.track_height_points(id), Ok(88.0));
    Ok(())
}

#[test]
fn set_track_height_returns_old_and_applies() -> Result<(), MtError> {
    let (mut m, id) = setup()?;
    assert_eq!(m.set_track_height(id, TrackHeight::Large), Ok(TrackHeight::Medium));
    assert_eq!(m.track_height(id), Ok(TrackHeight::Large));
    assert_eq!(m.track_height_points(id), Ok(132.0));
    Ok(())
}

#[test]
fn set_track_height_named_ignores_case_and_spaces() -> Result<(), MtError> {
    let (mut m, id) = setup()?;
    assert_eq!(m.set_track_height_named(id, "  SMALL "), Ok(TrackHeight::Medium));
    assert_eq!(m.track_height_points(id), Ok(46.0));
    Ok(())
}

#[test]
fn named_unknown_and_custom_are_refused_and_change_nothing() -> Result<(), MtError> {
    let (mut m, id) = setup()?;
    let msg = |name: &str| MtError(format!("a track height is one of micro, mini, small, medium, large, jumbo, extreme, not {name:?}"));
    assert_eq!(m.set_track_height_named(id, "huge"), Err(msg("huge")));
    assert_eq!(m.set_track_height_named(id, "custom"), Err(msg("custom")));
    assert_eq!(m.track_height(id), Ok(TrackHeight::Medium));
    Ok(())
}

#[test]
fn custom_height_points_are_clamped() -> Result<(), MtError> {
    let (mut m, id) = setup()?;
    m.set_track_height(id, TrackHeight::Custom(5000))?;
    assert_eq!(m.track_height_points(id), Ok(440.0));
    m.set_track_height(id, TrackHeight::Custom(1))?;
    assert_eq!(m.track_height_points(id), Ok(16.0));
    assert_eq!(m.track_height(id), Ok(TrackHeight::Custom(1)));
    Ok(())
}

#[test]
fn step_taller_from_medium_is_large() -> Result<(), MtError> {
    let (mut m, id) = setup()?;
    assert_eq!(m.step_track_height(id, true), Ok(TrackHeight::Large));
    assert_eq!(m.step_track_height(id, true), Ok(TrackHeight::Jumbo));
    assert_eq!(m.track_height(id), Ok(TrackHeight::Jumbo));
    Ok(())
}

#[test]
fn step_taller_stops_at_extreme() -> Result<(), MtError> {
    let (mut m, id) = setup()?;
    m.set_track_height(id, TrackHeight::Jumbo)?;
    assert_eq!(m.step_track_height(id, true), Ok(TrackHeight::Extreme));
    assert_eq!(m.step_track_height(id, true), Ok(TrackHeight::Extreme));
    Ok(())
}

#[test]
fn step_shorter_stops_at_micro() -> Result<(), MtError> {
    let (mut m, id) = setup()?;
    m.set_track_height(id, TrackHeight::Small)?;
    assert_eq!(m.step_track_height(id, false), Ok(TrackHeight::Mini));
    assert_eq!(m.step_track_height(id, false), Ok(TrackHeight::Micro));
    assert_eq!(m.step_track_height(id, false), Ok(TrackHeight::Micro));
    Ok(())
}

#[test]
fn step_from_custom_goes_to_the_next_preset() -> Result<(), MtError> {
    let (mut m, id) = setup()?;
    m.set_track_height(id, TrackHeight::Custom(100))?;
    assert_eq!(m.step_track_height(id, true), Ok(TrackHeight::Large));
    m.set_track_height(id, TrackHeight::Custom(100))?;
    assert_eq!(m.step_track_height(id, false), Ok(TrackHeight::Medium));
    Ok(())
}

#[test]
fn unknown_track_is_refused_everywhere() -> Result<(), MtError> {
    let (mut m, id) = setup()?;
    m.remove_track(id)?;
    let gone = Err(MtError("no such track".to_string()));
    assert_eq!(m.track_height(id), gone);
    assert_eq!(m.track_height_points(id), Err(MtError("no such track".to_string())));
    assert_eq!(m.set_track_height(id, TrackHeight::Large), Err(MtError("no such track".to_string())));
    assert_eq!(m.set_track_height_named(id, "large"), Err(MtError("no such track".to_string())));
    assert_eq!(m.step_track_height(id, true), Err(MtError("no such track".to_string())));
    Ok(())
}

#[test]
fn setting_one_track_leaves_the_others() -> Result<(), MtError> {
    let (mut m, id) = setup()?;
    let other = m.add_track(Some("Guitar"), 2)?;
    m.set_track_height(id, TrackHeight::Jumbo)?;
    assert_eq!(m.track_height(other), Ok(TrackHeight::Medium));
    assert_eq!(m.track_height(id), Ok(TrackHeight::Jumbo));
    Ok(())
}
