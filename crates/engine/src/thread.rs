//! The page's scroll choreography: from many lines to one.
//!
//! A single thread leaves the wake of the opening flow and is drawn as far as the reader
//! has travelled: down the gutters, through the point where the disciplines meet, square
//! through the grid of the areas of work, beside the philosophy, and finally along the
//! foot of the page. Each change of ground is a horizon that is strongly curved while
//! still ahead and flattens as the reader arrives. Everything here is a function of
//! scroll position, never of time.
//!
//! All coordinates are CSS pixels relative to the top-left corner of the page.

use crate::math::{clamp01, ease};
use std::fmt::Write;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub const fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }

    pub fn right(&self) -> f64 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f64 {
        self.y + self.h
    }
}

/// Two columns laid out side by side, or stacked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Columns {
    pub left: Rect,
    pub right: Rect,
}

impl Columns {
    /// The middle of the gutter, if the columns sit side by side.
    fn gutter(&self) -> Option<f64> {
        let beside =
            (self.left.y - self.right.y).abs() < 40.0 && self.right.x > self.left.right() - 1.0;
        beside.then(|| (self.left.right() + self.right.x) / 2.0)
    }
}

/// A block with an optional pair of columns inside it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    pub rect: Rect,
    pub columns: Option<Columns>,
}

/// The ground a horizon opens onto.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    /// The daylight ground.
    Day,
    /// The night ground.
    Night,
    /// The twilight ground.
    Twilight,
}

/// The figure whose four lines meet at a point, as laid out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Meeting {
    /// The drawing's box on the page.
    pub rect: Rect,
    /// Where the lines meet, as fractions of the box.
    pub at: (f64, f64),
    /// The drawing's view-box width, in its own units.
    pub view_box_width: f64,
    /// The bottom of the figure, legend included.
    pub figure_bottom: f64,
}

/// What the thread needs to know about the page, measured from the layout.
#[derive(Clone, Debug, PartialEq)]
pub struct PageLayout {
    pub width: f64,
    pub height: f64,
    /// Left edge of the content column.
    pub content_left: f64,
    pub hero: Rect,
    pub who: Option<Block>,
    pub meeting: Option<Meeting>,
    pub intro: Option<Rect>,
    /// The rows of the areas of work.
    pub rows: Vec<Block>,
    pub philosophy: Option<Block>,
    pub close: Option<Rect>,
    pub foot: Rect,
    /// The horizons between grounds, top to bottom, and the ground each opens onto.
    pub horizons: Vec<(Rect, Ground)>,
}

impl PageLayout {
    /// The wide layout: columns side by side, thread on the right.
    fn wide(&self) -> bool {
        self.width > 980.0
    }
}

/// The scroll position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    /// Top of the visible part of the page.
    pub top: f64,
    pub height: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Segment {
    Line([f64; 2], [f64; 2]),
    Quad([f64; 2], [f64; 2], [f64; 2]),
    Cubic([f64; 2], [f64; 2], [f64; 2], [f64; 2]),
}

impl Segment {
    fn point(&self, t: f64) -> [f64; 2] {
        let u = 1.0 - t;
        match *self {
            Self::Line(a, b) => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t],
            Self::Quad(a, c, b) => {
                std::array::from_fn(|i| u * u * a[i] + 2.0 * u * t * c[i] + t * t * b[i])
            }
            Self::Cubic(a, c1, c2, b) => std::array::from_fn(|i| {
                u * u * u * a[i]
                    + 3.0 * u * u * t * c1[i]
                    + 3.0 * u * t * t * c2[i]
                    + t * t * t * b[i]
            }),
        }
    }

    fn end(&self) -> [f64; 2] {
        match *self {
            Self::Line(_, b) | Self::Quad(_, _, b) | Self::Cubic(_, _, _, b) => b,
        }
    }
}

/// Subdivisions used to measure each curve; far finer than a pixel at these sizes.
const CURVE_SAMPLES: u32 = 48;

