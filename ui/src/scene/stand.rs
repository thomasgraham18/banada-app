//! Standing something on the ground: the darker patch under it, its shadow laid
//! away from the moon, itself tinted blue the further off it is, and a lip of
//! snow over its foot. A `Stage` takes everything that stands and paints it
//! back to front, the light on top.

use eframe::egui::{
    epaint::{Mesh, PathShape, PathStroke},
    pos2, vec2, Color32, ColorImage, Context, Id, Painter, Pos2, Rect, Shape, TextureHandle, TextureOptions, Vec2,
};

use std::{cell::Cell, rc::Rc};

use super::{
    alive::{self, snow, sparks, Daytime},
    front,
    layout::{depth, Layout, Place},
    light::{self, Lights},
    mesh,
    palette::Palette,
    places::{self, MOON},
    plate::{self, Placed, Plate},
};
use crate::{
    buddy::{feet, paint_buddy, Dressed},
    buddy3d, finish, gpu, lit, look,
    smooth,
    sprite::Pose,
    sticker::{self, Sticker},
};

type Draw<'a> = Box<dyn FnOnce(&Painter) + 'a>;

/// How a sticker is shown.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Shown {
    /// Its owner is away.
    pub away: bool,
    /// The finish it was bought in (`finish`), 0 for none.
    pub finish: u8,
}

/// The village as it is being put together for one frame.
pub struct Stage<'a> {
    pub layout: &'a Layout,
    pub palette: Palette,
    /// Seconds, for what moves; `None` holds it still.
    pub time: Option<f64>,
    pub lights: Lights,
    /// How far aside the next buddy to stand has walked, in points: its plain
    /// shadow goes with it.
    pub walked: f32,
    /// Depth, weather and the rest of what `alive` does.
    alive: alive::Frame,
    /// What lies flat on the ground, under everything that stands.
    under: Vec<Draw<'a>>,
    /// Each with how far down the picture it stands.
    standing: Vec<(f32, Draw<'a>)>,
    /// Each with how far down the picture its thing stands.
    plates: Vec<(Pos2, Plate)>,
    /// No name is put over any of these: whatever is painted there later.
    pub clear: Vec<Rect>,
    /// Where the lighthouse stands, while it shines.
    pub(super) beam: Option<Place>,
}

/// How much of its own colour something keeps at depth `y` (in its group's
/// units): blue comes first with distance, never grey.
fn tint(y: f32, away: bool) -> Color32 {
    let near = ((y - 520.0) / 520.0).clamp(0.0, 1.0);
    let night = match near {
        _ if away => Color32::from_rgb(128, 158, 219),
        t if t < 0.3 => Color32::from_rgb(173, 204, 255),
        t if t < 0.55 => Color32::from_rgb(199, 224, 255),
        t if t < 0.85 => Color32::from_rgb(230, 242, 255),
        _ => Color32::WHITE,
    };
    // By day distance hardly tints at all.
    if crate::look().light { night.lerp_to_gamma(Color32::WHITE, 0.6) } else { night }
}

/// A number of this buddy's own.
fn seed(d: &Dressed) -> u32 {
    buddy3d::who(d).bytes().fold(0x811c_9dc5, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))
}

/// What has a top that snow stays on.
fn roofed(what: Sticker) -> bool {
    use Sticker::*;
    matches!(
        what,
        IglooAwake | IglooAsleep | LittleAmber | LittleCyan | LittleMint | LittleViolet | LittleAmberAway | LittleCyanAway | LittleMintAway
            | LittleVioletAway | Gate | BellFrame | Bandstand | Lantern | SnowLantern
            | Mailbox | SnowFort | FishRack | LongTable | Hut | Spruce | GreatSpruce
    )
}

/// Where snow lies on a sticker.
fn roof(ctx: &Context, what: Sticker) -> std::sync::Arc<Vec<snow::Run>> {
    snow::kept(ctx, Id::unique(("banada-snow", what)), || {
        let Ok(picture) = eframe::icon_data::from_png_bytes(what.png()) else { return Vec::new() };
        let size = [picture.width as usize, picture.height as usize];
        snow::runs(|x, y| picture.rgba[(y * size[0] + x) * 4 + 3], size, 0.75)
    })
}

/// Lies flat: no shadow and no snow over its foot.
fn flat(what: Sticker) -> bool {
    matches!(what, Sticker::IceRink | Sticker::FishingHole | Sticker::WishingHole)
}

