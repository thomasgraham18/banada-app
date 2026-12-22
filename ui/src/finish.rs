//! Finishes: better versions of a thing bought for the corner or the village.
//! No new art: the thing is drawn as always and then recoloured. A sticker
//! keeps its navy line and takes the finish by how light each part is
//! (`recolor_sticker`). Every other colour
//! keeps its alpha and how strongly it stands out from the ground, and takes
//! the finish's colour for that strength. Drawings from SVG are recoloured as
//! their pixels are made (`sprite` asks `current`); egui's own shapes are
//! rewritten after they are added. Wrap the drawing in `paint`.

use std::f32::consts::TAU;

use eframe::egui::{
    self,
    epaint::{shape_transform::adjust_colors, ColorMode, TextureId},
    Color32, Context, Id, Painter, Rect, Shape,
};

/// The finishes, in order: 1 is the first. 0 is the thing as it comes.
pub const NAMES: [&str; 8] = ["Frosted", "Copper", "Silver", "Gold", "Ember", "Midnight", "Aurora", "Banadium"];
pub const MOST: u8 = NAMES.len() as u8;
const AURORA: u8 = 7;
const BANADIUM: u8 = 8;

pub fn name(n: u8) -> &'static str {
    usize::from(n).checked_sub(1).and_then(|i| NAMES.get(i)).copied().unwrap_or("Plain")
}

/// The stops of each finish, from what stands out least to what stands out
/// most: on a dark ground, then on a light one.
type Ramp = [[u8; 3]; 3];
const DARK: [Ramp; 8] = [
    [[0x6f, 0xa8, 0xff], [0xc2, 0xe0, 0xff], [0xf2, 0xf8, 0xff]],
    [[0x8f, 0x45, 0x28], [0xd2, 0x74, 0x42], [0xff, 0xb4, 0x8a]],
    [[0x68, 0x6c, 0x76], [0xa4, 0xa9, 0xb2], [0xdc, 0xdf, 0xe4]],
    [[0xb0, 0x7c, 0x00], [0xf2, 0xbc, 0x0c], [0xff, 0xe8, 0x5c]],
    [[0xb0, 0x1c, 0x10], [0xff, 0x4a, 0x14], [0xff, 0xa8, 0x2c]],
    [[0x2c, 0x2a, 0x96], [0x44, 0x46, 0xe0], [0x78, 0x80, 0xff]],
    // Aurora goes by place, not by strength: see `ramp`.
    [[0x3d, 0xff, 0xb4], [0x3c, 0xa0, 0xff], [0xc2, 0x62, 0xff]],
    [[0xb8, 0x9a, 0x5c], [0xea, 0xd6, 0x9c], [0xff, 0xf6, 0xda]],
];
const LIGHT: [Ramp; 8] = [
    [[0x8f, 0xc0, 0xe8], [0x4f, 0x94, 0xd0], [0x2a, 0x74, 0xbc]],
    [[0xc9, 0x8a, 0x63], [0xac, 0x57, 0x28], [0x80, 0x36, 0x10]],
    [[0xa6, 0xaa, 0xb0], [0x76, 0x7b, 0x84], [0x50, 0x54, 0x5c]],
    [[0xe4, 0xb8, 0x10], [0xbc, 0x90, 0x00], [0x96, 0x72, 0x00]],
    [[0xf0, 0x88, 0x30], [0xe0, 0x34, 0x10], [0xa8, 0x10, 0x04]],
    [[0x4c, 0x44, 0xa8], [0x2a, 0x14, 0x70], [0x14, 0x02, 0x3c]],
    [[0x00, 0x9c, 0x6c], [0x14, 0x66, 0xd8], [0x8c, 0x24, 0xc4]],
    [[0xc0, 0xae, 0x80], [0x9a, 0x86, 0x52], [0x74, 0x62, 0x36]],
];

/// A finish being painted in, and the time for Banadium's shimmer (`None`:
/// it stands still).
#[derive(Clone, Copy)]
pub(crate) struct Coat {
    pub n: u8,
    pub time: Option<f64>,
}

fn id() -> Id {
    Id::unique("banada-finish")
}

pub(crate) fn current(ctx: &Context) -> Option<Coat> {
    ctx.data(|d| d.get_temp::<Coat>(id()))
}

