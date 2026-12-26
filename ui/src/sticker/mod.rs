//! Places and things as pictures: 3D stickers made in Blender with their own line
//! and border, and the village's igloos and buildings in neon blocks, made by
//! reference/neon-village (`files.rs`, written by scripts/pack_places.py). A picture is opened
//! once, kept as a texture and then placed, turned, squashed or faded for free.
//! What is made of light (glows, smoke, notes, sparks) stays drawn: `neon`.
//! A thing bought in a finish gets a texture of its own for that finish, made
//! from the same picture (`finish::recolor_sticker`).

mod files;
pub mod moving;
mod small;

use eframe::egui::{
    emath::Rot2,
    epaint::{Mesh, Vertex},
    pos2, vec2, Color32, ColorImage, Context, Id, Painter, Pos2, Rect, Shape, TextureFilter, TextureHandle, TextureOptions, Vec2,
};

pub use files::Sticker;

use crate::{
    finish,
    ice::{Ice, Pond},
    smooth,
    sprite::Pose,
};

/// A sticker's file. `size` and `foot` (where the thing's own middle touches
/// the ground, or where it turns or hangs) are in the picture's pixels.
struct Made {
    png: &'static [u8],
    size: [f32; 2],
    foot: [f32; 2],
    unit: f32,
}

impl Sticker {
    /// Its file, for a picture put together from several (`whiteout_art`).
    pub(crate) fn png(self) -> &'static [u8] {
        self.made().png
    }

    /// Width by height, for keeping its shape.
    pub fn size(self) -> Vec2 {
        self.made().size.into()
    }

    /// Where its foot is, from the picture's top left, as a share of the picture.
    pub fn foot(self) -> Vec2 {
        Vec2::from(self.made().foot) / self.size()
    }

    /// Width and height in the units it was modelled in: parts of one thing
    /// keep their sizes to each other with them.
    pub fn units(self) -> Vec2 {
        self.size() / self.made().unit
    }

    /// How far its picture reaches left of, and above, its foot, in units.
    pub fn from_foot(self) -> Vec2 {
        Vec2::from(self.made().foot) / self.made().unit
    }

    /// Where it goes with its foot at `foot` and a unit `per_unit` points long.
    pub fn placed(self, foot: Pos2, per_unit: f32) -> Rect {
        Rect::from_min_size(foot - self.from_foot() * per_unit, self.units() * per_unit)
    }
}

/// The point `right` and `up` units from a thing's `foot`: where another part joins it.
pub fn join(foot: Pos2, per_unit: f32, right: f32, up: f32) -> Pos2 {
    foot + vec2(right, -up) * per_unit
}

/// In place of a finish: the picture as a faint blue plan of the thing.
const GHOST: u8 = u8::MAX;

/// Or only its shape, in white, to be inked.
const SHAPE: u8 = GHOST - 1;

/// Drawn towards blue by its own brightness, so it reads as not there yet.
fn ghost(rgba: &mut [u8]) {
    for p in rgba.as_chunks_mut::<4>().0 {
        let grey = 0.3 * f32::from(p[0]) + 0.6 * f32::from(p[1]) + 0.1 * f32::from(p[2]);
        let [r, g, b] = [0.6, 0.85, 1.2].map(|k| (grey * k).min(255.0) as u8);
        *p = [r, g, b, p[3]];
    }
}

/// Narrower than this, a neon icon is its simpler drawing (`small.rs`).
const SMALL: f32 = 64.0;

