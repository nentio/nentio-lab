//! The platform-independent core of the Nentio Lab website: the mathematics, geometry,
//! simulations and animation state behind its drawings. Nothing here depends on a
//! browser; drawings are described as a [`scene::Scene`] that a renderer replays.
#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![warn(
    missing_debug_implementations,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]

pub mod flow;
pub mod illustration;
pub mod invariant;
pub mod lorenz;
pub mod math;
pub mod motion;
pub mod parse;
pub mod rng;
pub mod scene;
pub mod search;
pub mod statement;
pub mod thread;
pub mod waves;
