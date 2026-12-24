//! Sparks off a fire: each rises, falls, bounces once on the snow and dies.
//! Like the snow, a spark is where the time says, and nothing is kept.

use eframe::egui::{
    epaint::Mesh,
    vec2, Color32, Painter, Pos2, Shape, Vec2,
};

use super::snow::chance;

const SPARKS: u32 = 18;
const FALL: f32 = 260.0;
/// How much of its speed a spark keeps off the snow.
const BOUNCE: f32 = 0.45;

/// Where a spark thrown at `speed` is after `age` seconds, `below` being how
/// far under it the snow is.
fn path(speed: Vec2, below: f32, age: f32) -> Vec2 {
    let up = -speed.y;
    // When it first comes down to the snow.
    let lands = (up + (up * up + 2.0 * FALL * below).sqrt()) / FALL;
    if age <= lands {
        return vec2(speed.x * age, speed.y * age + FALL * age * age / 2.0);
    }
    let after = age - lands;
    let again = BOUNCE * (speed.y + FALL * lands);
    let rise = (-again * after + FALL * after * after / 2.0).min(0.0);
    vec2(speed.x * (lands + 0.7 * after), below + rise)
}

/// The sparks of the fire whose flames are at `at`, `k` times the usual size.
pub(in super::super) fn paint(painter: &Painter, at: Pos2, k: f32, time: f64) {
    let mut mesh = Mesh::default();
    for i in 0..SPARKS {
        let life = 1.6 + 1.2 * chance(i, 10);
        // Each one rests a while between flights.
        let every = f64::from(life * (1.3 + chance(i, 11)));
        let from = time + every * f64::from(chance(i, 12));
        let (age, turn) = (from.rem_euclid(every) as f32, (from / every) as u32);
        if age >= life {
            continue;
        }
        let roll = |of: u32| chance(i.wrapping_add(turn.wrapping_mul(97)), of);
        let speed = vec2(-55.0 + 110.0 * roll(13), -70.0 - 120.0 * roll(14));
        let start = vec2(-14.0 + 28.0 * roll(15), -24.0 * roll(16));
        let below = 40.0 + 34.0 * roll(17) - start.y;
        let left = 1.0 - age / life;
        let bright = (left * 2.0).min(1.0);
        // No alpha: the colour is added to what is under it.
        let color = Color32::from_rgba_premultiplied((255.0 * bright) as u8, ((120.0 + 110.0 * left) * bright) as u8, (70.0 * left) as u8, 0);
        let here = at + (start + path(speed, below, age)) * k;
        let was = at + (start + path(speed, below, (age - 0.025).max(0.0))) * k;
        let along = (here - was).normalized();
        let along = if along == Vec2::ZERO { vec2(0.0, -1.0) } else { along };
        let side = along.rot90() * 1.7 * k;
        let first = mesh.vertices.len() as u32;
        for p in [was - along * 2.0 * k, here + side, here + along * 2.0 * k, here - side] {
            mesh.colored_vertex(p, color);
        }
        mesh.add_triangle(first, first + 1, first + 2);
        mesh.add_triangle(first, first + 2, first + 3);
    }
    painter.add(Shape::mesh(mesh));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spark_bounces_and_never_goes_under() {
        let speed = vec2(20.0, -120.0);
        let ys: Vec<f32> = (0..300).map(|i| path(speed, 50.0, i as f32 / 100.0).y).collect();
        assert!(ys.iter().all(|&y| y <= 50.01), "under the snow");
        assert!(ys[30] < 0.0, "it rises first");
        let landed = ys.iter().position(|&y| y > 49.0).unwrap();
        assert!(ys[landed..].iter().any(|&y| y < 40.0), "and bounces");
    }
}
