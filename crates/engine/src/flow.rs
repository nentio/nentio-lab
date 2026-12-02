//! The opening image: streamlines of a steady flow around the quiet space that holds the
//! statement, with vortices shed behind it and carried away.
//!
//! The quiet space is an ellipse. The conformal map `z = ζ + c²/ζ` (Joukowski) takes the
//! outside of a circle of radius `R₀` in the ζ-plane onto the outside of that ellipse, so
//! the flow is the classical potential flow past a circle, carried over by the map:
//!
//! * uniform flow at a small, slowly turning angle α: `ψ = Im(e^{-iα} ζ + e^{iα} R₀²/ζ)`;
//! * each vortex of strength Γ at ζᵥ, with its image at `R₀²/ζ̄ᵥ` so the body stays a
//!   streamline: `Γ/2 · ln(|ζ − ζᵥ|² / |ζ − R₀²/ζ̄ᵥ|²)`.
//!
//! Streamlines are level sets of ψ, extracted on a regular grid with marching squares.

use crate::math::{odd_sign, smoothstep, wave};
use crate::scene::{Pen, Scene, Stroke, View};

/// Which way the picture runs. On narrow screens the flow runs down the page instead of
/// across it: it is computed in the same frame and drawn with the axes swapped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Orientation {
    Wide,
    Tall,
}

impl Orientation {
    /// The orientation for a drawing surface of the given CSS width.
    pub fn for_width(css_width: f64) -> Self {
        if css_width < 980.0 {
            Self::Tall
        } else {
            Self::Wide
        }
    }
}

/// The geometry of the flow, in design units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlowConfig {
    /// Extent of the computed field.
    pub width: f64,
    pub height: f64,
    /// Centre and semi-axes of the quiet ellipse.
    pub cx: f64,
    pub cy: f64,
    pub a: f64,
    pub b: f64,
    /// Difference in ψ between neighbouring streamlines.
    pub contour_step: f64,
    /// Grid spacing.
    pub cell: f64,
    /// Strength of a fully formed vortex.
    pub strength: f64,
    /// Speed at which shed vortices drift downstream, in units per second.
    pub drift: f64,
    /// Seconds between two vortices being shed.
    pub interval: f64,
    /// Distance of the vortex street from the axis where it is shed.
    pub offset: f64,
    /// Width of the design along the surface's width.
    pub design_width: f64,
}

impl FlowConfig {
    pub const WIDE: Self = Self {
        width: 1440.0,
        height: 800.0,
        cx: 604.0,
        cy: 400.0,
        a: 540.0,
        b: 190.0,
        contour_step: 14.0,
        cell: 6.0,
        strength: 38.0,
        drift: 12.0,
        interval: 6.0,
        offset: 64.0,
        design_width: 1440.0,
    };

    pub const TALL: Self = Self {
        width: 760.0,
        height: 390.0,
        cx: 300.0,
        cy: 195.0,
        a: 200.0,
        b: 160.0,
        contour_step: 12.0,
        cell: 6.0,
        strength: 22.0,
        drift: 9.0,
        interval: 6.0,
        offset: 44.0,
        design_width: 390.0,
    };

    pub const fn for_orientation(orientation: Orientation) -> Self {
        match orientation {
            Orientation::Wide => Self::WIDE,
            Orientation::Tall => Self::TALL,
        }
    }

    /// Radius of the circle that the map takes onto the ellipse.
    pub fn r0(&self) -> f64 {
        (self.a + self.b) / 2.0
    }

    /// The map's parameter `c²`, chosen so the circle maps exactly onto the ellipse.
    pub fn c2(&self) -> f64 {
        self.r0() * (self.a - self.r0())
    }