/// `wide`: how wide it is drawn, in points.
fn texture(ctx: &Context, what: Sticker, coat: u8, wide: f32) -> TextureHandle {
    let small = small::small(what).filter(|_| wide < SMALL);
    let id = Id::unique(("sticker", what, coat, small.is_some()));
    if let Some(texture) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return texture;
    }
    let mut picture = eframe::icon_data::from_png_bytes(small.unwrap_or(what.made().png)).expect("a sticker is a PNG");
    if coat == GHOST {
        ghost(&mut picture.rgba);
    } else if coat == SHAPE {
        picture.rgba.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p[..3].fill(255));
    } else if coat > 0 {
        finish::recolor_sticker(&mut picture.rgba, picture.width, coat);
    }
    let image = ColorImage::from_rgba_unmultiplied([picture.width as usize, picture.height as usize], &picture.rgba);
    let options = TextureOptions { mipmap_mode: Some(TextureFilter::Linear), ..TextureOptions::LINEAR };
    let texture = ctx.load_texture(format!("sticker-{what:?}-{coat}-{}", small.is_some()), image, options);
    ctx.data_mut(|d| d.insert_temp(id, texture.clone()));
    texture
}

/// The largest that fits in `rect` with its shape kept: in the middle across, and
/// `down` it (0 at the top, 0.5 in the middle, 1 standing on the bottom).
pub fn fitted(rect: Rect, what: Sticker, down: f32) -> Rect {
    let size = what.size();
    let size = size * (rect.width() / size.x).min(rect.height() / size.y);
    Rect::from_min_size(pos2(rect.center().x - size.x / 2.0, rect.top() + (rect.height() - size.y) * down), size)
}

/// As large as fits in the middle of `rect`.
pub fn paint(painter: &Painter, rect: Rect, what: Sticker) {
    paint_in(painter, fitted(rect, what, 0.5), what, Pose::default());
}

/// On a coral key the shell's pink goes pale, so there, and only there, it gets
/// a thin dark line round it. Paint it first, then the sticker over it.
pub fn on_coral(painter: &Painter, rect: Rect, what: Sticker, alpha: f32) {
    if what != Sticker::Shell {
        return;
    }
    let line = crate::tokens::pal::on_fill().gamma_multiply(alpha);
    let thin = (rect.width() / 24.0).clamp(1.0, 1.5);
    for step in 0..8 {
        let turn = step as f32 * std::f32::consts::FRAC_PI_4;
        paint_shape(painter, rect.translate(thin * eframe::egui::vec2(turn.cos(), turn.sin())), what, line);
    }
}

/// Standing with its foot at `foot`, a unit `per_unit` points long.
pub fn place(painter: &Painter, foot: Pos2, per_unit: f32, what: Sticker, pose: Pose) {
    paint_in(painter, what.placed(foot, per_unit), what, pose);
}

/// Like `place`, bent sideways: its foot stays, and every point goes `lean`
/// times its height to the left.
pub fn bent(painter: &Painter, foot: Pos2, per_unit: f32, what: Sticker, lean: f32) {
    let warp = |p: Pos2| pos2(p.x + lean * (p.y - foot.y), p.y);
    paint_warped(painter, what.placed(foot, per_unit), what, Color32::WHITE, warp);
}

/// Standing with the bottom middle of its picture at `at`, `height` tall.
pub fn stand(painter: &Painter, at: Pos2, height: f32, what: Sticker, pose: Pose) {
    let size = what.size() * (height / what.size().y);
    paint_in(painter, Rect::from_min_size(at - vec2(size.x / 2.0, size.y), size), what, pose);
}

/// Exactly over `rect`. The pose turns and squashes it about its foot.
pub fn paint_in(painter: &Painter, rect: Rect, what: Sticker, pose: Pose) {
    if pose.alpha <= 0.0 || !rect.is_positive() || !painter.clip_rect().intersects(rect.expand(rect.width().max(rect.height()) * 0.5)) {
        return;
    }
    let foot = rect.min + what.foot() * rect.size();
    let turn = Rot2::from_angle(pose.angle);
    let place = |p: Pos2| {
        let from = p - foot;
        foot + turn * vec2(from.x * pose.scale.x * if pose.flip { -1.0 } else { 1.0 }, from.y * pose.scale.y)
    };
    paint_warped(painter, rect, what, Color32::WHITE.gamma_multiply(pose.alpha.min(1.0)), place);
}

