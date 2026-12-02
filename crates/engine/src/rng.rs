//! A small deterministic random number generator (Mulberry32).
//!
//! The design seeds its random illustrations with this generator; using the same one
//! keeps every run reproducible and identical to the design's.

#[derive(Clone, Debug)]
pub struct Mulberry32 {
    state: u32,
}

impl Mulberry32 {
    pub const fn new(seed: u32) -> Self {
        Self { state: seed }
    }

    /// The next value, uniform in `[0, 1)`.
    pub fn next_f64(&mut self) -> f64 {
        self.state = self.state.wrapping_add(0x6D2B_79F5);
        let a = self.state;
        let mut t = (a ^ (a >> 15)).wrapping_mul(1 | a);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Values produced by the design's JavaScript implementation for the same seeds.
    #[test]
    fn matches_the_reference_implementation() {
        let mut r = Mulberry32::new(7919 + 13);
        for expected in [
            0.56912403809838,
            0.576201164862141,
            0.7867464509326965,
            0.8593230771366507,
        ] {
            assert!((r.next_f64() - expected).abs() < 1e-15);
        }
        let mut r = Mulberry32::new(0);
        assert!((r.next_f64() - 0.26642920868471265).abs() < 1e-15);
        assert!((r.next_f64() - 0.0003297457005828619).abs() < 1e-15);
    }

    #[test]
    fn stays_in_the_unit_interval() {
        let mut r = Mulberry32::new(u32::MAX);
        for _ in 0..10_000 {
            let v = r.next_f64();
            assert!((0.0..1.0).contains(&v));
        }
    }
}
