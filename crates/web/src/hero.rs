//! The opening: the flow on its canvas, and the statement whose letters swell with it.
//!
//! The statement is real, kerned text that stays in place for assistive technology. A
//! second, hidden layer holds one element per letter; once the letters are measured from
//! the real text, that layer is shown over it and animated, and the real text is made
//! transparent. Without the runtime the plain statement simply stays visible.

use crate::dom::{Error, Result, find, find_all, set_style, window};
use crate::surface::Surface;
use engine::flow::{Flow, Orientation};
use engine::motion::Motion;
use engine::scene::Scene;
use engine::statement::{ENTRANCE_SECONDS, Glyph, Layout, LetterStyle, Rgb};
use std::fmt::Write;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlCanvasElement, HtmlElement, Node, Text};

/// `NodeFilter.SHOW_TEXT`.
const SHOW_TEXT: u32 = 4;

#[derive(Debug)]
pub struct Hero {
    surface: Surface,
    flow: Flow,
    scene: Scene,
    heading: HtmlElement,
    /// The real statement, and the layer of animated letters over it.
    text: HtmlElement,
    letters_layer: HtmlElement,
    letters: Vec<HtmlElement>,
    layout: Option<Layout>,
    styles: Vec<LetterStyle>,
    ink: Option<Rgb>,
    glow: Option<Rgb>,
    /// When the letters began to rise (ms on the page clock), until they have arrived.
    entrance_start: Option<f64>,
    /// Motion has run at least once, so the animated letters stay in charge.
    ran: bool,
    pub in_view: bool,
    needs_draw: bool,
    buffer: String,
}

impl Hero {
    pub fn new(root: &Element, motion: Motion, now: f64) -> Result<Self> {
        let canvas: HtmlCanvasElement = find(root, "[data-hero-canvas]")?;
        let heading: HtmlElement = find(root, "[data-statement]")?;
        let text: HtmlElement = find(&heading, "[data-statement-text]")?;
        let letters_layer: HtmlElement = find(&heading, "[data-statement-letters]")?;
        let letters = find_all::<HtmlElement>(&letters_layer, "span")?;
        let surface = Surface::new(canvas)?;
        let flow = Flow::new(Orientation::for_width(surface.css_width()));
        let style = window()?
            .get_computed_style(&heading)?
            .ok_or(Error::Missing("computed style"))?;
        let colour = |name: &str| {
            style
                .get_property_value(name)
                .ok()
                .and_then(|v| Rgb::parse_hex(&v))
        };
        let mut hero = Self {
            surface,
            flow,
            scene: Scene::default(),
            ink: colour("--ink"),
            glow: colour("--glow"),
            heading,
            text,
            letters_layer,
            letters,
            layout: None,
            styles: Vec::new(),
            entrance_start: motion.enabled().then_some(now),
            ran: false,
            in_view: false,
            needs_draw: true,
            buffer: String::new(),
        };
        hero.measure();
        Ok(hero)
    }

    pub const fn canvas(&self) -> &HtmlCanvasElement {
        self.surface.canvas()
    }

    /// Fits the canvas and lays the statement out again after a size change.
    pub fn resize(&mut self) -> Result<()> {
        self.surface.fit()?;
        self.flow
            .set_orientation(Orientation::for_width(self.surface.css_width()));
        self.measure();
        self.needs_draw = true;
        Ok(())
    }

    /// Lays the statement out again, for example once its fonts have loaded.
    pub fn remeasure(&mut self) {
        self.measure();
        self.needs_draw = true;
    }

    /// Motion was switched on or off.
    pub fn motion_changed(&mut self, motion: Motion) {
        if motion.enabled() {
            self.ran = true;
        }
        self.needs_draw = true;
    }

    const fn wants_frames(&self, motion: Motion, page_visible: bool) -> bool {
        self.in_view && page_visible && motion.enabled()
    }

    /// Advances and draws one frame if needed. Returns whether it wants another.
    pub fn frame(&mut self, now: f64, dt: f64, motion: Motion, page_visible: bool) -> bool {
        let wants = self.wants_frames(motion, page_visible);
        if wants {
            self.flow.step(dt);
            self.ran = true;
        }
        if wants || self.needs_draw {
            self.needs_draw = false;
            self.flow.draw(&mut self.scene);
            self.surface.render(&self.scene);
            self.draw_letters(now, motion);
        }
        wants
    }

    /// Measures every letter of the real text and places the animated letters on them.
    fn measure(&mut self) {
        match self.measure_glyphs() {
            Ok(Some(layout)) => self.layout = Some(layout),
            Ok(None) => self.layout = None,
            Err(e) => {
                crate::dom::report("statement", &e);
                self.layout = None;
            }
        }
        self.update_layers(false);
    }