/// Over `rect`, every corner then moved by `warp` (a shadow laid over the
/// ground, a reflection), its pixels multiplied by `tint`.
pub(crate) fn paint_warped(painter: &Painter, rect: Rect, what: Sticker, tint: Color32, warp: impl Fn(Pos2) -> Pos2) {
    let coat = finish::current(painter.ctx());
    let texture = texture(painter.ctx(), what, coat.map_or(0, |c| c.n), rect.width());
    painter.add(quad(&texture, rect, tint, &warp));
    // Banadium's light doesn't show on what is only its shadow.
    let lit = tint.r() > 0 || tint.g() > 0 || tint.b() > 0;
    // A finish makes it of something else than ice.
    if lit && coat.is_none() {
        ice_light(painter, rect, what, tint, &warp);
    }
    if let Some(time) = coat.filter(|c| lit && c.n == finish::MOST).and_then(|c| c.time) {
        glint(painter, &texture, rect, f32::from(tint.a()) / 255.0, time, warp);
    }
}

/// Narrower than this, light moving in it would not be seen.
const LEAST_ICE: f32 = 56.0;

/// Its mask, where it has ice in it: white is ice, grey thinner ice.
fn ice_mask(what: Sticker) -> Option<&'static [u8]> {
    macro_rules! mask {
        ($name:literal) => {
            include_bytes!(concat!("../../../assets/places-ice/", $name, ".ice.png"))
        };
    }
    Some(match what {
        Sticker::BrickStack => mask!("brick-stack"),
        Sticker::FishingHole => mask!("fishing-hole"),
        Sticker::HalfWall => mask!("half-wall"),
        Sticker::Hut => mask!("hut"),
        Sticker::IceBlock0 => mask!("ice-block-0"),
        Sticker::IceBlock1 => mask!("ice-block-1"),
        Sticker::IceBlock2 => mask!("ice-block-2"),
        Sticker::IceChips => mask!("ice-chips"),
        Sticker::IceRink => mask!("ice-rink"),
        Sticker::Plinth => mask!("plinth"),
        Sticker::PolarPulse => mask!("polar-pulse"),
        Sticker::SnowGlobe => mask!("snow-globe"),
        Sticker::SnowRun => mask!("snow-run"),
        _ => return None,
    })
}

/// Light moving inside its ice, unless the Graphics setting goes without.
fn ice_light(painter: &Painter, rect: Rect, what: Sticker, tint: Color32, warp: &dyn Fn(Pos2) -> Pos2) {
    if rect.width() < LEAST_ICE || !smooth::effects() || !painter.clip_rect().intersects(rect.expand(rect.width())) {
        return;
    }
    let Some(png) = ice_mask(what) else { return };
    let ctx = painter.ctx();
    let id = Id::unique(("sticker-ice", what));
    let ice = ctx.data(|d| d.get_temp::<Ice>(id)).or_else(|| {
        let mut ice = Ice::new(ctx, &format!("{what:?}"), png)?;
        match what {
            Sticker::IceRink => ice = ice.pond(Pond::Rink),
            Sticker::FishingHole => ice = ice.pond(Pond::Hole),
            _ => {}
        }
        ctx.data_mut(|d| d.insert_temp(id, ice.clone()));
        Some(ice)
    });
    let Some(ice) = ice else { return };
    // Still where things are to stand still.
    let time = if smooth::watched(ctx) {
        smooth::next(ctx);
        ctx.input(|i| i.time)
    } else {
        0.0
    };
    let warm = (what == Sticker::Hut).then_some(Color32::from_rgb(255, 150, 70));
    // By its width too, so that two of a kind need not move together.
    ice.light_warped(painter, rect, time, warm, what as u32 * 131 + rect.width() as u32, tint, warp);
}

/// The faint blue plan of a thing over `rect`.
pub(crate) fn paint_ghost(painter: &Painter, rect: Rect, what: Sticker, alpha: f32) {
    let texture = texture(painter.ctx(), what, GHOST, rect.width());
    painter.add(quad(&texture, rect, Color32::WHITE.gamma_multiply(alpha), &|p| p));
}

