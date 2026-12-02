//! A small, retained display list that illustrations draw into.
//!
//! Illustrations work in their own design coordinates (for example 800 units wide) and
//! describe what to draw; a platform renderer replays the list. This keeps every
//! illustration testable without a browser. Buffers are reused between frames, so a
//! steady animation does not allocate.

/// A named colour from the site's palette. The renderer resolves it from the theme in
/// effect where the drawing appears, so one illustration works on night and twilight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pen {
    Ground,
    Raised,
    Deep,
    Ink,
    Mist,
    Dusk,
    Twilight,
    Glow,
    Faint,
    Muted,
}

impl Pen {
    /// Every pen, in a fixed order; `index` is the position in this list.
    pub const ALL: [Self; 10] = [
        Self::Ground,
        Self::Raised,
        Self::Deep,
        Self::Ink,
        Self::Mist,
        Self::Dusk,
        Self::Twilight,
        Self::Glow,
        Self::Faint,
        Self::Muted,
    ];

    /// The CSS custom property that holds this pen's colour.
    pub const fn css_property(self) -> &'static str {
        match self {
            Self::Ground => "--ground",
            Self::Raised => "--raised",
            Self::Deep => "--deep",
            Self::Ink => "--ink",
            Self::Mist => "--mist",
            Self::Dusk => "--dusk",
            Self::Twilight => "--twi",
            Self::Glow => "--glow",
            Self::Faint => "--faint",
            Self::Muted => "--muted",
        }
    }

    /// Position of this pen in [`Pen::ALL`].
    pub const fn index(self) -> usize {
        self as usize
    }
}

/// How the design coordinates map onto the drawing surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// Width of the design coordinate system, in design units, along the surface's width.
    pub design_width: f64,
    /// Swaps the axes: design x runs down the surface and design y across it.
    pub transposed: bool,
}

