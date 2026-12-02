//! A closed curve changing continuously around a fixed point. It never repeats and never
//! touches the point, so it always goes around it exactly once: its winding number is 1.
//!
//! The curve is `r(θ) = R₀ (1 + ε Σ wₘ sin(νₘT + 1.3m) cos((m+2)θ + μₘT + m))`. With
//! `ε ≤ 0.6` and `Σ wₘ = 1`, the bracket stays above `1 − 0.6 = 0.4`, so `r > 0` always:
//! the curve is star-shaped around the centre and cannot reach it.

use crate::scene::{Fill, Pen, Scene, Stroke, View};
use std::f64::consts::TAU;

pub const DESIGN_WIDTH: f64 = 440.0;
const CENTER: f64 = 220.0;
const RADIUS: f64 = 132.0;
/// Samples around the curve; the last repeats the first.
const SAMPLES: usize = 240;
const WEIGHTS: [f64; 6] = [0.32, 0.24, 0.17, 0.12, 0.09, 0.06];
const NU: [f64; 6] = [0.23, 0.17, 0.29, 0.13, 0.37, 0.21];
const MU: [f64; 6] = [0.07, -0.05, 0.11, -0.09, 0.13, -0.04];
/// Seconds between the traces kept of earlier shapes.
const TRACE_INTERVAL: f64 = 2.6;
const TRACES: usize = 4;
const START_TIME: f64 = 12.0;

/// The latitude: how far the curve may stray from a circle at time `t`, in `[0.02, 0.6]`.
pub fn latitude(t: f64) -> f64 {
    (0.3 + 0.26 * (TAU * t / 43.0).sin() + 0.03 * (TAU * t / 17.0 + 1.0).sin()).clamp(0.02, 0.6)
}

/// Radius of the curve at angle `theta` and time `t`.
pub fn radius(theta: f64, t: f64) -> f64 {
    let mut sum = 0.0;
    for (m, ((w, nu), mu)) in WEIGHTS.iter().zip(NU).zip(MU).enumerate() {
        #[expect(clippy::cast_precision_loss)]
        let m = m as f64;
        sum += w * (nu * t + m * 1.3).sin() * ((m + 2.0) * theta + mu * t + m).cos();
    }
    RADIUS * (1.0 + latitude(t) * sum)
}

fn trace(t: f64, out: &mut Vec<f32>) {
    out.clear();
    for i in 0..=SAMPLES {
        #[expect(clippy::cast_precision_loss)]
        let th = i as f64 / SAMPLES as f64 * TAU;
        let r = radius(th, t);
        #[expect(clippy::cast_possible_truncation)]
        out.extend_from_slice(&[
            (CENTER + r * th.cos()) as f32,
            (CENTER + r * th.sin()) as f32,
        ]);
    }
}

#[derive(Debug)]
pub struct Invariant {
    time: f64,
    since_trace: f64,
    current: Vec<f32>,
    /// Earlier shapes, oldest first.
    traces: Vec<Vec<f32>>,
}

impl Default for Invariant {
    fn default() -> Self {
        Self::new()
    }
}

impl Invariant {
    pub fn new() -> Self {
        let mut traces = Vec::with_capacity(TRACES);
        for i in (1..=TRACES).rev() {
            let mut t = Vec::with_capacity(2 * (SAMPLES + 1));
            #[expect(clippy::cast_precision_loss)]
            trace(START_TIME - i as f64 * TRACE_INTERVAL, &mut t);
            traces.push(t);
        }
        let mut current = Vec::with_capacity(2 * (SAMPLES + 1));
        trace(START_TIME, &mut current);
        Self {
            time: START_TIME,
            since_trace: 0.0,
            current,
            traces,
        }
    }

    pub const fn view(&self) -> View {
        View::new(DESIGN_WIDTH)
    }

    pub fn latitude(&self) -> f64 {
        latitude(self.time)
    }

    pub fn step(&mut self, dt: f64) {
        self.time += dt.max(0.0);
        self.since_trace += dt.max(0.0);
        if self.since_trace >= TRACE_INTERVAL {
            self.since_trace = 0.0;
            // Reuse the oldest trace's buffer for the newest.
            self.traces.rotate_left(1);
            if let Some(newest) = self.traces.last_mut() {
                trace(self.time, newest);
            }
        }
        trace(self.time, &mut self.current);
    }

    pub fn draw(&self, scene: &mut Scene) {
        scene.reset(self.view());
        let n = self.traces.len();
        for (i, t) in self.traces.iter().enumerate() {
            scene.polyline(t, 0, SAMPLES + 1);
            let pen = if i + 2 >= n { Pen::Mist } else { Pen::Dusk };
            scene.stroke(Stroke::new(pen, 0.75));
        }
        scene.polyline(&self.current, 0, SAMPLES + 1);
        scene.close();
        scene.stroke(Stroke::new(Pen::Ink, 1.6));
        scene.circle(CENTER, CENTER, 5.0);
        scene.fill(Fill::new(Pen::Glow));
        scene.circle(CENTER, CENTER, 11.0);
        scene.stroke(Stroke::new(Pen::Glow, 1.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Winding number of a closed polyline around the centre, by summing turned angles.
    fn winding_number(points: &[f32]) -> f64 {
        let angle = |p: &[f32; 2]| (f64::from(p[1]) - CENTER).atan2(f64::from(p[0]) - CENTER);
        let mut total = 0.0;
        for w in points.as_chunks::<2>().0.windows(2) {
            let mut d = angle(&w[1]) - angle(&w[0]);
            if d > std::f64::consts::PI {
                d -= TAU;
            } else if d < -std::f64::consts::PI {
                d += TAU;
            }
            total += d;
        }
        total / TAU
    }

    #[test]
    fn the_winding_number_never_changes() {
        let mut c = Invariant::new();
        for _ in 0..3000 {
            c.step(0.1);
            assert!((winding_number(&c.current) - 1.0).abs() < 1e-9);
        }
    }

    #[test]
    fn the_curve_never_reaches_the_point() {
        let mut t = 0.0;
        while t < 2000.0 {
            for i in 0..SAMPLES {
                let th = f64::from(u32::try_from(i).unwrap_or(0)) / 240.0 * TAU;
                assert!(radius(th, t) >= RADIUS * 0.4 - 1e-9);
            }
            t += 0.77;
        }
    }

    #[test]
    fn latitude_stays_within_its_bounds() {
        let mut t = -100.0;
        while t < 500.0 {
            assert!((0.02..=0.6).contains(&latitude(t)));
            t += 0.31;
        }
    }

    #[test]
    fn traces_follow_on_a_fixed_rhythm() {
        let mut c = Invariant::new();
        let first = c.traces[0].clone();
        c.step(1.0);
        assert_eq!(c.traces[0], first, "not yet");
        c.step(TRACE_INTERVAL - 1.0);
        assert_eq!(c.traces.len(), TRACES);
        assert_ne!(c.traces[0], first, "the oldest trace was replaced");
        assert_eq!(c.traces.last(), Some(&c.current));
    }
}
