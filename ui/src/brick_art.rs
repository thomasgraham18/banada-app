//! Brick by Brick's drawings, as on its board: line icons, the village's
//! igloos and landmarks, the brick stack and the snow globes. The caller says
//! which colour the lines are (`look()`'s or `accent()`, or a status colour).

use eframe::egui::{vec2, Color32, Painter, Pos2, Rect, Vec2};

use crate::sprite::{self, hex, Pose};

/// Draw `body` (lines in `color`, not filled) in a box of `size` units.
struct Art {
    key: String,
    size: Vec2,
    color: Color32,
    line: f32,
    body: String,
}

impl Art {
    fn lines(&self) -> String {
        format!(
            r##"<g fill="none" stroke="{}" stroke-width="{}" stroke-linecap="round" stroke-linejoin="round">{}</g>"##,
            hex(self.color),
            self.line,
            self.body
        )
    }

    fn paint(&self, painter: &Painter, rect: Rect, blur: f32, alpha: f32) {
        let key = format!("brick-{}{}~{blur}", self.key, hex(self.color));
        let view = [0.0, 0.0, self.size.x, self.size.y];
        sprite::paint(painter, &key, view, blur * 3.0 + 3.0, rect, Pose { alpha, ..Pose::default() }, |f| f.glow(blur, self.color, &self.lines()));
    }

    /// Standing with its bottom middle on `foot`, `height` points tall.
    fn stand(&self, painter: &Painter, foot: Pos2, height: f32, alpha: f32) {
        let size = self.size * (height / self.size.y);
        self.paint(painter, Rect::from_min_size(foot - vec2(size.x / 2.0, size.y), size), 4.0, alpha);
    }
}

// ----------------------------------------------------------------- Icons ---

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Brick,
    Star,
    Snowman,
    Lemmings,
    Sled,
    Saw,
    Walrus,
    Kiln,
    Mitten,
    Pick,
}

