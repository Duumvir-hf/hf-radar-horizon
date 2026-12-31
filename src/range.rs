//! The altitude-modulated radar range formula.
//!
//! Vanilla `Fleet_DetectionStrength` rejects a target beyond the geometric horizon, which is
//! ~345 km for a grounded observer against a target at cruise altitude and saturates without
//! reaching a large radar's `m_mdl_radar` range. `MapMode_DrawRadarSweep` repeats the clamp.
//!
//! Instead, the effective radar range grows linearly with the observer's altitude:
//! - at minimum altitude (0 m) it is clamped to `MIN_RADAR_RANGE_KM` (350 km), capped by the
//!   radar's own range so small radars do not shrink;
//! - at maximum altitude (9000 m, the game's altitude clamp) it is the radar's full range;
//! - in between it interpolates linearly.

/// Grounded range floor in km (the ~350 km vanilla horizon against a 9 km cruise target).
pub(crate) const MIN_RADAR_RANGE_KM: f32 = 350.0;
/// The top of the game's strategic-map altitude ramp (`clamp(+0x168, 0, 9000)` in 1.163).
pub(crate) const MAX_ALTITUDE_M: f32 = 9000.0;

/// Effective radar range in km for the given observer altitude in metres and radar range in km.
pub(crate) fn effective_radar_range(altitude_m: f32, radar_max_km: f32) -> f32 {
    if !radar_max_km.is_finite() || radar_max_km <= 0.0 {
        return 0.0;
    }

    let low = radar_max_km.min(MIN_RADAR_RANGE_KM);
    let fraction = if altitude_m.is_finite() {
        (altitude_m / MAX_ALTITUDE_M).clamp(0.0, 1.0)
    } else {
        0.0
    };
    low + (radar_max_km - low) * fraction
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grounded_range_is_the_floor_capped_by_the_radar() {
        assert_eq!(effective_radar_range(0.0, 400.0), 350.0);
        assert_eq!(effective_radar_range(0.0, 750.0), 350.0);
        assert_eq!(effective_radar_range(0.0, 300.0), 300.0);
    }

    #[test]
    fn full_altitude_reaches_the_radar_range() {
        assert_eq!(effective_radar_range(MAX_ALTITUDE_M, 400.0), 400.0);
        assert_eq!(effective_radar_range(MAX_ALTITUDE_M, 750.0), 750.0);
        assert_eq!(effective_radar_range(MAX_ALTITUDE_M, 300.0), 300.0);
    }

    #[test]
    fn halfway_altitude_is_halfway_between_floor_and_radar() {
        assert_eq!(effective_radar_range(4500.0, 400.0), 375.0);
        assert_eq!(effective_radar_range(4500.0, 750.0), (350.0 + 750.0) / 2.0);
    }

    #[test]
    fn altitude_is_clamped_to_the_game_ramp() {
        assert_eq!(effective_radar_range(-100.0, 750.0), 350.0);
        assert_eq!(effective_radar_range(12000.0, 750.0), 750.0);
    }

    #[test]
    fn a_missing_or_nonsense_radar_range_is_zero() {
        assert_eq!(effective_radar_range(4500.0, 0.0), 0.0);
        assert_eq!(effective_radar_range(4500.0, -10.0), 0.0);
        assert_eq!(effective_radar_range(4500.0, f32::NAN), 0.0);
    }
}
