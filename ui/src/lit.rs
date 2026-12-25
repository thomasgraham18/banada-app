//! The buddies lit by the place they stand in: a fire or a lamp near them,
//! the night around it, a glint in their eyes, shadows on the snow and, at
//! High end, on themselves and each other. A test for now: only
//! `examples/campfire.rs` draws with it.
//!
//! `Graphics::Potato` draws them as before: the flat patch under them that
//! scenes already lay is all it has.
//!
//! Only the graphics card does any of this.

use eframe::egui::{layers::ShapeIdx, pos2, vec2, Color32, Context, Id, Painter, Pos2, Rect, Vec2};

use crate::{
    buddy::Dressed,
    buddy3d::{self, Picture},
    gpu::{self, Kind, Shot},
    living,
    model::{Rgb, Stance},
    model_files::{self, Villager},
    smooth::{self, Graphics},
    sprite::{self, Pose},
};

/// A light close by. `at`: from the buddy's feet in the model's units, to the
/// right and up as seen, and towards us.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fire {
    pub at: [f32; 3],
    pub colour: Rgb,
    /// 1 is the fire as it is; a flicker goes around it.
    pub strength: f32,
    /// Units at which it has faded to nothing.
    pub reach: f32,
}

/// What the place does to one who stands in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lit {
    /// What the night leaves of its own colours.
    pub night: Rgb,
    pub fire: Option<Fire>,
}

impl Default for Lit {
    fn default() -> Self {
        Lit { night: [0xa8, 0xb6, 0xf0], fire: None }
    }
}

/// The light a scene stands one buddy in, while it is drawn there: every
/// painter of buddies asks for it, so no scene has its own way of drawing them.
#[derive(Clone, Copy)]
pub(crate) struct Around {
    /// What the night leaves of its own colours.
    pub night: Rgb,
    /// The nearest warm light on the screen (or the moon), and how strong.
    pub from: Pos2,
    pub colour: Rgb,
    pub strength: f32,
    /// Where its shadow goes, kept free under everything that stands.
    pub slot: ShapeIdx,
    /// How far the view moves what is drawn now; the shadow goes along.
    pub shift: Vec2,
}

fn around_id() -> Id {
    Id::unique("banada-lit-around")
}

/// Draw what `draw` draws in `around`'s light. False: nothing took the light,
/// so the shadow's place is still free.
pub(crate) fn within(ctx: &Context, around: Around, draw: impl FnOnce()) -> bool {
    ctx.data_mut(|d| d.insert_temp(around_id(), Some(around)));
    draw();
    take(ctx).is_none()
}

/// The light for the buddy being drawn. Only the first to ask gets it.
pub(crate) fn take(ctx: &Context) -> Option<Around> {
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Option<Around>>(around_id()).take())
}

impl Around {
    /// For one whose feet are at `foot`, `unit` points to a unit of its model.
    pub(crate) fn lit(&self, foot: Pos2, unit: f32, mirrored: bool) -> Lit {
        let across = ((self.from.x - foot.x) / unit).clamp(-28.0, 28.0) * if mirrored { -1.0 } else { 1.0 };
        let fire = Fire { at: [across, 8.0, 15.0], colour: self.colour, strength: self.strength, reach: 46.0 };
        Lit { night: self.night, fire: Some(fire) }
    }
}

/// How a shadow lies for a light at `at` (model units), and how dark.
pub(crate) fn lay(fire: &Fire) -> ([f32; 2], f32) {
    let [x, _, z] = fire.at;
    // As if the flames stood a good way up: a low light throws endless shadows.
    let rise = (x.hypot(z).max(1.0) * 0.8).max(8.0);
    ([x / rise, z / rise], 1.3 * fire.strength.clamp(0.85, 1.2))
}