/// Draw with `draw` in finish `n` (0: as it comes). `time` moves Banadium's
/// shimmer: give it only while things may move and somebody is looking.
pub fn paint<R>(painter: &Painter, n: u8, time: Option<f64>, draw: impl FnOnce(&Painter) -> R) -> R {
    if n == 0 || n > MOST {
        return draw(painter);
    }
    let (ctx, layer) = (painter.ctx().clone(), painter.layer_id());
    let start = ctx.graphics_mut(|g| g.entry(layer).next_idx());
    ctx.data_mut(|d| d.insert_temp(id(), Coat { n, time }));
    let out = draw(painter);
    ctx.data_mut(|d| d.remove::<Coat>(id()));
    let (ground, light) = (crate::look().ground, crate::look().light);
    let end = ctx.graphics_mut(|g| {
        let list = g.entry(layer);
        let end = list.next_idx();
        // Where the whole thing is, for what goes by place.
        let mut all = Rect::NOTHING;
        for i in start.0..end.0 {
            list.mutate_shape(egui::layers::ShapeIdx(i), |c| {
                let r = c.shape.visual_bounding_rect();
                if r.is_finite() && r.is_positive() {
                    all = all.union(r);
                }
            });
        }
        for i in start.0..end.0 {
            list.mutate_shape(egui::layers::ShapeIdx(i), |c| recolor_shape(&mut c.shape, n, time, all, ground, light));
        }
        end
    });
    if n == BANADIUM && time.is_some() && end.0 > start.0 {
        crate::smooth::next(&ctx);
    }
    out
}

/// How far across `all` this is, 0 to 1.
fn across(x: f32, all: Rect) -> f32 {
    if all.width() > 0.0 { ((x - all.left()) / all.width()).clamp(0.0, 1.0) } else { 0.5 }
}

/// How bright Banadium's passing light is at `u` across, 0 to 1.
pub(crate) fn shimmer(u: f32, time: f64) -> f32 {
    let t = (time / 5.0).rem_euclid(1.0) as f32;
    (TAU * (u * 0.8 - t)).cos().max(0.0).powi(8)
}

fn recolor_shape(shape: &mut Shape, n: u8, time: Option<f64>, all: Rect, ground: Color32, light: bool) {
    match shape {
        Shape::Vec(shapes) => shapes.iter_mut().for_each(|s| recolor_shape(s, n, time, all, ground, light)),
        // A drawing's pixels are in its finish already.
        Shape::Mesh(mesh) if mesh.texture_id != TextureId::default() => {}
        // A line that runs a long way changes along it.
        Shape::Path(path) if n == AURORA || (n == BANADIUM && time.is_some()) => {
            if path.fill != Color32::TRANSPARENT {
                let u = across(shape_middle(&path.points), all);
                path.fill = tinted(path.fill, n, u, time, ground, light);
            }
            if let ColorMode::Solid(color) = path.stroke.color {
                path.stroke.color = ColorMode::UV(std::sync::Arc::new(move |_, at| tinted(color, n, across(at.x, all), time, ground, light)));
            }
        }
        _ => {
            let u = across(shape.visual_bounding_rect().center().x, all);
            adjust_colors(shape, move |c| *c = tinted(*c, n, u, time, ground, light));
        }
    }
}

fn shape_middle(points: &[egui::Pos2]) -> f32 {
    points.iter().map(|p| p.x).sum::<f32>() / points.len().max(1) as f32
}

/// Between three stops, `t` from 0 to 1.
fn along(ramp: &Ramp, t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0) * 2.0;
    let (a, b, f) = if t < 1.0 { (ramp[0], ramp[1], t) } else { (ramp[1], ramp[2], t - 1.0) };
    std::array::from_fn(|i| f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * f)
}

/// The finish's colour for a colour of this strength, at `u` across.
fn ramp(n: u8, rgb: [f32; 3], u: f32, light: bool) -> [f32; 3] {
    let luma = (0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2]) / 255.0;
    // How much it stands out: bright on night, dark on day.
    let strength = if light { (0.6 - luma) / 0.55 } else { (luma - 0.45) / 0.5 }.clamp(0.0, 1.0);
    let ramp = &(if light { LIGHT } else { DARK })[usize::from(n.clamp(1, MOST) - 1)];
    if n != AURORA {
        return along(ramp, strength);
    }
    let by_place = along(ramp, u);
    let k = 0.75 + 0.25 * strength;
    by_place.map(|c| if light { c } else { c * k })
}

/// The colour (straight, not premultiplied) in finish `n`. What is the
/// ground's own colour stays: it hides what is behind a thing.
fn map(rgb: [u8; 3], n: u8, u: f32, ground: Color32, light: bool) -> [f32; 3] {
    let g = [ground.r(), ground.g(), ground.b()];
    let near = rgb.iter().zip(g).all(|(a, b)| a.abs_diff(b) < 20);
    let rgb = rgb.map(f32::from);
    if near { rgb } else { ramp(n, rgb, u, light) }
}