/// Its shape alone over `rect`, in one colour.
pub(crate) fn paint_shape(painter: &Painter, rect: Rect, what: Sticker, color: Color32) {
    let texture = texture(painter.ctx(), what, SHAPE, rect.width());
    painter.add(quad(&texture, rect, color, &|p| p));
}

fn quad(texture: &TextureHandle, rect: Rect, tint: Color32, warp: &impl Fn(Pos2) -> Pos2) -> Shape {
    let mut mesh = Mesh::with_texture(texture.id());
    mesh.add_rect_with_uv(rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
    for v in &mut mesh.vertices {
        v.pos = warp(v.pos);
    }
    Shape::mesh(mesh)
}

/// Banadium's passing light, as sprites have it: the picture added to itself
/// where the light is (a vertex colour with no alpha adds).
fn glint(painter: &Painter, texture: &TextureHandle, rect: Rect, alpha: f32, time: f64, place: impl Fn(Pos2) -> Pos2) {
    const PARTS: u32 = 10;
    let mut mesh = Mesh::with_texture(texture.id());
    for i in 0..=PARTS {
        let u = i as f32 / PARTS as f32;
        let k = (140.0 * finish::shimmer(u, time) * alpha.clamp(0.0, 1.0)) as u8;
        let color = Color32::from_rgba_premultiplied(k, k, k, 0);
        let x = rect.left() + rect.width() * u;
        for (y, v) in [(rect.top(), 0.0), (rect.bottom(), 1.0)] {
            mesh.vertices.push(Vertex { pos: place(pos2(x, y)), uv: pos2(u, v), color });
        }
    }
    for i in 0..PARTS {
        let a = 2 * i;
        mesh.indices.extend([a, a + 1, a + 2, a + 2, a + 1, a + 3]);
    }
    painter.add(Shape::mesh(mesh));
}

/// A sticker with the power out: the same picture tinted night blue, made
/// into a texture of its own the first time, not every frame.
fn unlit_texture(ctx: &Context, what: Sticker) -> TextureHandle {
    let id = Id::unique(("sticker-unlit", what));
    if let Some(texture) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return texture;
    }
    let mut picture = eframe::icon_data::from_png_bytes(what.made().png).expect("a sticker is a PNG");
    for pixel in picture.rgba.as_chunks_mut::<4>().0 {
        let [r, g, b] = unlit([pixel[0], pixel[1], pixel[2]]);
        (pixel[0], pixel[1], pixel[2]) = (r, g, b);
    }
    let image = ColorImage::from_rgba_unmultiplied([picture.width as usize, picture.height as usize], &picture.rgba);
    let options = TextureOptions { mipmap_mode: Some(TextureFilter::Linear), ..TextureOptions::LINEAR };
    let texture = ctx.load_texture(format!("sticker-unlit-{what:?}"), image, options);
    ctx.data_mut(|d| d.insert_temp(id, texture.clone()));
    texture
}

