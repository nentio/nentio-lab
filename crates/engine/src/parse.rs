//! The formula behind the opening image, `ψ = U·y·(1 − R²/r²)`: its tokens appear, the
//! tree is built from the root down, nodes light from the leaves up, and the picture it
//! describes is drawn.

mod mini;

use crate::math::clamp01;
use crate::scene::{Align, Fill, Pen, Scene, Stroke, Text, View};

pub const DESIGN_WIDTH: f64 = 800.0;
/// Length of the whole sequence, in seconds.
pub const DURATION: f64 = 5.6;

const TOKENS: [(&str, f64); 13] = [
    ("ψ", 40.0),
    ("=", 74.0),
    ("U", 108.0),
    ("·", 142.0),
    ("y", 176.0),
    ("·", 210.0),
    ("(", 244.0),
    ("1", 278.0),
    ("−", 312.0),
    ("R²", 354.0),
    ("/", 380.0),
    ("r²", 422.0),
    (")", 448.0),
];
const BASELINE: f64 = 380.0;

struct TreeNode {
    x: f64,
    y: f64,
    label: &'static str,
    depth: usize,
    children: [(f64, f64); 2],
}

const TREE: [TreeNode; 5] = [
    TreeNode {
        x: 155.0,
        y: 146.0,
        label: "=",
        depth: 0,
        children: [(40.0, 354.0), (247.0, 208.0)],
    },
    TreeNode {
        x: 247.0,
        y: 208.0,
        label: "×",
        depth: 1,
        children: [(142.0, 270.0), (329.0, 270.0)],
    },
    TreeNode {
        x: 142.0,
        y: 270.0,
        label: "×",
        depth: 2,
        children: [(108.0, 354.0), (176.0, 354.0)],
    },
    TreeNode {
        x: 329.0,
        y: 270.0,
        label: "−",
        depth: 2,
        children: [(278.0, 354.0), (388.0, 332.0)],
    },
    TreeNode {
        x: 388.0,
        y: 332.0,
        label: "÷",
        depth: 3,
        children: [(354.0, 354.0), (422.0, 354.0)],
    },
];
/// When each depth of the tree appears (root first) and lights (leaves first).
const APPEAR: [f64; 4] = [1.1, 1.55, 2.0, 2.45];
const LIGHT: [f64; 4] = [4.35, 4.0, 3.65, 3.3];
/// Left edge of the picture the formula evaluates to.
const PICTURE_X: f64 = 516.0;

#[derive(Debug, Default)]
pub struct Parse {
    /// Seconds into the sequence; `None` before it starts.
    time: Option<f64>,
    playing: bool,
}

impl Parse {
    pub fn new() -> Self {
        Self::default()
    }

    pub const fn view(&self) -> View {
        View::new(DESIGN_WIDTH)
    }

    pub fn scrub(&mut self, p: f64) {
        self.playing = false;
        self.time = Some(DURATION * clamp01(p / 0.9));
    }

    pub fn complete(&mut self) {
        self.playing = false;
        self.time = Some(DURATION);
    }

    /// Plays the sequence from the start, or shows it complete unless `animate`.
    pub fn parse_again(&mut self, animate: bool) {
        if animate {
            self.time = Some(0.0);
            self.playing = true;
        } else {
            self.complete();
        }
    }

    pub const fn is_running(&self) -> bool {
        self.playing
    }

    pub fn step(&mut self, dt: f64) {
        if let (true, Some(t)) = (self.playing, self.time) {
            let t = (t + dt).min(DURATION);
            self.time = Some(t);
            self.playing = t < DURATION;
        }
    }

