//! The warm light, painted last, over everything: glows round doors and fires,
//! and the lighthouse's beam. None on a ground that shows no light.

use eframe::egui::{
    epaint::Mesh, layers::ShapeIdx,
    pos2, vec2, Color32, ColorImage, Context, Id, Painter, Pos2, Rect, Shape, TextureHandle, TextureOptions, Vec2,
};

use crate::lit::Around;

use super::{
    alive::{Depth, Light},
    layout::{Layout, Place},
    mesh,
    palette::ink,
};

/// A campfire's own light.
pub const FIRE: Color32 = Color32::from_rgb(0xff, 0xa0, 0x3c);

fn warm_id() -> Id {
    Id::unique("banada-village-warm")
}

/// How far the view has moved what is being drawn, for its shadow to follow.
pub(super) fn moved_by(ctx: &Context, by: Vec2) {
    ctx.data_mut(|d| d.insert_temp(shift_id(), by));
}

fn shift_id() -> Id {
    Id::unique("banada-village-shift")
}

/// What lights the buddy whose feet are at `ground`, by the hour's light
/// `sky`: the warm glow that reaches it most, or else the sun or moon.
pub(super) fn on(ctx: &Context, ground: Pos2, sky: Light, slot: ShapeIdx) -> Around {
    // The light theme is its own daylight.
    let night = if crate::look().light { 0.0 } else { sky.night };
    let tint = Color32::WHITE.lerp_to_gamma(Color32::from_rgb(0xc4, 0xce, 0xfb), night);
    let tint = [tint.r(), tint.g(), tint.b()];
    let shift: Vec2 = ctx.data(|d| d.get_temp(shift_id())).unwrap_or_default();
    let warm: Vec<(Pos2, f32, Color32)> = ctx.data(|d| d.get_temp(warm_id())).unwrap_or_default();
    // How much of a glow reaches this far, a buddy standing a little outside it.
    let reaches = |(at, radius, _): &(Pos2, f32, Color32)| 1.0 - at.distance(ground) / (radius * 2.2).max(1.0);
    match warm.iter().filter(|g| night > 0.3 && reaches(g) > 0.0).max_by(|a, b| reaches(a).total_cmp(&reaches(b))) {
        Some(glow) => Around { night: tint, from: glow.0, colour: [0xff, 0x9a, 0x4a], strength: (reaches(glow) * 1.6).clamp(0.35, 1.0) * night, slot, shift },
        None => {
            let from = pos2(ground.x + 4000.0 * sky.toward[0], ground.y);
            Around { night: tint, from, colour: [sky.key.r(), sky.key.g(), sky.key.b()], strength: 0.3, slot, shift }
        }
    }
}

/// How high a glow is for its width, lying on the ground.
pub const FLAT: f32 = 0.42;

/// The picture of one glow, white, to be added to what is under it.
fn glow_texture(ctx: &Context) -> TextureHandle {
    let id = Id::unique("banada-village-glow");
    if let Some(texture) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return texture;
    }
    const SIDE: usize = 128;
    let pixels = (0..SIDE * SIDE)
        .map(|i| {
            let at = vec2((i % SIDE) as f32 + 0.5, (i / SIDE) as f32 + 0.5) / (SIDE as f32 / 2.0) - vec2(1.0, 1.0);
            let r = at.length();
            let strength = match r {
                r if r < 0.35 => 0.62 + (0.26 - 0.62) * r / 0.35,
                r if r < 1.0 => 0.26 * (1.0 - r) / 0.65,
                _ => 0.0,
            };
            // A screen blend adds less than it is given.
            let v = (strength * 0.85 * 255.0) as u8;
            Color32::from_rgba_premultiplied(v, v, v, 0)
        })
        .collect();
    let texture = ctx.load_texture("village-glow", ColorImage::new([SIDE, SIDE], pixels), TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, texture.clone()));
    texture
}

/// The glows gathered while the village is drawn, on screen.
#[derive(Default)]
pub struct Lights(Vec<(Rect, Color32)>);