/// The shadow's picture around the feet at `foot`, `unit` points to a unit.
pub(crate) fn ground_rect(foot: Pos2, unit: f32) -> Rect {
    Rect::from_min_max(foot - vec2(2.2 * WIDE, UP) * unit, foot + vec2(2.2 * WIDE, UP * 0.6) * unit)
}

/// Who it is.
#[derive(Clone, Copy)]
pub enum Who<'a> {
    Buddy(&'a Dressed),
    Villager(Villager),
}

/// One standing in a scene: feet at `foot`, `scale` points to a unit of the
/// model, `time` seconds into its move `clip`.
#[derive(Clone, Copy)]
pub struct Standing<'a> {
    pub who: Who<'a>,
    pub foot: Pos2,
    pub scale: f32,
    /// Turned to look the other way.
    pub mirrored: bool,
    pub clip: &'a str,
    pub time: f64,
}

/// How it stands this frame: worked out once, drawn as often as needed.
pub struct Posed {
    key: String,
    picture: Picture,
    foot: Pos2,
    scale: f32,
    mirrored: bool,
}

/// The picture's size in the model's units: half as wide, above the feet, below.
const WIDE: f32 = 20.0;
const UP: f32 = 30.0;
const DOWN: f32 = 4.0;

pub fn pose(painter: &Painter, s: &Standing) -> Option<Posed> {
    let (f, name, yaw) = match s.who {
        Who::Buddy(d) => {
            let f = buddy3d::figure(d)?;
            let yaw = f.model.turn;
            (f, buddy3d::who(d), yaw)
        }
        Who::Villager(v) => (model_files::villager(v)?, format!("3d/{v:?}"), Stance::default().yaw),
    };
    let key = format!("lit/{name}/{}", s.mirrored);
    let ppp = painter.ctx().pixels_per_point();
    let px = [(2.0 * WIDE * s.scale * ppp) as u32, ((UP + DOWN) * s.scale * ppp) as u32];
    let spot = living::Spot { foot: s.foot, scale: s.scale * if s.mirrored { -1.0 } else { 1.0 }, yaw, layer: painter.layer_id(), lifted: false, busy: false, steady: false };
    let held = living::hold(painter.ctx(), &key, px, &f, Some((s.clip, s.time)), (s.clip, s.time), Some(spot), None);
    let picture = buddy3d::picture_of(painter.ctx(), s.who, &f, &held, yaw);
    // One picture for each place it stands; its habits go by who it is.
    let key = format!("{key}/{}", s.foot.x as i32);
    Some(Posed { key, picture, foot: s.foot, scale: s.scale, mirrored: s.mirrored })
}

impl Posed {
    fn rect(&self) -> Rect {
        Rect::from_min_max(self.foot - vec2(WIDE, UP) * self.scale, self.foot + vec2(WIDE, DOWN) * self.scale)
    }

    fn side(&self) -> f32 {
        if self.mirrored {
            -1.0
        } else {
            1.0
        }
    }

    /// The fire as its unturned picture sees it.
    fn seen(&self, lit: &Lit) -> Lit {
        let mut lit = *lit;
        if let Some(f) = &mut lit.fire {
            f.at[0] *= self.side();
        }
        lit
    }

    fn shot(&self, px: [u32; 2], off: [f32; 2], rect: Rect, kind: Kind) -> Shot {
        let point = px[1] as f32 / rect.height();
        let foot = [(self.foot.x - rect.left()) * point, (self.foot.y - rect.top()) * point];
        let foot = [if self.mirrored { px[0] as f32 - foot[0] } else { foot[0] } + off[0], foot[1] + off[1]];
        let scale = self.scale * point;
        let ground = matches!(kind, Kind::Ground { .. });
        let p = &self.picture;
        let look = p.look.filter(|_| !ground);
        let (rainbow, stars) = match p.layers.first() {
            Some((model, _)) if look.is_some() => buddy3d::extras(model, look, p.yaw, crate::model::Lies::default(), &p.held, scale, foot),
            _ => (None, Vec::new()),
        };
        Shot { layers: p.layers.clone(), px, scale, foot, border: p.border, tint: ([0; 3], 0.0), edge: None, snow: 0.0, fine: gpu::fineness(px, scale * p.size), kind, rainbow, stars }
    }

