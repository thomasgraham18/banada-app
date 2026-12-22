//! The drawings of the four questions before a buddy hatches, path for path
//! from the approved boards ("Buddy personality quiz").

use banada_core::quiz::Grab;
use eframe::egui::{pos2, vec2, Color32, Painter, Pos2, Rect, Vec2};

use crate::{
    paint,
    sprite::{self, hex, Pose},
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

    fn art(self) -> &'static str {
        match self {
            Thing::Cat => r##"<path d="M30 52 L33 18 L52 38 Q60 35 68 38 L87 18 L90 52 Q92 92 60 96 Q28 92 30 52 Z"/><circle cx="48" cy="60" r="2.3" fill="currentColor" stroke="none"/><circle cx="72" cy="60" r="2.3" fill="currentColor" stroke="none"/><path d="M57 70 L60 74 L63 70 Z" stroke="ACC"/><path d="M48 76 L26 72 M48 80 L26 86 M72 76 L94 72 M72 80 L94 86" stroke-width="1.4" fill="none"/>"##,
            Thing::Dog => r##"<path d="M40 34 Q16 34 20 72 Q28 76 38 62 Z"/><path d="M80 34 Q104 34 100 72 Q92 76 82 62 Z"/><path d="M36 42 Q60 22 84 42 Q90 82 60 96 Q30 82 36 42 Z"/><ellipse cx="60" cy="78" rx="13" ry="10" stroke-width="1.6"/><ellipse cx="60" cy="72" rx="4.5" ry="3.2" fill="ACC" stroke="ACC"/><circle cx="49" cy="56" r="2.3" fill="currentColor" stroke="none"/><circle cx="71" cy="56" r="2.3" fill="currentColor" stroke="none"/><path d="M56 87 Q60 95 64 87" stroke="#ff8a7a" stroke-width="1.6" fill="none"/>"##,
            Thing::Mitten => r##"<path d="M42 66 Q26 62 28 50 Q32 40 44 50"/><path d="M44 96 V50 Q44 30 62 30 Q80 30 80 50 V96 Z"/><path d="M40 96 H84 V106 H40 Z" stroke="ACC"/><path d="M52 58 h20 M52 68 h20" stroke-width="1.4" opacity=".6"/>"##,
            Thing::Rod => r##"<path d="M22 102 L90 18" fill="none"/><path d="M90 18 Q104 40 98 74" fill="none" stroke-width="1.4"/><path d="M98 74 q-5 6 -1 11 q5 -1 3 -6" stroke="ACC" fill="none"/><circle cx="36" cy="84" r="7"/><path d="M36 84 l4 -3" fill="none"/>"##,
            Thing::Compass => r##"<circle cx="60" cy="62" r="32"/><circle cx="60" cy="62" r="25" stroke-width="1.2" opacity=".5"/><path d="M60 40 L67 62 L53 62 Z" stroke="ACC"/><path d="M53 62 L60 84 L67 62"/><path d="M60 24 v6 M60 94 v6 M22 62 h6 M92 62 h6" fill="none"/><circle cx="60" cy="22" r="4"/>"##,
            Thing::Cocoa => r##"<path d="M32 48 H80 V88 Q80 100 68 100 H44 Q32 100 32 88 Z"/><path d="M80 58 Q96 58 96 70 Q96 82 80 82" fill="none"/><path d="M46 40 Q40 32 48 24 M58 40 Q52 32 60 24 M70 40 Q64 32 72 24" stroke="ACC" fill="none"/><path d="M40 62 h32" stroke-width="1.4" opacity=".6"/>"##,
        }
    }

    /// Its line colour and its second one.
    fn colours(self) -> (Color32, Color32) {
        match self {
            Thing::Cat => (crate::pal::violet(), crate::pal::amber()),
            Thing::Dog => (crate::pal::amber(), crate::pal::cyan()),
            _ => (crate::pal::cyan(), crate::pal::amber()),
        }
    }

    pub fn paint(self, painter: &Painter, rect: Rect, pose: Pose) {
        let (color, second) = self.colours();
        let width = (2.2 * 90.0 / rect.width()).clamp(2.2, 5.0);
        sprite::paint(painter, &format!("thing{self:?}"), [0.0, 0.0, 120.0, 120.0], 20.0, rect, pose, |f| {
            let line = hex(color);
            let shapes = self.art().replace("ACC", &hex(second)).replace("currentColor", &line);
            f.glow(6.0, color, &format!(r##"<g fill="{GROUND_HEX}" stroke="{line}" stroke-width="{width:.1}" stroke-linecap="round" stroke-linejoin="round">{shapes}</g>"##))
        });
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

/// The ice block in the corner, with a crack for each answer (0 to 4).
pub fn paint_answered_ice(painter: &Painter, rect: Rect, answered: usize) {
    const CRACKS: [&str; 4] = ["M50 14 L44 34 L56 46", "M56 46 L48 62 L58 78", "M56 46 L72 52 L80 44", "M48 62 L30 66 L24 58"];
    let n = answered.min(4);
    let color = if n == 4 { crate::pal::amber() } else { crate::pal::cyan() };
    sprite::paint(painter, &format!("quiz-ice{n}"), [0.0, 0.0, 100.0, 100.0], 38.0, rect, Pose::default(), |f| {
        let cracks: String = CRACKS[..n].iter().map(|d| format!(r#"<path d="{d}" stroke="{}" stroke-width="2"/>"#, hex(crate::pal::amber()))).collect();
        let art = format!(
            r#"<g fill="none" stroke="{}" stroke-width="2.4" stroke-linejoin="round" stroke-linecap="round"><path d="M50 8 L86 28 V72 L50 92 L14 72 V28 Z"/><path d="M14 28 L50 48 L86 28 M50 48 V92" opacity=".5"/>{cracks}</g>"#,
            hex(crate::pal::cyan())
        );
        f.glow(4.0 + 2.0 * n as f32, color, &art)
    });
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
    fn everything_to_choose_draws() {
        for thing in [Thing::Cat, Thing::Dog, Thing::Mitten, Thing::Rod, Thing::Compass, Thing::Cocoa] {
            let art = thing.art().replace("ACC", "#fff").replace("currentColor", "#fff");
            let svg = format!(r##"<g fill="none" stroke="#fff" stroke-width="2">{art}</g>"##);
            let rgba = sprite::render([0.0, 0.0, 120.0, 120.0], &svg, [60, 60]).expect("valid SVG");
            assert!(rgba.chunks(4).filter(|p| p[3] > 0).count() > 150, "{thing:?}");
        }
    }

    #[test]
    fn the_dial_is_the_boards() {
        let at = |i: f32| (sky_stop(i).x.round(), sky_stop(i).y.round());
        assert_eq!([at(0.0), at(1.0), at(2.0), at(5.0)], [(130.0, 230.0), (168.0, 112.0), (268.0, 40.0), (530.0, 230.0)]);
    }
}