/// The thread for one layout: its path, its length, and the table that ties depth on
/// the page to how much of it is drawn.
#[derive(Clone, Debug)]
pub struct Thread {
    path: String,
    /// The path flattened into points with their distance along it.
    points: Vec<[f64; 2]>,
    lengths: Vec<f64>,
    /// Depth on the page (non-decreasing) against length along the thread.
    depth_table: Vec<(f64, f64)>,
    /// The depth at which the thread passes through the meeting point.
    meeting_depth: Option<f64>,
    meeting: Option<Meeting>,
    horizons: Vec<(Rect, Ground)>,
    hero: Rect,
    width: f64,
    height: f64,
}

/// Formats numbers the way SVG paths here are written: one decimal.
struct Num(f64);

impl std::fmt::Display for Num {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:.1}", if self.0.abs() < 0.05 { 0.0 } else { self.0 })
    }
}

impl Thread {
    /// Routes the thread through the layout.
    pub fn new(layout: &PageLayout) -> Self {
        let wide = layout.wide();
        let w = layout.width;
        let lane_left = layout.content_left / 2.0;
        let lane_right = w - layout.content_left / 2.0;
        let lane = if wide { lane_right } else { lane_left };
        let mut pts: Vec<[f64; 2]> = Vec::new();
        let mut add = |x: f64, y: f64| {
            if pts.last().is_none_or(|l| y > l[1] + 8.0) {
                pts.push([x, y]);
            }
        };

        // 1. It leaves the opening's wake.
        add(
            if wide { w * 0.75 } else { w * 0.6 },
            layout.hero.bottom() - if wide { 236.0 } else { 190.0 },
        );
        // 2. Down the gutter between the two columns of "who we are".
        if let Some(who) = layout.who {
            let gx = who.columns.and_then(|c| c.gutter()).unwrap_or(lane_left);
            add(gx, who.rect.y - 12.0);
            add(gx, who.rect.bottom() + 12.0);
        }
        // 3. Through the point where the four disciplines meet, then straight down from it.
        let meeting_point = layout
            .meeting
            .map(|m| [m.rect.x + m.rect.w * m.at.0, m.rect.y + m.rect.h * m.at.1]);
        if let (Some(m), Some(p)) = (layout.meeting, meeting_point) {
            add(p[0], p[1]);
            add(p[0], m.figure_bottom + 14.0);
        }
        // 4. Past the sentence that opens "what we do", then between the areas of work.
        if let Some(intro) = layout.intro {
            add(lane, intro.y - 14.0);
            add(lane, intro.bottom() + 16.0);
        }
        for row in &layout.rows {
            let x = row.columns.and_then(|c| c.gutter()).unwrap_or(lane);
            add(x, row.rect.y - 14.0);
            add(x, row.rect.bottom() + 14.0);
        }
        // 5. Beside the philosophy, between the words and the curve that keeps its point.
        if let Some(phil) = layout.philosophy {
            let gx = phil.columns.and_then(|c| c.gutter()).unwrap_or(lane_left);
            add(gx, phil.rect.y - 16.0);
            add(gx, phil.rect.bottom() + 16.0);
        }
        // 6. Down to the foot of the page, where it turns and becomes the last line.
        let foot_y = layout.foot.y + 20.0;
        if let Some(close) = layout.close {
            add(lane, close.y + 8.0);
        }
        add(lane, foot_y - 60.0);

        let segments = route(&pts, foot_y, wide, w);
        let mut thread = Self {
            path: String::new(),
            points: Vec::new(),
            lengths: Vec::new(),
            depth_table: Vec::new(),
            meeting_depth: None,
            meeting: layout.meeting,
            horizons: layout.horizons.clone(),
            hero: layout.hero,
            width: w,
            height: layout.height,
        };
        thread.write_path(&segments);
        thread.measure(&segments);
        thread.build_depth_table(foot_y, meeting_point);
        thread
    }

    /// The SVG path data of the whole thread.
    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn length(&self) -> f64 {
        self.lengths.last().copied().unwrap_or(0.0)
    }

