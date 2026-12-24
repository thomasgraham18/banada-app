//! The hour and the weather, laid over the still ground: tonight's picture is
//! the village as it was drawn, and dawn, day, dusk, cloud and rain are washes
//! of colour over it, strongest in the sky.

use eframe::egui::{
    epaint::Mesh,
    layers::ShapeIdx,
    pos2, vec2, Color32, Painter, Rect, Shape, Vec2,
};

use super::super::{layout::Layout, mesh};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Daytime {
    #[default]
    Night,
    Dawn,
    Day,
    Dusk,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Weather {
    /// A few flakes: the village's own, where no town's weather is asked for.
    #[default]
    Flurries,
    Clear,
    Cloudy,
    Rain,
    Snow,
    /// Snow on a wind.
    Blizzard,
}

impl Weather {
    pub fn snows(self) -> bool {
        matches!(self, Weather::Flurries | Weather::Snow | Weather::Blizzard)
    }

    fn overcast(self) -> f32 {
        match self {
            Weather::Flurries | Weather::Clear => 0.0,
            Weather::Snow | Weather::Cloudy => 0.6,
            Weather::Rain | Weather::Blizzard => 1.0,
        }
    }
}

/// What is in the air over the village.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Air {
    pub day: Daytime,
    pub weather: Weather,
}

/// The light of the hour and the weather, for whatever is shaded: the one
/// setting of it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Light {
    /// What reaches every side of a thing.
    pub ambient: Color32,
    /// The moon's or the sun's.
    pub key: Color32,
    /// Toward the key light: right, up and out of the screen, of length 1. It
    /// stays on the left, where the shadows are laid away from.
    pub toward: [f32; 3],
    /// How much it is night, 0 by day to 1: how far fires and windows carry.
    pub night: f32,
}

impl Air {
    pub fn light(self) -> Light {
        let (ambient, key, [x, y, z], night): ([u8; 3], [u8; 3], [f32; 3], f32) = match self.day {
            Daytime::Night => ([92, 112, 176], [190, 214, 255], [-0.45, 0.72, 0.53], 1.0),
            Daytime::Dawn => ([150, 136, 178], [255, 190, 150], [-0.80, 0.30, 0.52], 0.45),
            Daytime::Day => ([186, 208, 238], [255, 244, 214], [-0.45, 0.72, 0.53], 0.0),
            Daytime::Dusk => ([124, 104, 160], [255, 150, 100], [-0.80, 0.30, 0.52], 0.55),
        };
        // Cloud takes from the key light and gives a little to the rest.
        let cloud = self.weather.overcast();
        let color = |[r, g, b]: [u8; 3]| Color32::from_rgb(r, g, b);
        Light {
            ambient: color(ambient),
            key: color(ambient).lerp_to_gamma(color(key), 1.0 - 0.6 * cloud),
            toward: [x, y, z],
            night,
        }
    }
}

/// A wash down the picture: how far down, the colour and how strong.
type Wash = [(f32, [u8; 3], f32); 4];

const DAWN: Wash = [(0.0, [84, 96, 170], 0.72), (0.32, [255, 186, 150], 0.66), (0.42, [170, 160, 210], 0.3), (1.0, [120, 150, 215], 0.22)];
const DAY: Wash = [(0.0, [96, 170, 240], 0.9), (0.31, [196, 232, 255], 0.78), (0.42, [190, 222, 250], 0.55), (1.0, [170, 208, 246], 0.48)];
const DUSK: Wash = [(0.0, [48, 40, 100], 0.6), (0.32, [255, 140, 96], 0.72), (0.42, [130, 90, 150], 0.28), (1.0, [60, 66, 140], 0.16)];
const CLOUD: Wash = [(0.0, [44, 52, 82], 0.82), (0.32, [92, 104, 140], 0.6), (0.42, [70, 86, 130], 0.2), (1.0, [48, 62, 110], 0.14)];

fn wash(painter: &Painter, rect: Rect, wash: &Wash, strength: f32) {
    let mut mesh = Mesh::default();
    for (i, &(down, [r, g, b], opacity)) in wash.iter().enumerate() {
        let y = rect.top() + rect.height() * down;
        let color = Color32::from_rgb(r, g, b).gamma_multiply(opacity * strength);
        mesh.colored_vertex(pos2(rect.left(), y), color);
        mesh.colored_vertex(pos2(rect.right(), y), color);
        if i > 0 {
            let a = 2 * i as u32 - 2;
            mesh.add_triangle(a, a + 1, a + 2);
            mesh.add_triangle(a + 2, a + 1, a + 3);
        }
    }
    painter.add(Shape::mesh(mesh));
}

/// Over the ground of `layout`, before anything stands on it. A theme on a
/// light ground is daytime already, and is left as it is.
pub(in super::super) fn grade(painter: &Painter, layout: &Layout, air: Air) {
    if crate::look().light {
        return;
    }
    let ground = layout.ground();
    let painter = painter.with_clip_rect(ground.intersect(painter.clip_rect()));
    let by_hour = match air.day {
        Daytime::Night => None,
        Daytime::Dawn => Some(&DAWN),
        Daytime::Day => Some(&DAY),
        Daytime::Dusk => Some(&DUSK),
    };
    if let Some(colors) = by_hour {
        wash(&painter, ground, colors, 1.0);
    }
    let cloud = air.weather.overcast();
    if cloud > 0.0 {
        // By night it only hides the stars; by day it takes less of the light.
        wash(&painter, ground, &CLOUD, if air.day == Daytime::Night { cloud } else { cloud * 0.6 });
    }
    if air.day == Daytime::Day && cloud < 0.5 {
        let s = layout.scale;
        let sun = layout.scene.min + vec2(layout.map.x * 0.28, 205.0 + layout.lift) * s;
        for (size, strength) in [(190.0, 0.12), (120.0, 0.22)] {
            painter.add(mesh::soft_ellipse(sun, Vec2::splat(size * s), Color32::from_rgb(255, 236, 170).gamma_multiply(strength), 0.2, 1.0));
        }
        painter.circle_filled(sun, 70.0 * s, Color32::from_rgb(255, 244, 200));
    }
}

/// Draw with `draw`, then move each shape it added by what `shift` says for
/// where the shape is.
pub(in super::super) fn moved(painter: &Painter, shift: impl Fn(Rect) -> Vec2, draw: impl FnOnce(&Painter)) {
    let (ctx, layer) = (painter.ctx().clone(), painter.layer_id());
    let start = ctx.graphics_mut(|g| g.entry(layer).next_idx());
    draw(painter);
    ctx.graphics_mut(|g| {
        let list = g.entry(layer);
        for i in start.0..list.next_idx().0 {
            list.mutate_shape(ShapeIdx(i), |c| {
                // A place kept for later (a buddy's shadow) has no bounds yet.
                let bounds = c.shape.visual_bounding_rect();
                if !bounds.is_finite() {
                    return;
                }
                let by = shift(bounds);
                if by != Vec2::ZERO && by.is_finite() {
                    c.shape.translate(by);
                }
            });
        }
    });
}
