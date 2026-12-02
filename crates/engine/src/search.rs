//! A search spreading through a space of possibilities until one path reaches the goal:
//! a rapidly-exploring random tree (RRT) grown around obstacles, then the path back from
//! the goal traced in afterglow.

use crate::math::clamp01;
use crate::rng::Mulberry32;
use crate::scene::{Fill, Pen, Scene, Stroke, View};

pub const DESIGN_WIDTH: f64 = 464.0;
const HEIGHT: f64 = 420.0;
/// Obstacles as `(x, y, radius)`.
const OBSTACLES: [(f64, f64, f64); 5] = [
    (150.0, 150.0, 54.0),
    (300.0, 270.0, 62.0),
    (330.0, 96.0, 34.0),
    (120.0, 320.0, 30.0),
    (230.0, 380.0, 22.0),
];
const START: (f64, f64) = (36.0, 384.0);
const GOAL: (f64, f64) = (420.0, 48.0);
const STEP: f64 = 13.0;
const MAX_NODES: usize = 1400;
/// The goal may only be reached once the tree has spread this far.
const MIN_NODES_FOR_GOAL: usize = 520;
/// Nodes added per second while it plays.
const NODES_PER_SECOND: f64 = 140.0;
/// Seconds to trace the path back once found.
const TRACE_SECONDS: f64 = 1.2;
/// The newest edges are drawn brightest.
const FRESH: usize = 14;

