//! Two-source interference: circular waves spread from two sources; where they meet they
//! reinforce or cancel, and a screen records still bands while the waves move.

use crate::math::clamp01;
use crate::scene::{Fill, Pen, Scene, Stroke, View};

pub const DESIGN_WIDTH: f64 = 800.0;
const HEIGHT: f64 = 480.0;
const WAVELENGTH: f64 = 22.0;
const SOURCE_X: f64 = 110.0;
const SOURCES_Y: [f64; 2] = [186.0, 294.0];
const SCREEN_X: f64 = 668.0;
/// Seconds for one wavelength of travel at full speed.
const PERIOD: f64 = 2.4;
/// Phase shown before anything moves.
const REST_PHASE: f64 = 0.35;

#[derive(Debug)]
pub struct Waves {
    /// Fraction of a wavelength the wavefronts have travelled.
    phase: f64,
    /// Current and target speed, as a fraction of full speed.
    speed: f64,
    target: f64,
    /// Radius beyond which wavefronts are not drawn yet.
    reach: f64,
    /// Opacity of the screen's intensity profile.
    profile_alpha: f64,
    show_cancellation: bool,
    /// Intensity on the screen, as an interleaved polyline, and its brightest point.
    profile: Vec<f32>,
    peak: (f64, f64),
    /// Lines of complete cancellation, one interleaved polyline each.
    nodal_lines: Vec<Vec<f32>>,
}

impl Default for Waves {
    fn default() -> Self {
        Self::new()
    }
}

/// Intensity of two coherent sources at a point on the screen, under a soft envelope.
pub fn screen_intensity(y: f64) -> f64 {
    let dx = SCREEN_X - SOURCE_X;
    let r1 = dx.hypot(y - SOURCES_Y[0]);
    let r2 = dx.hypot(y - SOURCES_Y[1]);
    (std::f64::consts::PI * (r2 - r1) / WAVELENGTH)
        .cos()
        .powi(2)
        * (-((y - HEIGHT / 2.0) / 264.0).powi(2)).exp()
}

impl Waves {
    pub fn new() -> Self {
        let mut profile = Vec::new();
        let (mut best, mut best_y) = (0.0, HEIGHT / 2.0);
        for step in 0..=240_u32 {
            let y = f64::from(step) * 2.0;
            let intensity = screen_intensity(y);
            push(&mut profile, SCREEN_X + 8.0 + intensity * 108.0, y);
            if intensity > best {
                best = intensity;
                best_y = y;
            }
        }

        // Destructive interference: |r₂ − r₁| = (m + ½)λ, a hyperbola with foci at the
        // sources. Its semi-axes: a = |D|/2 and b = √(d² − a²), d the half separation.
        let half_separation = (SOURCES_Y[1] - SOURCES_Y[0]) / 2.0;
        let mid_y = HEIGHT / 2.0;
        let mut nodal_lines = Vec::new();
        for m in -5..=4_i32 {
            let path_difference = (f64::from(m) + 0.5) * WAVELENGTH;
            let ah = path_difference.abs() / 2.0;
            let bh = (half_separation * half_separation - ah * ah).sqrt();
            let mut line = Vec::new();
            let mut x = SOURCE_X + 2.0;
            while x <= SCREEN_X - 16.0 {
                let y = mid_y
                    - path_difference.signum() * ah * (1.0 + ((x - SOURCE_X) / bh).powi(2)).sqrt();
                if !(-10.0..=490.0).contains(&y) {
                    break;
                }
                push(&mut line, x, y);
                x += 6.0;
            }
            nodal_lines.push(line);
        }

        Self {
            phase: REST_PHASE,
            speed: 0.0,
            target: 0.0,
            reach: f64::INFINITY,
            profile_alpha: 1.0,
            show_cancellation: false,
            profile,
            peak: (SCREEN_X + 8.0 + best * 108.0, best_y),
            nodal_lines,
        }
    }

    pub const fn view(&self) -> View {
        View::new(DESIGN_WIDTH)
    }

    pub fn scrub(&mut self, p: f64) {
        self.reach = 598.0 * clamp01(p / 0.7);
        self.phase = (REST_PHASE + p * 2.2).rem_euclid(1.0);
        self.profile_alpha = clamp01((p - 0.62) / 0.2);
    }

    pub fn complete(&mut self) {
        self.reach = f64::INFINITY;
        self.profile_alpha = 1.0;
    }

    /// Stops the waves at once, for when all motion is paused.
    pub fn stop(&mut self) {
        self.target = 0.0;
        self.speed = 0.0;
    }

    /// Starts or stops the waves; the full picture is shown either way.
    pub fn toggle_playing(&mut self) {
        self.complete();
        self.target = if self.target > 0.0 { 0.0 } else { 1.0 };
    }

    pub fn is_playing(&self) -> bool {
        self.target > 0.0
    }

    pub const fn toggle_cancellation(&mut self) {
        self.show_cancellation = !self.show_cancellation;
    }

    pub const fn shows_cancellation(&self) -> bool {
        self.show_cancellation
    }

