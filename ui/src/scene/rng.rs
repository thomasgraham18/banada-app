//! The drawing's own scatter: the same stars, woods and flakes every time.

/// The drawing's generator (a Lehmer one, seeded with 7 there).
pub struct Scatter(u64);

impl Scatter {
    pub fn new(seed: u32) -> Scatter {
        Scatter(u64::from(seed.max(1)))
    }

    /// The next number, 0 to 1.
    pub fn next(&mut self) -> f32 {
        self.0 = self.0 * 16807 % 2_147_483_647;
        (self.0 as f64 / 2_147_483_647.0) as f32
    }

    /// The next one between `low` and `high`.
    pub fn between(&mut self, low: f32, high: f32) -> f32 {
        low + self.next() * (high - low)
    }
}