/// The shadow of a picture over `rect`, laid towards the viewer and skewed away
/// from the moon. `nudge` moves it, for a soft edge.
pub(super) fn shadow_of(rect: Rect, x: f32, nudge: f32) -> impl Fn(Pos2) -> Pos2 {
    let skew = ((x - MOON.x) / 60.0).clamp(-24.0, 38.0).to_radians().tan();
    let middle = pos2(rect.center().x, rect.bottom());
    move |p: Pos2| {
        let down = (middle.y - p.y) * 0.34;
        pos2(p.x - skew * down + nudge, middle.y + down)
    }
}

/// A buddy's shape in black, standing still, to lay down as its shadow: the
/// texture, the side of its square in it, and where its feet are.
fn silhouette(ctx: &Context, d: &Dressed) -> Option<(TextureHandle, f32, f32)> {
    let id = Id::unique(("banada-village-silhouette", buddy3d::who(d)));
    if let Some(found) = ctx.data(|data| data.get_temp::<(TextureHandle, f32, f32)>(id)) {
        return Some(found);
    }
    // Drawn outside `sprite`, so it has to ask for itself.
    if crate::sprite::blank(ctx) {
        return None;
    }
    const SIDE: u32 = 128;
    let (mut rgba, square) = buddy3d::picture(d, SIDE, false, None)?;
    for p in rgba.as_chunks_mut::<4>().0 {
        *p = [0, 0, 0, p[3]];
    }
    let image = ColorImage::from_rgba_premultiplied([SIDE as usize; 2], &rgba);
    let texture = ctx.load_texture("village-silhouette", image, TextureOptions::LINEAR);
    let found = (texture, square / SIDE as f32, buddy3d::square_foot(d, square) / SIDE as f32);
    ctx.data_mut(|data| data.insert_temp(id, found.clone()));
    Some(found)
}

/// How far past its picture a soft shadow reaches, of the picture's width.
const SOFT: f32 = 0.14;

/// A broad thing's shape in black, soft all round and paler the further it is
/// from the foot: laid down sharp, a wall's shadow is a slab.
fn soft_shadow(ctx: &Context, what: Sticker) -> Option<TextureHandle> {
    let id = Id::unique(("banada-soft-shadow", what));
    if let Some(found) = ctx.data(|data| data.get_temp::<TextureHandle>(id)) {
        return Some(found);
    }
    if crate::sprite::blank(ctx) {
        return None;
    }
    let picture = eframe::icon_data::from_png_bytes(what.png()).ok()?;
    let (w, h) = (picture.width as usize, picture.height as usize);
    const WIDE: usize = 80;
    let pad = (WIDE as f32 * SOFT) as usize;
    let high = (WIDE * h).div_ceil(w);
    let size = [WIDE + 2 * pad, high + 2 * pad];
    let mut dark = vec![0.0_f32; size[0] * size[1]];
    for y in 0..high {
        let near = (y + 1) as f32 / high as f32;
        for x in 0..WIDE {
            let from = (y * h / high * w + x * w / WIDE) * 4 + 3;
            dark[(y + pad) * size[0] + x + pad] = f32::from(picture.rgba[from]) / 255.0 * near;
        }
    }
    // Three even blurs each way come close to a round one.
    let reach = pad / 3;
    for _ in 0..3 {
        // Along each row, then down each column: (to the next pixel, to the
        // next line, how many lines, how long).
        for (step, next, lines, long) in [(1, size[0], size[1], size[0]), (size[0], 1, size[0], size[1])] {
            for line in 0..lines {
                let at = |i: usize| line * next + i * step;
                let old: Vec<f32> = (0..long).map(|i| dark[at(i)]).collect();
                for i in 0..long {
                    let around = &old[i.saturating_sub(reach)..(i + reach + 1).min(long)];
                    dark[at(i)] = around.iter().sum::<f32>() / (2 * reach + 1) as f32;
                }
            }
        }
    }
    let pixels = dark.iter().map(|d| Color32::from_black_alpha((d * 255.0) as u8)).collect();
    let texture = ctx.load_texture("village-soft-shadow", ColorImage::new(size, pixels), TextureOptions::LINEAR);
    ctx.data_mut(|data| data.insert_temp(id, texture.clone()));
    Some(texture)
}

/// How dark a shadow is, of 255, for each of the two passes that soften it.
fn shadow() -> u8 {
    if crate::look().light { 24 } else { 40 }
}