    /// Needs frames while moving or easing to rest.
    pub fn is_running(&self) -> bool {
        self.target > 0.0 || self.speed > 0.003
    }

    /// Advances the waves, easing their speed towards playing or still.
    pub fn step(&mut self, dt: f64) {
        self.speed += (self.target - self.speed) * (dt * 1.4).min(1.0);
        self.phase = (self.phase + self.speed * dt / PERIOD).rem_euclid(1.0);
    }

    pub fn draw(&self, scene: &mut Scene) {
        scene.reset(self.view());
        scene.rect(0.0, 0.0, SCREEN_X - 16.0, HEIGHT);
        scene.clip();
        for (y, pen) in [(SOURCES_Y[0], Pen::Mist), (SOURCES_Y[1], Pen::Twilight)] {
            for k in 0..46_u32 {
                let r = (f64::from(k) + self.phase) * WAVELENGTH;
                if r > self.reach {
                    break;
                }
                if r >= 2.0 {
                    scene.circle(SOURCE_X, y, r);
                }
            }
            scene.stroke(Stroke::new(pen, 0.9));
        }
        if self.show_cancellation {
            for line in &self.nodal_lines {
                scene.polyline(line, 0, line.len() / 2);
            }
            scene.stroke(Stroke::new(Pen::Ink, 0.9).dashed(2.0, 4.0));
        }
        scene.restore();
        for y in SOURCES_Y {
            scene.marker(SOURCE_X, y, 6.0, Fill::new(Pen::Ink));
        }
        scene.rect(SCREEN_X, 0.0, 132.0, HEIGHT);
        scene.fill(Fill::new(Pen::Deep));
        scene.polyline(&self.profile, 0, self.profile.len() / 2);
        scene.stroke(Stroke::new(Pen::Ink, 1.25).alpha(self.profile_alpha));
        scene.marker(
            self.peak.0,
            self.peak.1,
            7.0,
            Fill::new(Pen::Glow).alpha(self.profile_alpha),
        );
    }
}

#[expect(clippy::cast_possible_truncation)]
fn push(points: &mut Vec<f32>, x: f64, y: f64) {
    points.push(x as f32);
    points.push(y as f32);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::Command;

    #[test]
    fn nodal_lines_are_where_the_path_difference_is_half_a_wavelength() {
        let waves = Waves::new();
        assert_eq!(waves.nodal_lines.len(), 10);
        for line in &waves.nodal_lines {
            assert!(line.len() >= 4);
            for p in line.as_chunks::<2>().0 {
                let (x, y) = (f64::from(p[0]), f64::from(p[1]));
                let r1 = (x - SOURCE_X).hypot(y - SOURCES_Y[0]);
                let r2 = (x - SOURCE_X).hypot(y - SOURCES_Y[1]);
                let cycles = (r2 - r1) / WAVELENGTH;
                let off = (cycles - cycles.floor() - 0.5).abs();
                assert!(off < 1e-3, "path difference {cycles} λ at ({x}, {y})");
            }
        }
    }

    #[test]
    fn the_screen_is_brightest_on_the_axis_between_the_sources() {
        let waves = Waves::new();
        assert!((waves.peak.1 - HEIGHT / 2.0).abs() < 1e-9);
        assert!((screen_intensity(HEIGHT / 2.0) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn scrolling_spreads_the_waves_then_shows_the_screen() {
        let mut waves = Waves::new();
        waves.scrub(0.0);
        assert_eq!(waves.reach, 0.0);
        assert_eq!(waves.profile_alpha, 0.0);
        waves.scrub(1.0);
        assert!((waves.reach - 598.0).abs() < 1e-9);
        assert_eq!(waves.profile_alpha, 1.0);
    }

    #[test]
    fn playing_eases_in_and_pausing_eases_out() {
        let mut waves = Waves::new();
        assert!(!waves.is_running());
        waves.toggle_playing();
        assert!(waves.is_playing() && waves.is_running());
        for _ in 0..120 {
            waves.step(1.0 / 60.0);
        }
        assert!(waves.speed > 0.8);
        waves.toggle_playing();
        for _ in 0..600 {
            waves.step(1.0 / 60.0);
        }
        assert!(!waves.is_running());
        assert!((0.0..1.0).contains(&waves.phase));
    }

    #[test]
    fn stopping_is_immediate() {
        let mut waves = Waves::new();
        waves.toggle_playing();
        for _ in 0..120 {
            waves.step(1.0 / 60.0);
        }
        waves.stop();
        assert!(!waves.is_playing() && !waves.is_running());
    }

    #[test]
    fn cancellation_lines_are_drawn_only_on_request() {
        let mut waves = Waves::new();
        let mut scene = Scene::default();
        let dashed = |scene: &Scene| {
            scene
                .commands()
                .iter()
                .any(|c| matches!(c, Command::Stroke(_, s) if s.dash.is_some()))
        };
        waves.draw(&mut scene);
        assert!(!dashed(&scene));
        waves.toggle_cancellation();
        waves.draw(&mut scene);
        assert!(dashed(&scene));
    }
}