impl Lights {
    /// A glow round `at` (the point's `width` counts for nothing), `radius`
    /// map units wide each way and `tall` of that high.
    pub fn glow(&mut self, layout: &Layout, at: Place, radius: f32, color: Color32, strength: f32, tall: f32) {
        let middle = layout.to_screen(at.group, at.x, at.y);
        let size = vec2(radius, radius * tall) * 2.0 * layout.scale;
        self.0.push((Rect::from_center_size(middle, size), color.gamma_multiply(strength)));
    }

    /// Each with what it lights, as the view moves.
    pub(super) fn moved(&mut self, view: Depth) {
        for (rect, _) in &mut self.0 {
            *rect = rect.translate(view.at(rect.center().y));
        }
    }

    /// Keep where the warm ones are, for the buddies that stand among them.
    pub(super) fn for_buddies(&self, ctx: &Context) {
        let warm: Vec<(Pos2, f32, Color32)> = self.0.iter().filter(|(_, c)| c.r() > c.b()).map(|(r, c)| (r.center(), r.width() / 2.0, *c)).collect();
        ctx.data_mut(|d| d.insert_temp(warm_id(), warm));
    }

    pub(super) fn paint(&self, painter: &Painter) {
        if crate::look().glow <= 0.0 || self.0.is_empty() {
            return;
        }
        let mut mesh = Mesh::with_texture(glow_texture(painter.ctx()).id());
        for &(rect, color) in &self.0 {
            mesh.add_rect_with_uv(rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), color);
        }
        painter.add(Shape::mesh(mesh));
    }
}

/// `color` as light added to what is under it, this strong.
fn added(color: Color32, strength: f32) -> Color32 {
    let [r, g, b] = [color.r(), color.g(), color.b()].map(|c| (f32::from(c) * strength) as u8);
    Color32::from_rgba_premultiplied(r, g, b, 0)
}

/// One beam: across the sky from the lamp to a far end `from` to `to` high,
/// its edges soft. `strengths`: along it, evenly.
fn beam(painter: &Painter, lamp: [Pos2; 2], end: [Pos2; 2], strengths: &[f32]) {
    const SOFT: f32 = 14.0;
    let light = Color32::from_rgb(0xff, 0xe0, 0x96);
    let soft = SOFT * (lamp[1].y - lamp[0].y) / 16.0;
    let mut edges: [Vec<(Pos2, Color32)>; 4] = Default::default();
    for (i, &strength) in strengths.iter().enumerate() {
        let t = i as f32 / (strengths.len() - 1) as f32;
        let (mut top, mut low) = (lamp[0].lerp(end[0], t), lamp[1].lerp(end[1], t));
        let (above, below) = (top - vec2(0.0, soft), low + vec2(0.0, soft));
        // At the lamp the beam is thinner than its soft edges, which must not cross.
        top.y += soft;
        low.y -= soft;
        if top.y > low.y {
            top = top.lerp(low, 0.5);
            low = top;
        }
        edges[0].push((above, Color32::TRANSPARENT));
        edges[1].push((top, added(light, strength)));
        edges[2].push((low, added(light, strength)));
        edges[3].push((below, Color32::TRANSPARENT));
    }
    for pair in edges.windows(2) {
        painter.add(mesh::ribbon(&pair[0], &pair[1]));
    }
}

/// The lighthouse's two beams and the glow of its lamp. `lighthouse`: where it
/// stands.
pub(super) fn beams(painter: &Painter, layout: &Layout, lighthouse: Place, lights: &mut Lights) {
    if crate::look().glow <= 0.0 {
        return;
    }
    let at = |x: f32, y: f32| layout.to_screen(lighthouse.group, x, y);
    let lamp = [at(3130.0, 352.0), at(3130.0, 368.0)];
    beam(painter, lamp, [at(1900.0, 100.0), at(1900.0, 330.0)], &[0.45, 0.12, 0.0]);
    beam(painter, lamp, [at(5200.0, 470.0), at(5200.0, 900.0)], &[0.45, 0.26, 0.08]);
    lights.glow(layout, Place::new(lighthouse.group, 3130.0, 360.0, 0.0), 110.0, ink::GOLD, 0.7, 1.0);
}
