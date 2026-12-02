//! The Lorenz system, integrated step by step. Each new run starts 0.001 away from the
//! last: the paths soon part; the shape remains.

use crate::math::clamp01;
use crate::scene::{Fill, Pen, Scene, Stroke, View};

pub const DESIGN_WIDTH: f64 = 464.0;
/// Integration steps in one run.
pub const STEPS: usize = 9000;
const DT: f64 = 0.006;
/// Steps traced per second while a run plays: one run takes about 8.5 s.
const STEPS_PER_SECOND: f64 = 1050.0;
/// The most recent steps are drawn brighter.
const TAIL: usize = 1100;
const START_X: f64 = 0.1;
const NUDGE: f64 = 0.001;
const SIGMA: f64 = 10.0;
const RHO: f64 = 28.0;
const BETA: f64 = 8.0 / 3.0;

fn derivative([x, y, z]: [f64; 3]) -> [f64; 3] {
    [SIGMA * (y - x), x * (RHO - z) - y, x * y - BETA * z]
}

fn advance(p: [f64; 3], k: [f64; 3], h: f64) -> [f64; 3] {
    [p[0] + h * k[0], p[1] + h * k[1], p[2] + h * k[2]]
}

/// One classical Runge–Kutta step.
pub fn rk4_step(p: [f64; 3], dt: f64) -> [f64; 3] {
    let k1 = derivative(p);
    let k2 = derivative(advance(p, k1, dt / 2.0));
    let k3 = derivative(advance(p, k2, dt / 2.0));
    let k4 = derivative(advance(p, k3, dt));
    std::array::from_fn(|i| p[i] + dt / 6.0 * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i]))
}

/// Integrates a run from `(x0, 0, 0)` into `out`, projected onto the x–z plane of the
/// drawing.
fn integrate(x0: f64, out: &mut Vec<f32>) {
    out.clear();
    let mut p = [x0, 0.0, 0.0];
    for _ in 0..STEPS {
        p = rk4_step(p, DT);
        // The projection stays well inside the drawing, so it fits an f32.
        #[expect(clippy::cast_possible_truncation)]
        out.extend_from_slice(&[(232.0 + p[0] * 9.98) as f32, (456.0 - p[2] * 8.32) as f32]);
    }
}

#[derive(Debug, Default)]
struct Run {
    points: Vec<f32>,
    /// How many steps are shown; fractional while it plays.
    shown: f64,
}

#[derive(Debug, Default)]
pub struct Lorenz {
    /// Number of runs started; each starts a little further from the first.
    runs: u32,
    current: Option<Run>,
    previous: Option<Run>,
    /// The current run is the one that follows the scroll.
    scrolled: bool,
    playing: bool,
}

impl Lorenz {
    pub fn new() -> Self {
        Self::default()
    }

    pub const fn view(&self) -> View {
        View::new(DESIGN_WIDTH)
    }

    /// Starts a new run from a nearby point; shown complete at once unless `animate`.
    pub fn run_again(&mut self, animate: bool) {
        let mut run = self.previous.take().unwrap_or_default();
        integrate(START_X + NUDGE * f64::from(self.runs), &mut run.points);
        run.shown = if animate { 2.0 } else { steps_f64() };
        self.runs += 1;
        self.previous = self.current.replace(run);
        self.scrolled = false;
        self.playing = animate;
    }

    pub fn scrub(&mut self, p: f64) {
        if !self.scrolled {
            self.runs = 0;
            self.run_again(false);
            self.previous = None;
            self.scrolled = true;
        }
        self.playing = false;
        if let Some(run) = &mut self.current {
            run.shown = 2.0 + (steps_f64() - 2.0) * clamp01(p / 0.92);
        }
    }

    pub fn complete(&mut self) {
        match &mut self.current {
            Some(run) => run.shown = steps_f64(),
            None => self.run_again(false),
        }
        self.playing = false;
    }

    pub const fn is_running(&self) -> bool {
        self.playing
    }

    pub fn step(&mut self, dt: f64) {
        if !self.playing {
            return;
        }
        if let Some(run) = &mut self.current {
            run.shown = (run.shown + dt * STEPS_PER_SECOND).min(steps_f64());
            self.playing = run.shown < steps_f64();
        }
    }