    /// The point at distance `l` along the thread.
    pub fn point_at(&self, l: f64) -> [f64; 2] {
        let i = self.lengths.partition_point(|&x| x < l);
        match (i.checked_sub(1), self.points.get(i)) {
            (Some(j), Some(b)) => {
                let a = self.points[j];
                let span = self.lengths[i] - self.lengths[j];
                let t = if span > 0.0 {
                    (l - self.lengths[j]) / span
                } else {
                    0.0
                };
                [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
            }
            (None, Some(&b)) => b,
            (_, None) => self.points.last().copied().unwrap_or_default(),
        }
    }

    fn write_path(&mut self, segments: &[Segment]) {
        let p = &mut self.path;
        p.clear();
        let Some(first) = segments.first() else {
            return;
        };
        let start = match *first {
            Segment::Line(a, _) | Segment::Quad(a, _, _) | Segment::Cubic(a, _, _, _) => a,
        };
        // Writing to a String cannot fail.
        let _ = write!(p, "M{} {}", Num(start[0]), Num(start[1]));
        for s in segments {
            let _ = match *s {
                Segment::Line(_, b) => write!(p, "L{} {}", Num(b[0]), Num(b[1])),
                Segment::Quad(_, c, b) => {
                    write!(
                        p,
                        "Q{} {} {} {}",
                        Num(c[0]),
                        Num(c[1]),
                        Num(b[0]),
                        Num(b[1])
                    )
                }
                Segment::Cubic(_, c1, c2, b) => write!(
                    p,
                    "C{} {} {} {} {} {}",
                    Num(c1[0]),
                    Num(c1[1]),
                    Num(c2[0]),
                    Num(c2[1]),
                    Num(b[0]),
                    Num(b[1])
                ),
            };
        }
    }

    fn measure(&mut self, segments: &[Segment]) {
        self.points.clear();
        self.lengths.clear();
        let Some(first) = segments.first() else {
            return;
        };
        self.points.push(first.point(0.0));
        self.lengths.push(0.0);
        let mut total = 0.0;
        for s in segments {
            let n = match s {
                Segment::Line(..) => 1,
                _ => CURVE_SAMPLES,
            };
            for k in 1..=n {
                let p = if k == n {
                    s.end()
                } else {
                    s.point(f64::from(k) / f64::from(n))
                };
                let last = self.points[self.points.len() - 1];
                total += (p[0] - last[0]).hypot(p[1] - last[1]);
                self.points.push(p);
                self.lengths.push(total);
            }
        }
    }

    /// Ties depth on the page to length along the thread. Depth never goes back up, and a
    /// sideways run costs depth too, so the pen draws at an even pace instead of jumping.
    /// The last line, along the foot, is drawn over the final stretch of the page.
    fn build_depth_table(&mut self, foot_y: f64, meeting_point: Option<[f64; 2]>) {
        let total = self.length();
        // A whole number of samples, at least 600.
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let n = ((total / 6.0).round() as usize).max(600);
        let mut table = Vec::with_capacity(n + 1);
        let mut depth = f64::NEG_INFINITY;
        let mut prev_x: Option<f64> = None;
        let mut foot_start: Option<f64> = None;
        let mut nearest = (f64::INFINITY, 0);
        for i in 0..=n {
            #[expect(clippy::cast_precision_loss)]
            let l = total * i as f64 / n as f64;
            let p = self.point_at(l);
            if foot_start.is_none() && p[1] >= foot_y - 4.0 && l > total * 0.5 {
                foot_start = Some(l);
            }
            depth = p[1].max(depth + prev_x.map_or(0.0, |px| 0.35 * (p[0] - px).abs()));
            prev_x = Some(p[0]);
            table.push((depth, l));
            if let Some(m) = meeting_point {
                let d = (p[0] - m[0]).hypot(p[1] - m[1]);
                if d < nearest.0 {
                    nearest = (d, i);
                }
            }
        }
        if let Some(l0) = foot_start {
            let i0 = table.partition_point(|&(_, l)| l < l0);
            if let Some(&(base, _)) = table.get(i0) {
                let rate = (self.height + 2.0 - base) / (total - l0).max(1.0);
                let mut last = base;
                for entry in &mut table[i0..] {
                    let d = last.max(base + (entry.1 - l0) * rate);
                    entry.0 = d;
                    last = d;
                }
            }
        }
        self.meeting_depth = meeting_point.and_then(|_| table.get(nearest.1).map(|e| e.0));
        self.depth_table = table;
    }

    /// How much of the thread is drawn when the reading line is at depth `y`.
    pub fn drawn_length(&self, y: f64) -> f64 {
        let i = self.depth_table.partition_point(|&(d, _)| d <= y);
        match i.checked_sub(1) {
            Some(j) => self.depth_table[j].1,
            None => 0.0,
        }
    }

    /// Computes everything that answers the scroll for one frame into `frame`.
    /// With `live` false, the page is at rest: everything is complete and still.
    pub fn frame(&self, view: Viewport, live: bool, frame: &mut Frame) {
        let (vt, vh) = (view.top, view.height);
        // The reading line sits low in the view and sweeps to the very end over the last
        // screen.
        let max_top = (self.height - vh).max(1.0);
        let reading = vt + vh * (0.72 + 0.32 * ease((vt - (max_top - vh * 0.9)) / (vh * 0.9)));
        let total = self.length();
        let drawn = if live {
            self.drawn_length(reading)
        } else {
            total
        };
        frame.length = total;
        frame.drawn = drawn;

        // Horizons: curved while still ahead, flattening as the reader arrives.
        frame
            .horizons
            .resize_with(self.horizons.len(), Default::default);
        frame.domes.clear();
        for (&(rect, ground), paths) in self.horizons.iter().zip(&mut frame.horizons) {
            let e = if live {
                ease((vt + vh - rect.y) / (vh * 0.8))
            } else {
                0.6
            };
            let sag = 92.0 - 74.0 * e;
            write_horizon(sag, e, paths);
            // The grounds between horizons, so the thread can take each ground's colour.
            frame.domes.push(Dome::new(rect, sag, ground));
        }
        let domes = &frame.domes;
        frame.day.clear();
        frame.twilight.clear();
        for (i, d) in domes.iter().enumerate() {
            let out = match d.ground {
                Ground::Day => &mut frame.day,
                Ground::Twilight => &mut frame.twilight,
                Ground::Night => continue,
            };
            d.region_path(domes.get(i + 1), self.height, out);
        }
        frame.night.clear();
        let _ = write!(
            frame.night,
            "M-50 -50H{}V{}H-50Z{}{}",
            Num(self.width + 50.0),
            Num(self.height + 50.0),
            frame.day,
            frame.twilight
        );

        // The pen's tip, where the drawing has reached.
        frame.tip = (live && drawn > 1.0 && drawn < total - 1.0).then(|| {
            let p = self.point_at(drawn);
            // The ground of the last horizon above the tip; above them all, the night.
            let ground = domes
                .iter()
                .enumerate()
                .find(|&(i, d)| {
                    p[1] > d.y_at(p[0])
                        && domes.get(i + 1).is_none_or(|next| p[1] < next.y_at(p[0]))
                })
                .map_or(Ground::Night, |(_, d)| d.ground);
            Tip {
                x: p[0],
                y: p[1],
                ground,
            }
        });

        // The opening recedes a little behind the day that rises over it.
        let shift = if live {
            vt.max(0.0).min(self.hero.bottom()) * 0.22
        } else {
            0.0
        };
        frame.hero_shift = if shift > 0.5 { shift } else { 0.0 };

        // The four lines reach their shared point together with the thread.
        frame.meeting = match (self.meeting, self.meeting_depth) {
            (Some(m), Some(depth)) => {
                let point = m.at.0;
                let reach = if live {
                    clamp01(point + (reading - depth) / 480.0)
                } else {
                    1.0
                };
                Some(MeetingFrame {
                    clip_width: reach * m.view_box_width + 20.0,
                    point_opacity: clamp01((reach - (point - 0.02)) / 0.05),
                })
            }
            _ => None,
        };
    }
}

/// Joins the waypoints: curves in open space, square routing where there is too little
/// room for a curve, then the final turn into a gently waving line along the foot.
fn route(pts: &[[f64; 2]], foot_y: f64, wide: bool, width: f64) -> Vec<Segment> {
    let mut segs = Vec::new();
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        if dx.abs() < 0.5 {
            segs.push(Segment::Line(a, b));
        } else if dx.abs() > dy * 2.0 {
            let my = a[1] + dy / 2.0;
            let r = 22.0_f64.min(dy / 2.0 - 0.5).min(dx.abs() / 2.0);
            let s = dx.signum();
            let p1 = [a[0], my - r];
            let p2 = [a[0] + s * r, my];
            let p3 = [b[0] - s * r, my];
            let p4 = [b[0], my + r];
            segs.push(Segment::Line(a, p1));
            segs.push(Segment::Quad(p1, [a[0], my], p2));
            segs.push(Segment::Line(p2, p3));
            segs.push(Segment::Quad(p3, [b[0], my], p4));
            segs.push(Segment::Line(p4, b));
        } else {
            segs.push(Segment::Cubic(
                a,
                [a[0], a[1] + dy * 0.55],
                [b[0], b[1] - dy * 0.55],
                b,
            ));
        }
    }
    let Some(&last) = pts.last() else {
        return segs;
    };
    let dir = if wide { -1.0 } else { 1.0 };
    let jx = last[0] + dir * 48.0;
    let swell = |x: f64| 4.0 * (x / 140.0).sin() + 2.5 * (x / 53.0 + 1.3).sin();
    let turn_end = [jx, foot_y];
    segs.push(Segment::Cubic(
        last,
        [last[0], foot_y - 26.0],
        [last[0] + dir * 14.0, foot_y],
        turn_end,
    ));
    let end = if wide { 0.0 } else { width };
    let mut prev = turn_end;
    let mut x = jx + dir * 8.0;
    while if dir < 0.0 { x > end } else { x < end } {
        let p = [x, foot_y + swell(x) - swell(jx)];
        segs.push(Segment::Line(prev, p));
        prev = p;
        x += dir * 8.0;
    }
    segs.push(Segment::Line(prev, [end, foot_y + swell(end) - swell(jx)]));
    segs
}

