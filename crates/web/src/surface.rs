//! A canvas that replays engine scenes, sized for the device's pixel ratio.

use crate::dom::{Error, Result, window};
use engine::scene::{Align, Cap, Command, PathOp, Pen, Scene, View};
use std::f64::consts::TAU;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

/// The highest pixel ratio drawn at; beyond it the cost grows with no visible gain.
const MAX_PIXEL_RATIO: f64 = 2.0;
const MONOSPACE: &str = "'IBM Plex Mono', ui-monospace, Menlo, monospace";

#[derive(Debug)]
pub struct Surface {
    canvas: HtmlCanvasElement,
    context: CanvasRenderingContext2d,
    /// Pen colours, resolved from the theme where the canvas sits, by [`Pen::index`].
    palette: [String; Pen::ALL.len()],
    /// Width in CSS pixels, and the pixel ratio drawn at.
    css_width: f64,
    ratio: f64,
    /// Reused for each stroke's dash pattern and text's font, so drawing allocates nothing.
    dash: js_sys::Array,
    font: String,
}

impl Surface {
    pub fn new(canvas: HtmlCanvasElement) -> Result<Self> {
        let context = canvas
            .get_context("2d")?
            .and_then(|c| c.dyn_into::<CanvasRenderingContext2d>().ok())
            .ok_or(Error::Missing("2d canvas context"))?;
        let mut surface = Self {
            canvas,
            context,
            palette: Default::default(),
            css_width: 0.0,
            ratio: 1.0,
            dash: js_sys::Array::new(),
            font: String::new(),
        };
        surface.resolve_palette()?;
        surface.fit()?;
        Ok(surface)
    }

    pub const fn canvas(&self) -> &HtmlCanvasElement {
        &self.canvas
    }

    pub const fn css_width(&self) -> f64 {
        self.css_width
    }

    fn resolve_palette(&mut self) -> Result<()> {
        let style = window()?
            .get_computed_style(&self.canvas)?
            .ok_or(Error::Missing("computed style"))?;
        for pen in Pen::ALL {
            self.palette[pen.index()] = style
                .get_property_value(pen.css_property())?
                .trim()
                .to_owned();
        }
        Ok(())
    }

    /// Matches the backing store to the canvas's displayed size. Returns whether the size
    /// changed, in which case the canvas was cleared and must be drawn again.
    pub fn fit(&mut self) -> Result<bool> {
        let ratio = window()?.device_pixel_ratio().clamp(1.0, MAX_PIXEL_RATIO);
        let w = f64::from(self.canvas.client_width()).max(1.0);
        let h = f64::from(self.canvas.client_height()).max(1.0);
        // Positive pixel counts far below u32::MAX.
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let (pw, ph) = ((w * ratio).round() as u32, (h * ratio).round() as u32);
        let changed = pw != self.canvas.width() || ph != self.canvas.height();
        if changed {
            self.canvas.set_width(pw);
            self.canvas.set_height(ph);
        }
        self.css_width = w;
        self.ratio = ratio;
        Ok(changed)
    }

    /// Clears the canvas and draws the scene.
    pub fn render(&mut self, scene: &Scene) {
        let ctx = &self.context;
        let _ = ctx.set_transform(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
        ctx.clear_rect(
            0.0,
            0.0,
            f64::from(self.canvas.width()),
            f64::from(self.canvas.height()),
        );
        let View {
            design_width,
            transposed,
        } = scene.view();
        if design_width <= 0.0 {
            return;
        }
        // Design units to CSS pixels, then to device pixels.
        let scale = self.css_width / design_width;
        let k = self.ratio * scale;
        let _ = if transposed {
            ctx.set_transform(0.0, k, k, 0.0, 0.0, 0.0)
        } else {
            ctx.set_transform(k, 0.0, 0.0, k, 0.0, 0.0)
        };
        ctx.set_line_join("round");

        for command in scene.commands() {
            match *command {
                Command::Stroke(span, stroke) => {
                    self.trace(scene.ops(span));
                    ctx.set_global_alpha(stroke.alpha);
                    ctx.set_stroke_style_str(&self.palette[stroke.pen.index()]);
                    ctx.set_line_width(stroke.width / scale);
                    ctx.set_line_cap(match stroke.cap {
                        Cap::Round => "round",
                        Cap::Square => "square",
                    });
                    self.dash.set_length(0);
                    if let Some([on, off]) = stroke.dash {
                        self.dash.push(&JsValue::from_f64(on / scale));
                        self.dash.push(&JsValue::from_f64(off / scale));
                    }
                    let _ = ctx.set_line_dash(&self.dash);
                    ctx.stroke();
                }
                Command::Fill(span, fill) => {
                    self.trace(scene.ops(span));
                    ctx.set_global_alpha(fill.alpha);
                    ctx.set_fill_style_str(&self.palette[fill.pen.index()]);
                    ctx.fill();
                }
                Command::Clip(span) => {
                    ctx.save();
                    self.trace(scene.ops(span));
                    ctx.clip();
                }
                Command::Restore => ctx.restore(),
                Command::Text(text) => {
                    use std::fmt::Write;
                    self.font.clear();
                    let _ = write!(self.font, "{}px {MONOSPACE}", text.size);
                    ctx.set_font(&self.font);
                    ctx.set_text_align(match text.align {
                        Align::Left => "left",
                        Align::Center => "center",
                    });
                    ctx.set_text_baseline("alphabetic");
                    ctx.set_global_alpha(text.fill.alpha);
                    ctx.set_fill_style_str(&self.palette[text.fill.pen.index()]);
                    let _ = ctx.fill_text(text.text, text.x, text.y);
                }
            }
        }
        ctx.set_global_alpha(1.0);
    }

    fn trace(&self, ops: &[PathOp]) {
        let ctx = &self.context;
        ctx.begin_path();
        for op in ops {
            match *op {
                PathOp::MoveTo(x, y) => ctx.move_to(x, y),
                PathOp::LineTo(x, y) => ctx.line_to(x, y),
                PathOp::Circle { cx, cy, r } => {
                    ctx.move_to(cx + r, cy);
                    let _ = ctx.arc(cx, cy, r, 0.0, TAU);
                }
                PathOp::Rect { x, y, w, h } => ctx.rect(x, y, w, h),
                PathOp::Close => ctx.close_path(),
            }
        }
    }
}