    fn measure_glyphs(&mut self) -> Result<Option<Layout>> {
        let document = crate::dom::document()?;
        let origin = self.heading.get_bounding_client_rect();
        let range = document.create_range()?;
        let walker = document.create_tree_walker_with_what_to_show(&self.text, SHOW_TEXT)?;
        let mut glyphs = Vec::with_capacity(self.letters.len());
        let mut word = 0;
        let mut after_space = false;
        while let Some(node) = walker.next_node()? {
            let Some(text) = node.dyn_ref::<Text>() else {
                continue;
            };
            let value = text.data();
            let mut offset: u32 = 0;
            for ch in value.chars() {
                // A char is at most two UTF-16 units.
                #[expect(clippy::cast_possible_truncation)]
                let len = ch.len_utf16() as u32;
                if ch.is_whitespace() {
                    after_space = true;
                } else {
                    if after_space && !glyphs.is_empty() {
                        word += 1;
                    }
                    after_space = false;
                    range.set_start(text.unchecked_ref::<Node>(), offset)?;
                    range.set_end(text.unchecked_ref::<Node>(), offset + len)?;
                    let r = range.get_bounding_client_rect();
                    glyphs.push(Glyph {
                        x: r.left() - origin.left(),
                        y: r.top() - origin.top(),
                        width: r.width(),
                        height: r.height(),
                        word,
                    });
                }
                offset += len;
            }
            // A line break between text nodes separates words too.
            after_space = true;
        }
        if glyphs.is_empty() || glyphs.len() != self.letters.len() {
            return Ok(None);
        }
        for (g, el) in glyphs.iter().zip(&self.letters) {
            self.buffer.clear();
            let _ = write!(self.buffer, "{:.2}px", g.x + g.width / 2.0);
            set_style(el, "left", &self.buffer);
            self.buffer.clear();
            let _ = write!(self.buffer, "{:.2}px", g.y);
            set_style(el, "top", &self.buffer);
            self.buffer.clear();
            let _ = write!(self.buffer, "{:.2}px", g.height);
            set_style(el, "line-height", &self.buffer);
        }

        // Centre the statement in the quiet space the flow leaves for it.
        let block = self.text.get_bounding_client_rect();
        let config = self.flow.config();
        let scale = self.surface.css_width() / config.design_width;
        let (cx, cy) = match self.flow.orientation() {
            Orientation::Wide => (config.cx * scale, config.cy * scale),
            Orientation::Tall => (config.cy * scale, config.cx * scale),
        };
        self.buffer.clear();
        let _ = write!(self.buffer, "{:.1}px", cx - block.width() / 2.0);
        set_style(&self.heading, "left", &self.buffer);
        self.buffer.clear();
        let _ = write!(self.buffer, "{:.1}px", cy - block.height() / 2.0);
        set_style(&self.heading, "top", &self.buffer);

        Ok(Some(Layout::new(
            glyphs,
            block.width(),
            self.flow.orientation(),
        )))
    }

    /// Shows the animated letters once they are measured and motion has been allowed;
    /// otherwise the plain statement. Returns whether the animated letters are shown.
    fn update_layers(&self, motion_enabled: bool) -> bool {
        let show = self.layout.is_some() && (motion_enabled || self.ran);
        set_style(
            &self.letters_layer,
            "visibility",
            if show { "visible" } else { "hidden" },
        );
        if show {
            set_style(&self.text, "color", "transparent");
        } else {
            let _ = self.text.style().remove_property("color");
        }
        show
    }

    fn draw_letters(&mut self, now: f64, motion: Motion) {
        if !self.update_layers(motion.enabled()) {
            return;
        }
        let Some(layout) = &self.layout else {
            return;
        };
        let since_entry = self.entrance_start.map(|t0| (now - t0) / 1000.0);
        // The entrance runs on the page clock from load, whether or not frames are drawn
        // yet; pausing motion settles it.
        if !motion.enabled() || since_entry.is_some_and(|t| t > ENTRANCE_SECONDS) {
            self.entrance_start = None;
        }
        layout.styles(
            self.flow.time(),
            self.flow.config().interval,
            self.entrance_start.and(since_entry),
            &mut self.styles,
        );
        let b = &mut self.buffer;
        for (el, s) in self.letters.iter().zip(&self.styles) {
            match s.opacity {
                Some(o) => {
                    b.clear();
                    let _ = write!(b, "{o:.3}");
                    set_style(el, "opacity", b);
                }
                None => {
                    let _ = el.style().remove_property("opacity");
                }
            }
            b.clear();
            let _ = write!(
                b,
                "translate(-50%, 0) translate({:.4}em, {:.4}em) rotate({:.3}deg)",
                s.dx, s.dy, s.rotate_deg
            );
            set_style(el, "transform", b);
            b.clear();
            let _ = write!(b, "'wght' {:.1}, 'opsz' {:.1}", s.weight, s.optical_size);
            set_style(el, "font-variation-settings", b);
            if let (Some(ink), Some(glow)) = (self.ink, self.glow) {
                let Rgb(r, g, bl) = ink.mix(glow, s.warmth);
                b.clear();
                let _ = write!(b, "rgb({r},{g},{bl})");
                set_style(el, "color", b);
            }
        }
    }
}