    fn paint_as(&self, painter: &Painter, key: &str, rect: Rect, alpha: f32, kind: Kind) {
        let pose = Pose { flip: self.mirrored, alpha, ..Pose::default() };
        sprite::paint_live(painter, key, 0.0, rect, pose, |px, off| self.shot(px, off, rect, kind));
    }

    /// Itself. `others`: who may throw a shadow on it (High end).
    pub fn paint(&self, painter: &Painter, lit: &Lit, others: &[&Posed]) {
        let kind = match smooth::graphics() {
            Graphics::Potato => Kind::Plain,
            setting => {
                let casters = others
                    .iter()
                    .filter(|_| setting == Graphics::HighEnd)
                    .map(|o| {
                        let grow = o.scale / self.scale;
                        let at = [(o.foot.x - self.foot.x) / self.scale * self.side(), (self.foot.y - o.foot.y) / self.scale, 0.0];
                        gpu::Caster { layers: o.picture.layers.clone(), grow: [grow * o.side() * self.side(), grow, grow], at }
                    })
                    .collect();
                Kind::Lit { lit: self.seen(lit), shadows: (setting == Graphics::HighEnd).then_some(casters) }
            }
        };
        self.paint_as(painter, &self.key, self.rect(), 1.0, kind);
    }

    /// Itself as it is drawn today, to compare.
    pub fn plain(&self, painter: &Painter) {
        self.paint_as(painter, &self.key, self.rect(), 1.0, Kind::Plain);
    }

    /// Its shadow on the ground, thrown away from the fire. Before anyone is painted.
    pub fn ground(&self, painter: &Painter, lit: &Lit, dark: f32) {
        if smooth::graphics() == Graphics::Potato {
            return;
        }
        let Some(fire) = self.seen(lit).fire else { return };
        let (lay, much) = lay(&fire);
        let rect = ground_rect(self.foot, self.scale);
        self.paint_as(painter, &format!("{}/ground", self.key), rect, 1.0, Kind::Ground { lay, dark: much.min(dark) });
    }

    /// Faintly upside down under its feet, as on ice.
    pub fn reflection(&self, painter: &Painter, lit: &Lit, strength: f32) {
        if smooth::graphics() == Graphics::Potato {
            return;
        }
        let rect = self.rect();
        // The same picture as `paint` asks for, laid the other way up.
        let mut shape = eframe::egui::epaint::Mesh::default();
        let kind = Kind::Lit { lit: self.seen(lit), shadows: None };
        let key = format!("{}/ice", self.key);
        let hidden = painter.with_clip_rect(Rect::from_min_size(pos2(-1.0e4, -1.0e4), vec2(1.0, 1.0)).union(rect));
        let texture = sprite::live_texture(&hidden, &key, rect, |px, off| self.shot(px, off, rect, kind));
        let Some(texture) = texture else { return };
        shape.texture_id = texture;
        let deep = 6.5 * self.scale;
        let v_foot = UP / (UP + DOWN);
        let (u0, u1) = if self.mirrored { (1.0, 0.0) } else { (0.0, 1.0) };
        for (y, v, alpha) in [(self.foot.y, v_foot, strength), (self.foot.y + deep, v_foot - deep / rect.height(), 0.0)] {
            for (x, u) in [(rect.left(), u0), (rect.right(), u1)] {
                shape.vertices.push(eframe::egui::epaint::Vertex { pos: pos2(x, y), uv: pos2(u, v), color: Color32::from_white_alpha((alpha * 255.0) as u8) });
            }
        }
        shape.indices.extend([0, 1, 2, 2, 1, 3]);
        painter.add(shape);
    }
}