fn tinted(color: Color32, n: u8, u: f32, time: Option<f64>, ground: Color32, light: bool) -> Color32 {
    let [r, g, b, a] = color.to_srgba_unmultiplied();
    if a == 0 {
        return color;
    }
    let mut out = map([r, g, b], n, u, ground, light);
    if let Some(time) = time.filter(|_| n == BANADIUM) {
        let s = 0.7 * shimmer(u, time);
        out = out.map(|c| c + (255.0 - c) * s);
    }
    Color32::from_rgba_unmultiplied(out[0] as u8, out[1] as u8, out[2] as u8, a)
}

/// Recolour a drawing's premultiplied pixels, `width` to a row.
pub(crate) fn recolor_pixels(rgba: &mut [u8], width: u32, n: u8) {
    let (ground, light) = (crate::look().ground, crate::look().light);
    let width = width.max(1) as usize;
    // Where the lines are (not the room around them, nor their glow), so
    // that what goes by place runs from one side of the thing to the other.
    let (from, to) = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .enumerate()
        .filter(|(_, p)| p[3] > 160)
        .fold((width, 0), |(from, to), (i, _)| (from.min(i % width), to.max(i % width)));
    let wide = to.saturating_sub(from).max(1) as f32;
    for (i, p) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let a = p[3];
        if a == 0 {
            continue;
        }
        let k = 255.0 / f32::from(a);
        let straight = [p[0], p[1], p[2]].map(|c| (f32::from(c) * k).min(255.0) as u8);
        let u = ((i % width).saturating_sub(from) as f32 / wide).min(1.0);
        let out = map(straight, n, u, ground, light);
        for (to, c) in p.iter_mut().zip(out) {
            *to = (c / k).round().clamp(0.0, f32::from(a)) as u8;
        }
    }
}

/// A sticker's finish, from its shaded side to where the light catches it.
const STICKER: [[[u8; 3]; 4]; 8] = [
    [[0x1f, 0x52, 0xb0], [0x3f, 0x86, 0xe0], [0x74, 0xbe, 0xfa], [0xc4, 0xec, 0xff]],
    [[0x5e, 0x24, 0x10], [0x9c, 0x46, 0x22], [0xd8, 0x7c, 0x4a], [0xff, 0xc0, 0x98]],
    [[0x44, 0x48, 0x52], [0x72, 0x77, 0x82], [0xa8, 0xad, 0xb6], [0xe4, 0xe6, 0xea]],
    [[0x84, 0x54, 0x00], [0xc8, 0x90, 0x00], [0xfa, 0xc4, 0x10], [0xff, 0xee, 0x80]],
    [[0x72, 0x08, 0x08], [0xc4, 0x22, 0x0c], [0xff, 0x5c, 0x14], [0xff, 0xba, 0x38]],
    [[0x1c, 0x14, 0x52], [0x30, 0x28, 0x90], [0x4a, 0x46, 0xd4], [0x8e, 0x92, 0xff]],
    // Aurora goes by place: see `recolor_sticker`.
    [[0x2a, 0xf0, 0xa4], [0x34, 0x9c, 0xff], [0xb8, 0x56, 0xfa], [0xb8, 0x56, 0xfa]],
    [[0x76, 0x60, 0x34], [0xac, 0x90, 0x52], [0xe4, 0xcc, 0x88], [0xff, 0xf6, 0xd4]],
];

/// Recolour a sticker's pixels (straight RGBA, `width` to a row) in finish `n`.
/// Alpha stays and so does the navy line; the rest takes the finish's colour
/// for how light it is.
pub(crate) fn recolor_sticker(rgba: &mut [u8], width: u32, n: u8) {
    let width = width.max(1) as usize;
    let last = (width - 1).max(1) as f32;
    for (i, p) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        if p[3] == 0 {
            continue;
        }
        let out = coated([p[0], p[1], p[2]], n, (i % width) as f32 / last);
        p[..3].copy_from_slice(&out);
    }
}