/// The faint lines and filled dome of one horizon, in its own 1440 × 120 view box.
fn write_horizon(sag: f64, e: f64, out: &mut [String; 4]) {
    const W: f64 = 1440.0;
    const H: f64 = 120.0;
    let r = (W * W / 4.0 + sag * sag) / (2.0 * sag);
    let offsets = [8.0 + 6.0 * e, 15.0 + 22.0 * e, 22.0 + 44.0 * e];
    for s in out.iter_mut() {
        s.clear();
    }
    for (s, off) in out.iter_mut().zip(offsets) {
        let y = H - off;
        let _ = write!(
            s,
            "M0 {} A {} {} 0 0 1 {W} {}",
            Num(y),
            Num(r),
            Num(r),
            Num(y)
        );
    }
    let _ = write!(out[3], "M0 {H} A {} {} 0 0 1 {W} {H} Z", Num(r), Num(r));
}

/// A horizon's dome in page coordinates.
#[derive(Clone, Copy, Debug)]
struct Dome {
    x0: f64,
    x1: f64,
    y: f64,
    rx: f64,
    ry: f64,
    radius: f64,
    sx: f64,
    sy: f64,
    sag: f64,
    ground: Ground,
}

impl Dome {
    fn new(rect: Rect, sag: f64, ground: Ground) -> Self {
        let (sx, sy) = (rect.w / 1440.0, rect.h / 120.0);
        let radius = (1440.0 * 1440.0 / 4.0 + sag * sag) / (2.0 * sag);
        Self {
            x0: rect.x,
            x1: rect.right(),
            y: rect.bottom(),
            rx: radius * sx,
            ry: radius * sy,
            radius,
            sx,
            sy,
            sag,
            ground,
        }
    }