/// Whether a point is clear of the walls and of every obstacle, with a margin.
pub fn is_free(x: f64, y: f64) -> bool {
    if !(4.0..=DESIGN_WIDTH - 4.0).contains(&x) || !(4.0..=HEIGHT - 4.0).contains(&y) {
        return false;
    }
    OBSTACLES
        .iter()
        .all(|&(ox, oy, r)| (x - ox).powi(2) + (y - oy).powi(2) >= (r + 4.0).powi(2))
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Node {
    x: f64,
    y: f64,
    /// Index of the node it grew from; the root is its own parent.
    parent: usize,
}

#[derive(Debug)]
pub struct Search {
    rng: Mulberry32,
    /// Number of runs started; each uses a different seed.
    runs: u32,
    nodes: Vec<Node>,
    /// Indices from the start to the goal, once found.
    path: Vec<usize>,
    found: bool,
    /// Fraction of the path traced.
    traced: f64,
    /// While scrolling, how many nodes are shown.
    shown: Option<usize>,
    scrolled: bool,
    playing: bool,
}

impl Default for Search {
    fn default() -> Self {
        Self::new()
    }
}

impl Search {
    pub fn new() -> Self {
        Self {
            rng: Mulberry32::new(0),
            runs: 0,
            nodes: Vec::with_capacity(MAX_NODES),
            path: Vec::new(),
            found: false,
            traced: 0.0,
            shown: None,
            scrolled: false,
            playing: false,
        }
    }

    pub const fn view(&self) -> View {
        View::new(DESIGN_WIDTH)
    }

    /// Starts a new search with the next seed; completes it at once unless `animate`.
    pub fn search_again(&mut self, animate: bool) {
        self.runs += 1;
        self.rng = Mulberry32::new(self.runs.wrapping_mul(7919).wrapping_add(13));
        self.nodes.clear();
        self.nodes.push(Node {
            x: START.0,
            y: START.1,
            parent: 0,
        });
        self.path.clear();
        self.found = false;
        self.traced = 0.0;
        self.shown = None;
        self.scrolled = false;
        self.playing = animate;
        if !animate {
            self.grow_to_end();
            self.traced = 1.0;
        }
    }

    pub fn scrub(&mut self, p: f64) {
        if !self.scrolled {
            self.runs = 0;
            self.search_again(false);
            self.scrolled = true;
        }
        self.playing = false;
        // A count of nodes: a non-negative whole number below the total.
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss
        )]
        let shown = (self.nodes.len() as f64 * clamp01(p / 0.8)).round() as usize;
        self.shown = Some(shown.max(1));
        self.traced = clamp01((p - 0.8) / 0.18);
    }

    pub fn complete(&mut self) {
        if self.nodes.is_empty() {
            self.search_again(false);
        } else {
            self.grow_to_end();
        }
        self.shown = None;
        self.traced = 1.0;
        self.playing = false;
    }

    pub const fn is_running(&self) -> bool {
        self.playing
    }

    pub fn step(&mut self, dt: f64) {
        if !self.playing {
            return;
        }
        if !self.found && self.nodes.len() < MAX_NODES {
            // A small whole number of nodes for this frame.
            #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let count = (dt * NODES_PER_SECOND).round().max(1.0) as usize;
            self.grow(count);
        } else {
            self.traced = (self.traced + dt / TRACE_SECONDS).min(1.0);
            self.playing = self.traced < 1.0;
        }
    }

    fn grow_to_end(&mut self) {
        let mut rounds = 0;
        while !self.found && self.nodes.len() < MAX_NODES && rounds < 400 {
            self.grow(20);
            rounds += 1;
        }
    }

    /// Adds up to `count` nodes, each a fixed step from the node nearest a random target.
    fn grow(&mut self, mut count: usize) {
        let mut tries = 0;
        while count > 0 && tries < count * 30 && !self.found && self.nodes.len() < MAX_NODES {
            tries += 1;
            let (tx, ty) = if self.nodes.len() >= MIN_NODES_FOR_GOAL && self.rng.next_f64() < 0.05 {
                GOAL
            } else {
                (
                    self.rng.next_f64() * DESIGN_WIDTH,
                    self.rng.next_f64() * HEIGHT,
                )
            };
            let Some((nearest, near)) = self.nodes.iter().enumerate().min_by(|a, b| {
                let da = (a.1.x - tx).powi(2) + (a.1.y - ty).powi(2);
                let db = (b.1.x - tx).powi(2) + (b.1.y - ty).powi(2);
                da.total_cmp(&db)
            }) else {
                return;
            };
            let (dx, dy) = (tx - near.x, ty - near.y);
            let length = dx.hypot(dy);
            if length < 1.0 {
                continue;
            }
            let (nx, ny) = (near.x + dx / length * STEP, near.y + dy / length * STEP);
            if !is_free(nx, ny) || !is_free((near.x + nx) / 2.0, (near.y + ny) / 2.0) {
                continue;
            }
            self.nodes.push(Node {
                x: nx,
                y: ny,
                parent: nearest,
            });
            count -= 1;
            if self.nodes.len() >= MIN_NODES_FOR_GOAL
                && (nx - GOAL.0).hypot(ny - GOAL.1) < STEP * 1.2
            {
                self.found = true;
                self.trace_path();
            }
        }
    }

    fn trace_path(&mut self) {
        self.path.clear();
        let mut i = self.nodes.len() - 1;
        loop {
            self.path.push(i);
            let parent = self.nodes[i].parent;
            if parent == i {
                break;
            }
            i = parent;
        }
        self.path.reverse();
    }

    pub fn draw(&self, scene: &mut Scene) {
        scene.reset(self.view());
        for (x, y, r) in OBSTACLES {
            scene.circle(x, y, r);
        }
        scene.fill(Fill::new(Pen::Deep));

        let n = self
            .shown
            .map_or(self.nodes.len(), |s| s.min(self.nodes.len()));
        let old = n * 6 / 10;
        let fresh = n.saturating_sub(FRESH).max(1);
        for (from, to, stroke) in [
            (1, old, Stroke::new(Pen::Dusk, 0.9)),
            (old.max(1), fresh, Stroke::new(Pen::Mist, 0.9)),
            (fresh, n, Stroke::new(Pen::Ink, 1.25)),
        ] {
            for node in self.nodes.get(from..to).unwrap_or_default() {
                let p = self.nodes[node.parent];
                scene.segment(p.x, p.y, node.x, node.y);
            }
            scene.stroke(stroke);
        }

        if self.found && self.traced > 0.0 {
            // The count of path nodes to show; small and non-negative.
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                clippy::cast_precision_loss
            )]
            let m = ((self.path.len() as f64 * self.traced).ceil() as usize)
                .max(2)
                .min(self.path.len());
            for (k, &i) in self.path[..m].iter().enumerate() {
                let p = self.nodes[i];
                if k == 0 {
                    scene.move_to(p.x, p.y);
                } else {
                    scene.line_to(p.x, p.y);
                }
            }
            scene.stroke(Stroke::new(Pen::Glow, 1.75));
        }
        scene.marker(START.0, START.1, 7.0, Fill::new(Pen::Ink));
        scene.marker(GOAL.0, GOAL.1, 7.0, Fill::new(Pen::Glow));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_seed_in_use_reaches_the_goal_through_free_space() {
        // Visitors can press "Search again" any number of times; cover far more runs
        // than anyone will.
        let mut s = Search::new();
        for _ in 0..200 {
            s.search_again(false);
            assert!(s.found, "run {} found no path", s.runs);
            assert!(s.nodes.len() >= MIN_NODES_FOR_GOAL && s.nodes.len() <= MAX_NODES);
            let first = s.nodes[s.path[0]];
            let last = s.nodes[*s.path.last().unwrap_or(&0)];
            assert_eq!((first.x, first.y), START);
            assert!((last.x - GOAL.0).hypot(last.y - GOAL.1) < STEP * 1.2);
            for node in &s.nodes[1..] {
                assert!(is_free(node.x, node.y));
                let p = s.nodes[node.parent];
                assert!(((node.x - p.x).hypot(node.y - p.y) - STEP).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn runs_are_reproducible() {
        let (mut a, mut b) = (Search::new(), Search::new());
        a.search_again(false);
        b.search_again(false);
        assert_eq!(a.nodes, b.nodes);
        a.search_again(false);
        assert_ne!(a.nodes, b.nodes, "the next run uses another seed");
    }

    #[test]
    fn obstacles_and_walls_are_not_free() {
        assert!(!is_free(150.0, 150.0));
        assert!(!is_free(2.0, 200.0));
        assert!(!is_free(200.0, HEIGHT));
        assert!(is_free(START.0, START.1));
        assert!(is_free(GOAL.0, GOAL.1));
    }

    #[test]
    fn scrolling_grows_the_tree_and_then_traces_the_path() {
        let mut s = Search::new();
        s.scrub(0.4);
        assert_eq!(s.runs, 1, "the scrolled search always uses the first seed");
        let total = s.nodes.len();
        let half = total.div_ceil(2);
        assert!(s.shown == Some(half) || s.shown == Some(total / 2));
        assert_eq!(s.traced, 0.0);
        s.scrub(1.0);
        assert_eq!(s.shown, Some(total));
        assert_eq!(s.traced, 1.0);
    }

    #[test]
    fn a_search_plays_then_stops() {
        let mut s = Search::new();
        s.search_again(true);
        let mut t = 0.0;
        while s.is_running() && t < 30.0 {
            s.step(1.0 / 60.0);
            t += 1.0 / 60.0;
        }
        assert!(!s.is_running());
        assert!(s.found);
        assert!(t > 3.0, "it takes a few seconds, {t}");
    }
}
