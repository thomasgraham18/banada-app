//! The pictures of the four questions before a buddy hatches: the things to
//! choose as neon blocks (reference/neon-village/quiz.js), the rest path for path from the approved boards
//! ("Buddy personality quiz").

use banada_core::quiz::Grab;
use eframe::egui::{pos2, vec2, Color32, Painter, Pos2, Rect, Vec2};

use crate::{
    buddy::paint_warmth,
    paint,
    sprite::{self, hex, Pose},
    sticker::{self, Sticker},
};

/// The boards' ground: `sprite::paint` puts the theme's in its place.
const GROUND_HEX: &str = "#070b1f";

/// Something to choose, 120 x 120.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Thing {
    Cat,
    Dog,
    Mitten,
    Rod,
    Compass,
    Cocoa,
}

impl Thing {
    /// What was grabbed, unless that was nothing.
    pub fn of(grab: Grab) -> Option<Thing> {
        Some(match grab {
            Grab::Hand => Thing::Mitten,
            Grab::Rod => Thing::Rod,
            Grab::Compass => Thing::Compass,
            Grab::Cocoa => Thing::Cocoa,
            Grab::Nothing => return None,
        })
    }

    fn sticker(self) -> Sticker {
        match self {
            Thing::Cat => Sticker::QuizCat,
            Thing::Dog => Sticker::QuizDog,
            Thing::Mitten => Sticker::QuizMitten,
            Thing::Rod => Sticker::QuizRod,
            Thing::Compass => Sticker::QuizCompass,
            Thing::Cocoa => Sticker::Cocoa,
        }
    }

    pub fn paint(self, painter: &Painter, rect: Rect, pose: Pose) {
        let what = self.sticker();
        sticker::paint_in(painter, sticker::fitted(rect.shrink(rect.width() * 0.04), what, 1.0), what, pose);
    }
}

/// The banana's size on the board.
pub const BANANA: Vec2 = Vec2::new(300.0, 230.0);

