//! Applies the scroll choreography computed by [`engine::thread`] to the page: the thread
//! and its tip, the horizons between grounds, the four lines meeting at their point, and
//! the opening receding behind the day.

use crate::dom::{
    Error, Result, find, find_all, is_rendered, number_attribute, rect_in, set_attribute,
    set_style, window,
};
use engine::thread::{Block, Columns, Frame, Ground, Meeting, PageLayout, Thread, Viewport};
use std::fmt::Write;
use web_sys::{Element, HtmlElement};

#[derive(Debug)]
struct Horizon {
    element: Element,
    ground: Ground,
    edges: Vec<Element>,
    dome: Option<Element>,
}

#[derive(Debug)]
struct MeetingFigure {
    element: Element,
    clip: Option<Element>,
    point: Option<Element>,
}

#[derive(Debug)]
pub struct Choreography {
    root: Element,
    /// The opening's inner layer, which recedes.
    opening: Option<HtmlElement>,
    paths: Vec<Element>,
    /// Clip regions for the night, day and twilight grounds.
    clips: [Option<Element>; 3],
    tip: Option<Element>,
    horizons: Vec<Horizon>,
    meetings: Vec<MeetingFigure>,
    /// The meeting figure in use at this width.
    meeting: Option<usize>,
    thread: Option<Thread>,
    frame: Frame,
    /// The page root's top on the document.
    root_top: f64,
    /// Whether the last frame applied was live, to write at-rest values only once.
    applied_live: Option<bool>,
    buffer: String,
}

fn ground(name: &str) -> Option<Ground> {
    match name {
        "day" => Some(Ground::Day),
        "night" => Some(Ground::Night),
        "twilight" => Some(Ground::Twilight),
        _ => None,
    }
}