    /// The ζ-plane point for the design point `(x, y)`: the inverse of the map, taking
    /// the root outside the circle.
    pub fn zeta(&self, x: f64, y: f64) -> Complex {
        let z = Complex::new(x - self.cx, y - self.cy);
        let root = (z * z - Complex::new(4.0 * self.c2(), 0.0)).sqrt();
        let (p, q) = ((z + root).scale(0.5), (z - root).scale(0.5));
        if p.norm_sqr() >= q.norm_sqr() { p } else { q }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Complex {
    pub re: f64,
    pub im: f64,
}

impl Complex {
    pub const fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    pub fn norm_sqr(self) -> f64 {
        self.re * self.re + self.im * self.im
    }

    pub fn scale(self, k: f64) -> Self {
        Self::new(self.re * k, self.im * k)
    }

    /// Principal square root.
    pub fn sqrt(self) -> Self {
        let m = self.re.hypot(self.im);
        let re = ((m + self.re) / 2.0).max(0.0).sqrt();
        let im = ((m - self.re) / 2.0).max(0.0).sqrt();
        Self::new(re, if self.im < 0.0 { -im } else { im })
    }
}

impl std::ops::Add for Complex {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Self::new(self.re + o.re, self.im + o.im)
    }
}

impl std::ops::Sub for Complex {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        Self::new(self.re - o.re, self.im - o.im)
    }
}

impl std::ops::Mul for Complex {
    type Output = Self;
    fn mul(self, o: Self) -> Self {
        Self::new(
            self.re * o.re - self.im * o.im,
            self.re * o.im + self.im * o.re,
        )
    }
}

/// A shed vortex at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vortex {
    /// Position in the design.
    pub x: f64,
    pub y: f64,
    /// Signed strength.
    pub strength: f64,
    /// Position in the ζ-plane, and of its image inside the circle.
    zeta: Complex,
    image: Complex,
    ln_radius: f64,
}

/// Segments of streamlines, grouped by how they are drawn.
#[derive(Debug, Default)]
struct Contours {
    far: Vec<f64>,
    mid: Vec<f64>,
    near: Vec<f64>,
    eddy: Vec<f64>,
    glow: Vec<f64>,
}

impl Contours {
    fn clear(&mut self) {
        for bucket in [
            &mut self.far,
            &mut self.mid,
            &mut self.near,
            &mut self.eddy,
            &mut self.glow,
        ] {
            bucket.clear();
        }
    }
}

/// The time on the flow's clock when the page opens.
pub const START_TIME: f64 = 60.0;

#[derive(Debug)]
pub struct Flow {
    config: FlowConfig,
    orientation: Orientation,
    time: f64,
    nx: usize,
    ny: usize,
    /// Per grid point: the uniform flow's stream function along x and along y, so a
    /// turned flow is a weighted sum; the point in the ζ-plane; inside the quiet space.
    psi_x: Vec<f64>,
    psi_y: Vec<f64>,
    zeta: Vec<Complex>,
    inside: Vec<bool>,
    psi: Vec<f64>,
    vortices: Vec<Vortex>,
    contours: Contours,
}

impl Flow {
    pub fn new(orientation: Orientation) -> Self {
        let mut flow = Self {
            config: FlowConfig::for_orientation(orientation),
            orientation,
            time: START_TIME,
            nx: 0,
            ny: 0,
            psi_x: Vec::new(),
            psi_y: Vec::new(),
            zeta: Vec::new(),
            inside: Vec::new(),
            psi: Vec::new(),
            vortices: Vec::new(),
            contours: Contours::default(),
        };
        flow.build_grid();
        flow
    }

    pub const fn config(&self) -> &FlowConfig {
        &self.config
    }

    pub const fn orientation(&self) -> Orientation {
        self.orientation
    }

    pub const fn time(&self) -> f64 {
        self.time
    }

    /// Switches orientation, rebuilding the grid only when it changes. The clock runs on.
    pub fn set_orientation(&mut self, orientation: Orientation) {
        if orientation != self.orientation {
            self.orientation = orientation;
            self.config = FlowConfig::for_orientation(orientation);
            self.build_grid();
        }
    }

    pub fn step(&mut self, dt: f64) {
        self.time += dt.max(0.0);
    }

    pub fn view(&self) -> View {
        View {
            design_width: self.config.design_width,
            transposed: self.orientation == Orientation::Tall,
        }
    }