impl View {
    pub const fn new(design_width: f64) -> Self {
        Self {
            design_width,
            transposed: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cap {
    Round,
    Square,
}

/// Stroke settings. Widths and dashes are in CSS pixels, independent of the scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    pub pen: Pen,
    pub width: f64,
    pub alpha: f64,
    pub dash: Option<[f64; 2]>,
    pub cap: Cap,
}

impl Stroke {
    pub const fn new(pen: Pen, width: f64) -> Self {
        Self {
            pen,
            width,
            alpha: 1.0,
            dash: None,
            cap: Cap::Round,
        }
    }

    #[must_use]
    pub const fn alpha(mut self, alpha: f64) -> Self {
        self.alpha = alpha;
        self
    }

    #[must_use]
    pub const fn dashed(mut self, on: f64, off: f64) -> Self {
        self.dash = Some([on, off]);
        self
    }

    #[must_use]
    pub const fn square(mut self) -> Self {
        self.cap = Cap::Square;
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fill {
    pub pen: Pen,
    pub alpha: f64,
}

impl Fill {
    pub const fn new(pen: Pen) -> Self {
        Self { pen, alpha: 1.0 }
    }

    #[must_use]
    pub const fn alpha(mut self, alpha: f64) -> Self {
        self.alpha = alpha;
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
}

/// A line of monospaced text, placed on its alphabetic baseline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Text {
    pub text: &'static str,
    pub x: f64,
    pub y: f64,
    /// Font size in design units.
    pub size: f64,
    pub align: Align,
    pub fill: Fill,
}

/// One element of a path, in design units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PathOp {
    MoveTo(f64, f64),
    LineTo(f64, f64),
    /// A full circle, as its own closed subpath.
    Circle {
        cx: f64,
        cy: f64,
        r: f64,
    },
    /// An axis-aligned rectangle, as its own closed subpath.
    Rect {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
    },
    Close,
}

/// A range of path operations inside a [`Scene`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    Stroke(Span, Stroke),
    Fill(Span, Fill),
    /// Saves the state and clips to the path until the matching [`Command::Restore`].
    Clip(Span),
    Restore,
    Text(Text),
}

/// The display list for one frame of one drawing surface.
#[derive(Debug)]
pub struct Scene {
    view: View,
    ops: Vec<PathOp>,
    commands: Vec<Command>,
    path_start: usize,
}

impl Default for Scene {
    fn default() -> Self {
        Self::new(View::new(1.0))
    }
}

impl Scene {
    pub const fn new(view: View) -> Self {
        Self {
            view,
            ops: Vec::new(),
            commands: Vec::new(),
            path_start: 0,
        }
    }

    /// Empties the list for a new frame, keeping its buffers.
    pub fn reset(&mut self, view: View) {
        self.view = view;
        self.ops.clear();
        self.commands.clear();
        self.path_start = 0;
    }

    pub const fn view(&self) -> View {
        self.view
    }

    pub fn commands(&self) -> &[Command] {
        &self.commands
    }

    /// The operations of a path recorded in this scene; empty if the span is not valid.
    pub fn ops(&self, span: Span) -> &[PathOp] {
        self.ops.get(span.start..span.end).unwrap_or_default()
    }

    pub fn move_to(&mut self, x: f64, y: f64) {
        self.ops.push(PathOp::MoveTo(x, y));
    }

    pub fn line_to(&mut self, x: f64, y: f64) {
        self.ops.push(PathOp::LineTo(x, y));
    }

    pub fn circle(&mut self, cx: f64, cy: f64, r: f64) {
        self.ops.push(PathOp::Circle { cx, cy, r });
    }

    pub fn rect(&mut self, x: f64, y: f64, w: f64, h: f64) {
        self.ops.push(PathOp::Rect { x, y, w, h });
    }

    pub fn close(&mut self) {
        self.ops.push(PathOp::Close);
    }

    /// A line segment as its own subpath.
    pub fn segment(&mut self, x0: f64, y0: f64, x1: f64, y1: f64) {
        self.move_to(x0, y0);
        self.line_to(x1, y1);
    }

    /// Adds the points `from..to` of an interleaved `[x0, y0, x1, y1, ...]` list as one
    /// polyline. Fewer than two points add nothing; indices past the end are ignored.
    pub fn polyline(&mut self, points: &[f32], from: usize, to: usize) {
        let to = to.min(points.len() / 2);
        if to < from + 2 {
            return;
        }
        let mut pairs = points[2 * from..2 * to].as_chunks::<2>().0.iter();
        if let Some(first) = pairs.next() {
            self.move_to(f64::from(first[0]), f64::from(first[1]));
        }
        for p in pairs {
            self.line_to(f64::from(p[0]), f64::from(p[1]));
        }
    }

    /// Strokes the path recorded since the last command.
    pub fn stroke(&mut self, stroke: Stroke) {
        let span = self.take_path();
        if span.end > span.start {
            self.commands.push(Command::Stroke(span, stroke));
        }
    }

    /// Fills the path recorded since the last command.
    pub fn fill(&mut self, fill: Fill) {
        let span = self.take_path();
        if span.end > span.start {
            self.commands.push(Command::Fill(span, fill));
        }
    }

    /// Clips everything that follows to the path recorded since the last command.
    pub fn clip(&mut self) {
        let span = self.take_path();
        self.commands.push(Command::Clip(span));
    }

    pub fn restore(&mut self) {
        self.take_path();
        self.commands.push(Command::Restore);
    }

    pub fn text(&mut self, text: Text) {
        self.take_path();
        self.commands.push(Command::Text(text));
    }

    /// Fills a square of side `size` centred on a point: the design's marker.
    pub fn marker(&mut self, x: f64, y: f64, size: f64, fill: Fill) {
        self.take_path();
        let h = size / 2.0;
        self.rect(x - h, y - h, size, size);
        self.fill(fill);
    }

    fn take_path(&mut self) -> Span {
        let span = Span {
            start: self.path_start,
            end: self.ops.len(),
        };
        self.path_start = self.ops.len();
        span
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_take_the_path_recorded_since_the_last_command() {
        let mut scene = Scene::default();
        scene.segment(0.0, 0.0, 1.0, 1.0);
        scene.stroke(Stroke::new(Pen::Ink, 1.0));
        scene.circle(5.0, 5.0, 2.0);
        scene.fill(Fill::new(Pen::Glow));

        let commands = scene.commands();
        assert_eq!(commands.len(), 2);
        let Command::Stroke(first, _) = commands[0] else {
            unreachable!("first command is a stroke")
        };
        let Command::Fill(second, _) = commands[1] else {
            unreachable!("second command is a fill")
        };
        assert_eq!(scene.ops(first).len(), 2);
        assert_eq!(
            scene.ops(second),
            &[PathOp::Circle {
                cx: 5.0,
                cy: 5.0,
                r: 2.0
            }]
        );
    }

    #[test]
    fn empty_paths_are_not_drawn() {
        let mut scene = Scene::default();
        scene.stroke(Stroke::new(Pen::Ink, 1.0));
        scene.polyline(&[1.0, 2.0], 0, 1);
        scene.fill(Fill::new(Pen::Ink));
        assert!(scene.commands().is_empty());
    }

    #[test]
    fn polyline_clamps_to_the_points_it_has() {
        let mut scene = Scene::default();
        scene.polyline(&[0.0, 0.0, 1.0, 0.0, 2.0, 0.0], 0, 99);
        scene.stroke(Stroke::new(Pen::Ink, 1.0));
        let Command::Stroke(span, _) = scene.commands()[0] else {
            unreachable!("a stroke was recorded")
        };
        assert_eq!(scene.ops(span).len(), 3);
    }

    #[test]
    fn reset_keeps_nothing_from_the_previous_frame() {
        let mut scene = Scene::default();
        scene.marker(1.0, 1.0, 2.0, Fill::new(Pen::Ink));
        scene.reset(View::new(10.0));
        assert!(scene.commands().is_empty());
        assert!((scene.view().design_width - 10.0).abs() < f64::EPSILON);
    }

    #[test]
    fn pen_indices_follow_the_list() {
        for (i, pen) in Pen::ALL.iter().enumerate() {
            assert_eq!(pen.index(), i);
        }
    }
}