impl<'a> Stage<'a> {
    /// How it is alive just now, and its hour.
    pub fn live(&mut self, frame: alive::Frame) {
        self.palette = Palette::now().at(frame.air.day);
        self.alive = frame;
    }

    pub fn new(layout: &'a Layout) -> Stage<'a> {
        Stage {
            layout,
            palette: Palette::now(),
            time: None,
            lights: Lights::default(),
            walked: 0.0,
            alive: alive::Frame::default(),
            under: Vec::new(),
            standing: Vec::new(),
            plates: Vec::new(),
            clear: Vec::new(),
            beam: None,
        }
    }

    /// Something that lies on the ground.
    pub fn lay(&mut self, draw: impl FnOnce(&Painter) + 'a) {
        self.under.push(Box::new(draw));
    }

    /// Anything painted, standing as far down the picture as `at`.
    pub fn add(&mut self, at: Place, draw: impl FnOnce(&Painter) + 'a) {
        let row = at.y + self.layout.offset(at.group).y;
        self.standing.push((row, Box::new(draw)));
    }

    /// A name over a roof, or a goal under its site: its bottom middle (or,
    /// below, its top middle) at `at` on screen. Returns its number among the
    /// plates, which is where `paint` says it went.
    pub fn plate(&mut self, at: Pos2, plate: Plate) -> usize {
        self.plates.push((at, plate));
        self.plates.len() - 1
    }

    /// How many plates there are, which is the next one's number.
    pub fn plate_count(&self) -> usize {
        self.plates.len()
    }

    /// Something of the caller's own that stands at `at`, `width` points wide:
    /// the darker patch under it, and `draw` in its turn.
    pub fn custom(&mut self, at: Place, width: f32, draw: impl FnOnce(&Painter) + 'a) {
        let foot = self.layout.to_screen(at.group, at.x, at.y);
        self.patch(foot, width);
        self.add(at, draw);
    }

    /// The darker patch under something this wide whose foot is at `foot`.
    fn patch(&mut self, foot: Pos2, width: f32) {
        let shade = self.palette.shade.gamma_multiply(0.55);
        let middle = foot + vec2(4.0 * self.layout.scale, -width * 0.02);
        self.lay(move |painter| {
            painter.add(mesh::soft_ellipse(middle, vec2(width * 0.5, width * 0.085), shade, 0.8, 1.2));
        });
    }

    /// Stand a sticker at `at`. Gives where its picture is.
    pub fn sticker(&mut self, what: Sticker, at: Place, shown: Shown) -> Rect {
        let rect = self.layout.rect(at, what.size());
        let foot = self.layout.to_screen(at.group, at.x, at.y);
        let s = self.layout.scale;
        let shadowed = !flat(what) && what != Sticker::Harbour;
        if what != Sticker::Harbour && what != Sticker::Gate {
            self.patch(foot, rect.width());
        }
        if shadowed {
            let lying = rect.translate(vec2(0.0, -rect.height() * 0.03));
            self.lay(move |painter| {
                if roofed(what) {
                    let Some(texture) = soft_shadow(painter.ctx(), what) else { return };
                    let around = lying.expand(lying.width() * SOFT);
                    let warp = shadow_of(lying, at.x, 0.0);
                    let mut shape = Mesh::with_texture(texture.id());
                    shape.add_rect_with_uv(around, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::from_white_alpha(shadow() * 3));
                    shape.vertices.iter_mut().for_each(|v| v.pos = warp(v.pos));
                    painter.add(shape);
                    return;
                }
                for nudge in [-2.0 * s, 2.0 * s] {
                    sticker::paint_warped(painter, lying, what, Color32::from_black_alpha(shadow()), shadow_of(lying, at.x, nudge));
                }
            });
        }
        let (tint, time) = (self.lit(tint(at.y, shown.away)), self.time);
        let lying = if roofed(what) { self.alive.lying } else { 0.0 };
        let deep = (rect.width() * 0.05).clamp(3.0, 12.0 * depth(at.y).max(0.6)) * lying;
        self.add(at, move |painter| {
            finish::paint(painter, shown.finish, time, |painter| sticker::paint_warped(painter, rect, what, tint, |p| p));
            if deep > 0.0 {
                snow::lie(painter, rect, &roof(painter.ctx(), what), deep, tint);
            }
        });
        if matches!(what, Sticker::CampfireA | Sticker::CampfireB) {
            if let Some(time) = self.alive.time {
                let flames = rect.center() + vec2(0.0, rect.height() * 0.1);
                let k = rect.width() / 110.0;
                self.add(at, move |painter| sparks::paint(painter, flames, k, time));
                // The fire breathes.
                let breath = ((time * 11.0).sin() * (time * 7.3 + 1.0).sin()) as f32;
                self.lights.glow(self.layout, at.moved(0.0, -30.0), 120.0, light::FIRE, 0.22 + 0.1 * breath, 0.7);
            }
        }
        if shadowed && !matches!(what, Sticker::Gate | Sticker::Bandstand) {
            let island = what == Sticker::Lighthouse;
            let color = if island { self.palette.lake } else { self.palette.snow(at.y - 40.0) };
            self.lip(at, rect.width(), color);
        }
        rect
    }

    /// The village's one lantern, on a post behind `at` with its arm out over
    /// that spot. `at.width`: how tall who stands under it is, where the scale
    /// is 1. `out`: which side of the spot the post is on, -1 or 1. Returns the
    /// lamp's place on screen, before the view moves.
    pub fn lantern(&mut self, at: Place, out: f32) -> Rect {
        let high = at.width * self.layout.per_unit(at.y);
        let foot = self.layout.to_screen(at.group, at.x, at.y);
        let post = foot + vec2(out * high * 0.85, -high * 0.04);
        let top = foot.y - high * 1.35;
        let lamp = Rect::from_min_size(pos2(foot.x + out * high * 0.42 - high * 0.19, top + high * 0.07), Vec2::splat(high * 0.38));
        let hung = Sticker::SquareLantern.size();
        let lamp = Rect::from_min_size(lamp.min, vec2(lamp.width(), lamp.width() * hung.y / hung.x));
        self.patch(post, high * 0.3);
        // Behind whoever stands under it.
        self.add(at.moved(0.0, -4.0), move |painter| {
            let ink = Color32::from_rgb(0xff, 0xf3, 0xe0);
            let dark = Color32::from_rgb(0x3a, 0x26, 0x30);
            let wood = Color32::from_rgb(0xe0, 0x92, 0x5a);
            let thick = (high * 0.055).max(2.0);
            let arm = vec![pos2(post.x, top), pos2(lamp.center().x, top)];
            let line = |points: Vec<Pos2>, width: f32, color: Color32| painter.add(PathShape::line(points, PathStroke::new(width, color)));
            let stem = vec![post, pos2(post.x, top - thick / 2.0)];
            for (width, color) in [(thick + 1.0, wood), (thick - 2.0, dark)] {
                line(stem.clone(), width, color);
                line(arm.clone(), width, color);
            }
            line(vec![pos2(lamp.center().x, top), pos2(lamp.center().x, lamp.top() + lamp.height() * 0.08)], 2.0, ink);
            sticker::paint_warped(painter, lamp, Sticker::SquareLantern, Color32::WHITE, |p| p);
            let mound = |width: f32, height: f32, color: Color32| painter.add(mesh::soft_ellipse(post, vec2(width, height), color, 0.9, 1.2));
            mound(high * 0.13, high * 0.04, Color32::from_rgb(214, 232, 255));
        });
        let glow = at.moved((lamp.center().x - foot.x) / self.layout.scale, -(foot.y - lamp.center().y) / self.layout.scale);
        self.lights.glow(self.layout, glow, at.width * 0.8, light::FIRE, 0.4, 1.0);
        lamp
    }

    /// Snow banked over the foot of something `width` points wide.
    fn lip(&mut self, at: Place, width: f32, color: Color32) {
        let foot = self.layout.to_screen(at.group, at.x, at.y);
        let s = self.layout.scale;
        let b = width * 0.56;
        let k = (width * 0.05).max(8.0 * s);
        let edge = self.palette.lip_edge.gamma_multiply(0.7);
        let line = (3.0 * depth(at.y)).max(2.0) * s;
        self.add(at, move |painter| {
            let p = |dx: f32, dy: f32| foot + vec2(dx * b, dy * k);
            let top = mesh::chain(
                p(-1.0, 0.7),
                &[
                    (p(-0.8, -1.1), p(-0.5, -0.5)),
                    (p(-0.2, 0.3), p(0.1, -0.1)),
                    (p(0.4, -0.5), p(0.62, -0.7)),
                    (p(0.85, -0.9), p(1.0, 0.7)),
                ],
            );
            // The underside, a quadratic whose x runs evenly from side to side.
            let under = |x: f32| {
                let t = ((foot.x + b - x) / (2.0 * b)).clamp(0.0, 1.0);
                foot.y + k * ((1.0 - t) * (1.0 - t) * 0.7 + 2.0 * (1.0 - t) * t * 1.7 + t * t * 0.7)
            };
            let upper: Vec<(Pos2, Color32)> = top.iter().map(|&q| (q, color)).collect();
            let lower: Vec<(Pos2, Color32)> = top.iter().map(|&q| (pos2(q.x, under(q.x).max(q.y)), color)).collect();
            painter.add(mesh::ribbon(&upper, &lower));
            painter.add(PathShape::line(top, PathStroke::new(1.0, color)));
            for side in [
                mesh::quadratic(p(-0.9, -0.1), p(-0.76, -0.95), p(-0.5, -0.5)),
                mesh::quadratic(p(0.4, -0.45), p(0.75, -1.1), p(0.9, 0.0)),
            ] {
                painter.add(PathShape::line(side, PathStroke::new(line, edge)));
            }
        });
    }

    /// A buddy standing with its feet at `at`, `at.width` tall where the scale
    /// is 1.
    pub fn buddy(&mut self, d: Dressed, at: Place) {
        let high = at.width * self.layout.per_unit(at.y);
        let tall = buddy3d::tall(&d);
        // `paint_buddy` draws a tall one smaller.
        let size = high / tall.min(0.92);
        let time = self.time;
        let square = size * (0.92 / tall).min(1.0);
        let dust = snow::Dust::idle(&self.alive, seed(&d));
        let shake = dust.wiggle() * square;
        self.stand_buddy(d, at, square, dust, true, move |painter, ground| {
            let ground = ground + vec2(shake, 0.0);
            // Mirrored: they look left, towards the middle of their own plot.
            let pose = Pose { flip: true, play: time.map(|t| (crate::sprite::Play::Idle, t)), ..Pose::default() };
            paint_buddy(painter, &d, ground + vec2(0.0, feet(size)), size, pose);
        });
    }

    /// The snow on a buddy that only stands about, for `stand_buddy`.
    pub fn dust(&self, d: &Dressed) -> snow::Dust {
        snow::Dust::idle(&self.alive, seed(d))
    }

    /// The patch, shadow and lip of snow of a buddy standing at `at` (as tall
    /// as `at.width` where the scale is 1), with `draw` between them: it gets
    /// where the feet are. `square`: the side of the square it is drawn in,
    /// `dust`: the snow on it. `lip`: its feet are in the snow, not all of it on top.
    pub fn stand_buddy(&mut self, d: Dressed, at: Place, square: f32, dust: snow::Dust, lip: bool, draw: impl FnOnce(&Painter, Pos2) + 'a) {
        let high = at.width * self.layout.per_unit(at.y);
        let ground = self.layout.to_screen(at.group, at.x, at.y);
        let width = high * 0.8;
        self.patch(ground, width);
        // Lit by what is near, where the card can: its shadow then has its
        // place kept here and is filled when it is drawn, so it moves with it.
        let slot = Rc::new(Cell::new(None));
        let kept = slot.clone();
        let feet = ground + vec2(std::mem::take(&mut self.walked), 0.0);
        let flat = move |painter: &Painter| -> Option<Shape> {
            let (texture, share, foot) = silhouette(painter.ctx(), &d)?;
            let side = square / share;
            let rect = Rect::from_min_size(feet - vec2(side / 2.0, side * foot), Vec2::splat(side));
            // Its feet are what the shadow turns about.
            let warp = shadow_of(Rect::from_min_max(rect.min, pos2(rect.right(), ground.y)), at.x, 0.0);
            let mut shape = Mesh::with_texture(texture.id());
            // The picture as `picture` gives it looks right: mirrored, as they stand.
            shape.add_rect_with_uv(rect, Rect::from_min_max(pos2(1.0, 0.0), pos2(0.0, 1.0)), Color32::WHITE);
            // Short, dark at the feet and gone by the head: long and even, what
            // falls past a step in the ground lies there loose, like a patch.
            for v in &mut shape.vertices {
                v.color = Color32::from_white_alpha(if v.pos.y > rect.center().y { shadow() * 4 } else { 0 });
                v.pos = warp(pos2(v.pos.x, ground.y + (v.pos.y - ground.y) * 0.55));
            }
            Some(Shape::mesh(shape))
        };
        let real = smooth::effects() && gpu::works() && look::of(&d).is_none();
        let flat = Rc::new(flat);
        let without = flat.clone();
        self.lay(move |painter| {
            if real {
                kept.set(Some(painter.add(Shape::Noop)));
            } else if let Some(shadow) = flat(painter) {
                painter.add(shadow);
            }
        });
        let sky = self.alive.air.light();
        // What it shakes off flies from its head and back.
        let high = buddy3d::tall(&d).min(1.0) * square;
        self.add(at, move |painter| {
            // A stretch or a look about shakes it off too.
            let dust = dust.stirred(crate::living::stirred(painter.ctx(), &buddy3d::who(&d)));
            buddy3d::snowed(painter.ctx(), dust.lying, || {
                let Some(slot) = slot.get() else { return draw(painter, ground) };
                let around = light::on(painter.ctx(), ground, sky, slot);
                // Something that draws its buddy another way keeps the plain shadow.
                if !lit::within(painter.ctx(), around, || draw(painter, ground)) {
                    if let Some(mut shadow) = without(painter) {
                        shadow.translate(around.shift);
                        painter.set(slot, shadow);
                    }
                }
            });
            if let Some(age) = dust.shaking {
                // As wide as its picture: the flakes are sized by it.
                let over = Rect::from_min_max(ground - vec2(square, high * 0.9), ground + vec2(square, 0.0));
                // Two arcs over its head and back.
                let arc = |low: f32| (0..36).map(|i| { let u = i as f32 / 35.0; [0.33 + 0.34 * u, low + 0.3 * (2.0 * u - 1.0).powi(2), 1.0] }).collect();
                snow::fly(painter, over, &[arc(0.0), arc(0.25)], age);
            }
        });
        if lip {
            self.lip(at, width, self.palette.snow(at.y - 40.0));
        }
    }

    /// Paint it all: what lies, what stands from the back, the light, what is
    /// in front, and the names over everything.
    /// Returns where each plate went.
    pub fn paint(mut self, painter: &Painter) -> Vec<Placed> {
        let painter = painter.with_clip_rect(self.layout.ground().intersect(painter.clip_rect()));
        let (view, top, scale) = (self.alive.depth, self.layout.scene.top(), self.layout.scale);
        for draw in self.under.drain(..) {
            alive::moved(&painter, |shape| view.at(shape.center().y), draw);
        }
        // A stable sort: parts of one thing keep their order.
        self.standing.sort_by(|a, b| a.0.total_cmp(&b.0));
        self.lights.for_buddies(painter.ctx());
        for (row, draw) in self.standing.drain(..) {
            let by = view.at(top + row * scale);
            light::moved_by(painter.ctx(), by);
            alive::moved(&painter, |_| by, draw);
        }
        if let Some(lighthouse) = self.beam.filter(|_| self.alive.air.day != Daytime::Day) {
            let by = view.at(self.layout.to_screen(lighthouse.group, lighthouse.x, lighthouse.y).y);
            alive::moved(&painter, |_| by, |painter| light::beams(painter, self.layout, lighthouse, &mut self.lights));
        }
        self.lights.moved(view);
        self.lights.paint(&painter);
        front::paint(&painter, self.layout, &self.palette, &self.alive);
        snow::fall(&painter, self.layout.ground(), &self.alive);
        let clear = &self.clear;
        self.plates
            .iter()
            .map(|(at, plate)| {
                // With the roof it hangs over, which stands a little lower.
                let at = &(*at + view.at(at.y + 80.0 * scale));
                if !clear.is_empty() {
                    let room = plate::bounds(&painter, self.layout, *at, plate);
                    if clear.iter().any(|c| c.intersects(room)) {
                        return Placed { rect: Rect::NOTHING, name: Rect::NOTHING };
                    }
                }
                plate::plate(&painter, self.layout, *at, plate)
            })
            .collect()
    }

    /// What something is tinted by at this hour: by day distance hardly shows.
    fn lit(&self, tint: Color32) -> Color32 {
        if self.alive.air.day == Daytime::Day { tint.lerp_to_gamma(Color32::WHITE, 0.6) } else { tint }
    }

    /// The top of the Sleepy Bear, for what is put on it and over it.
    pub(super) fn home_top(&self) -> f32 {
        let what = Sticker::IglooAwake.size();
        places::HOME.y - places::HOME.width * depth(places::HOME.y) * what.y / what.x
    }
}