    fn build_grid(&mut self) {
        let m = self.config;
        // Truncation is intended: the grid count is a small positive whole number.
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let (nx, ny) = (
            (m.width / m.cell).ceil() as usize + 3,
            (m.height / m.cell).ceil() as usize + 3,
        );
        let n = nx * ny;
        self.nx = nx;
        self.ny = ny;
        self.psi_x.clear();
        self.psi_y.clear();
        self.zeta.clear();
        self.inside.clear();
        self.psi.clear();
        self.psi.resize(n, 0.0);
        let r2 = m.r0() * m.r0();
        for j in 0..ny {
            for i in 0..nx {
                let (x, y) = grid_point(&m, i, j);
                let z = m.zeta(x, y);
                let d = z.norm_sqr();
                self.zeta.push(z);
                self.psi_x.push(z.im - r2 * z.im / d);
                self.psi_y.push(-z.re + r2 * z.re / d);
                let (ex, ey) = ((x - m.cx) / m.a, (y - m.cy) / m.b);
                self.inside.push(ex * ex + ey * ey < 1.0);
            }
        }
    }

    /// The vortices alive at the current time, in the order they were shed.
    pub fn vortices(&mut self) -> &[Vortex] {
        self.collect_vortices();
        &self.vortices
    }

    fn collect_vortices(&mut self) {
        let m = self.config;
        let t = self.time;
        let x0 = m.cx + m.a + 22.0;
        let x_end = m.width + 60.0;
        let life = (x_end - x0) / m.drift;
        let r2 = m.r0() * m.r0();
        self.vortices.clear();
        // Whole-number vortex indices; the range is a handful of values around t / interval.
        #[expect(clippy::cast_possible_truncation)]
        let (first, last) = (
            ((t - life) / m.interval).ceil() as i64,
            (t / m.interval).floor() as i64,
        );
        for k in first..=last {
            #[expect(clippy::cast_precision_loss)]
            let kf = k as f64;
            let age = t - kf * m.interval;
            if age < 0.0 {
                continue;
            }
            let x = x0 + m.drift * age;
            if x > x_end {
                continue;
            }
            let side = odd_sign(k);
            let y = m.cy
                + side * m.offset * (1.0 + 0.45 * (x - x0) / 300.0)
                + 3.0 * (0.5 * t + kf * 1.7).sin();
            let strength = m.strength
                * side
                * smoothstep(0.0, 3.5, age)
                * (1.0 - smoothstep(m.width - 160.0, m.width + 40.0, x));
            if strength.abs() < 0.05 {
                continue;
            }
            let zeta = m.zeta(x, y);
            let d = zeta.norm_sqr();
            self.vortices.push(Vortex {
                x,
                y,
                strength,
                zeta,
                image: zeta.scale(r2 / d),
                ln_radius: 0.5 * d.ln(),
            });
        }
    }

    /// The stream function at every grid point, for the current time.
    fn compute_field(&mut self) -> f64 {
        let m = self.config;
        let t = self.time;
        let angle = 0.022 * wave(t, 37.0, 0.0) + 0.011 * wave(t, 23.0, 1.0);
        let (ca, sa) = (angle.cos(), angle.sin());
        self.collect_vortices();
        let ln_r0 = m.r0().ln();
        // The body is a streamline; with vortices about, its value is no longer zero.
        let body: f64 = self
            .vortices
            .iter()
            .map(|v| v.strength * (v.ln_radius - ln_r0))
            .sum();
        let vortices = &self.vortices;
        for (((psi, &inside), (&px, &py)), &z) in self
            .psi
            .iter_mut()
            .zip(&self.inside)
            .zip(self.psi_x.iter().zip(&self.psi_y))
            .zip(&self.zeta)
        {
            *psi = if inside {
                body
            } else {
                let mut v = px * ca + py * sa;
                for o in vortices {
                    let near = (z - o.zeta).norm_sqr() + 1e-6;
                    let image = (z - o.image).norm_sqr() + 1e-6;
                    v += o.strength * 0.5 * (near / image).ln();
                }
                v
            };
        }
        body
    }

    /// Computes the streamlines for the current time and adds them to the scene.
    pub fn draw(&mut self, scene: &mut Scene) {
        scene.reset(self.view());
        let body = self.compute_field();
        self.trace_contours(body);
        let c = &self.contours;
        for (segments, stroke) in [
            (&c.far, Stroke::new(Pen::Dusk, 0.75)),
            (&c.mid, Stroke::new(Pen::Mist, 0.9)),
            (&c.near, Stroke::new(Pen::Ink, 1.0)),
            (&c.eddy, Stroke::new(Pen::Twilight, 1.0)),
            (&c.glow, Stroke::new(Pen::Glow, 1.6)),
        ] {
            for s in segments.as_chunks::<4>().0 {
                scene.segment(s[0], s[1], s[2], s[3]);
            }
            scene.stroke(stroke);
        }
    }

