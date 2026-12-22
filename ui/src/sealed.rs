//! A buddy's later stages, kept secret: a broken neon signal of something,
//! sealed in frosted ice. Drawn so that nothing of the real stage (its size,
//! its extras, its name) can be read from it, not even while it flickers.

use banada_core::buddy::{Buddy, Stage};
use eframe::egui::{pos2, vec2, Align2, Color32, Painter, Pos2, Rect, Stroke, Vec2};

use crate::{
    buddy::Dressed,
    buddy3d,
    fonts::mono_bold,
    look,
    sprite::{self, hex, Pose},
    };

/// Seconds between the small changes of the signal, and between flickers.
const TICK: f64 = 0.45;
const FLICKER_EVERY: f64 = 7.0;
const FLICKER: f64 = 0.22;
/// The signal is cut in this many strips, each out of place on its own.
const STRIPS: usize = 9;
const SIGNS: &[u8] = b"#%&/<>=+*?$@";

/// Numbers that look random, the same for the same question.
fn noise(seed: u32, tick: u64, i: usize) -> f32 {
    let mut x = u64::from(seed) ^ (tick << 20) ^ ((i as u64) << 8) ^ 0x9e37_79b9_7f4a_7c15;
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((x ^ (x >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}

/// The state of the signal at `time`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Signal {
    seed: u32,
    tick: u64,
    flicker: bool,
}

impl Signal {
    pub fn at(seed: u32, time: f64) -> Signal {
        let into = (time + f64::from(seed) * 2.9).rem_euclid(FLICKER_EVERY);
        let flicker = into < FLICKER;
        // Faster while it flickers.
        let tick = if flicker { (time / 0.05) as u64 } else { (time / TICK) as u64 };
        Signal { seed, tick, flicker }
    }

    /// Nothing moves (animations are off).
    pub fn still(seed: u32) -> Signal {
        Signal { seed, tick: 3, flicker: false }
    }

    /// Seconds until it looks different.
    pub fn next(self) -> f64 {
        if self.flicker { 0.05 } else { 0.2 }
    }

    /// What stands where its name would: always six signs, never letters.
    fn name(self) -> [char; 6] {
        std::array::from_fn(|i| SIGNS[(noise(self.seed, self.tick / 2, 100 + i) * SIGNS.len() as f32) as usize % SIGNS.len()] as char)
    }
}

/// The scrambled name, its colours split, around `middle`.
pub fn paint_name(painter: &Painter, middle: Pos2, size: f32, signal: Signal) {
    let step = size * 0.72;
    let split = if signal.flicker { 3.0 } else { 1.2 };
    for (i, c) in signal.name().into_iter().enumerate() {
        let at = middle + vec2((i as f32 - 2.5) * step, 0.0);
        // Now and then a sign is only a block.
        if noise(signal.seed, signal.tick / 2, 200 + i) < 0.3 {
            let block = Rect::from_center_size(at, vec2(step * 0.8, size * 0.8));
            painter.rect_filled(block.translate(vec2(-split, 0.0)), 0, crate::pal::error().gamma_multiply(0.45));
            painter.rect_filled(block.translate(vec2(split, 0.0)), 0, crate::pal::cyan().gamma_multiply(0.45));
            continue;
        }
        for (x, color) in [(-split, crate::pal::error().gamma_multiply(0.8)), (split, crate::pal::cyan().gamma_multiply(0.8)), (0.0, crate::pal::warm_white().gamma_multiply(0.75))] {
            painter.text(at + vec2(x, 0.0), Align2::CENTER_CENTER, c, mono_bold(size), color);
        }
    }
}

/// One colour of the signal: the shape of the little one it was, in one colour.
fn ghost(painter: &Painter, buddy: Buddy, color: Color32, rect: Rect, alpha: f32) {
    let key = format!("ghost/{}/{}", buddy.species.word(), hex(color));
    let pose = Pose { alpha, ..Pose::default() };
    sprite::paint_pixels(painter, &key, rect.width() * 0.4, rect, pose, |[side, _]| {
        let young = Dressed { stage: Stage::Hatchling, ..Dressed::plain(buddy) };
        let (mut rgba, _) = buddy3d::picture(&young, side, false, None)?;
        for p in rgba.as_chunks_mut::<4>().0 {
            // Its own light and dark, faintly.
            let light = 0.45 + 0.55 * f32::from(p[0].max(p[1]).max(p[2])) / 255.0;
            let a = f32::from(p[3]) / 255.0;
            *p = [color.r(), color.g(), color.b(), 255].map(|c| (f32::from(c) * light * a) as u8);
        }
        Some(rgba)
    });
}

/// A frozen stage in `rect` (square). `crack`: how much the player's pointer
/// has cracked the ice, 0 to 1. `strain`: 0, or up to 1 just before it bursts.
pub fn paint_frozen(painter: &Painter, buddy: Buddy, rect: Rect, signal: Signal, crack: f32, strain: f32) {
    let k = rect.width() / 100.0;
    let shake = if strain > 0.0 { (noise(signal.seed, signal.tick, 50) - 0.5) * 7.0 * strain } else { 0.0 };
    let rect = rect.translate(vec2(shake, 0.0));

    // The signal, strip by strip: each strip slips sideways, and the red and
    // the cyan of it slip apart.
    let inner = Rect::from_center_size(rect.center() + vec2(0.0, 2.0 * k), Vec2::splat(62.0 * k));
    let wild = if signal.flicker { 2.2 } else { 1.0 + 1.5 * strain };
    let alpha = (if signal.flicker { 1.0 } else { 0.85 }) + 0.15 * strain;
    let high = inner.height() / STRIPS as f32;
    for i in 0..STRIPS {
        let top = inner.top() + high * i as f32;
        let strip = Rect::from_x_y_ranges(rect.x_range(), top..=top + high);
        // Some strips are lost altogether, never the same ones for long.
        if noise(signal.seed, signal.tick, i) < 0.24 {
            continue;
        }
        let painter = painter.with_clip_rect(strip.intersect(painter.clip_rect()));
        let slip = (noise(signal.seed, signal.tick, 20 + i) - 0.5) * 20.0 * k * wild;
        let split = (1.6 + 2.4 * noise(signal.seed, signal.tick, 40 + i)) * k * wild;
        for (x, color, a) in [(-split, crate::pal::error(), 1.0), (split, crate::pal::cyan(), 1.0), (0.0, crate::pal::violet(), 0.7)] {
            ghost(&painter, buddy, color, inner.translate(vec2(slip + x, 0.0)), alpha.min(1.0) * a);
        }
    }
    // Scanlines, in the ground's colour.
    let mut y = inner.top() - 6.0;
    while y < inner.bottom() + 6.0 {
        painter.hline((rect.left() + 14.0 * k)..=(rect.right() - 14.0 * k), y, Stroke::new(1.3, look().ground.gamma_multiply(0.6)));
        y += 4.0;
    }

    // The ice over it: the block from the first meeting, but frosted.
    sprite::paint(painter, "frozen", [0.0, 0.0, 100.0, 100.0], 24.0, rect, Pose::default(), |f| {
        let c = hex(crate::pal::cyan());
        f.glow(
            6.0,
            crate::pal::cyan(),
            &format!(
                r##"<linearGradient id="frost" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#cfefff" stop-opacity=".34"/><stop offset=".45" stop-color="{c}" stop-opacity=".12"/><stop offset="1" stop-color="#b49cff" stop-opacity=".24"/></linearGradient><g stroke-linejoin="round" stroke-linecap="round"><path d="M50 8 L86 28 V72 L50 92 L14 72 V28 Z" fill="url(#frost)" stroke="{c}" stroke-width="2"/><path d="M50 8 L86 28 L50 48 L14 28 Z" fill="#cfefff" fill-opacity=".13" stroke="none"/><g fill="none" stroke="{c}"><path d="M14 28 L50 48 L86 28 M50 48 V92" stroke-width="1.4" opacity=".4"/><g stroke="#dff6ff" stroke-width="1" opacity=".55"><path d="M20 36 l7 9 M20 43 l5 6 M27 38 l5 8 M80 60 l-7 6 M80 66 l-5 5 M73 58 l-4 7 M44 15 l6 3 M57 15 l-5 5 M38 21 l8 2"/><path d="M22 62 l6 4 M25 60 v8 M22 67 l6 -4 M70 38 l6 4 M73 36 v8 M70 43 l6 -4"/></g></g></g>"##
            ),
        )
    });
    for (n, d, shown) in [
        (1, "M50 8 L46 20 L53 30 L47 41 L51 50", crack.max(strain * 3.0)),
        (2, "M53 30 L66 37 L70 50 M47 41 L33 45 L28 58", strain * 3.0 - 1.0),
        (3, "M51 50 L45 62 L54 74 L50 92 M70 50 L82 55 M28 58 L17 60 M45 62 L36 76", strain * 3.0 - 2.0),
    ] {
        let pose = Pose { alpha: shown.clamp(0.0, 1.0), ..Pose::default() };
        sprite::paint(painter, &format!("frozen-crack{n}"), [0.0, 0.0, 100.0, 100.0], 10.0, rect, pose, |f| {
            f.glow(3.0, crate::pal::warm_white(), &format!(r##"<path d="{d}" fill="none" stroke="#fff3e0" stroke-width="1.3" stroke-linejoin="round" stroke-linecap="round"/>"##))
        });
    }
}

/// The pieces of the block flying off, `t` 0 (just burst) to 1 (gone).
pub fn paint_burst(painter: &Painter, rect: Rect, t: f32) {
    let k = rect.width() / 100.0;
    let at = |x: f32, y: f32| rect.min + vec2(x, y) * k;
    const PIECES: [[(f32, f32); 3]; 9] = [
        [(50.0, 8.0), (86.0, 28.0), (53.0, 30.0)],
        [(50.0, 8.0), (53.0, 30.0), (14.0, 28.0)],
        [(86.0, 28.0), (86.0, 52.0), (66.0, 37.0)],
        [(14.0, 28.0), (47.0, 41.0), (14.0, 55.0)],
        [(66.0, 37.0), (86.0, 72.0), (51.0, 50.0)],
        [(47.0, 41.0), (45.0, 62.0), (14.0, 55.0)],
        [(51.0, 50.0), (86.0, 72.0), (54.0, 74.0)],
        [(45.0, 62.0), (50.0, 92.0), (14.0, 72.0)],
        [(54.0, 74.0), (86.0, 72.0), (50.0, 92.0)],
    ];
    let fade = 1.0 - t;
    for (i, piece) in PIECES.into_iter().enumerate() {
        let middle = piece.iter().fold(Vec2::ZERO, |sum, (x, y)| sum + vec2(*x, *y)) / 3.0;
        let away = (middle - vec2(50.0, 50.0)).normalized();
        // Out fast, then down.
        let flown = away * (70.0 + 50.0 * noise(7, 1, i)) * t.sqrt() * k + vec2(0.0, 80.0 * t * t * k);
        let turn = eframe::egui::emath::Rot2::from_angle((noise(7, 2, i) - 0.5) * 5.0 * t);
        let points: Vec<Pos2> = piece.iter().map(|(x, y)| at(middle.x, middle.y) + flown + turn * ((vec2(*x, *y) - middle) * k * (1.0 - 0.4 * t))).collect();
        painter.add(eframe::egui::Shape::convex_polygon(points.clone(), crate::pal::cyan().gamma_multiply(0.12 * fade), Stroke::NONE));
        crate::paint::neon_closed(painter, points, 1.5, crate::pal::cyan().gamma_multiply(fade));
    }
    // One quick flash.
    let flash = (1.0 - t * 4.0).max(0.0);
    if flash > 0.0 {
        painter.circle_filled(pos2(rect.center().x, rect.center().y), rect.width() * (0.3 + t), crate::pal::warm_white().gamma_multiply(0.35 * flash));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_never_shows_letters_and_keeps_changing() {
        let names: Vec<_> = (0..200).map(|i| Signal::at(3, f64::from(i) * 0.1).name()).collect();
        assert!(names.iter().flatten().all(|c| !c.is_alphanumeric()));
        assert!(names.windows(2).filter(|w| w[0] != w[1]).count() > 10);
    }

    #[test]
    fn it_flickers_rarely_and_briefly() {
        let lit = (0..7000).filter(|i| Signal::at(2, f64::from(*i) * 0.01).flicker).count();
        // 0.22 of every 7 seconds.
        assert!((180..=260).contains(&lit), "{lit}");
        assert_eq!(Signal::still(2), Signal::still(2));
    }

    #[test]
    fn the_noise_spreads_out() {
        let all: Vec<f32> = (0..400).map(|i| noise(1, i, 4)).collect();
        assert!(all.iter().all(|n| (0.0..1.0).contains(n)));
        assert!((all.iter().sum::<f32>() / 400.0 - 0.5).abs() < 0.08);
    }
}

#[cfg(test)]
mod scale_tests {
    use super::*;
    use eframe::egui;

    #[test]
    fn a_frozen_stage_draws_at_125_percent_wherever_it_sits() {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(1.25);
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 900.0))), max_texture_side: Some(8192), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| {
            let buddy = Buddy::of("a test install");
            for i in 0..40 {
                let at = Pos2::new(7.4 + 0.37 * i as f32, 22.94 + 1.147 * i as f32);
                ghost(ui.painter(), buddy, Color32::WHITE, Rect::from_min_size(at, Vec2::splat(18.0 + 4.0 * (i % 6) as f32)), 1.0);
            }
        });
        out.textures_delta.clear();
    }
}