fn icon_art(icon: Icon, color: Color32) -> Art {
    let (key, body) = match icon {
        Icon::Brick => ("brick", r#"<path d="M3 8 L12 4 L21 8 V16 L12 20 L3 16 Z"/><path d="M3 8 L12 12 L21 8 M12 12 V20"/>"#),
        Icon::Star => ("star", r#"<path d="M12 2 L14 10 L22 12 L14 14 L12 22 L10 14 L2 12 L10 10 Z"/>"#),
        Icon::Snowman => ("snowman", r#"<circle cx="12" cy="7" r="4"/><circle cx="12" cy="16.5" r="5.5"/><path d="M6.5 13 L3 10 M17.5 13 L21 10"/>"#),
        Icon::Lemmings => ("lemmings", r#"<ellipse cx="12" cy="14" rx="8" ry="6"/><circle cx="7" cy="8.5" r="2"/><circle cx="17" cy="8.5" r="2"/><path d="M10 15 h4"/>"#),
        Icon::Sled => ("sled", r#"<path d="M3 17 H18 Q22 17 21 13"/><path d="M5 17 V11 H16 V17 M5 11 L3 8"/>"#),
        Icon::Saw => ("saw", r#"<path d="M3 6 H21 V10 L19 12 L17 10 L15 12 L13 10 L11 12 L9 10 L7 12 L5 10 L3 12 Z"/><path d="M12 12 V21"/>"#),
        Icon::Walrus => ("walrus", r#"<circle cx="12" cy="10" r="7"/><path d="M9 14 L8 21 M15 14 L16 21"/><path d="M7 5 H17"/>"#),
        Icon::Kiln => ("kiln", r#"<path d="M5 21 V12 A7 7 0 0 1 19 12 V21 Z"/><path d="M9 21 V16 A3 3 0 0 1 15 16 V21"/><path d="M4 5 Q12 0 20 5"/>"#),
        Icon::Mitten => ("mitten", r#"<path d="M7 21 V10 Q7 4 12 4 Q17 4 17 10 V21 Z"/><path d="M7 13 Q2 12 4 8"/><path d="M7 17 H17"/>"#),
        Icon::Pick => ("pick", r#"<path d="M4 10 Q12 2 20 10"/><path d="M12 6 V21 M10 21 H14"/>"#),
    };
    Art { key: key.into(), size: vec2(24.0, 24.0), color, line: 1.8, body: body.into() }
}

pub fn paint_icon(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    icon_art(icon, color).paint(painter, rect, 2.5, 1.0);
}

// --------------------------------------------------------------- Village ---

fn hut(color: Color32, door: Color32, lamp: Option<Color32>) -> Art {
    let lamp_svg = lamp.map_or(String::new(), |l| format!(r##"<circle cx="50" cy="20" r="4" fill="{0}" stroke="{0}"/>"##, hex(l)));
    Art {
        key: format!("hut{}{}", hex(door), lamp.map_or(String::new(), hex)),
        size: vec2(100.0, 58.0),
        color,
        line: 2.0,
        body: format!(
            r##"<path d="M6 56 A44 44 0 0 1 94 56 Z"/><path d="M22 56 A28 28 0 0 1 78 56" opacity=".45"/><path d="M40 56 V44 A10 10 0 0 1 60 44 V56" stroke="{}"/>{lamp_svg}"##,
            hex(door)
        ),
    }
}

/// An igloo `width` wide, its bottom middle on `foot`. `lamp`: lit.
pub fn paint_hut(painter: &Painter, foot: Pos2, width: f32, color: Color32, door: Color32, lamp: Option<Color32>, alpha: f32) {
    hut(color, door, lamp).stand(painter, foot, width * 0.58, alpha);
}

fn lantern(color: Color32) -> Art {
    Art { key: "lantern".into(), size: vec2(14.0, 46.0), color, line: 1.8, body: r#"<path d="M7 45 V12"/><rect x="2" y="2" width="10" height="10"/>"#.into() }
}

pub fn paint_lantern(painter: &Painter, foot: Pos2, height: f32, color: Color32, alpha: f32) {
    lantern(color).stand(painter, foot, height, alpha);
}

fn stack(color: Color32) -> Art {
    let body: String = (0..3)
        .flat_map(|r| (0..3 - i32::from(r > 1)).map(move |i| format!(r#"<rect x="{}" y="{}" width="20" height="12"/>"#, 4 + (r % 2) * 6 + i * 22, 44 - r * 14)))
        .collect();
    Art { key: "stack".into(), size: vec2(84.0, 60.0), color, line: 1.8, body }
}

pub fn paint_stack(painter: &Painter, foot: Pos2, height: f32, color: Color32) {
    stack(color).stand(painter, foot, height, 1.0);
}

/// The half-built wall the foreman sits on: two courses, the top one stopping
/// short, and one block more where the dome begins to curve.
fn half_wall(color: Color32) -> Art {
    let body = r#"<rect x="3" y="18" width="24" height="14"/><rect x="29" y="18" width="24" height="14"/><rect x="55" y="18" width="24" height="14"/><rect x="11" y="2" width="28" height="14"/><rect x="41" y="2" width="26" height="14"/><rect x="69" y="4" width="12" height="12"/>"#;
    Art { key: "half-wall".into(), size: vec2(84.0, 34.0), color, line: 1.8, body: body.into() }
}

/// How far above its foot the foreman's seat is, for a wall of this height.
pub fn wall_seat(height: f32) -> f32 {
    height * (34.0 - 2.0) / 34.0
}

pub fn paint_half_wall(painter: &Painter, foot: Pos2, height: f32, color: Color32) {
    half_wall(color).stand(painter, foot, height, 1.0);
}

/// The landmarks that aren't igloos or lanterns.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    FishingHut,
    Depot,
    Cocoa,
    Rink,
    Lighthouse,
    HotSpring,
    Tower,
}

impl Place {
    pub const ALL: [Place; 7] = [Place::FishingHut, Place::Depot, Place::Cocoa, Place::Rink, Place::Lighthouse, Place::HotSpring, Place::Tower];

    /// Its drawing's width over its height.
    pub fn shape(self) -> f32 {
        let size = place(self, Color32::WHITE).size;
        size.x / size.y
    }
}

fn place(what: Place, color: Color32) -> Art {
    let (key, w, h, body) = match what {
        Place::FishingHut => ("fishing", 60.0, 52.0, r#"<path d="M8 50 V24 L26 10 L44 24 V50 Z"/><path d="M4 27 L26 9 L48 27"/><path d="M20 50 V36 H32 V50"/><path d="M50 50 V16 L58 24 M58 24 V40"/><path d="M55 44 Q58 40 58 44 Q58 48 55 44"/>"#),
        Place::Depot => ("depot", 68.0, 46.0, r#"<path d="M4 44 V18 L34 4 L64 18 V44"/><path d="M4 44 H64"/><path d="M16 38 H48 Q56 38 54 30"/><path d="M20 38 V30 H44 V38 M20 30 L15 25"/>"#),
        Place::Cocoa => ("cocoa", 56.0, 52.0, r#"<path d="M6 16 H50 L46 6 H10 Z"/><path d="M6 16 Q11 24 17 16 Q22 24 28 16 Q34 24 39 16 Q45 24 50 16"/><path d="M10 20 V50 M46 20 V50 M6 36 H50"/><path d="M22 36 V28 H32 V36 M32 30 Q37 30 36 33 Q35 35 32 34"/><path d="M25 25 Q23 23 26 21 M30 25 Q28 23 31 21"/>"#),
        Place::Rink => ("rink", 76.0, 34.0, r#"<ellipse cx="38" cy="24" rx="35" ry="9"/><path d="M5 24 V10 M71 24 V10 M5 10 Q38 22 71 10"/><path d="M22 25 Q34 18 44 26 T58 23" opacity=".6"/>"#),
        Place::Lighthouse => ("lighthouse", 52.0, 84.0, r#"<path d="M15 82 L20 28 H32 L37 82 Z"/><path d="M17 64 L35 56 M19 46 L33 40" opacity=".6"/><path d="M18 28 H34 M20 28 V16 H32 V28 M18 16 L26 8 L34 16 Z"/><path d="M38 19 L50 15 M38 25 L50 29 M14 19 L2 15 M14 25 L2 29"/>"#),
        Place::HotSpring => ("spring", 66.0, 42.0, r#"<ellipse cx="33" cy="32" rx="30" ry="9"/><path d="M10 32 Q18 28 26 32 T42 32 T56 31" opacity=".6"/><path d="M20 22 Q15 17 20 12 Q25 7 20 2 M34 22 Q29 17 34 12 Q39 7 34 2 M48 22 Q43 17 48 12 Q53 7 48 2"/>"#),
        Place::Tower => ("tower", 64.0, 104.0, r#"<path d="M22 102 L29 34 H35 L42 102"/><path d="M25 74 H39 M27 54 H37"/><path d="M32 34 V14"/><circle cx="32" cy="10" r="4"/><path d="M4 40 Q14 12 32 26 T60 14 M8 52 Q20 28 32 42 T56 30"/>"#),
    };
    Art { key: key.into(), size: vec2(w, h), color, line: 2.0, body: body.into() }
}

/// A landmark, its bottom middle on `foot`, `height` points tall.
pub fn paint_place(painter: &Painter, foot: Pos2, height: f32, what: Place, color: Color32, alpha: f32) {
    place(what, color).stand(painter, foot, height, alpha);
}

/// How tall each landmark stands next to the others (the tower is the tallest).
pub fn place_height(what: Place) -> f32 {
    place(what, Color32::WHITE).size.y
}

fn globe(color: Color32, base: Color32) -> Art {
    Art {
        key: format!("globe{}", hex(base)),
        size: vec2(64.0, 72.0),
        color,
        line: 2.0,
        body: format!(
            r##"<circle cx="32" cy="30" r="27"/><path d="M19 47 A13 13 0 0 1 45 47 Z M28 47 V43 A4 4 0 0 1 36 43 V47"/><path d="M11 47 Q32 43 53 47" opacity=".5"/><g fill="{0}" stroke="none"><circle cx="18" cy="22" r="1.4"/><circle cx="30" cy="13" r="1.4"/><circle cx="44" cy="20" r="1.4"/><circle cx="38" cy="30" r="1.1"/><circle cx="23" cy="34" r="1.1"/></g><path d="M14 58 H50 L54 69 H10 Z" stroke="{0}"/>"##,
            hex(base)
        ),
    }
}

pub fn paint_globe(painter: &Painter, rect: Rect, color: Color32, base: Color32) {
    let art = globe(color, base);
    let k = (rect.width() / art.size.x).min(rect.height() / art.size.y);
    art.paint(painter, Rect::from_center_size(rect.center(), art.size * k), 3.0, 1.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_draws() {
        let c = Color32::from_rgb(1, 200, 250);
        let icons = [Icon::Brick, Icon::Star, Icon::Snowman, Icon::Lemmings, Icon::Sled, Icon::Saw, Icon::Walrus, Icon::Kiln, Icon::Mitten, Icon::Pick];
        let mut all: Vec<Art> = icons.map(|i| icon_art(i, c)).into();
        all.extend(Place::ALL.map(|p| place(p, c)));
        all.extend([hut(c, c, Some(c)), hut(c, c, None), lantern(c), stack(c), globe(c, c)]);
        for art in all {
            let size = [art.size.x as u32, art.size.y as u32];
            let rgba = sprite::render([0.0, 0.0, art.size.x, art.size.y], &art.lines(), size).unwrap_or_else(|| panic!("{}: bad SVG", art.key));
            assert!(rgba.chunks(4).filter(|p| p[3] > 0).count() > 40, "{}", art.key);
        }
    }
}
