//! Small numeric helpers shared by the illustrations.

use std::f64::consts::TAU;

/// Clamps to `[0, 1]`. `NaN` maps to 0 so a bad input can never escape the range.
pub fn clamp01(x: f64) -> f64 {
    if x.is_nan() { 0.0 } else { x.clamp(0.0, 1.0) }
}

/// Hermite smoothstep of `x` between the edges `a` and `b`.
pub fn smoothstep(a: f64, b: f64, x: f64) -> f64 {
    let t = clamp01((x - a) / (b - a));
    t * t * (3.0 - 2.0 * t)
}

/// Smoothstep on the unit interval.
pub fn ease(x: f64) -> f64 {
    smoothstep(0.0, 1.0, x)
}

/// `sin(2πt / period + phase)`: a slow oscillation with the given period in seconds.
pub fn wave(t: f64, period: f64, phase: f64) -> f64 {
    (TAU * t / period + phase).sin()
}

/// Parity of an integer as a sign: odd is `+1`, even is `-1`. Correct for negatives.
pub fn odd_sign(k: i64) -> f64 {
    if k.rem_euclid(2) == 1 { 1.0 } else { -1.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamp01_handles_out_of_range_and_nan() {
        assert_eq!(clamp01(-1.0), 0.0);
        assert_eq!(clamp01(2.0), 1.0);
        assert_eq!(clamp01(f64::NAN), 0.0);
        assert_eq!(clamp01(0.25), 0.25);
    }

    #[test]
    fn smoothstep_is_monotonic_with_fixed_ends() {
        assert_eq!(smoothstep(2.0, 4.0, 1.0), 0.0);
        assert_eq!(smoothstep(2.0, 4.0, 5.0), 1.0);
        assert!((smoothstep(2.0, 4.0, 3.0) - 0.5).abs() < 1e-12);
        let mut last = 0.0;
        for i in 0..=100 {
            let v = ease(f64::from(i) / 100.0);
            assert!(v >= last);
            last = v;
        }
    }

    #[test]
    fn odd_sign_alternates_for_negative_numbers_too() {
        assert_eq!(odd_sign(-3), 1.0);
        assert_eq!(odd_sign(-2), -1.0);
        assert_eq!(odd_sign(0), -1.0);
        assert_eq!(odd_sign(1), 1.0);
    }
}