    pub fn draw(&self, scene: &mut Scene) {
        scene.reset(self.view());
        let Some(t) = self.time else {
            return;
        };
        for (i, &(token, x)) in TOKENS.iter().enumerate() {
            #[expect(clippy::cast_precision_loss)]
            let a = clamp01((t - 0.1 - i as f64 * 0.06) / 0.3);
            if a > 0.0 {
                scene.text(Text {
                    text: token,
                    x,
                    y: BASELINE + (1.0 - a) * 6.0,
                    size: 22.0,
                    align: Align::Center,
                    fill: Fill::new(Pen::Ink).alpha(a),
                });
            }
        }

        for node in &TREE {
            let appear = APPEAR[node.depth];
            let a = clamp01((t - appear) / 0.3);
            if a <= 0.0 {
                continue;
            }
            draw_branches(scene, node, clamp01((t - appear - 0.1) / 0.45));
            let root = node.depth == 0;
            let pen = match (t >= LIGHT[node.depth], root) {
                (false, _) => Pen::Mist,
                (true, true) => Pen::Glow,
                (true, false) => Pen::Ink,
            };
            scene.marker(
                node.x,
                node.y,
                if root { 9.0 } else { 7.0 },
                Fill::new(pen).alpha(a),
            );
            scene.text(Text {
                text: node.label,
                x: node.x + 12.0,
                y: node.y - 8.0,
                size: 16.0,
                align: Align::Left,
                fill: Fill::new(Pen::Muted).alpha(a),
            });
        }

        let root = &TREE[0];
        let lead = clamp01((t - 4.4) / 0.5);
        if lead > 0.0 {
            let x0 = root.x + 8.0;
            scene.segment(x0, root.y, x0 + (PICTURE_X - x0) * lead, root.y);
            scene.stroke(Stroke::new(Pen::Mist, 1.0));
            scene.text(Text {
                text: "evaluated",
                x: 340.0,
                y: root.y - 8.0,
                size: 14.0,
                align: Align::Center,
                fill: Fill::new(Pen::Faint).alpha(lead),
            });
        }

        let shown = clamp01((t - 4.7) / 0.5);
        if shown > 0.0 {
            scene.rect(520.0, 40.0, 260.0, 170.0);
            scene.fill(Fill::new(Pen::Raised).alpha(shown));
            for (lines, stroke) in [
                (mini::MID, Stroke::new(Pen::Mist, 0.9)),
                (mini::NEAR, Stroke::new(Pen::Ink, 1.0)),
                (mini::EDDY, Stroke::new(Pen::Twilight, 1.0)),
                (mini::DYE, Stroke::new(Pen::Glow, 1.5)),
            ] {
                for line in lines {
                    scene.polyline(line, 0, line.len() / 2);
                }
                scene.stroke(stroke.alpha(shown));
            }
        }
    }
}

/// Draws a node's square-routed branches to its children, the first `progress` of their
/// length: down, across, then down to the child.
fn draw_branches(scene: &mut Scene, node: &TreeNode, progress: f64) {
    let bus = node.y + 24.0;
    for &(cx, cy) in &node.children {
        let legs = [
            (node.x, node.y, node.x, bus),
            (node.x, bus, cx, bus),
            (cx, bus, cx, cy),
        ];
        let lengths = legs.map(|(x0, y0, x1, y1)| (x1 - x0).abs() + (y1 - y0).abs());
        let mut left = progress * lengths.iter().sum::<f64>();
        for ((x0, y0, x1, y1), len) in legs.into_iter().zip(lengths) {
            if left <= 0.0 {
                break;
            }
            let f = (left / if len > 0.0 { len } else { 1.0 }).min(1.0);
            scene.segment(x0, y0, x0 + (x1 - x0) * f, y0 + (y1 - y0) * f);
            left -= len;
        }
    }
    scene.stroke(Stroke::new(Pen::Mist, 1.0).square());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::Command;

    fn texts(scene: &Scene) -> Vec<&'static str> {
        scene
            .commands()
            .iter()
            .filter_map(|c| match c {
                Command::Text(t) => Some(t.text),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn nothing_is_drawn_before_it_starts() {
        let mut scene = Scene::default();
        Parse::new().draw(&mut scene);
        assert!(scene.commands().is_empty());
    }

    #[test]
    fn the_complete_sequence_shows_every_part() {
        let mut parse = Parse::new();
        parse.complete();
        let mut scene = Scene::default();
        parse.draw(&mut scene);
        let shown = texts(&scene);
        for (token, _) in TOKENS {
            assert!(shown.contains(&token), "{token}");
        }
        for node in &TREE {
            assert!(shown.contains(&node.label));
        }
        assert!(shown.contains(&"evaluated"));
        assert!(
            scene
                .commands()
                .iter()
                .any(|c| matches!(c, Command::Stroke(_, s) if s.pen == Pen::Glow))
        );
    }

    #[test]
    fn nodes_light_from_the_leaves_up() {
        for pair in LIGHT.windows(2) {
            assert!(pair[0] > pair[1]);
        }
        for pair in APPEAR.windows(2) {
            assert!(pair[0] < pair[1]);
        }
    }

    #[test]
    fn it_plays_once_and_stops() {
        let mut parse = Parse::new();
        parse.parse_again(true);
        let mut t = 0.0;
        while parse.is_running() {
            parse.step(1.0 / 60.0);
            t += 1.0 / 60.0;
        }
        assert!((DURATION - 0.05..DURATION + 0.05).contains(&t));
    }

    #[test]
    fn scrolling_maps_onto_the_timeline() {
        let mut parse = Parse::new();
        parse.scrub(0.45);
        let t = parse.time.unwrap_or(0.0);
        assert!((t - DURATION / 2.0).abs() < 1e-12);
        parse.scrub(2.0);
        assert_eq!(parse.time, Some(DURATION));
    }

    #[test]
    fn the_picture_stays_inside_its_panel() {
        for lines in [mini::MID, mini::NEAR, mini::EDDY, mini::DYE] {
            for line in lines {
                for p in line.as_chunks::<2>().0 {
                    assert!((516.0..=784.0).contains(&p[0]) && (35.0..=217.0).contains(&p[1]));
                }
            }
        }
    }
}