    /// Marching squares over the grid for every streamline level.
    fn trace_contours(&mut self, body: f64) {
        let m = self.config;
        let step = m.contour_step;
        let res = m.cell;
        let eddy_r2 = (m.offset * 0.85).powi(2);
        let core_r2 = match self.orientation {
            Orientation::Wide => 15.0_f64 * 15.0,
            Orientation::Tall => 10.0_f64 * 10.0,
        };
        let (nx, ny) = (self.nx, self.ny);
        let ps = &self.psi;
        self.contours.clear();
        for j in 0..ny - 1 {
            for i in 0..nx - 1 {
                let a = j * nx + i;
                let (v0, v1, v3, v2) = (ps[a], ps[a + 1], ps[a + nx], ps[a + nx + 1]);
                let lo = v0.min(v1).min(v2).min(v3);
                let hi = v0.max(v1).max(v2).max(v3);
                // Level indices crossing this cell; a few at most.
                #[expect(clippy::cast_possible_truncation)]
                let (k0, k1) = (
                    ((lo - body) / step - 0.5).ceil() as i64,
                    ((hi - body) / step - 0.5).floor() as i64,
                );
                if k1 < k0 {
                    continue;
                }
                let (x, y) = grid_point(&m, i, j);
                let (cx, cy) = (x + res / 2.0, y + res / 2.0);
                let mut eddy = false;
                let mut core = false;
                for o in &self.vortices {
                    let d2 = (cx - o.x).powi(2) + (cy - o.y).powi(2);
                    if d2 < core_r2 {
                        core = true;
                        break;
                    }
                    if o.strength.abs() > 0.35 * m.strength && d2 < eddy_r2 {
                        eddy = true;
                    }
                }
                if core {
                    continue;
                }
                for k in k0..=k1 {
                    #[expect(clippy::cast_precision_loss)]
                    let level_index = k as f64 + 0.5;
                    let level = body + level_index * step;
                    let mut p = [0.0; 8];
                    let mut n = 0;
                    let mut push = |px: f64, py: f64| {
                        if n < 8 {
                            p[n] = px;
                            p[n + 1] = py;
                            n += 2;
                        }
                    };
                    if (v0 - level) * (v1 - level) < 0.0 {
                        push(x + res * (level - v0) / (v1 - v0), y);
                    }
                    if (v1 - level) * (v2 - level) < 0.0 {
                        push(x + res, y + res * (level - v1) / (v2 - v1));
                    }
                    if (v3 - level) * (v2 - level) < 0.0 {
                        push(x + res * (level - v3) / (v2 - v3), y + res);
                    }
                    if (v0 - level) * (v3 - level) < 0.0 {
                        push(x, y + res * (level - v0) / (v3 - v0));
                    }
                    if n < 4 {
                        continue;
                    }
                    let c = &mut self.contours;
                    let bucket = if k == 0 {
                        &mut c.glow
                    } else if eddy {
                        &mut c.eddy
                    } else if level_index.abs() <= 4.5 {
                        &mut c.near
                    } else if level_index.abs() <= 13.0 {
                        &mut c.mid
                    } else {
                        &mut c.far
                    };
                    bucket.extend_from_slice(&p[..4]);
                    if n == 8 {
                        bucket.extend_from_slice(&p[4..]);
                    }
                }
            }
        }
    }
}

