//! Small helpers over the DOM and the runtime's error type.

use engine::thread::Rect;
use std::fmt;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Document, Element, HtmlElement, Window};

/// Why part of the runtime could not start.
#[derive(Debug)]
pub enum Error {
    /// A required element or browser object is missing.
    Missing(&'static str),
    /// A browser API reported an error.
    Js(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(what) => write!(f, "missing {what}"),
            Self::Js(message) => write!(f, "browser error: {message}"),
        }
    }
}

impl From<JsValue> for Error {
    fn from(value: JsValue) -> Self {
        Self::Js(
            value
                .as_string()
                .or_else(|| {
                    value
                        .dyn_ref::<js_sys::Error>()
                        .map(|e| String::from(e.message()))
                })
                .unwrap_or_else(|| format!("{value:?}")),
        )
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// Reports a problem in the console. The page itself keeps working without the runtime.
pub fn report(context: &str, error: &Error) {
    web_sys::console::warn_1(&JsValue::from_str(&format!("nentio: {context}: {error}")));
}

pub fn window() -> Result<Window> {
    web_sys::window().ok_or(Error::Missing("window"))
}

pub fn document() -> Result<Document> {
    window()?.document().ok_or(Error::Missing("document"))
}

/// The first element matching `selector` inside `root`, as type `T`.
pub fn find<T: JsCast>(root: &Element, selector: &'static str) -> Result<T> {
    root.query_selector(selector)?
        .and_then(|e| e.dyn_into::<T>().ok())
        .ok_or(Error::Missing(selector))
}

/// Every element matching `selector` inside `root` that is of type `T`.
pub fn find_all<T: JsCast>(root: &Element, selector: &str) -> Result<Vec<T>> {
    let list = root.query_selector_all(selector)?;
    Ok((0..list.length())
        .filter_map(|i| list.item(i))
        .filter_map(|n| n.dyn_into::<T>().ok())
        .collect())
}

/// An element's box relative to the page root, in CSS pixels.
pub fn rect_in(element: &Element, root: &Element) -> Rect {
    let r = element.get_bounding_client_rect();
    let o = root.get_bounding_client_rect();
    Rect::new(
        r.left() - o.left(),
        r.top() - o.top(),
        r.width(),
        r.height(),
    )
}

/// Whether an element takes part in layout (it is not `display: none`).
pub fn is_rendered(element: &Element) -> bool {
    element.dyn_ref::<HtmlElement>().map_or_else(
        || element.get_bounding_client_rect().width() > 0.0,
        |h| h.offset_width() > 0,
    )
}

/// A numeric attribute, if present and valid.
pub fn number_attribute(element: &Element, name: &str) -> Option<f64> {
    element
        .get_attribute(name)
        .and_then(|v| v.trim().parse::<f64>().ok())
        .filter(|v| v.is_finite())
}

/// Sets an inline style property, ignoring a refusal: styles are presentation only.
pub fn set_style(element: &HtmlElement, property: &str, value: &str) {
    let _ = element.style().set_property(property, value);
}

/// Sets an attribute, ignoring a refusal: attributes written here are presentation only.
pub fn set_attribute(element: &Element, name: &str, value: &str) {
    let _ = element.set_attribute(name, value);
}
