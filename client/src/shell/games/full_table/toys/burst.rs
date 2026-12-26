//! Hold'em's big pot win: chips spray up out of your stack. (Igloo 21's
//! blackjack is `neon`.)

use eframe::egui::{vec2, Painter, Shape, Stroke};

use crate::shell::games::full_table::{auras::on_felt, chips, draw, Places, Spot};

const CHIPS: u32 = 30;
/// All of it, in seconds: a chip is in the air for 1.15 at the longest.
const LONG: f64 = 1.2;

/// A number from 0 to 1 that is always the same for chip `i` and `k`. The
/// shifts matter: without them one chip's numbers are a step from the last
/// one's, and all of them fly as a clump.
fn roll(i: u32, k: u32) -> f32 {
    let n = i.wrapping_mul(2_654_435_761).wrapping_add(k.wrapping_mul(1_013_904_223)).wrapping_add(0x6D2B_79F5);
    let n = (n ^ (n >> 16)).wrapping_mul(2_246_822_519);
    let n = (n ^ (n >> 13)).wrapping_mul(3_266_489_917);
    ((n ^ (n >> 16)) >> 16) as f32 / 65_536.0
}

pub(in crate::shell::games) fn burst(
    painter: &Painter,
    places: &Places,
    bursts: &mut Vec<(Spot, f64)>,
    now: f64,
) {
    bursts.retain(|b| now < b.1 + LONG);
    let chip = places.pick(66.0, 46.0);
    for &(spot, since) in bursts.iter() {
        let from = places.spot_at(spot);
        for i in 0..CHIPS {
            let t = ((now - since) as f32 / (0.8 + 0.35 * roll(i, 1))).max(0.0);
            if t >= 1.0 {
                continue;
            }
            let angle = -std::f32::consts::FRAC_PI_2 + (roll(i, 2) - 0.5) * 2.6;
            let far = chip * (1.4 + 2.2 * roll(i, 3));
            let at = from
                + vec2(
                    angle.cos() * far * t,
                    angle.sin() * far * t * (2.0 - t) + chip * 2.2 * t * t,
                );
            let size = places.len(chip * 0.42 * (0.6 + 0.7 * roll(i, 4)));
            // It tumbles as it goes, and fades at the end.
            let flat = 0.35 + 0.65 * (t * (roll(i, 5) - 0.5) * 20.0).cos().abs();
            let fade = if t < 0.75 { 1.0 } else { (1.0 - t) * 4.0 };
            // At poker your stack lies by the edge: none flies out over the rim.
            let fade = if places.long { fade * on_felt(places, places.at(at)) } else { fade };
            let colour = chips::color((i % 5) as usize).gamma_multiply(fade);
            let ring = draw::ellipse(places.at(at), size / 2.0, size / 2.0 * flat);
            painter.add(Shape::closed_line(
                ring.clone(),
                Stroke::new(size * 0.34, colour.gamma_multiply(0.3)),
            ));
            painter.add(Shape::closed_line(ring, Stroke::new(size * 0.18, colour)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// They came out as two clumps in 0.130.0.
    #[test]
    fn the_chips_spray_out_every_way() {
        for k in 1..=5 {
            let rolls: Vec<f32> = (0..CHIPS).map(|i| roll(i, k)).collect();
            for part in 0..4 {
                let (from, to) = (part as f32 / 4.0, (part + 1) as f32 / 4.0);
                assert!(rolls.iter().filter(|r| (from..to).contains(*r)).count() >= 3, "{k}: {rolls:?}");
            }
            let near = rolls.windows(2).filter(|w| (w[0] - w[1]).abs() < 0.03).count();
            assert!(near < 8, "{k}: next chips are alike: {rolls:?}");
        }
    }
}
