//! Brake lever handling with Zwift-style thresholds and hysteresis.
//!
//! ZL brakes when pushed right, ZR when pushed left; the steering direction of
//! each lever is ignored. Users can invert either lever.

/// Lever deflection that starts braking (raw units, 0..100).
pub const BRAKE_PRESS: i32 = 35;
/// Lever deflection that releases braking.
pub const BRAKE_RELEASE: i32 = 20;

/// How far a lever is pulled in the braking direction, 0..1.
pub fn lever_amount(raw: i32, invert: bool) -> f32 {
    let signed = if invert { -raw } else { raw };
    (signed as f32 / 100.0).clamp(0.0, 1.0)
}

#[derive(Debug, Clone, Copy, Default)]
pub struct BrakeState {
    engaged: [bool; 2],
}

impl BrakeState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.engaged = [false; 2];
    }

    /// Combined brake pressure, 0..1.
    ///
    /// `analog` keeps the lever position as pressure once engaged; otherwise
    /// braking is digital like Zwift.
    pub fn pressure(
        &mut self,
        levers: [i32; 4],
        invert_left: bool,
        invert_right: bool,
        analog: bool,
    ) -> f32 {
        let invert = [invert_left, invert_right];
        let mut pressure: f32 = 0.0;
        for side in 0..2 {
            let amount = lever_amount(levers[side], invert[side]);
            let raw = amount * 100.0;
            if self.engaged[side] {
                if raw <= BRAKE_RELEASE as f32 {
                    self.engaged[side] = false;
                }
            } else if raw >= BRAKE_PRESS as f32 {
                self.engaged[side] = true;
            }
            if self.engaged[side] {
                let value = if analog { amount } else { 1.0 };
                pressure = pressure.max(value);
            }
        }
        pressure
    }
}

/// Progressive virtual grade for a brake pressure.
pub fn brake_grade_pct(pressure: f32, strength_pct: f32) -> f32 {
    if pressure <= 0.0 {
        return 0.0;
    }
    pressure.powf(1.4) * strength_pct.clamp(0.0, 25.0)
}

/// Work out whether a lever's brake polarity is inverted from a squeeze.
pub fn invert_from_lever(raw: i32) -> Option<bool> {
    if raw.abs() >= 20 { Some(raw < 0) } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pressure_is_zero_at_centre() {
        let mut brake = BrakeState::new();
        assert_eq!(brake.pressure([0, 0, 0, 0], false, true, false), 0.0);
        assert_eq!(brake.pressure([10, -10, 0, 0], false, true, false), 0.0);
    }

    #[test]
    fn default_polarity_matches_zwift() {
        let mut brake = BrakeState::new();
        // ZL push right, ZR push left.
        assert!((brake.pressure([100, 0, 0, 0], false, true, false) - 1.0).abs() < 1e-6);
        brake.clear();
        assert!((brake.pressure([0, -100, 0, 0], false, true, false) - 1.0).abs() < 1e-6);
        brake.clear();
        // Steering directions do not brake.
        assert_eq!(brake.pressure([-100, 100, 0, 0], false, true, false), 0.0);
    }

    #[test]
    fn hysteresis_holds_until_release_threshold() {
        let mut brake = BrakeState::new();
        assert_eq!(brake.pressure([34, 0, 0, 0], false, true, false), 0.0);
        assert_eq!(brake.pressure([36, 0, 0, 0], false, true, false), 1.0);
        assert_eq!(brake.pressure([25, 0, 0, 0], false, true, false), 1.0);
        assert_eq!(brake.pressure([19, 0, 0, 0], false, true, false), 0.0);
    }

    #[test]
    fn analog_pressure_follows_lever() {
        let mut brake = BrakeState::new();
        assert!((brake.pressure([60, 0, 0, 0], false, true, true) - 0.6).abs() < 1e-6);
        assert!((brake.pressure([80, 0, 0, 0], false, true, true) - 0.8).abs() < 1e-6);
        assert!((brake.pressure([40, 0, 0, 0], false, true, true) - 0.4).abs() < 1e-6);
        assert_eq!(brake.pressure([10, 0, 0, 0], false, true, true), 0.0);
    }

    #[test]
    fn grade_curve_is_progressive() {
        assert_eq!(brake_grade_pct(0.0, 10.0), 0.0);
        let half = brake_grade_pct(0.5, 10.0);
        assert!(half > 0.0 && half < 10.0);
        assert!((brake_grade_pct(1.0, 10.0) - 10.0).abs() < 1e-6);
        assert!((brake_grade_pct(1.0, 100.0) - 25.0).abs() < 1e-6);
    }

    #[test]
    fn learns_inverted_lever() {
        assert_eq!(invert_from_lever(-70), Some(true));
        assert_eq!(invert_from_lever(70), Some(false));
        assert_eq!(invert_from_lever(5), None);
    }
}
