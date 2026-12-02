//! The statement's letters: they rise into place once, then a slow swell passes through
//! them in time with each vortex shed behind them. The letters never leave their places.

use crate::flow::Orientation;
use crate::math::{clamp01, odd_sign, wave};

/// Where one letter sits in the laid-out statement, in CSS pixels relative to the
/// heading.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glyph {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// Index of the word the letter belongs to, from 0.
    pub word: u32,
}

impl Glyph {
    fn cx(&self) -> f64 {
        self.x + self.width / 2.0
    }

    fn cy(&self) -> f64 {
        self.y + self.height / 2.0
    }
}

/// The measured statement, ready to animate.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    glyphs: Vec<Glyph>,
    /// Index of the line each glyph is on, from 0.
    lines: Vec<u32>,
    orientation: Orientation,
    /// Range of positions along the direction the swell travels.
    min_along: f64,
    max_along: f64,
    /// Horizontal middle of the text block.
    mid: f64,
}

/// Seconds the letters take to rise into place.
pub const ENTRANCE_SECONDS: f64 = 4.5;

/// How one letter is drawn at a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LetterStyle {
    /// Offset from its place, in em.
    pub dx: f64,
    pub dy: f64,
    pub rotate_deg: f64,
    pub weight: f64,
    pub optical_size: f64,
    /// How far the colour moves from ink towards glow, `0..=0.3`.
    pub warmth: f64,
    /// `None` once the letter has fully arrived.
    pub opacity: Option<f64>,
}

impl Layout {
    /// Builds the layout from glyph boxes in reading order. Lines are found from the
    /// glyphs' vertical positions. `block_width` is the width of the text block.
    pub fn new(glyphs: Vec<Glyph>, block_width: f64, orientation: Orientation) -> Self {
        let mut tops: Vec<i64> = glyphs.iter().map(|g| round_px(g.y)).collect();
        tops.sort_unstable();
        tops.dedup();
        let lines = glyphs
            .iter()
            .map(|g| {
                let line = tops.binary_search(&round_px(g.y)).unwrap_or(0);
                u32::try_from(line).unwrap_or(u32::MAX)
            })
            .collect();
        let along = |g: &Glyph| match orientation {
            Orientation::Wide => g.cx(),
            Orientation::Tall => g.cy(),
        };
        let min_along = glyphs.iter().map(along).fold(f64::INFINITY, f64::min);
        let max_along = glyphs.iter().map(along).fold(f64::NEG_INFINITY, f64::max);
        Self {
            glyphs,
            lines,
            orientation,
            min_along,
            max_along,
            mid: block_width / 2.0,
        }
    }

    pub fn glyphs(&self) -> &[Glyph] {
        &self.glyphs
    }

    /// The style of every letter at time `t` on the shared clock (`interval` is the
    /// flow's shedding interval), `since_entry` seconds after the letters began to rise,
    /// or `None` for `since_entry` once they have arrived.
    pub fn styles(
        &self,
        t: f64,
        interval: f64,
        since_entry: Option<f64>,
        out: &mut Vec<LetterStyle>,
    ) {
        out.clear();
        let tall = self.orientation == Orientation::Tall;
        let sigma = if tall { 50.0 } else { 130.0 };
        let tau = 7.0;
        let a0 = self.min_along - 2.0 * sigma;
        let a1 = self.max_along + 0.5 * sigma;
        let amp = 0.75 + 0.25 * wave(t, 47.0, 0.0);

        // Each swell crosses the statement over `tau` seconds, ending as its vortex is shed.
        let mut swells = [(0.0, 0.0); 4];
        let mut n_swells = 0;
        #[expect(clippy::cast_possible_truncation)]
        let (first, last) = (
            ((t - 2.0) / interval).floor() as i64,
            ((t + tau) / interval).ceil() as i64,
        );
        for k in first..=last {
            #[expect(clippy::cast_precision_loss)]
            let tk = k as f64 * interval;
            if t < tk - tau || t > tk + 2.0 || n_swells == swells.len() {
                continue;
            }
            swells[n_swells] = (a0 + (a1 - a0) * (t - (tk - tau)) / tau, odd_sign(k));
            n_swells += 1;
        }
        let swells = &swells[..n_swells];

        for (i, (g, &line)) in self.glyphs.iter().zip(&self.lines).enumerate() {
            #[expect(clippy::cast_precision_loss)]
            let fi = i as f64;
            let along = if tall { g.cy() } else { g.cx() };
            let across = if tall {
                if g.cx() < self.mid { -1.0 } else { 1.0 }
            } else if line == 0 {
                -1.0
            } else {
                1.0
            };
            let (mut sw, mut pw) = (0.0, 0.0);
            for &(pos, side) in swells {
                let d = (along - pos) / sigma;
                let f = if side * across > 0.0 { 1.0 } else { 0.3 };
                let gauss = (-d * d).exp();
                sw += gauss * f;
                pw += -2.0 * d * gauss * f;
            }
            let n1 = wave(t, 11.3, 1.7 * fi);
            let n2 = wave(t, 17.9, 2.3 * fi + 1.0);
            let n3 = wave(t, 13.1, 0.9 * fi + 2.0);
            let lam = clamp01(amp * sw + 0.08 * (n1 + 1.0) / 2.0);
            let arrival = since_entry.map(|te| {
                let delay = 0.25
                    + if tall { 0.3 } else { 0.35 } * f64::from(line)
                    + 0.09 * f64::from(g.word);
                1.0 - (1.0 - clamp01((te - delay) / 1.4)).powi(3)
            });
            let e = arrival.unwrap_or(1.0);
            let shift = amp * pw * 1.9;
            let dy = (-3.0 * lam + 0.4 * n2) / 88.0 + (1.0 - e) * 0.11;
            let (dx, dy_swell) = if tall {
                (0.5 * n3 / 88.0, shift / 88.0)
            } else {
                ((0.5 * n3 + shift) / 88.0, 0.0)
            };
            out.push(LetterStyle {
                dx,
                dy: dy + dy_swell,
                rotate_deg: 0.6 * lam,
                weight: 340.0 + 120.0 * lam,
                optical_size: 72.0 - 30.0 * lam,
                warmth: 0.3 * lam,
                opacity: arrival.filter(|&e| e < 1.0),
            });
        }
    }
}

