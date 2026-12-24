//! Brick by Brick's pictures: the upgrades' line icons, in the colour the
//! caller says, and the village's igloos, landmarks, brick stack and snow
//! globes as 3D stickers.

use eframe::egui::{vec2, Color32, Painter, Pos2, Rect, Vec2};

use crate::{
    buddy::paint_warmth,
    sprite::{self, hex, Pose},
    sticker::{self, Sticker},
};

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

/// An igloo `width` wide, its bottom middle on `foot`. `lamp`: lit, seen as a
/// glow in its door.
pub fn paint_hut(painter: &Painter, foot: Pos2, width: f32, lamp: Option<Color32>, alpha: f32) {
    let what = Sticker::Hut;
    let size = what.size() * (width / what.size().x);
    let rect = Rect::from_min_size(foot - vec2(size.x / 2.0, size.y - 2.0), size);
    sticker::paint_in(painter, rect, what, Pose { alpha, ..Pose::default() });
    if let Some(color) = lamp {
        // Low in the doorway.
        let at = rect.min + vec2(0.562, 0.78) * size;
        paint_warmth(painter, Rect::from_center_size(at, Vec2::splat(width * 0.26)), color, 0.9, alpha);
        painter.circle_filled(at, (width * 0.022).max(1.4), color.gamma_multiply(alpha));
    }
}

/// A lantern on its post, its light the colour of this Winter.
pub fn paint_lantern(painter: &Painter, foot: Pos2, height: f32, color: Color32, alpha: f32) {
    let what = Sticker::Lantern;
    let head = foot - vec2(0.0, height * 0.82);
    paint_warmth(painter, Rect::from_center_size(head, Vec2::splat(height * 0.72)), color, 0.75, alpha);
    sticker::stand(painter, foot + vec2(0.0, 2.0), height * 1.08, what, Pose { alpha, ..Pose::default() });
}

pub fn paint_stack(painter: &Painter, foot: Pos2, height: f32) {
    sticker::stand(painter, foot + vec2(0.0, 2.0), height * 0.94, Sticker::BrickStack, Pose::default());
}

/// How much taller the half wall's picture is than the wall that was drawn:
/// its dome has begun to rise.
pub const WALL_RISE: f32 = 1.65;

/// How far above its foot the foreman's seat is, for a wall of this height.
pub fn wall_seat(height: f32) -> f32 {
    height * WALL_RISE * 0.56
}

/// The half-built wall the foreman sits on.
pub fn paint_half_wall(painter: &Painter, foot: Pos2, height: f32) {
    sticker::stand(painter, foot + vec2(0.0, 1.0), height * WALL_RISE, Sticker::HalfWall, Pose::default());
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

    fn sticker(self) -> Sticker {
        match self {
            Place::FishingHut => Sticker::PlaceFishingHut,
            Place::Depot => Sticker::PlaceDepot,
            Place::Cocoa => Sticker::PlaceCocoa,
            Place::Rink => Sticker::PlaceRink,
            Place::Lighthouse => Sticker::PlaceLighthouse,
            Place::HotSpring => Sticker::PlaceHotSpring,
            Place::Tower => Sticker::PlaceTower,
        }
    }

    /// Its picture's width over its height.
    pub fn shape(self) -> f32 {
        let size = self.sticker().size();
        size.x / size.y
    }
}

/// A landmark, its bottom middle on `foot`, `height` points tall.
pub fn paint_place(painter: &Painter, foot: Pos2, height: f32, what: Place, alpha: f32) {
    sticker::stand(painter, foot + vec2(0.0, 2.0), height, what.sticker(), Pose { alpha, ..Pose::default() });
}

/// How tall each landmark stands next to the others (the tower is the tallest).
pub fn place_height(what: Place) -> f32 {
    match what {
        Place::FishingHut | Place::Cocoa => 52.0,
        Place::Depot => 46.0,
        Place::Rink => 34.0,
        Place::Lighthouse => 84.0,
        Place::HotSpring => 42.0,
        Place::Tower => 104.0,
    }
}

pub fn paint_globe(painter: &Painter, rect: Rect) {
    sticker::paint(painter, rect, Sticker::SnowGlobe);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_draws() {
        let c = Color32::from_rgb(1, 200, 250);
        let icons = [Icon::Brick, Icon::Star, Icon::Snowman, Icon::Lemmings, Icon::Sled, Icon::Saw, Icon::Walrus, Icon::Kiln, Icon::Mitten, Icon::Pick];
        for art in icons.map(|i| icon_art(i, c)) {
            let size = [art.size.x as u32, art.size.y as u32];
            let rgba = sprite::render([0.0, 0.0, art.size.x, art.size.y], &art.lines(), size).unwrap_or_else(|| panic!("{}: bad SVG", art.key));
            assert!(rgba.chunks(4).filter(|p| p[3] > 0).count() > 40, "{}", art.key);
        }
    }
}
