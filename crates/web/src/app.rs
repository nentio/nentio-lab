//! The runtime: owns every component, listens to the browser, and drives one animation
//! loop in step with the browser's rendering.
//!
//! Events only record what changed and ask for a frame; all reading of layout and all
//! drawing happens in the frame callback, reads first, then writes. The loop runs only
//! while something is moving and stops by itself when everything is at rest.

use crate::choreography::Choreography;
use crate::dom::{self, Error, Result, find_all, report};
use crate::events::{Listener, Resizes, Visibility};
use crate::figure::{Figure, Philosophy, Scroll};
use crate::hero::Hero;
use engine::illustration::Action;
use engine::motion::Motion;
use std::cell::RefCell;
use std::rc::{Rc, Weak};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Document, Element, HtmlElement, MediaQueryList, Window};

const REDUCED_MOTION: &str = "(prefers-reduced-motion: reduce)";
/// The longest step the clocks take, so a stalled tab does not jump on return.
const MAX_STEP_SECONDS: f64 = 0.1;

#[derive(Debug)]
struct App {
    window: Window,
    document: Document,
    motion: Motion,
    page_visible: bool,
    hero: Option<Hero>,
    figures: Vec<Figure>,
    philosophy: Option<Philosophy>,
    choreography: Option<Choreography>,
    motion_controls: Vec<HtmlElement>,
    /// The frame callback, and whether a frame has been requested.
    on_frame: Option<js_sys::Function>,
    frame_requested: bool,
    last_frame: Option<f64>,
    /// What changed since the last frame.
    resized: bool,
    layout_changed: bool,
    scrolled: bool,
}

/// Everything that must live as long as the page: the app and its registrations.
#[derive(Debug)]
struct Runtime {
    _app: Rc<RefCell<App>>,
    _frame: Closure<dyn FnMut(f64)>,
    _fonts: Option<Closure<dyn FnMut(JsValue)>>,
    _listeners: Vec<Listener>,
    _resizes: Resizes,
    _visibility: Vec<Visibility>,
}

thread_local! {
    static RUNTIME: RefCell<Option<Runtime>> = const { RefCell::new(None) };
}

/// Runs `f` on the app if it is still alive and not already in use.
fn with_app(app: &Weak<RefCell<App>>, f: impl FnOnce(&mut App)) {
    if let Some(app) = app.upgrade()
        && let Ok(mut app) = app.try_borrow_mut()
    {
        f(&mut app);
    }
}

/// Mounts one optional component, reporting rather than failing if it cannot start.
fn optional<T>(what: &str, result: Result<T>) -> Option<T> {
    result.map_err(|e| report(what, &e)).ok()
}

