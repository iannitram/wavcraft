//! Piecewise-linear envelope sanitization and evaluation.

pub fn piecewise_linear(points: &[(f32, f32)], times: &[f32]) -> Vec<f32> {
    if points.is_empty() {
        return Vec::new();
    }

    // Sanitize input points according to the rules
    let mut sanitized_points = Vec::with_capacity(points.len());
    let mut last_time = f32::NEG_INFINITY;

    for &(time, gain) in points {
        // Rule 1: Drop points with non-finite time
        if !time.is_finite() {
            continue;
        }

        // Rule 2: Replace non-finite gains with 1.0
        let sanitized_gain = if gain.is_finite() { gain } else { 1.0 };

        // Rule 3: Drop points whose time is not strictly greater than the last kept point
        if time <= last_time {
            continue;
        }

        sanitized_points.push((time, sanitized_gain));
        last_time = time;
    }

    // Rule 4: Return empty Vec if no points remain after sanitization
    if sanitized_points.is_empty() {
        return Vec::new();
    }

    let mut result = Vec::with_capacity(times.len());

    for &t in times {
        if t <= sanitized_points[0].0 {
            // Clamp low
            result.push(sanitized_points[0].1);
        } else if t >= sanitized_points[sanitized_points.len() - 1].0 {
            // Clamp high
            result.push(sanitized_points[sanitized_points.len() - 1].1);
        } else {
            // Find the segment and interpolate
            let mut found = false;
            for i in 0..sanitized_points.len() - 1 {
                let (t0, g0) = sanitized_points[i];
                let (t1, g1) = sanitized_points[i + 1];

                if t0 <= t && t <= t1 {
                    // Handle the case where t1 == t0 (avoid division by zero)
                    if t1 == t0 {
                        result.push(g1);
                    } else {
                        let gain = g0 + (t - t0) / (t1 - t0) * (g1 - g0);
                        result.push(gain);
                    }
                    found = true;
                    break;
                }
            }

            // This shouldn't happen due to the earlier clamping, but just in case
            if !found {
                result.push(sanitized_points[sanitized_points.len() - 1].1);
            }
        }
    }

    result
}