/// Rounds a pixel position to a whole number for grouping glyphs into lines.
#[expect(clippy::cast_possible_truncation)]
fn round_px(v: f64) -> i64 {
    v.round() as i64
}

/// An sRGB colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    /// Parses `#rrggbb` (the leading `#` is optional).
    pub fn parse_hex(s: &str) -> Option<Self> {
        let hex = s.trim().trim_start_matches('#');
        if hex.len() != 6 || !hex.is_ascii() {
            return None;
        }
        let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
        Some(Self(byte(0)?, byte(2)?, byte(4)?))
    }

    /// Linear mix towards `other` by `t` in `[0, 1]`, rounded to whole channels.
    pub fn mix(self, other: Self, t: f64) -> Self {
        let t = clamp01(t);
        let ch = |a: u8, b: u8| {
            let v = f64::from(a) + (f64::from(b) - f64::from(a)) * t;
            // The value lies between two bytes, so it fits.
            #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let v = v.round().clamp(0.0, 255.0) as u8;
            v
        };
        Self(
            ch(self.0, other.0),
            ch(self.1, other.1),
            ch(self.2, other.2),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two_lines() -> Layout {
        let mut glyphs = Vec::new();
        for (line, word_base) in [(0.0, 0), (92.0, 3)] {
            for i in 0..12 {
                glyphs.push(Glyph {
                    x: f64::from(i) * 45.0,
                    y: line,
                    width: 40.0,
                    height: 92.0,
                    word: word_base + u32::try_from(i / 4).unwrap_or(0),
                });
            }
        }
        Layout::new(glyphs, 540.0, Orientation::Wide)
    }

    #[test]
    fn lines_are_found_from_positions() {
        let layout = two_lines();
        assert_eq!(layout.lines.iter().filter(|&&l| l == 0).count(), 12);
        assert_eq!(layout.lines.iter().filter(|&&l| l == 1).count(), 12);
    }

    #[test]
    fn styles_stay_within_the_designed_ranges() {
        let layout = two_lines();
        let mut out = Vec::new();
        let mut t = 60.0;
        while t < 160.0 {
            layout.styles(t, 6.0, None, &mut out);
            assert_eq!(out.len(), 24);
            for s in &out {
                assert!((340.0..=460.0).contains(&s.weight));
                assert!((42.0..=72.0).contains(&s.optical_size));
                assert!((0.0..=0.3).contains(&s.warmth));
                assert!(s.dx.abs() < 0.2 && s.dy.abs() < 0.2);
                assert!(s.opacity.is_none());
            }
            t += 0.173;
        }
    }

    #[test]
    fn letters_rise_into_place_word_by_word() {
        let layout = two_lines();
        let mut out = Vec::new();
        layout.styles(60.0, 6.0, Some(0.0), &mut out);
        assert!(out.iter().all(|s| s.opacity == Some(0.0)));
        layout.styles(60.0, 6.0, Some(1.0), &mut out);
        let first = out[0].opacity.unwrap_or(1.0);
        let later = out[23].opacity.unwrap_or(1.0);
        assert!(first > later, "the first word arrives first");
        layout.styles(60.0, 6.0, Some(ENTRANCE_SECONDS), &mut out);
        assert!(out.iter().all(|s| s.opacity.is_none()));
    }

    #[test]
    fn colours_parse_and_mix() {
        let ink = Rgb::parse_hex("#EEECE7");
        assert_eq!(ink, Some(Rgb(0xEE, 0xEC, 0xE7)));
        assert_eq!(Rgb::parse_hex("e4b8a4"), Some(Rgb(0xE4, 0xB8, 0xA4)));
        assert_eq!(Rgb::parse_hex("#fff"), None);
        assert_eq!(Rgb::parse_hex("#gggggg"), None);
        assert_eq!(Rgb::parse_hex("#éé1234"), None);
        let (a, b) = (Rgb(0, 100, 200), Rgb(100, 100, 0));
        assert_eq!(a.mix(b, 0.0), a);
        assert_eq!(a.mix(b, 1.0), b);
        assert_eq!(a.mix(b, 0.5), Rgb(50, 100, 100));
    }

    #[test]
    fn an_empty_statement_is_harmless() {
        let layout = Layout::new(Vec::new(), 0.0, Orientation::Tall);
        let mut out = vec![];
        layout.styles(60.0, 6.0, Some(1.0), &mut out);
        assert!(out.is_empty());
    }
}