pub fn start() -> Result<()> {
    let window = dom::window()?;
    let document = dom::document()?;
    let root: Element = document
        .query_selector("[data-page]")?
        .ok_or(Error::Missing("page root"))?;
    let reduced_query: Option<MediaQueryList> = window.match_media(REDUCED_MOTION)?;
    let motion = Motion {
        reduced: reduced_query.as_ref().is_some_and(MediaQueryList::matches),
        ..Motion::default()
    };
    let now = window.performance().map_or(0.0, |p| p.now());

    let hero = optional("opening", Hero::new(&root, motion, now));
    let mut figures = Vec::new();
    let mut controls = Vec::new();
    for container in find_all::<Element>(&root, "[data-illustration]")? {
        if let Some(Some((figure, figure_controls))) =
            optional("illustration", Figure::new(&container))
        {
            controls.push((figures.len(), figure_controls));
            figures.push(figure);
        }
    }
    let philosophy = match root.query_selector("[data-invariant]")? {
        Some(container) => optional("philosophy", Philosophy::new(&container)),
        None => None,
    };
    let choreography = optional("scroll choreography", Choreography::new(&root));
    let motion_controls = find_all::<HtmlElement>(&root, "[data-motion-toggle]")?;

    let app = Rc::new(RefCell::new(App {
        window: window.clone(),
        document: document.clone(),
        motion,
        page_visible: !document.hidden(),
        hero,
        figures,
        philosophy,
        choreography,
        motion_controls,
        on_frame: None,
        frame_requested: false,
        last_frame: None,
        resized: false,
        layout_changed: true,
        scrolled: true,
    }));
    let weak = Rc::downgrade(&app);

    let frame = {
        let weak = weak.clone();
        Closure::<dyn FnMut(f64)>::new(move |now: f64| with_app(&weak, |app| app.frame(now)))
    };
    let mut listeners = Vec::new();
    let mut visibility = Vec::new();
    let observed: Vec<Element>;
    {
        let mut a = app.try_borrow_mut().map_err(|_| Error::Missing("app"))?;
        a.on_frame = Some(frame.as_ref().unchecked_ref::<js_sys::Function>().clone());

        let w = weak.clone();
        listeners.push(Listener::new(&window, "scroll", move |_| {
            with_app(&w, |app| {
                app.scrolled = true;
                app.request_frame();
            });
        })?);
        let w = weak.clone();
        listeners.push(Listener::new(&window, "resize", move |_| {
            with_app(&w, |app| {
                app.resized = true;
                app.request_frame();
            });
        })?);
        let w = weak.clone();
        listeners.push(Listener::new(&document, "visibilitychange", move |_| {
            with_app(&w, |app| {
                app.page_visible = !app.document.hidden();
                app.request_frame();
            });
        })?);
        if let Some(query) = &reduced_query {
            let w = weak.clone();
            let q = query.clone();
            listeners.push(Listener::new(query, "change", move |_| {
                with_app(&w, |app| {
                    app.set_motion(Motion {
                        reduced: q.matches(),
                        ..app.motion
                    })
                });
            })?);
        }
        for button in &a.motion_controls {
            let w = weak.clone();
            listeners.push(Listener::new(button, "click", move |_| {
                with_app(&w, |app| app.set_motion(app.motion.toggled()));
            })?);
        }
        for (index, figure_controls) in controls {
            for (button, action) in figure_controls {
                let w = weak.clone();
                listeners.push(Listener::new(&button, "click", move |_| {
                    with_app(&w, |app| app.act(index, action));
                })?);
            }
        }

        if let Some(hero) = &a.hero {
            let w = weak.clone();
            visibility.push(Visibility::new(hero.canvas(), move |seen| {
                with_app(&w, |app| {
                    if let Some(h) = &mut app.hero {
                        h.in_view = seen;
                    }
                    app.request_frame();
                });
            })?);
        }
        for (index, figure) in a.figures.iter().enumerate() {
            let w = weak.clone();
            visibility.push(Visibility::new(figure.canvas(), move |seen| {
                with_app(&w, |app| {
                    if let Some(f) = app.figures.get_mut(index) {
                        f.in_view = seen;
                    }
                    app.request_frame();
                });
            })?);
        }
        if let Some(p) = &a.philosophy {
            let w = weak.clone();
            visibility.push(Visibility::new(p.canvas(), move |seen| {
                with_app(&w, |app| {
                    if let Some(p) = &mut app.philosophy {
                        p.in_view = seen;
                    }
                    app.request_frame();
                });
            })?);
        }

        let mut elements: Vec<Element> = vec![root.clone()];
        elements.extend(a.hero.iter().map(|h| h.canvas().clone().into()));
        elements.extend(a.figures.iter().map(|f| f.canvas().clone().into()));
        elements.extend(a.philosophy.iter().map(|p| p.canvas().clone().into()));
        observed = elements;
    }

    let w = weak.clone();
    let observed_refs: Vec<&Element> = observed.iter().collect();
    let resizes = Resizes::new(&observed_refs, move || {
        with_app(&w, |app| {
            app.resized = true;
            app.request_frame();
        });
    })?;

    // Once the fonts are in, the statement and the page settle into their final layout.
    let fonts = document.fonts().ready().ok().map(|ready| {
        let w = weak.clone();
        let loaded = Closure::<dyn FnMut(JsValue)>::new(move |_| {
            with_app(&w, |app| {
                if let Some(h) = &mut app.hero {
                    h.remeasure();
                }
                // Labels drawn on canvases in a fallback font are drawn again.
                for f in &mut app.figures {
                    f.redraw();
                }
                app.layout_changed = true;
                app.request_frame();
            });
        });
        let _ = ready.then(&loaded);
        loaded
    });

    let live = Rc::clone(&app);
    RUNTIME.with(|r| {
        *r.borrow_mut() = Some(Runtime {
            _app: app,
            _frame: frame,
            _fonts: fonts,
            _listeners: listeners,
            _resizes: resizes,
            _visibility: visibility,
        });
    });
    // Only now is everything registered, so only now do the controls work.
    live.try_borrow_mut()
        .map_err(|_| Error::Missing("app"))?
        .go_live();
    Ok(())
}

