const MIN_MOTION_FOR_FIT: f64 = 1.0;
const MAX_DAILY_STEPS: i64 = 60_000;

#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct Motion {
    previous: Option<[f64; 3]>,
    total: f64,
}

impl Motion {
    pub(crate) fn push(&mut self, x: f64, y: f64, z: f64) {
        if !x.is_finite() || !y.is_finite() || !z.is_finite() {
            return;
        }
        if let Some([px, py, pz]) = self.previous {
            let dx = px - x;
            let dy = py - y;
            let dz = pz - z;
            let delta = (dx * dx + dy * dy + dz * dz).sqrt();
            if !delta.is_finite() {
                return;
            }
            let next_total = self.total + delta;
            if !next_total.is_finite() {
                return;
            }
            self.total = next_total;
        }
        self.previous = Some([x, y, z]);
    }

    #[must_use]
    pub(crate) fn total(&self) -> f64 {
        self.total
    }
}

#[must_use]
pub(crate) fn estimate(motion: f64, coefficient: f64) -> Option<i64> {
    if !motion.is_finite()
        || !coefficient.is_finite()
        || motion < MIN_MOTION_FOR_FIT
        || coefficient <= 0.0
    {
        return None;
    }
    let rounded = (motion * coefficient).round();
    Some(rounded.clamp(0.0, MAX_DAILY_STEPS as f64) as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_motion_is_zero() {
        assert_eq!(Motion::default().total().to_bits(), 0.0_f64.to_bits());
    }

    #[test]
    fn single_sample_has_zero_motion() {
        let mut motion = Motion::default();
        motion.push(1.0, 2.0, 3.0);
        assert_eq!(motion.total().to_bits(), 0.0_f64.to_bits());
    }

    #[test]
    fn accumulates_euclidean_deltas_between_consecutive_samples() {
        let mut motion = Motion::default();
        motion.push(0.0, 0.0, 0.0);
        motion.push(3.0, 4.0, 0.0);
        motion.push(3.0, 4.0, 12.0);
        motion.push(1.0, 2.0, 11.0);
        assert!((motion.total() - 20.0).abs() < 1e-12);
    }

    #[test]
    fn ignores_nonfinite_samples_without_breaking_sequence() {
        let mut motion = Motion::default();
        motion.push(f64::NAN, 0.0, 0.0);
        motion.push(0.0, f64::INFINITY, 0.0);
        motion.push(0.0, 0.0, f64::NEG_INFINITY);
        assert_eq!(motion.total().to_bits(), 0.0_f64.to_bits());

        motion.push(0.0, 0.0, 0.0);
        motion.push(f64::NAN, 1.0, 2.0);
        motion.push(1.0, f64::INFINITY, 2.0);
        motion.push(1.0, 2.0, f64::NEG_INFINITY);
        motion.push(3.0, 4.0, 0.0);
        assert!((motion.total() - 5.0).abs() < 1e-12);
    }

    #[test]
    fn ignores_delta_overflow_from_extreme_finite_samples() {
        let mut motion = Motion::default();
        motion.push(f64::MAX, 0.0, 0.0);
        motion.push(-f64::MAX, 0.0, 0.0);
        assert!(motion.total().is_finite());
        assert_eq!(motion.total().to_bits(), 0.0_f64.to_bits());
    }

    #[test]
    fn estimate_returns_none_below_minimum_motion() {
        assert_eq!(estimate(0.0, 100.0), None);
        assert_eq!(estimate(0.999_999, 100.0), None);
        assert_eq!(estimate(-5.0, 100.0), None);
    }

    #[test]
    fn estimate_accepts_exact_minimum_motion() {
        assert_eq!(estimate(1.0, 100.0), Some(100));
    }

    #[test]
    fn estimate_returns_none_for_nonpositive_coefficient() {
        assert_eq!(estimate(10.0, 0.0), None);
        assert_eq!(estimate(10.0, -2.5), None);
    }

    #[test]
    fn estimate_rejects_nonfinite_inputs() {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(estimate(bad, 100.0), None);
            assert_eq!(estimate(10.0, bad), None);
            assert_eq!(estimate(bad, bad), None);
        }
    }

    #[test]
    fn estimate_rounds_half_away_from_zero() {
        assert_eq!(estimate(1.0, 10.4), Some(10));
        assert_eq!(estimate(1.0, 10.5), Some(11));
        assert_eq!(estimate(1.0, 11.5), Some(12));
        assert_eq!(estimate(2.0, 10.25), Some(21));
    }

    #[test]
    fn estimate_caps_at_noop_max_daily_steps() {
        assert_eq!(estimate(1000.0, 100.0), Some(60_000));
        assert_eq!(estimate(1.0, 60_000.0), Some(60_000));
        assert_eq!(estimate(1.0, 60_000.4), Some(60_000));
        assert_eq!(estimate(1.0, 60_000.6), Some(60_000));
        assert_eq!(estimate(f64::MAX, 2.0), Some(60_000));
    }

    #[test]
    fn motion_total_feeds_estimate() {
        let mut motion = Motion::default();
        motion.push(0.0, 0.0, 0.0);
        motion.push(6.0, 8.0, 0.0);
        assert_eq!(estimate(motion.total(), 850.5), Some(8_505));
    }
}
