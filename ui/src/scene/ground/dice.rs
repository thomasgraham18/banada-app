//! The chance the scenery was drawn with: the same mountains, trees and stars
//! every time, as they were approved.

pub struct Dice(u32);

impl Dice {
    pub fn new(seed: u32) -> Dice {
        Dice(seed)
    }

    /// The next number, from 0 to under 1.
    pub fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        f64::from(self.0) / 4_294_967_296.0
    }

    /// A whole number under `many`.
    pub fn below(&mut self, many: usize) -> usize {
        (self.next() * many as f64) as usize
    }
}

/// A smooth roughness, 0 to 1 at every point.
pub struct Grain(Vec<f64>);

pub fn grain(seed: u32) -> Grain {
    let mut dice = Dice::new(seed);
    Grain((0..512).map(|_| dice.next()).collect())
}

impl Grain {
    fn corner(&self, x: i64, y: i64) -> f64 {
        let first = self.0[(x & 255) as usize];
        self.0[((first * 255.0 + y as f64) as i64 & 255) as usize]
    }

    pub fn at(&self, x: f64, y: f64) -> f64 {
        let (a, b) = (x.floor(), y.floor());
        let eased = |v: f64| v * v * (3.0 - 2.0 * v);
        let (u, v) = (eased(x - a), eased(y - b));
        let (a, b) = (a as i64, b as i64);
        let row = |y: i64| self.corner(a, y) * (1.0 - u) + self.corner(a + 1, y) * u;
        row(b) * (1.0 - v) + row(b + 1) * v
    }
}
