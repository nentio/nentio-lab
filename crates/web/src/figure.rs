//! An illustration of an area of work on its canvas, with its controls.
//!
//! While motion is allowed and the page can scroll, it follows the scroll: a function of
//! position, fully reversible. Its own control takes over from the scroll. At rest it
//! shows its finished result.

use crate::dom::{Result, find, find_all, set_attribute};
use crate::surface::Surface;
use engine::illustration::{Action, Illustration};
use engine::math::clamp01;
use engine::motion::Motion;
use engine::scene::Scene;
use web_sys::{Element, HtmlCanvasElement, HtmlElement};

/// A control button and the action it performs.
pub type Control = (HtmlElement, Action);

/// The scroll position, as the figures need it.
#[derive(Clone, Copy, Debug)]
pub struct Scroll {
    /// Distance scrolled from the top of the document.
    pub y: f64,
    pub viewport_height: f64,
    pub can_scroll: bool,
}

#[derive(Debug)]
pub struct Figure {
    surface: Surface,
    illustration: Illustration,
    scene: Scene,
    /// Controls with an on and an off state, and their labels.
    toggles: Vec<Control>,
    /// The canvas's top on the document, and its height, from the last layout.
    top: f64,
    height: f64,
    pub in_view: bool,
    /// A control took over from the scroll.
    taken: bool,
    /// The scroll is driving the illustration.
    scrubbed: bool,
    progress: Option<f64>,
    needs_draw: bool,
    /// Elements that only work with the runtime, such as the controls.
    runtime_only: Vec<HtmlElement>,
}

impl Figure {
    /// Builds the figure inside `container`; returns it with its controls and actions.
    pub fn new(container: &Element) -> Result<Option<(Self, Vec<Control>)>> {
        let Some(illustration) = container
            .get_attribute("data-illustration")
            .and_then(|name| Illustration::parse(&name))
        else {
            return Ok(None);
        };
        let canvas: HtmlCanvasElement = find(container, "canvas")?;
        let controls: Vec<Control> = find_all::<HtmlElement>(container, "[data-action]")?
            .into_iter()
            .filter_map(|b| {
                let action = Action::parse(&b.get_attribute("data-action")?)?;
                Some((b, action))
            })
            .collect();
        let toggles = controls
            .iter()
            .filter(|(b, _)| b.has_attribute("data-on"))
            .cloned()
            .collect();
        let figure = Self {
            surface: Surface::new(canvas)?,
            illustration,
            scene: Scene::default(),
            toggles,
            top: 0.0,
            height: 0.0,
            in_view: false,
            taken: false,
            scrubbed: false,
            progress: None,
            needs_draw: true,
            runtime_only: find_all(container, "[data-runtime-only]")?,
        };
        Ok(Some((figure, controls)))
    }

    pub const fn canvas(&self) -> &HtmlCanvasElement {
        self.surface.canvas()
    }

    /// Records where the canvas is, for scroll progress, given the current scroll.
    pub fn measure(&mut self, scroll_y: f64) {
        let r = self.surface.canvas().get_bounding_client_rect();
        self.top = r.top() + scroll_y;
        self.height = r.height();
    }

    pub fn resize(&mut self) -> Result<()> {
        self.surface.fit()?;
        self.needs_draw = true;
        Ok(())
    }

    /// Follows the scroll, or leaves it.
    pub fn scroll(&mut self, scroll: Scroll, motion: Motion) {
        let scrubbing = !self.taken && motion.enabled() && scroll.can_scroll;
        if !scrubbing {
            if !self.taken && (self.scrubbed || self.progress.is_none()) {
                self.scrubbed = false;
                self.progress = Some(1.0);
                self.illustration.complete();
                self.needs_draw = true;
            }
            return;
        }
        // From entering the view to well inside it.
        let vh = scroll.viewport_height;
        let top = self.top - scroll.y;
        let p = clamp01((vh * 0.95 - top) / (vh * 0.5 + self.height * 0.5));
        if self.progress != Some(p) || !self.scrubbed {
            self.progress = Some(p);
            self.scrubbed = true;
            self.illustration.scrub(p);
            self.needs_draw = true;
        }
    }

