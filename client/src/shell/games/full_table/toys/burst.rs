//! A blackjack bursts into little chips that fly up and fall, over everything,
//! and its cards glow.
//! All of it follows from the time it started.

use eframe::egui::{epaint::Shadow, vec2, Color32, Painter, Rect, Shape, Stroke};

use crate::shell::games::full_table::{auras::on_felt, chips, draw, Places, Spot};

const CHIPS: u32 = 30;
/// All of it, in seconds: a chip is in the air for 1.15 at the longest, the
/// cards glow this long.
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

/// The part of the time until the cards glow brightest, and their light: the
/// approved page's.
const RISES: f32 = 0.3;
const GOLD: Color32 = Color32::from_rgb(0xff, 0xd2, 0x7a);

/// How far the light round the cards reaches (0 to 1), `since` seconds in.
fn reach(since: f64) -> f32 {
    let t = (since / LONG) as f32;
    (t / RISES).min((1.0 - t) / (1.0 - RISES)).clamp(0.0, 1.0)
}

/// The gold light round a card at `rest`, which lies under it.
pub(in crate::shell::games) fn glow(painter: &Painter, places: &Places, rest: Rect, since: f64) {
    let reach = reach(since);
    if reach > 0.0 {
        let card = places.area(rest);
        // The page's 16 units are how far the light is soft to one side.
        let blur = places.len(32.0 * reach).round().min(255.0) as u8;
        let light = Shadow { offset: [0, 0], blur, spread: places.len(3.0 * reach).round() as u8, color: GOLD };
        painter.add(light.as_shape(card, card.width() * 0.09));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_glow_rises_fast_and_goes_slowly() {
        assert_eq!((reach(0.0), reach(1.2), reach(5.0)), (0.0, 0.0, 0.0));
        assert!((reach(0.36) - 1.0).abs() < 1e-3 && reach(0.18) > 0.45 && reach(0.8) < reach(0.5));
    }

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
