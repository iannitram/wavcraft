//! High-DPI physical pixel column and hairline maths.

/// `pixels_per_point` as the maths may use it: finite and above zero, else 1.
pub fn sane_scale(ppp: f32) -> f32 {
    if ppp.is_finite() && ppp > 0.0 { ppp } else { 1.0 }
}

/// How many columns span `width_points` at `ppp`: one per physical pixel (at least 1).
pub fn physical_columns(width_points: f32, ppp: f32) -> usize {
    (width_points.max(0.0) * sane_scale(ppp)).round().max(1.0) as usize
}

/// The x (in points) of the centre of physical-pixel column `i` of a lane whose left edge is
/// `left_points`. The left edge is snapped down to a whole physical pixel first, so the columns never run past
/// the lane's right edge.
pub fn column_x(left_points: f32, i: usize, ppp: f32) -> f32 {
    let ppp = sane_scale(ppp);
    ((left_points * ppp).floor() + i as f32 + 0.5) / ppp
}

/// A line one physical pixel wide, in points.
#[cfg(test)]
pub fn hairline(ppp: f32) -> f32 {
    1.0 / sane_scale(ppp)
}