fn coated(rgb: [u8; 3], n: u8, u: f32) -> [u8; 3] {
    let luma = (0.299 * f32::from(rgb[0]) + 0.587 * f32::from(rgb[1]) + 0.114 * f32::from(rgb[2])) / 255.0;
    // The line's navy (and eyes, doorways) stays; a soft step keeps its edge smooth.
    let take = ((luma - 0.23) / 0.12).clamp(0.0, 1.0);
    let strength = ((luma - 0.32) / 0.7).clamp(0.0, 1.0);
    let ramp = &STICKER[usize::from(n.clamp(1, MOST) - 1)];
    let between = |a: [u8; 3], b: [u8; 3], f: f32| -> [f32; 3] { std::array::from_fn(|i| f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * f) };
    let new = if n == AURORA {
        // Across from mint to violet, darker in the shade and pale in the light.
        let at = u.clamp(0.0, 1.0) * 2.0;
        let hue = if at < 1.0 { between(ramp[0], ramp[1], at) } else { between(ramp[1], ramp[2], at - 1.0) };
        let pale = ((strength - 0.7) * 2.0).max(0.0);
        hue.map(|c| c * (0.45 + 0.65 * strength).min(1.0) * (1.0 - pale) + 255.0 * pale)
    } else {
        let at = strength * 3.0;
        let i = (at as usize).min(2);
        between(ramp[i], ramp[i + 1], at - i as f32)
    };
    std::array::from_fn(|i| (f32::from(rgb[i]) + (new[i] - f32::from(rgb[i])) * take).round().clamp(0.0, 255.0) as u8)
}

/// A square of the finish itself, for picking it.
pub fn swatch(painter: &Painter, rect: Rect, n: u8) {
    if n == 0 {
        painter.rect_stroke(rect, 0, egui::Stroke::new(1.5, crate::pal::muted()), egui::StrokeKind::Inside);
        return;
    }
    let light = crate::look().light;
    let ramp = &(if light { LIGHT } else { DARK })[usize::from(n.min(MOST) - 1)];
    let parts = 6;
    for i in 0..parts {
        let [r, g, b] = along(ramp, i as f32 / (parts - 1) as f32).map(|c| c as u8);
        let w = rect.width() / parts as f32;
        let part = Rect::from_min_size(rect.min + egui::vec2(w * i as f32, 0.0), egui::vec2(w + 0.5, rect.height()));
        painter.rect_filled(part.intersect(rect), 0, Color32::from_rgb(r, g, b));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokens::Theme;

    #[test]
    fn a_sticker_looks_different_in_each_finish_and_keeps_its_line() {
        // Snow and a spruce's green, plain and in each finish.
        for rgb in [[0xd6, 0xec, 0xff], [0x2f, 0xb4, 0x88]] {
            let made: Vec<[u8; 3]> = std::iter::once(rgb).chain((1..=MOST).map(|n| coated(rgb, n, 0.5))).collect();
            for (i, a) in made.iter().enumerate() {
                for b in &made[i + 1..] {
                    let apart: u32 = a.iter().zip(b).map(|(a, b)| u32::from(a.abs_diff(*b))).sum();
                    assert!(apart > 40, "{rgb:?}: {a:?} {b:?}");
                }
            }
        }
        let mut px = [0x1d, 0x2c, 0x66, 200, 9, 9, 9, 0];
        recolor_sticker(&mut px, 2, 4);
        assert_eq!(px, [0x1d, 0x2c, 0x66, 200, 9, 9, 9, 0]);
    }

    #[test]
    fn eight_finishes_differ_from_each_other_and_keep_alpha_and_the_ground() {
        for theme in [Theme::Igloo, Theme::Daylight] {
            let look = theme.look();
            // The accent, as a line of a drawing has it.
            let line = [look.accent.r(), look.accent.g(), look.accent.b()];
            let made: Vec<[u8; 3]> = (1..=MOST).map(|n| map(line, n, 0.5, look.ground, look.light).map(|c| c as u8)).collect();
            for (i, a) in made.iter().enumerate() {
                for b in &made[i + 1..] {
                    let apart: u32 = a.iter().zip(b).map(|(a, b)| u32::from(a.abs_diff(*b))).sum();
                    assert!(apart > 40, "{theme:?}: {a:?} {b:?}");
                }
            }
            let ground = [look.ground.r(), look.ground.g(), look.ground.b()];
            assert_eq!(map(ground, 4, 0.0, look.ground, look.light), ground.map(f32::from));
        }
        let half = Color32::from_rgba_unmultiplied(0x7f, 0xf0, 0xff, 100);
        assert_eq!(tinted(half, 4, 0.0, None, Color32::BLACK, false).a(), 100);
        assert_eq!((name(0), name(1), name(8), name(9)), ("Plain", "Frosted", "Banadium", "Plain"));
    }
}