    /// The dome's outline height at page position `x`.
    fn y_at(&self, x: f64) -> f64 {
        if self.sx <= 0.0 {
            return self.y;
        }
        let dx = (x - self.x0) / self.sx - 720.0;
        self.y
            - ((self.radius * self.radius - dx * dx).max(0.0).sqrt() - (self.radius - self.sag))
                * self.sy
    }

    /// The ground this dome opens: from its outline down to the next dome, or to the end.
    fn region_path(&self, next: Option<&Self>, page_height: f64, out: &mut String) {
        let _ = write!(
            out,
            "M{} {}A{} {} 0 0 1 {} {}",
            Num(self.x0),
            Num(self.y),
            Num(self.rx),
            Num(self.ry),
            Num(self.x1),
            Num(self.y)
        );
        let _ = match next {
            Some(b) => write!(
                out,
                "L{} {}A{} {} 0 0 0 {} {}Z",
                Num(b.x1),
                Num(b.y),
                Num(b.rx),
                Num(b.ry),
                Num(b.x0),
                Num(b.y)
            ),
            None => write!(
                out,
                "L{} {}L{} {}Z",
                Num(self.x1),
                Num(page_height),
                Num(self.x0),
                Num(page_height)
            ),
        };
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tip {
    pub x: f64,
    pub y: f64,
    /// The ground under the tip, which sets its colour.
    pub ground: Ground,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeetingFrame {
    /// Width of the clip that reveals the four lines, in view-box units.
    pub clip_width: f64,
    pub point_opacity: f64,
}

/// Everything that answers the scroll in one frame. Reused between frames.
#[derive(Clone, Debug, Default)]
pub struct Frame {
    pub length: f64,
    pub drawn: f64,
    /// Per horizon: three faint lines and the dome, as SVG path data.
    pub horizons: Vec<[String; 4]>,
    domes: Vec<Dome>,
    /// Clip regions for the thread on each ground.
    pub day: String,
    pub twilight: String,
    pub night: String,
    pub tip: Option<Tip>,
    /// How far the opening is pushed down, in pixels.
    pub hero_shift: f64,
    pub meeting: Option<MeetingFrame>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(width: f64) -> PageLayout {
        let wide = width > 980.0;
        let col = |y: f64, h: f64| {
            if wide {
                Some(Columns {
                    left: Rect::new(64.0, y, width * 0.4, h),
                    right: Rect::new(width * 0.5, y, width * 0.4, h),
                })
            } else {
                None
            }
        };
        PageLayout {
            width,
            height: 6252.0,
            content_left: 64.0,
            hero: Rect::new(0.0, 80.0, width, 800.0),
            who: Some(Block {
                rect: Rect::new(64.0, 1000.0, width - 128.0, 400.0),
                columns: col(1000.0, 400.0),
            }),
            meeting: Some(Meeting {
                rect: Rect::new(64.0, 1500.0, width - 128.0, 360.0),
                at: (0.55, 0.5),
                view_box_width: 1312.0,
                figure_bottom: 1950.0,
            }),
            intro: Some(Rect::new(64.0, 2300.0, 1000.0, 200.0)),
            rows: vec![
                Block {
                    rect: Rect::new(64.0, 2600.0, width - 128.0, 800.0),
                    columns: col(2600.0, 800.0),
                },
                Block {
                    rect: Rect::new(64.0, 3500.0, width - 128.0, 700.0),
                    columns: col(3500.0, 700.0),
                },
            ],
            philosophy: Some(Block {
                rect: Rect::new(64.0, 4700.0, width - 128.0, 600.0),
                columns: col(4700.0, 600.0),
            }),
            close: Some(Rect::new(0.0, 5600.0, width, 400.0)),
            foot: Rect::new(0.0, 6000.0, width, 252.0),
            horizons: vec![
                (Rect::new(0.0, 776.0, width, 104.0), Ground::Day),
                (Rect::new(0.0, 2100.0, width, 104.0), Ground::Night),
                (Rect::new(0.0, 4400.0, width, 104.0), Ground::Twilight),
                (Rect::new(0.0, 5400.0, width, 104.0), Ground::Night),
            ],
        }
    }

    #[test]
    fn the_path_is_measured_consistently() {
        for width in [1440.0, 1024.0, 390.0] {
            let t = Thread::new(&layout(width));
            assert!(t.path().starts_with('M'));
            assert!(t.length() > 5000.0);
            for w in t.lengths.windows(2) {
                assert!(w[1] >= w[0]);
            }
            let end = t.point_at(t.length());
            assert!((end[0] - if width > 980.0 { 0.0 } else { width }).abs() < 1e-9);
            let start = t.point_at(0.0);
            assert_eq!(start, t.points[0]);
            assert_eq!(t.point_at(-5.0), start);
        }
    }

    #[test]
    fn a_straight_line_has_its_exact_length() {
        let segs = [Segment::Line([0.0, 0.0], [3.0, 4.0])];
        let mut t = Thread::new(&layout(1440.0));
        t.measure(&segs);
        assert!((t.length() - 5.0).abs() < 1e-12);
        assert_eq!(t.point_at(2.5), [1.5, 2.0]);
    }

    #[test]
    fn curves_are_measured_accurately() {
        // A quarter circle approximated by a cubic: length close to π/2 · r.
        let k = 0.552_284_749_831;
        let r = 1000.0;
        let segs = [Segment::Cubic([r, 0.0], [r, k * r], [k * r, r], [0.0, r])];
        let mut t = Thread::new(&layout(1440.0));
        t.measure(&segs);
        assert!((t.length() - std::f64::consts::FRAC_PI_2 * r).abs() < 0.5);
    }

    #[test]
    fn depth_never_goes_back_up_and_ends_at_the_bottom() {
        for width in [1440.0, 390.0] {
            let l = layout(width);
            let t = Thread::new(&l);
            for w in t.depth_table.windows(2) {
                assert!(w[1].0 >= w[0].0 && w[1].1 >= w[0].1);
            }
            let last = t.depth_table.last().map_or(0.0, |e| e.0);
            assert!((last - (l.height + 2.0)).abs() < 1.0, "{last}");
        }
    }

    #[test]
    fn the_thread_is_drawn_as_far_as_the_reader_has_travelled() {
        let t = Thread::new(&layout(1440.0));
        let mut frame = Frame::default();
        let mut last = -1.0;
        let mut top = 0.0;
        while top <= 6252.0 - 900.0 {
            t.frame(Viewport { top, height: 900.0 }, true, &mut frame);
            assert!(frame.drawn >= last);
            last = frame.drawn;
            top += 37.0;
        }
        t.frame(
            Viewport {
                top: 6252.0 - 900.0,
                height: 900.0,
            },
            true,
            &mut frame,
        );
        assert!(
            (frame.drawn - frame.length).abs() < 1e-9,
            "complete at the bottom"
        );
        t.frame(
            Viewport {
                top: 0.0,
                height: 900.0,
            },
            true,
            &mut frame,
        );
        assert!(frame.drawn < frame.length * 0.05, "barely begun at the top");
    }

    #[test]
    fn at_rest_everything_is_complete_and_still() {
        let t = Thread::new(&layout(1440.0));
        let mut frame = Frame::default();
        t.frame(
            Viewport {
                top: 0.0,
                height: 900.0,
            },
            false,
            &mut frame,
        );
        assert_eq!(frame.drawn, frame.length);
        assert!(frame.tip.is_none());
        assert_eq!(frame.hero_shift, 0.0);
        let m = frame.meeting.map(|m| (m.clip_width, m.point_opacity));
        assert_eq!(m, Some((1312.0 + 20.0, 1.0)));
    }

    #[test]
    fn the_lines_reach_their_point_as_it_lights_wherever_it_is() {
        for at in [0.3, 0.5256, 0.55] {
            let mut page = layout(390.0);
            if let Some(m) = &mut page.meeting {
                m.at.0 = at;
                m.view_box_width = 390.0;
            }
            let t = Thread::new(&page);
            let mut frame = Frame::default();
            for top in (0..4000).step_by(10) {
                t.frame(
                    Viewport {
                        top: f64::from(top),
                        height: 844.0,
                    },
                    true,
                    &mut frame,
                );
                let Some(m) = frame.meeting else {
                    panic!("no meeting");
                };
                let reach = (m.clip_width - 20.0) / 390.0;
                if reach < at - 0.02 {
                    assert_eq!(m.point_opacity, 0.0, "{at}: lit before the lines arrive");
                }
                if reach > at + 0.03 {
                    assert_eq!(m.point_opacity, 1.0, "{at}: lines passed an unlit point");
                }
            }
        }
    }

    #[test]
    fn horizons_flatten_as_the_reader_arrives() {
        let t = Thread::new(&layout(1440.0));
        let mut frame = Frame::default();
        t.frame(
            Viewport {
                top: 0.0,
                height: 900.0,
            },
            true,
            &mut frame,
        );
        let ahead = frame.domes[2].sag;
        t.frame(
            Viewport {
                top: 4400.0,
                height: 900.0,
            },
            true,
            &mut frame,
        );
        let arrived = frame.domes[2].sag;
        assert!((ahead - 92.0).abs() < 1e-9 && (arrived - 18.0).abs() < 1e-9);
        assert_eq!(frame.horizons.len(), 4);
        assert!(frame.horizons[0][3].ends_with('Z'));
    }

    #[test]
    fn the_tip_takes_the_colour_of_the_ground_it_is_on() {
        let t = Thread::new(&layout(1440.0));
        let mut frame = Frame::default();
        t.frame(
            Viewport {
                top: 900.0,
                height: 900.0,
            },
            true,
            &mut frame,
        );
        let tip = frame.tip.map(|t| (t.y, t.ground));
        assert!(
            matches!(tip, Some((y, Ground::Day)) if y > 880.0 && y < 2100.0),
            "{tip:?}"
        );
        t.frame(
            Viewport {
                top: 3000.0,
                height: 900.0,
            },
            true,
            &mut frame,
        );
        assert!(matches!(
            frame.tip,
            Some(Tip {
                ground: Ground::Night,
                ..
            })
        ));
        assert!(frame.night.starts_with("M-50 -50H1490.0V6302.0H-50Z"));
        t.frame(
            Viewport {
                top: 4300.0,
                height: 900.0,
            },
            true,
            &mut frame,
        );
        let tip = frame.tip.map(|t| (t.y, t.ground));
        assert!(
            matches!(tip, Some((y, Ground::Twilight)) if y > 4500.0 && y < 5400.0),
            "{tip:?}"
        );
        assert!(!frame.day.is_empty() && !frame.twilight.is_empty());
    }

    #[test]
    fn square_routing_is_used_where_there_is_no_room_for_a_curve() {
        let segs = route(&[[100.0, 0.0], [500.0, 60.0]], 1000.0, true, 1440.0);
        assert!(matches!(segs[1], Segment::Quad(..)));
        let segs = route(&[[100.0, 0.0], [120.0, 600.0]], 1000.0, true, 1440.0);
        assert!(matches!(segs[0], Segment::Cubic(..)));
    }

    #[test]
    fn the_dome_is_lowest_at_its_edges() {
        let d = Dome::new(Rect::new(0.0, 0.0, 1440.0, 120.0), 60.0, Ground::Day);
        assert!((d.y_at(0.0) - 120.0).abs() < 1e-9);
        assert!((d.y_at(720.0) - 60.0).abs() < 1e-9);
    }
}