/// The banana, scored `score` (1 to 11): from a frown to a smile, brighter
/// all the way, sparkling from 9. `rect` has `BANANA`'s shape.
pub fn paint_banana(painter: &Painter, rect: Rect, score: u8, color: Color32) {
    // The board's 104 x 84 drawing, in the middle of its 300 x 230.
    let view_h = 104.0 * BANANA.y / BANANA.x;
    let view = [10.0, 14.0 - (view_h - 84.0) / 2.0, 104.0, view_h];
    let k = rect.width() / BANANA.x;
    sprite::paint(painter, &format!("banana{score}"), view, 48.0, rect, Pose::default(), |f| {
        let c = hex(color);
        let mouth = 77.0 + ((f32::from(score) - 5.5) * 1.1).round();
        let sparkle = if score >= 9 {
            format!(r#"<path d="M92 26 v10 M87 31 h10 M104 38 v6 M101 41 h6 M78 20 v6 M75 23 h6" stroke="{}" fill="none"/>"#, hex(crate::pal::amber()))
        } else {
            String::new()
        };
        let art = format!(
            r##"<g fill="{GROUND_HEX}" stroke="{c}" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M22 40 Q48 112 104 58 L108 52 Q56 82 28 34 Z"/><path d="M28 34 L22 24 L27 22"/><circle cx="56" cy="71" r="1.6" fill="{c}" stroke="none"/><circle cx="70" cy="70" r="1.6" fill="{c}" stroke="none"/><path d="M58 77 Q63 {mouth} 68 76" fill="none"/>{sparkle}</g>"##
        );
        f.glow((4.0 + f32::from(score)) * k, color, &art)
    });
}

/// The sky dial's size on the board.
pub const SKY: Vec2 = Vec2::new(660.0, 270.0);

/// Where a stop of the dial (0 to 5, or between two) is on the board.
pub fn sky_stop(at: f32) -> Pos2 {
    let (sin, cos) = (180.0 - 36.0 * at).to_radians().sin_cos();
    pos2(330.0 + 200.0 * cos, 230.0 - 200.0 * sin)
}

/// The sky over the igloo, with the sun at `at` (0 to 5); past the sunset it
/// is the moon. `night` (0 to 1) brings the stars out. `rect` has `SKY`'s
/// shape.
pub fn paint_sky(painter: &Painter, rect: Rect, at: f32, night: f32) {
    let k = rect.width() / SKY.x;
    let place = |p: Pos2| rect.min + p.to_vec2() * k;
    let part = |x: f32, y: f32, w: f32, h: f32| ([x, y, w, h], Rect::from_min_size(place(pos2(x, y)), vec2(w, h) * k));
    let (view, all) = part(0.0, 0.0, SKY.x, SKY.y);
    sprite::paint(painter, "sky-stars", view, 2.0, all, Pose { alpha: night, ..Pose::default() }, |_| {
        let stars: String = [(120, 60), (520, 70), (210, 30), (460, 150), (300, 90), (580, 190)]
            .map(|(x, y)| format!("M{x} {} v8 M{} {y} h8 ", y - 4, x - 4))
            .concat();
        format!(r#"<path d="{stars}" fill="none" stroke="{}" stroke-width="1.2" stroke-linecap="round"/>"#, hex(crate::pal::violet()))
    });
    sprite::paint(painter, "sky-arc", view, 2.0, all, Pose::default(), |_| {
        format!(r#"<path d="M130 230 A200 200 0 0 1 530 230" fill="none" stroke="{}" stroke-width="1.4" stroke-dasharray="3 7" stroke-linecap="round" opacity=".6"/>"#, hex(crate::pal::cyan()))
    });
    paint::neon_line(painter, vec![place(pos2(40.0, 230.0)), place(pos2(620.0, 230.0))], 2.5, crate::pal::violet());
    let (view, igloo) = part(270.0, 170.0, 120.0, 64.0);
    sprite::paint(painter, "sky-igloo", view, 20.0, igloo, Pose::default(), |f| {
        let line = |d: &str, c| format!(r#"<path d="{d}" fill="none" stroke="{}" stroke-width="2" stroke-linecap="round"/>"#, hex(c));
        let dome = f.glow(6.0, crate::pal::cyan(), &line("M280 230 A50 50 0 0 1 380 230", crate::pal::cyan()));
        dome + &line("M318 230 V214 A12 12 0 0 1 342 214 V230", crate::pal::coral())
    });

    let light = Rect::from_center_size(place(sky_stop(at)), Vec2::splat(72.0 * k));
    let moon = at > 3.5;
    let (key, color) = if moon { ("sky-moon", crate::pal::violet()) } else { ("sky-sun", crate::pal::amber()) };
    // Not quite 1: an unscaled picture snaps to whole pixels while it slides.
    let pose = Pose { scale: Vec2::splat(1.0001), ..Pose::default() };
    sprite::paint(painter, key, [-36.0, -36.0, 72.0, 72.0], 32.0, light, pose, |f| {
        let c = hex(color);
        let art = if moon {
            format!(r##"<path d="M6 -18 A18 18 0 1 0 14 12 A14 14 0 1 1 6 -18 Z" fill="{GROUND_HEX}" stroke="{c}" stroke-width="2.4" stroke-linecap="round"/>"##)
        } else {
            format!(r##"<circle r="16" fill="{GROUND_HEX}" stroke="{c}" stroke-width="2.4"/><path d="M0 -26 v-6 M0 26 v6 M-26 0 h-6 M26 0 h6 M-18 -18 l-4 -4 M18 18 l4 4 M18 -18 l4 -4 M-18 18 l-4 4" fill="none" stroke="{c}" stroke-width="2" stroke-linecap="round"/>"##)
        };
        f.glow(10.0, color, &art)
    });
}

/// The ice block in the corner, more cracked with each answer (0 to 4).
pub fn paint_answered_ice(painter: &Painter, rect: Rect, answered: usize) {
    if answered >= 4 {
        paint_warmth(painter, rect.expand(rect.width() * 0.25), crate::pal::amber(), 0.7, 1.0);
    }
    let what = [Sticker::IceBlock0, Sticker::IceBlock1, Sticker::IceBlock2][answered.div_ceil(2).min(2)];
    sticker::paint(painter, rect, what);
}

/// The floe's size on the board.
pub const FLOE: Vec2 = Vec2::new(760.0, 40.0);

/// The ice the four things stand on, cracked in three places. `rect` has
/// `FLOE`'s shape.
pub fn paint_floe(painter: &Painter, rect: Rect) {
    let k = rect.width() / FLOE.x;
    let at = |x: f32| rect.min + vec2(x, 14.0) * k;
    paint::neon_line(painter, vec![at(10.0), at(750.0)], 2.5, crate::pal::violet());
    sprite::paint(painter, "floe", [0.0, 0.0, FLOE.x, FLOE.y], 2.0, rect, Pose::default(), |_| {
        format!(r#"<path d="M190 14 L200 26 L192 36 M380 14 L372 24 L384 34 M570 14 L580 28 L572 38" fill="none" stroke="{}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#, hex(crate::pal::amber()))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dial_is_the_boards() {
        let at = |i: f32| (sky_stop(i).x.round(), sky_stop(i).y.round());
        assert_eq!([at(0.0), at(1.0), at(2.0), at(5.0)], [(130.0, 230.0), (168.0, 112.0), (268.0, 40.0), (530.0, 230.0)]);
    }
}