    pub fn draw(&self, scene: &mut Scene) {
        scene.reset(self.view());
        if let Some(prev) = &self.previous {
            scene.polyline(&prev.points, 0, STEPS);
            scene.stroke(Stroke::new(Pen::Dusk, 0.75));
        }
        let Some(run) = &self.current else {
            scene.marker(232.0, 456.0, 4.0, Fill::new(Pen::Dusk));
            return;
        };
        // `shown` is within 0..=STEPS by construction.
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let n = run.shown.floor().max(0.0) as usize;
        let cut = n.saturating_sub(TAIL);
        scene.polyline(&run.points, 0, cut + 1);
        scene.stroke(Stroke::new(Pen::Mist, 0.9));
        scene.polyline(&run.points, cut, n);
        scene.stroke(Stroke::new(Pen::Ink, 1.25));
        let head = n.saturating_sub(1);
        if let Some(p) = run.points.get(2 * head..2 * head + 2) {
            scene.marker(f64::from(p[0]), f64::from(p[1]), 7.0, Fill::new(Pen::Glow));
        }
    }
}

#[expect(clippy::cast_precision_loss)]
const fn steps_f64() -> f64 {
    STEPS as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_trajectory_stays_on_the_attractor_and_in_the_drawing() {
        let mut points = Vec::new();
        integrate(START_X, &mut points);
        assert_eq!(points.len(), 2 * STEPS);
        for p in points.as_chunks::<2>().0 {
            assert!((0.0..=464.0).contains(&p[0]), "x {}", p[0]);
            assert!((0.0..=480.0).contains(&p[1]), "y {}", p[1]);
        }
    }

    #[test]
    fn nearby_starts_part_but_keep_the_shape() {
        let (mut a, mut b) = (Vec::new(), Vec::new());
        integrate(START_X, &mut a);
        integrate(START_X + NUDGE, &mut b);
        let dist = |i: usize| (a[2 * i] - b[2 * i]).hypot(a[2 * i + 1] - b[2 * i + 1]);
        assert!(dist(0) < 0.05, "they start together");
        assert!((STEPS / 2..STEPS).any(|i| dist(i) > 50.0), "and soon part");
    }

    #[test]
    fn rk4_is_accurate_to_fourth_order() {
        // Halving the step should cut the one-step error by about 2⁵.
        let p = [1.0, 1.0, 1.0];
        let exact = {
            let mut q = p;
            for _ in 0..1024 {
                q = rk4_step(q, 0.01 / 1024.0);
            }
            q
        };
        let err = |h: f64, n: usize| {
            let mut q = p;
            for _ in 0..n {
                q = rk4_step(q, h);
            }
            (q[0] - exact[0]).abs()
        };
        let ratio = err(0.01, 1) / err(0.005, 2);
        assert!(ratio > 12.0, "ratio {ratio}");
    }

    #[test]
    fn a_run_plays_out_in_about_eight_and_a_half_seconds() {
        let mut l = Lorenz::new();
        l.run_again(true);
        let mut t = 0.0;
        while l.is_running() {
            l.step(1.0 / 60.0);
            t += 1.0 / 60.0;
        }
        assert!((8.4..8.7).contains(&t), "{t}");
    }

    #[test]
    fn scrolling_traces_the_first_run_forward_and_back() {
        let mut l = Lorenz::new();
        l.run_again(false);
        l.scrub(0.5);
        assert!(l.previous.is_none(), "the scrolled run stands alone");
        let half = l.current.as_ref().map_or(0.0, |r| r.shown);
        l.scrub(0.1);
        let less = l.current.as_ref().map_or(0.0, |r| r.shown);
        assert!(less < half);
        l.scrub(1.0);
        assert_eq!(l.current.as_ref().map_or(0.0, |r| r.shown), steps_f64());
    }

    #[test]
    fn each_new_run_keeps_the_last_one_as_a_trace() {
        let mut l = Lorenz::new();
        let mut scene = Scene::default();
        l.draw(&mut scene);
        assert_eq!(scene.commands().len(), 1, "only the starting point");
        l.complete();
        l.run_again(false);
        l.draw(&mut scene);
        assert_eq!(scene.commands().len(), 4);
        assert!(!l.is_running());
    }
}