impl App {
    fn request_frame(&mut self) {
        if self.frame_requested {
            return;
        }
        if let Some(callback) = &self.on_frame
            && self.window.request_animation_frame(callback).is_ok()
        {
            self.frame_requested = true;
        }
    }

    fn scroll(&self) -> Scroll {
        let viewport_height = self
            .window
            .inner_height()
            .ok()
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);
        let can_scroll = self
            .document
            .document_element()
            .is_some_and(|e| f64::from(e.scroll_height()) > viewport_height + 4.0);
        Scroll {
            y: self.window.scroll_y().unwrap_or(0.0),
            viewport_height,
            can_scroll,
        }
    }

    fn frame(&mut self, now: f64) {
        self.frame_requested = false;
        let dt = self.last_frame.map_or(0.0, |last| {
            ((now - last) / 1000.0).clamp(0.0, MAX_STEP_SECONDS)
        });
        self.last_frame = Some(now);

        if std::mem::take(&mut self.resized) {
            if let Some(h) = &mut self.hero
                && let Err(e) = h.resize()
            {
                report("opening", &e);
            }
            for f in &mut self.figures {
                if let Err(e) = f.resize() {
                    report("illustration", &e);
                }
            }
            if let Some(p) = &mut self.philosophy
                && let Err(e) = p.resize()
            {
                report("philosophy", &e);
            }
            self.layout_changed = true;
        }
        let scroll = self.scroll();
        if std::mem::take(&mut self.layout_changed) {
            if let Some(c) = &mut self.choreography
                && let Err(e) = c.layout(scroll.y)
            {
                report("scroll choreography", &e);
                self.choreography = None;
            }
            for f in &mut self.figures {
                f.measure(scroll.y);
            }
            self.scrolled = true;
        }
        if std::mem::take(&mut self.scrolled) {
            let live = scroll.can_scroll && self.motion.enabled();
            if let Some(c) = &mut self.choreography {
                c.update(scroll.y, scroll.viewport_height, live);
            }
            for f in &mut self.figures {
                f.scroll(scroll, self.motion);
            }
        }

        let (motion, visible) = (self.motion, self.page_visible);
        let mut more = false;
        if let Some(h) = &mut self.hero {
            more |= h.frame(now, dt, motion, visible);
        }
        for f in &mut self.figures {
            more |= f.frame(dt, motion, visible);
        }
        if let Some(p) = &mut self.philosophy {
            more |= p.frame(now, dt, motion, visible);
        }
        if more {
            self.request_frame();
        } else {
            self.last_frame = None;
        }
    }

    fn set_motion(&mut self, motion: Motion) {
        let was = self.motion.enabled();
        self.motion = motion;
        if motion.enabled() != was {
            if let Some(h) = &mut self.hero {
                h.motion_changed(motion);
            }
            if !motion.enabled() {
                for f in &mut self.figures {
                    f.rest();
                }
            }
        }
        self.update_motion_controls();
        self.scrolled = true;
        self.request_frame();
    }

    fn act(&mut self, index: usize, action: Action) {
        if let Some(f) = self.figures.get_mut(index) {
            f.act(action, self.motion);
            self.request_frame();
        }
    }

    /// Shows the controls of every part that started, and draws the first frame.
    fn go_live(&mut self) {
        for f in &self.figures {
            f.reveal_controls();
        }
        // Pausing motion only means something if a moving part started.
        if self.hero.is_some() || self.philosophy.is_some() || !self.figures.is_empty() {
            for button in &self.motion_controls {
                button.set_hidden(false);
            }
        }
        self.update_motion_controls();
        self.request_frame();
    }

    fn update_motion_controls(&self) {
        let on = self.motion.enabled();
        for button in &self.motion_controls {
            if let Some(label) = button.get_attribute(if on { "data-on" } else { "data-off" }) {
                match button.query_selector("[data-motion-label]").ok().flatten() {
                    Some(target) => target.set_text_content(Some(&label)),
                    None => button.set_text_content(Some(&label)),
                }
            }
            dom::set_attribute(button, "data-state", if on { "on" } else { "off" });
        }
    }
}
