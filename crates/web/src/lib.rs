//! The browser side of the Nentio Lab website: it connects the engine's drawings and
//! choreography to the page. Everything it does is an enhancement; the page is complete
//! and readable without it.
#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![warn(
    missing_debug_implementations,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]

mod app;
mod choreography;
mod dom;
mod events;
mod figure;
mod hero;
mod surface;

use wasm_bindgen::prelude::wasm_bindgen;

/// Starts the runtime once the module is loaded.
#[wasm_bindgen(start)]
pub fn start() {
    if let Err(e) = app::start() {
        dom::report("could not start", &e);
    }
}