impl Choreography {
    pub fn new(root: &Element) -> Result<Self> {
        let thread_svg: Element = find(root, "[data-thread]")?;
        let clip = |name: &'static str| -> Option<Element> {
            thread_svg
                .query_selector(&format!("[data-clip=\"{name}\"]"))
                .ok()
                .flatten()
        };
        let horizons = find_all::<Element>(root, "[data-horizon]")?
            .into_iter()
            .filter_map(|element| {
                let g = ground(&element.get_attribute("data-horizon")?)?;
                Some(Horizon {
                    edges: find_all::<Element>(&element, "[data-edge]").unwrap_or_default(),
                    dome: element.query_selector("[data-dome]").ok().flatten(),
                    ground: g,
                    element,
                })
            })
            .collect();
        let meetings = find_all::<Element>(root, "[data-meeting]")?
            .into_iter()
            .map(|element| MeetingFigure {
                clip: element.query_selector("[data-meeting-clip]").ok().flatten(),
                point: element
                    .query_selector("[data-meeting-point]")
                    .ok()
                    .flatten(),
                element,
            })
            .collect();
        Ok(Self {
            opening: find(root, "[data-opening]").ok(),
            paths: find_all(&thread_svg, "[data-thread-path]")?,
            clips: [clip("night"), clip("day"), clip("twilight")],
            tip: thread_svg.query_selector("[data-tip]").ok().flatten(),
            root: root.clone(),
            horizons,
            meetings,
            meeting: None,
            thread: None,
            frame: Frame::default(),
            root_top: 0.0,
            applied_live: None,
            buffer: String::new(),
        })
    }

    fn marked(&self, name: &str) -> Option<Element> {
        self.root
            .query_selector(&format!("[data-t=\"{name}\"]"))
            .ok()
            .flatten()
            .filter(is_rendered)
    }

    fn rect(&self, name: &str) -> Option<engine::thread::Rect> {
        self.marked(name).map(|e| rect_in(&e, &self.root))
    }

    fn columns(&self, left: Option<Element>, right: Option<Element>) -> Option<Columns> {
        Some(Columns {
            left: rect_in(&left?, &self.root),
            right: rect_in(&right?, &self.root),
        })
    }

    fn block(&self, element: &Element, columns: Option<Columns>) -> Block {
        Block {
            rect: rect_in(element, &self.root),
            columns,
        }
    }

    /// Reads the layout and routes the thread through it. Call after any layout change.
    pub fn layout(&mut self, scroll_y: f64) -> Result<()> {
        let root_rect = self.root.get_bounding_client_rect();
        self.root_top = root_rect.top() + scroll_y;
        let hero = self.rect("hero").ok_or(Error::Missing("opening section"))?;
        let foot = self.rect("foot").ok_or(Error::Missing("page foot"))?;

        let content_left = match self.root.query_selector(".wrap")? {
            Some(wrap) => {
                let pad = window()?
                    .get_computed_style(&wrap)?
                    .and_then(|s| s.get_property_value("padding-left").ok())
                    .and_then(|v| v.trim_end_matches("px").parse::<f64>().ok())
                    .unwrap_or(0.0);
                rect_in(&wrap, &self.root).x + pad
            }
            None => 0.0,
        };

        let who = self.marked("who-grid").map(|grid| {
            let cols = self.columns(self.marked("who-l"), self.marked("who-r"));
            self.block(&grid, cols)
        });
        self.meeting = self.meetings.iter().position(|m| is_rendered(&m.element));
        let figure_bottom = self.rect("who-f").map(|r| r.bottom());
        let meeting = self.meeting.and_then(|i| {
            let el = &self.meetings[i].element;
            let rect = rect_in(el, &self.root);
            Some(Meeting {
                rect,
                at: (
                    number_attribute(el, "data-px")?,
                    number_attribute(el, "data-py")?,
                ),
                view_box_width: number_attribute(el, "data-vbw")?,
                figure_bottom: figure_bottom.unwrap_or(rect.bottom()),
            })
        });
        let rows = find_all::<Element>(&self.root, "[data-t=\"row\"]")?
            .iter()
            .filter(|row| is_rendered(row))
            .map(|row| {
                let kids = row.children();
                let cols = self.columns(kids.item(0), kids.item(1));
                self.block(row, cols)
            })
            .collect();
        let philosophy = self.marked("phil").map(|phil| {
            let cols = self.columns(self.marked("phil-l"), self.marked("phil-f"));
            self.block(&phil, cols)
        });
        let horizons = self
            .horizons
            .iter()
            .map(|h| (rect_in(&h.element, &self.root), h.ground))
            .collect();

        let page = PageLayout {
            width: root_rect.width(),
            height: root_rect.height(),
            content_left,
            hero,
            who,
            meeting,
            intro: self.rect("intro"),
            rows,
            philosophy,
            close: self.rect("close"),
            foot,
            horizons,
        };
        let thread = Thread::new(&page);
        self.buffer.clear();
        let length = thread.length();
        let _ = write!(self.buffer, "{length:.1}");
        for p in &self.paths {
            set_attribute(p, "d", thread.path());
            // Measure dashes in the engine's units, whatever the browser's own estimate.
            set_attribute(p, "pathLength", &self.buffer);
        }
        self.buffer.clear();
        let _ = write!(self.buffer, "{:.1} {:.1}", length, length + 10.0);
        for p in &self.paths {
            set_attribute(p, "stroke-dasharray", &self.buffer);
        }
        self.thread = Some(thread);
        self.applied_live = None;
        Ok(())
    }

    /// Applies the choreography for the current scroll position.
    pub fn update(&mut self, scroll_y: f64, viewport_height: f64, live: bool) {
        let Some(thread) = &self.thread else {
            return;
        };
        if !live && self.applied_live == Some(false) {
            return; // At rest nothing changes.
        }
        self.applied_live = Some(live);
        let view = Viewport {
            top: scroll_y - self.root_top,
            height: viewport_height,
        };
        thread.frame(view, live, &mut self.frame);
        let f = &self.frame;
        let b = &mut self.buffer;

        b.clear();
        let _ = write!(b, "{:.1}", f.length - f.drawn);
        for p in &self.paths {
            set_attribute(p, "stroke-dashoffset", b);
        }
        for (h, paths) in self.horizons.iter().zip(&f.horizons) {
            for (edge, d) in h.edges.iter().zip(paths) {
                set_attribute(edge, "d", d);
            }
            if let Some(dome) = &h.dome {
                set_attribute(dome, "d", &paths[3]);
            }
        }
        for (clip, d) in self.clips.iter().zip([&f.night, &f.day, &f.twilight]) {
            if let Some(clip) = clip {
                set_attribute(clip, "d", if d.is_empty() { "M0 0Z" } else { d });
            }
        }
        if let Some(tip) = &self.tip {
            let (x, y, ground) = f.tip.map_or((-40.0, -40.0, Ground::Night), |t| {
                (t.x - 3.5, t.y - 3.5, t.ground)
            });
            b.clear();
            let _ = write!(b, "{x:.1}");
            set_attribute(tip, "x", b);
            b.clear();
            let _ = write!(b, "{y:.1}");
            set_attribute(tip, "y", b);
            let ground = match ground {
                Ground::Day => "day",
                Ground::Night => "night",
                Ground::Twilight => "twilight",
            };
            set_attribute(tip, "data-ground", ground);
        }
        if let Some(opening) = &self.opening {
            if f.hero_shift > 0.0 {
                b.clear();
                let _ = write!(b, "translate3d(0, {:.1}px, 0)", f.hero_shift);
                set_style(opening, "transform", b);
            } else {
                let _ = opening.style().remove_property("transform");
            }
        }
        if let (Some(i), Some(m)) = (self.meeting, f.meeting) {
            let figure = &self.meetings[i];
            if let Some(clip) = &figure.clip {
                b.clear();
                let _ = write!(b, "{:.1}", m.clip_width);
                set_attribute(clip, "width", b);
            }
            if let Some(point) = &figure.point {
                b.clear();
                let _ = write!(b, "{:.2}", m.point_opacity);
                set_attribute(point, "opacity", b);
            }
        }
    }
}