/// The design position of grid point `(i, j)`; the grid starts one cell outside.
#[expect(clippy::cast_precision_loss)]
fn grid_point(m: &FlowConfig, i: usize, j: usize) -> (f64, f64) {
    ((i as f64 - 1.0) * m.cell, (j as f64 - 1.0) * m.cell)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::Command;
    use std::f64::consts::TAU;

    fn joukowski(m: &FlowConfig, zeta: Complex) -> (f64, f64) {
        let inv = Complex::new(zeta.re, -zeta.im).scale(1.0 / zeta.norm_sqr());
        let z = zeta + inv.scale(m.c2());
        (z.re + m.cx, z.im + m.cy)
    }

    #[test]
    fn the_inverse_map_round_trips() {
        for m in [FlowConfig::WIDE, FlowConfig::TALL] {
            for (x, y) in [
                (0.0, 0.0),
                (1400.0, 790.0),
                (m.cx + m.a + 1.0, m.cy),
                (10.0, 400.0),
            ] {
                let (bx, by) = joukowski(&m, m.zeta(x, y));
                assert!((bx - x).abs() < 1e-6 && (by - y).abs() < 1e-6, "({x}, {y})");
            }
        }
    }

    #[test]
    fn the_ellipse_maps_onto_the_circle() {
        for m in [FlowConfig::WIDE, FlowConfig::TALL] {
            for i in 0..64 {
                let th = TAU * f64::from(i) / 64.0;
                let z = m.zeta(m.cx + m.a * th.cos(), m.cy + m.b * th.sin());
                assert!((z.norm_sqr().sqrt() - m.r0()).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn the_uniform_flow_is_parallel_far_away_and_zero_on_the_body() {
        let flow = Flow::new(Orientation::Wide);
        let m = flow.config;
        // Far from the body the stream function approaches y − cy.
        let z = m.zeta(m.cx, m.cy + 50_000.0);
        let r2 = m.r0() * m.r0();
        let psi = z.im - r2 * z.im / z.norm_sqr();
        assert!((psi - 50_000.0).abs() / 50_000.0 < 1e-3);
        // On the body it vanishes.
        let z = m.zeta(m.cx, m.cy + m.b);
        assert!((z.im - r2 * z.im / z.norm_sqr()).abs() < 1e-6);
    }

    #[test]
    fn vortices_alternate_sides_and_stay_in_the_wake() {
        let mut flow = Flow::new(Orientation::Wide);
        for _ in 0..200 {
            flow.step(0.37);
            let m = *flow.config();
            let vs = flow.vortices().to_vec();
            assert!(!vs.is_empty() && vs.len() <= 6, "{} vortices", vs.len());
            for w in vs.windows(2) {
                assert!(w[0].strength.signum() != w[1].strength.signum());
                assert!(w[0].x > w[1].x, "older vortices are further downstream");
            }
            for v in &vs {
                assert!(v.x > m.cx + m.a && v.x <= m.width + 60.0);
                assert!(v.strength.abs() <= m.strength);
            }
        }
    }

    #[test]
    fn streamlines_are_finite_and_inside_the_field() {
        for orientation in [Orientation::Wide, Orientation::Tall] {
            let mut flow = Flow::new(orientation);
            let mut scene = Scene::default();
            for _ in 0..5 {
                flow.step(1.3);
                flow.draw(&mut scene);
                let m = flow.config;
                let mut drawn = 0;
                for c in scene.commands() {
                    let Command::Stroke(span, _) = *c else {
                        continue;
                    };
                    for op in scene.ops(span) {
                        let (crate::scene::PathOp::MoveTo(x, y)
                        | crate::scene::PathOp::LineTo(x, y)) = *op
                        else {
                            unreachable!("streamlines are made of segments")
                        };
                        assert!(x.is_finite() && y.is_finite());
                        assert!((-m.cell..=m.width + 2.0 * m.cell).contains(&x));
                        assert!((-m.cell..=m.height + 2.0 * m.cell).contains(&y));
                        drawn += 1;
                    }
                }
                assert!(
                    drawn > 1000,
                    "a full picture has many segments, got {drawn}"
                );
            }
        }
    }

    #[test]
    fn the_warm_streamline_is_drawn() {
        let mut flow = Flow::new(Orientation::Wide);
        let mut scene = Scene::default();
        flow.draw(&mut scene);
        assert!(
            scene
                .commands()
                .iter()
                .any(|c| matches!(c, Command::Stroke(_, s) if s.pen == Pen::Glow))
        );
    }

    #[test]
    fn orientation_follows_the_width_and_keeps_the_clock() {
        assert_eq!(Orientation::for_width(1440.0), Orientation::Wide);
        assert_eq!(Orientation::for_width(390.0), Orientation::Tall);
        let mut flow = Flow::new(Orientation::Wide);
        flow.step(2.0);
        flow.set_orientation(Orientation::Tall);
        assert!((flow.time() - START_TIME - 2.0).abs() < 1e-12);
        assert!(flow.view().transposed);
    }
}