    /// Draws again, for example once the fonts its labels use have loaded.
    pub const fn redraw(&mut self) {
        self.needs_draw = true;
    }

    /// Motion was paused: stop and show the finished result.
    pub fn rest(&mut self) {
        self.illustration.rest();
        self.scrubbed = false;
        self.update_toggles();
        self.needs_draw = true;
    }

    /// Shows the controls, which are hidden until the runtime is running.
    pub fn reveal_controls(&self) {
        for element in &self.runtime_only {
            element.set_hidden(false);
        }
    }

    /// A control was pressed.
    pub fn act(&mut self, action: Action, motion: Motion) {
        // A control takes over from the scroll for good, from the complete picture.
        if !self.taken {
            self.taken = true;
            self.illustration.complete();
            self.needs_draw = true;
        }
        self.scrubbed = false;
        // With motion paused or reduced, a control shows its result at once.
        if self.illustration.act(action, motion.enabled()) {
            self.update_toggles();
            self.needs_draw = true;
        }
    }

    fn update_toggles(&self) {
        for (button, action) in &self.toggles {
            let on = self.illustration.is_on(*action);
            let label = if on { "data-on" } else { "data-off" };
            if let Some(text) = button.get_attribute(label) {
                button.set_text_content(Some(&text));
            }
            if button.has_attribute("aria-pressed") {
                set_attribute(button, "aria-pressed", if on { "true" } else { "false" });
            }
        }
    }

    /// Advances and draws one frame if needed. Returns whether it wants another.
    pub fn frame(&mut self, dt: f64, motion: Motion, page_visible: bool) -> bool {
        // Pausing motion stops everything; an illustration resumes when motion returns.
        let running =
            self.in_view && page_visible && motion.enabled() && self.illustration.is_running();
        if running {
            self.illustration.step(dt);
            if !self.illustration.is_running() {
                self.update_toggles();
            }
        }
        if running || self.needs_draw {
            self.needs_draw = false;
            self.illustration.draw(&mut self.scene);
            self.surface.render(&self.scene);
        }
        running && self.illustration.is_running()
    }
}

#[derive(Debug)]
pub struct Philosophy {
    surface: Surface,
    curve: engine::invariant::Invariant,
    scene: Scene,
    readout: Option<HtmlElement>,
    last_readout: f64,
    pub in_view: bool,
    needs_draw: bool,
    buffer: String,
}

/// How often the latitude readout changes, in milliseconds: readable, not flickering.
const READOUT_INTERVAL_MS: f64 = 250.0;

impl Philosophy {
    pub fn new(container: &Element) -> Result<Self> {
        Ok(Self {
            surface: Surface::new(find(container, "canvas")?)?,
            curve: engine::invariant::Invariant::new(),
            scene: Scene::default(),
            readout: find(container, "[data-latitude]").ok(),
            last_readout: f64::NEG_INFINITY,
            in_view: false,
            needs_draw: true,
            buffer: String::new(),
        })
    }

    pub const fn canvas(&self) -> &HtmlCanvasElement {
        self.surface.canvas()
    }

    pub fn resize(&mut self) -> Result<()> {
        self.surface.fit()?;
        self.needs_draw = true;
        Ok(())
    }

    pub fn frame(&mut self, now: f64, dt: f64, motion: Motion, page_visible: bool) -> bool {
        let wants = self.in_view && page_visible && motion.enabled();
        if wants {
            self.curve.step(dt);
        }
        if wants || self.needs_draw {
            self.needs_draw = false;
            self.curve.draw(&mut self.scene);
            self.surface.render(&self.scene);
            if let Some(readout) = &self.readout
                && now - self.last_readout >= READOUT_INTERVAL_MS
            {
                use std::fmt::Write;
                self.last_readout = now;
                self.buffer.clear();
                let _ = write!(self.buffer, "{:.2}", self.curve.latitude());
                if readout.text_content().as_deref() != Some(self.buffer.as_str()) {
                    readout.set_text_content(Some(&self.buffer));
                }
            }
        }
        wants
    }
}