/// The drawings' filter for the village in the dark: grayscale, dimmed, sepia,
/// turned to blue, saturated, dimmed again (the CSS filters' own matrices).
pub fn unlit(rgb: [u8; 3]) -> [u8; 3] {
    let [r, g, b] = rgb.map(|c| f32::from(c) / 255.0);
    let grey = ((0.2126 * r + 0.7152 * g + 0.0722 * b) * 0.55).clamp(0.0, 1.0);
    let mut c = [(0.393 + 0.769 + 0.189) * grey, (0.349 + 0.686 + 0.168) * grey, (0.272 + 0.534 + 0.131) * grey].map(|c| c.clamp(0.0, 1.0));
    let turn = |c: [f32; 3], m: [[f32; 3]; 3]| m.map(|row| (row[0] * c[0] + row[1] * c[1] + row[2] * c[2]).clamp(0.0, 1.0));
    let (sin, cos) = 195.0_f32.to_radians().sin_cos();
    c = turn(
        c,
        [
            [0.213 + cos * 0.787 - sin * 0.213, 0.715 - cos * 0.715 - sin * 0.715, 0.072 - cos * 0.072 + sin * 0.928],
            [0.213 - cos * 0.213 + sin * 0.143, 0.715 + cos * 0.285 + sin * 0.140, 0.072 - cos * 0.072 - sin * 0.283],
            [0.213 - cos * 0.213 - sin * 0.787, 0.715 - cos * 0.715 + sin * 0.715, 0.072 + cos * 0.928 + sin * 0.072],
        ],
    );
    let s = 4.0;
    c = turn(
        c,
        [
            [0.213 + 0.787 * s, 0.715 - 0.715 * s, 0.072 - 0.072 * s],
            [0.213 - 0.213 * s, 0.715 + 0.285 * s, 0.072 - 0.072 * s],
            [0.213 - 0.213 * s, 0.715 - 0.715 * s, 0.072 + 0.928 * s],
        ],
    );
    c.map(|c| (c * 0.36 * 255.0).round() as u8)
}

/// Exactly over `rect`, with the power out.
pub fn paint_unlit(painter: &Painter, rect: Rect, what: Sticker) {
    let mut mesh = Mesh::with_texture(unlit_texture(painter.ctx(), what).id());
    mesh.add_rect_with_uv(rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    painter.add(Shape::mesh(mesh));
}

/// The corners of what a circle and a rectangle share (empty: nothing).
pub fn circle_in(rect: Rect, center: Pos2, radius: f32) -> Vec<Pos2> {
    const CORNERS: usize = 96;
    if radius <= 0.0 {
        return Vec::new();
    }
    let mut shape: Vec<Pos2> = (0..CORNERS)
        .map(|i| {
            let (s, c) = (i as f32 / CORNERS as f32 * std::f32::consts::TAU).sin_cos();
            center + vec2(c, s) * radius
        })
        .collect();
    // Cut off what is past each of the four sides.
    for (axis_x, edge, keep_above) in [(true, rect.left(), true), (true, rect.right(), false), (false, rect.top(), true), (false, rect.bottom(), false)] {
        let along = |p: Pos2| if axis_x { p.x } else { p.y };
        let inside = |p: Pos2| if keep_above { along(p) >= edge } else { along(p) <= edge };
        let mut kept = Vec::with_capacity(shape.len() + 1);
        for (i, &p) in shape.iter().enumerate() {
            let before = shape[(i + shape.len() - 1) % shape.len()];
            if inside(p) != inside(before) {
                let t = (edge - along(before)) / (along(p) - along(before));
                kept.push(before + (p - before) * t);
            }
            if inside(p) {
                kept.push(p);
            }
        }
        shape = kept;
    }
    shape
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dark_village_is_a_dim_blue() {
        let [r, g, b] = unlit([255, 255, 255]);
        assert!(b > r && b > g && b < 120, "{r} {g} {b}");
        assert_eq!(unlit([0, 0, 0]), [0, 0, 0]);
    }

    #[test]
    fn light_stays_inside_the_picture_and_the_circle() {
        let rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(10.0, 10.0));
        assert!(circle_in(rect, pos2(50.0, 5.0), 10.0).is_empty(), "not there yet");
        let all = circle_in(rect, pos2(5.0, 5.0), 100.0);
        assert!(all.iter().all(|p| rect.contains(*p)) && all.len() >= 4, "{all:?}");
        let part = circle_in(rect, pos2(0.0, 5.0), 5.0);
        assert!(!part.is_empty() && part.iter().all(|p| rect.expand(0.001).contains(*p)));
    }

    #[test]
    fn every_sticker_opens_at_its_size() {
        for what in Sticker::ALL {
            let picture = eframe::icon_data::from_png_bytes(what.made().png).expect("a PNG");
            assert_eq!(vec2(picture.width as f32, picture.height as f32), what.size(), "{what:?}");
        }
    }
}
