//! The edge of the chip area lighting up where a chip hits it: that spot only,
//! wider and brighter the harder the hit, and gone in under a second (the
//! sketch the owner said yes to).

use eframe::egui::{Painter, Pos2, Shape, Stroke};

use crate::shell::games::full_table::{draw, Places};

/// This fast (chip widths a second) and faster is as hard as a hit gets.
pub const HARDEST: f32 = 20.0;

/// The line's layers: how wide (chip widths) and how strong.
const LAYERS: [(f32, f32); 3] = [(0.31, 0.10), (0.17, 0.22), (0.053, 0.95)];

/// How long a hit of `hard` (0 to 1) shows, in seconds.
fn life(hard: f32) -> f64 {
    f64::from(0.45 + 0.35 * hard)
}

/// A hit at `at`. Two at once in one place are one, as hard as the harder.
pub fn hit(glows: &mut Vec<(Pos2, f32, f64)>, at: Pos2, hard: f32, now: f64, d: f32) {
    match glows.iter_mut().find(|g| now - g.2 < 0.08 && g.0.distance(at) < d * 0.9) {
        Some(g) => g.1 = g.1.max(hard),
        None => glows.push((at, hard, now)),
    }
}

/// How strong the light is at each point of the closed `line`, for one hit:
/// full at the nearest point, nothing `half` along it either way. All dark
/// where the hit was not on the line at all (a button in the way).
fn along(line: &[Pos2], at: Pos2, half: f32, reach: f32) -> Vec<(usize, f32)> {
    let n = line.len();
    let Some(near) = (0..n).min_by(|&a, &b| line[a].distance_sq(at).total_cmp(&line[b].distance_sq(at))) else { return Vec::new() };
    if line[near].distance(at) > reach {
        return Vec::new();
    }
    let strength = |far: f32| (far / half * std::f32::consts::FRAC_PI_2).cos().powi(2);
    let mut out = vec![(near, 1.0)];
    for way in [1, n - 1] {
        let (mut from, mut far) = (near, 0.0);
        for _ in 0..n / 2 {
            let to = (from + way) % n;
            far += line[from].distance(line[to]);
            if far >= half {
                break;
            }
            out.push((to, strength(far)));
            from = to;
        }
    }
    // In the line's order, starting at one end of the lit stretch.
    out.sort_by_key(|p| (p.0 + n + n / 2 - near) % n);
    out
}

pub fn paint(painter: &Painter, places: &Places, line: &[Pos2], glows: &mut Vec<(Pos2, f32, f64)>, d: f32, now: f64) {
    glows.retain(|g| now - g.2 < life(g.1));
    for &(at, hard, since) in glows.iter() {
        let left = 1.0 - ((now - since) / life(hard)) as f32;
        let light = left * left * (0.35 + 0.65 * hard);
        // A chip's middle stops about half a chip short of the edge.
        let lit = along(line, at, d * (0.67 + 1.93 * hard), d * 1.3);
        for (width, share) in LAYERS {
            for pair in lit.windows(2) {
                let color = draw::ink::CYAN.gamma_multiply(light * share * (pair[0].1 + pair[1].1) / 2.0);
                painter.add(Shape::line_segment([places.at(line[pair[0].0]), places.at(line[pair[1].0])], Stroke::new(places.len(d * width).max(1.0), color)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::pos2;

    use super::*;

    #[test]
    fn only_the_spot_that_was_hit_lights_and_harder_is_wider() {
        let square: Vec<Pos2> = (0..400)
            .map(|i| {
                let t = (i % 100) as f32;
                match i / 100 {
                    0 => pos2(t, 0.0),
                    1 => pos2(100.0, t),
                    2 => pos2(100.0 - t, 100.0),
                    _ => pos2(0.0, 100.0 - t),
                }
            })
            .collect();
        let soft = along(&square, pos2(50.0, 5.0), 10.0, 20.0);
        let hard = along(&square, pos2(50.0, 5.0), 30.0, 20.0);
        assert!(soft.len() < hard.len() && hard.len() < 80);
        assert!(hard.iter().all(|&(i, s)| (20..80).contains(&i) && s <= 1.0));
        assert!(soft.windows(2).all(|w| w[1].0 == (w[0].0 + 1) % 400), "one stretch");
        // Round the corner where the line starts over.
        let corner = along(&square, pos2(0.0, 0.0), 10.0, 20.0);
        assert!(corner.windows(2).all(|w| w[1].0 == (w[0].0 + 1) % 400), "{corner:?}");
        assert!(along(&square, pos2(50.0, 50.0), 30.0, 20.0).is_empty());
        let mut glows = Vec::new();
        hit(&mut glows, pos2(0.0, 0.0), 0.2, 1.0, 10.0);
        hit(&mut glows, pos2(2.0, 0.0), 0.9, 1.01, 10.0);
        assert_eq!(glows.len(), 1);
        assert!(life(1.0) < 1.0 && life(0.0) >= 0.4);
    }
}
