//! A path made of cubic curves, and points along it by distance: what a ribbon
//! of trodden snow needs.

use eframe::egui::{pos2, Pos2};

/// Steps each cubic is cut into.
const STEPS: usize = 24;

/// A curve flattened to short lines, each point with how far along it is.
pub struct Flat(Vec<(Pos2, f32)>);

impl Flat {
    /// `numbers`: x, y of the start, then x, y of the two handles and the end
    /// of each cubic (an SVG path's `M` and `C`s).
    pub fn new(numbers: &[f32]) -> Flat {
        let points: Vec<Pos2> = numbers.as_chunks::<2>().0.iter().map(|p| pos2(p[0], p[1])).collect();
        let mut flat = vec![(points[0], 0.0)];
        let mut far = 0.0;
        for i in 0..(points.len() - 1) / 3 {
            let [a, b, c, d] = [points[3 * i], points[3 * i + 1], points[3 * i + 2], points[3 * i + 3]];
            for step in 1..=STEPS {
                let t = step as f32 / STEPS as f32;
                let u = 1.0 - t;
                let at = (a.to_vec2() * (u * u * u) + b.to_vec2() * (3.0 * u * u * t) + c.to_vec2() * (3.0 * u * t * t) + d.to_vec2() * (t * t * t)).to_pos2();
                far += flat.last().map_or(0.0, |(last, _)| last.distance(at));
                flat.push((at, far));
            }
        }
        Flat(flat)
    }

    pub fn length(&self) -> f32 {
        self.0.last().map_or(0.0, |p| p.1)
    }

    /// The point `far` along it.
    pub fn at(&self, far: f32) -> Pos2 {
        let far = far.clamp(0.0, self.length());
        let after = self.0.partition_point(|p| p.1 < far).clamp(1, self.0.len() - 1);
        let ((a, from), (b, to)) = (self.0[after - 1], self.0[after]);
        a.lerp(b, if to > from { (far - from) / (to - from) } else { 0.0 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_go_by_distance_not_by_the_curves_own_count() {
        // A straight line whose handles bunch its points at the start.
        let flat = Flat::new(&[0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 100.0, 0.0]);
        assert!((flat.length() - 100.0).abs() < 0.01);
        assert!((flat.at(50.0).x - 50.0).abs() < 0.5, "{:?}", flat.at(50.0));
        assert_eq!((flat.at(-1.0).x, flat.at(200.0).x), (0.0, 100.0));
    }
}
