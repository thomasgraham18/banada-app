//! An aura as light around a buddy: a companion that circles it, a rune ring
//! in the snow or a band of northern light (`Signature`), nearly invisible at
//! rest and flaring when it cheers (`cheer`). Flat meshes of light, one behind
//! the buddy and one in front of it, so nothing is built or kept: all of it
//! comes from where the buddy stands and the time.
//!
//! Lengths are worked out from how far the buddy stands out from its middle
//! (`r`) and how high it is (`h`), in points.

use std::f32::consts::{PI, TAU};

use banada_core::aura::{Aura, Colours, Signature};

use eframe::egui::{
    self,
    epaint::{Vertex, WHITE_UV},
    pos2, vec2, Color32, Id, Mesh, Painter, Pos2, Shape as Drawing,
};

use crate::model::Rgb;

/// How long a cheer lasts, in seconds, from waking to rest.
pub const CHEER: f64 = 6.0;

/// An aura's moment when nothing moves.
pub(crate) const STILL: f64 = 12.0;

fn cheer_id(aura: &Aura) -> Id {
    Id::unique(("banada-aura-cheer", *aura))
}

/// A win, a new level, a happy moment: every drawing of this aura flares.
pub fn cheer(ctx: &egui::Context, aura: &Aura) {
    let aura = aura.tidy();
    ctx.data_mut(|d| {
        let now = d.get_temp::<f64>(Id::unique("banada-aura-now")).unwrap_or_default();
        // One still going is left to finish, so the companion never jumps.
        if d.get_temp::<f64>(cheer_id(&aura)).is_none_or(|at| now - at >= CHEER) {
            d.insert_temp(cheer_id(&aura), now);
        }
    });
    ctx.request_repaint();
}

/// Seconds since it cheered, while it still does.
pub(crate) fn since(ctx: &egui::Context, aura: &Aura) -> Option<f64> {
    let now = ctx.input(|i| i.time);
    ctx.data_mut(|d| {
        d.insert_temp(Id::unique("banada-aura-now"), now);
        d.get_temp::<f64>(cheer_id(&aura.tidy())).map(|at| now - at).filter(|s| (0.0..CHEER).contains(s))
    })
}

/// Soft from 0 to 1.
fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How far awake it is, 0 at rest, `since` seconds into a cheer.
pub fn flare(since: Option<f64>) -> f32 {
    let Some(s) = since.map(|s| s as f32) else { return 0.0 };
    ease(s / 0.3) * (1.0 - ease((s - 3.2) / 1.8))
}

/// A short flash, at its height `at` seconds in.
fn flash(since: Option<f64>, at: f32, wide: f32) -> f32 {
    since.map_or(0.0, |s| (-((s as f32 - at) / wide).powi(2)).exp())
}

/// The light along a buddy's outline that everybody's aura has, from below
/// (`low`) to above (`high`), where its solid border would be. `strength` 0 to
/// 1: nearly nothing at rest, strong on a cheer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edge {
    pub low: Rgb,
    pub high: Rgb,
    pub strength: f32,
}

impl Edge {
    pub fn of(aura: &Aura, since: Option<f64>) -> Edge {
        let [first, second] = steps(&aura.tidy());
        Edge { low: first[1], high: second[1], strength: flare(since) }
    }

    /// How far it reaches, for a solid border `wide`.
    pub(crate) fn reach(wide: f32) -> f32 {
        3.0 * wide
    }

    /// How strong it is `far` from the shape. The graphics card does the same (`gpu.rs`).
    pub(crate) fn at(&self, far: f32, wide: f32) -> f32 {
        let s = self.strength;
        let line = (wide * (0.5 + 0.5 * s) + 0.5 - far).clamp(0.0, 1.0) * (0.22 + 0.78 * s);
        let halo = (1.0 - far / Edge::reach(wide)).clamp(0.0, 1.0).powi(2) * (0.08 + 0.55 * s);
        line.max(halo)
    }
}

/// Where the buddy an aura is painted around stands.
#[derive(Clone, Copy, Debug)]
pub struct Stand {
    pub foot: Pos2,
    pub r: f32,
    pub h: f32,
}

/// What is painted before the buddy and after it.
#[derive(Default)]
pub struct Lights {
    pub behind: Mesh,
    pub front: Mesh,
}

/// A colour as strong as `k`. It adds to what is under it; on a light ground,
/// where light can't be added, it covers it instead.
#[derive(Clone, Copy)]
struct Ink {
    alpha: f32,
    cover: bool,
}

impl Ink {
    fn of(self, c: Rgb, k: f32) -> Color32 {
        let k = (k * self.alpha).clamp(0.0, 1.0);
        let [r, g, b] = c.map(|v| (f32::from(v) * k).round() as u8);
        Color32::from_rgba_premultiplied(r, g, b, if self.cover { (255.0 * k).round() as u8 } else { 0 })
    }
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| (f32::from(a[i]) * (1.0 - t) + f32::from(b[i]) * t).round() as u8)
}

fn vertex(mesh: &mut Mesh, pos: Pos2, color: Color32) {
    mesh.vertices.push(Vertex { pos, uv: WHITE_UV, color });
}

/// Rows of points joined to the next: every row as long as the first.
fn sheet(mesh: &mut Mesh, ink: Ink, rows: &[Vec<(Pos2, Rgb, f32)>]) {
    let Some(long) = rows.first().map(Vec::len) else { return };
    let from = mesh.vertices.len() as u32;
    for &(at, c, k) in rows.iter().flatten() {
        vertex(mesh, at, ink.of(c, k));
    }
    let n = long as u32;
    for row in 0..rows.len() as u32 - 1 {
        for i in 0..n - 1 {
            let (a, b, c, d) = (from + row * n + i, from + row * n + i + 1, from + (row + 1) * n + i, from + (row + 1) * n + i + 1);
            mesh.add_triangle(a, b, c);
            mesh.add_triangle(b, d, c);
        }
    }
}

/// A line of light along `path`, each place with its width, colour and strength.
fn line(mesh: &mut Mesh, ink: Ink, path: &[(Pos2, f32, Rgb, f32)]) {
    if path.len() < 2 {
        return;
    }
    let mut rows = [(); 3].map(|()| Vec::with_capacity(path.len()));
    for (i, &(at, wide, c, k)) in path.iter().enumerate() {
        let along = path[(i + 1).min(path.len() - 1)].0 - path[i.saturating_sub(1)].0;
        let side = along.normalized().rot90() * wide;
        rows[0].push((at - side, c, 0.0));
        rows[1].push((at, c, k));
        rows[2].push((at + side, c, 0.0));
    }
    sheet(mesh, ink, &rows);
}

/// A line with its glow around it.
fn neon(mesh: &mut Mesh, ink: Ink, path: &[(Pos2, f32, Rgb, f32)]) {
    let soft: Vec<_> = path.iter().map(|&(p, w, c, k)| (p, w * 4.5, c, k * 0.34)).collect();
    line(mesh, ink, &soft);
    line(mesh, ink, path);
}

/// A round light, or a flat one on the ground.
fn pool(mesh: &mut Mesh, ink: Ink, at: Pos2, [rx, ry]: [f32; 2], c: Rgb, k: f32) {
    const ROUND: usize = 36;
    let rows: Vec<Vec<_>> = [(0.0, 1.0), (0.45, 0.55), (1.0, 0.0)]
        .iter()
        .map(|&(out, by)| {
            (0..=ROUND)
                .map(|i| {
                    let (sin, cos) = (i as f32 / ROUND as f32 * TAU).sin_cos();
                    (at + vec2(cos * rx * out, sin * ry * out), c, k * by)
                })
                .collect()
        })
        .collect();
    sheet(mesh, ink, &rows);
}

/// Everything an aura needs to be drawn at one moment.
struct Now {
    at: Stand,
    /// Counted in turns, so a PC that has been on for weeks still moves smoothly.
    time: f64,
    phase: f32,
    since: Option<f64>,
    f: f32,
    ink: Ink,
    /// Its two colours, plain and light.
    first: Rgb,
    second: Rgb,
    pale: Rgb,
}

impl Now {
    /// Where in a round of `secs` seconds, 0 to 1.
    fn turn(&self, secs: f64) -> f32 {
        ((self.time / secs).fract() as f32 + self.phase).rem_euclid(1.0)
    }

    fn wide(&self, of_height: f32) -> f32 {
        (self.at.h * of_height).max(0.6)
    }
}

/// A rune ring in the snow.
fn mark(n: &Now, out: &mut Lights) {
    let Stand { foot, r, h } = n.at;
    let middle = foot - vec2(0.0, 0.02 * h);
    let pulse = 0.5 + 0.5 * (n.turn(2.5) * TAU).sin();
    let k = 0.24 + 0.14 * pulse + 0.72 * n.f;
    let wide = r * 1.45 * (1.0 + 0.07 * n.f);
    let on = |out: f32, a: f32| middle + vec2(out * wide * a.cos(), out * wide * 0.27 * a.sin());
    let arc = |out: f32, from: f32, long: f32, c: Rgb, k: f32, thick: f32| -> Vec<_> { (0..=40).map(|i| (on(out, from + long * i as f32 / 40.0), thick, c, k)).collect() };
    pool(&mut out.behind, n.ink, middle, [wide, wide * 0.27], n.first, 0.07 + 0.25 * n.f);
    let turn = n.turn(10.0) * TAU;
    neon(&mut out.behind, n.ink, &arc(1.0, 0.0, TAU, n.first, k, n.wide(0.008)));
    for i in 0..3 {
        neon(&mut out.behind, n.ink, &arc(0.8, turn + i as f32 * TAU / 3.0, 1.55, n.second, k, n.wide(0.006)));
    }
    for i in 0..6 {
        let a = -turn + i as f32 * PI / 3.0;
        let c = if i % 2 == 0 { n.second } else { n.first };
        let rune = [on(0.50, a), on(0.68, a + 0.13), on(0.62, a - 0.10)].map(|p| (p, n.wide(0.006), c, k));
        neon(&mut out.behind, n.ink, &rune);
    }
    // Two waves run out of it when it wakes.
    for from in [0.05, 0.75] {
        let Some(u) = n.since.map(|s| (s as f32 - from) / 1.1).filter(|u| (0.0..1.0).contains(u)) else { continue };
        let far = 1.0 + 0.32 * (1.0 - (1.0 - u) * (1.0 - u));
        neon(&mut out.behind, n.ink, &arc(far, 0.0, TAU, mix(n.first, n.second, 0.5), 1.0 - u, n.wide(0.01)));
    }
}

/// The ribbon `u` of the way up, `ph` round in its sway: where it is, how much
/// of its height shows there, and whether it is in front.
fn ribbon_at(Stand { foot, r, h }: Stand, ph: f32, u: f32) -> (Pos2, f32, bool) {
    let a = 1.95 + u * TAU * 1.12 + 0.22 * (2.0 * ph).sin();
    let out = r * (1.55 - 0.25 * u) + 0.02 * h * (3.0 * PI * u + 3.0 * ph).sin();
    let y = foot.y - 0.05 * h - u * 0.98 * h + 0.025 * h * (5.0 * u + 4.0 * ph).sin();
    // Nothing of the band at its turns, left and right, where it would
    // stand edge-on and end in a straight upright edge: only the hem goes round.
    let full = (PI * u).sin().max(0.0).powf(0.8) * ease(a.sin().abs() * 1.25);
    // Higher than its chest it only passes behind: nothing may cross the face.
    // Nearly flat: more of a dip and the hem turns in a sharp point.
    (pos2(foot.x + out * a.cos(), y + out * 0.07 * a.sin()), full, a.sin() > 0.0 && u < 0.45)
}

/// One band of northern light, winding up round it.
fn ribbon(n: &Now, out: &mut Lights) {
    const MANY: usize = 110;
    let Stand { h, .. } = n.at;
    let ph = n.turn(10.0) * TAU;
    let high = h * (0.19 + 0.15 * n.f);
    let at = |u: f32| ribbon_at(n.at, ph, u);
    let mut start = 0;
    while start < MANY {
        let front = at((start as f32 + 0.5) / MANY as f32).2;
        let end = (start + 1..MANY).find(|&i| at((i as f32 + 0.5) / MANY as f32).2 != front).unwrap_or(MANY);
        let mesh = if front { &mut out.front } else { &mut out.behind };
        let mut rows = vec![Vec::new(); 4];
        let mut hem = Vec::new();
        for i in start..=end {
            let u = i as f32 / MANY as f32;
            let (low, full, _) = at(u);
            let c = mix(n.first, n.second, u);
            let taper = (PI * u).sin().max(0.0).powf(0.8);
            // The folds of northern light, running along it.
            let folds = 0.72 + 0.28 * (u * 55.0 - 14.0 * ph).sin();
            let k = (0.18 + 0.60 * n.f) * folds * taper;
            for (row, (up, by)) in rows.iter_mut().zip([(-0.04, 0.0), (0.04, 1.0), (0.55, 0.5), (1.0, 0.0)]) {
                row.push((low - vec2(0.0, up * high * full), c, k * by * full.sqrt()));
            }
            hem.push((low, n.wide(0.006) * (1.0 + 0.6 * n.f), c, ((0.34 + 0.62 * n.f) * taper * 1.3).min(1.0)));
        }
        sheet(mesh, n.ink, &rows);
        neon(mesh, n.ink, &hem);
        start = end;
    }
}

/// One small light that circles it, with a tail.
fn companion(n: &Now, out: &mut Lights) {
    const TAIL: usize = 36;
    let Stand { foot, r, h } = n.at;
    let f = n.f;
    // A cheer is one excited dash: a whole round more, in two parts, so it ends where it would be.
    let dash = n.since.map_or(0.0, |s| 0.5 * ease(s as f32 / 1.6) + 0.5 * ease((s as f32 - 3.0) / 2.5));
    let now = (n.turn(5.0) + dash) * TAU + 0.6;
    let at = |a: f32| (pos2(foot.x + r * 1.55 * a.cos(), foot.y - 0.46 * h + 0.2 * h * a.sin() + 0.02 * h * (3.0 * a).sin()), a.sin() > 0.0);
    let long = 1.0 + 1.7 * f;
    let size = n.wide(0.017) * (1.0 + 0.8 * f);
    let tail = |i: usize| {
        let u = i as f32 / TAIL as f32;
        let (p, front) = at(now - u * long);
        ((p, (size * (1.0 - u)).max(0.3), mix(n.first, n.second, u), (1.0 - u).powf(1.3) * (0.42 + 0.58 * f)), front)
    };
    for front in [false, true] {
        let mesh = if front { &mut out.front } else { &mut out.behind };
        let mut run = Vec::new();
        for i in 0..=TAIL {
            let (place, side) = tail(i);
            if side == front {
                run.push(place);
            } else {
                // Up to the first place on the other side, so nothing is missing between the two.
                if !run.is_empty() {
                    run.push(place);
                }
                neon(mesh, n.ink, &run);
                run.clear();
            }
        }
        neon(mesh, n.ink, &run);
    }
    let (p, front) = at(now);
    let mesh = if front { &mut out.front } else { &mut out.behind };
    let size = size * if front { 1.0 } else { 0.8 };
    pool(mesh, n.ink, p, [size * 7.0; 2], n.first, 0.22 + 0.3 * f);
    pool(mesh, n.ink, p, [size * 2.4; 2], n.first, 0.6 + 0.4 * f);
    pool(mesh, n.ink, p, [size * 1.3; 2], n.pale, 0.8 + 0.2 * f);
    let glint = flash(n.since, 0.45, 0.28) + 0.8 * flash(n.since, 2.6, 0.25);
    if glint > 0.03 {
        for way in [vec2(1.0, 0.0), vec2(0.0, 1.0)] {
            let reach = way * h * 0.13 * glint;
            line(mesh, n.ink, &[(p - reach, 0.3, n.pale, 0.0), (p, size * 0.5, n.pale, glint.min(1.0)), (p + reach, 0.3, n.pale, 0.0)]);
        }
    }
}

/// An aura's light around a buddy at `time`, `since` seconds into a cheer.
/// `light`: on a light ground.
pub fn lights(aura: &Aura, at: Stand, time: f64, since: Option<f64>, alpha: f32, light: bool) -> Lights {
    let aura = aura.tidy();
    let [first, second] = steps(&aura);
    let n = Now {
        at,
        time,
        phase: f32::from(aura.phase) / 256.0,
        since,
        f: flare(since),
        ink: Ink { alpha, cover: light },
        first: first[1],
        second: second[1],
        pale: mix(first[2], [255; 3], 0.6),
    };
    let mut out = Lights::default();
    match aura.shape.signature() {
        Signature::Companion => companion(&n, &mut out),
        Signature::GroundMark => mark(&n, &mut out),
        Signature::Ribbon => ribbon(&n, &mut out),
    }
    out
}

/// Draw a mesh of light into `rgba` (premultiplied, `wide` pixels a row), a
/// pixel to a point: for pictures made without a window.
pub(crate) fn draw_into(rgba: &mut [u8], wide: usize, mesh: &Mesh) {
    let high = rgba.len() / 4 / wide;
    for t in mesh.indices.as_chunks::<3>().0 {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| mesh.vertices[i as usize]);
        let area = (b.pos - a.pos).x * (c.pos - a.pos).y - (b.pos - a.pos).y * (c.pos - a.pos).x;
        if area.abs() < 1e-6 {
            continue;
        }
        let span = |v: [f32; 3], most: usize| {
            let low = v.into_iter().fold(f32::MAX, f32::min).floor().max(0.0) as usize;
            let top = v.into_iter().fold(f32::MIN, f32::max).ceil().clamp(0.0, most as f32) as usize;
            low..top
        };
        for y in span([a.pos.y, b.pos.y, c.pos.y], high) {
            for x in span([a.pos.x, b.pos.x, c.pos.x], wide) {
                let p = pos2(x as f32 + 0.5, y as f32 + 0.5);
                let edge = |u: Pos2, v: Pos2| ((v - u).x * (p - u).y - (v - u).y * (p - u).x) / area;
                let w = [edge(b.pos, c.pos), edge(c.pos, a.pos), edge(a.pos, b.pos)];
                // On a shared edge only one of the two triangles counts.
                if w.iter().any(|w| *w < 0.0) {
                    continue;
                }
                let value = |i: usize| w[0] * f32::from(a.color.to_array()[i]) + w[1] * f32::from(b.color.to_array()[i]) + w[2] * f32::from(c.color.to_array()[i]);
                let keep = 1.0 - value(3) / 255.0;
                let px = &mut rgba[(y * wide + x) * 4..][..4];
                for (i, to) in px.iter_mut().enumerate().take(3) {
                    *to = (value(i) + f32::from(*to) * keep).round().min(255.0) as u8;
                }
                // Light added where nothing is still shows on a see-through picture.
                let lit = px[..3].iter().copied().max().unwrap_or(0);
                px[3] = ((value(3) + f32::from(px[3]) * keep).round().min(255.0) as u8).max(lit);
            }
        }
    }
}

/// The three steps of each of an aura's colours: in shade, plain, in light.
pub(crate) fn steps(aura: &Aura) -> [[Rgb; 3]; 2] {
    const CYAN: [Rgb; 3] = [[0x2f, 0x8f, 0xc4], [0x4f, 0xc7, 0xea], [0x7f, 0xf0, 0xff]];
    const MINT: [Rgb; 3] = [[0x24, 0x9a, 0x7d], [0x3f, 0xcf, 0x9f], [0x5e, 0xf2, 0xc2]];
    const AMBER: [Rgb; 3] = [[0xd9, 0x7a, 0x3f], [0xff, 0x9c, 0x4a], [0xff, 0xc2, 0x70]];
    const VIOLET: [Rgb; 3] = [[0x6a, 0x50, 0xc0], [0x9a, 0x7d, 0xf0], [0xb4, 0x9c, 0xff]];
    const CORAL: [Rgb; 3] = [[0xb8, 0x43, 0x4f], [0xef, 0x6a, 0x5b], [0xff, 0x95, 0x83]];
    const WHITE: [Rgb; 3] = [[0xc9, 0xbf, 0xd0], [0xff, 0xf0, 0xd8], [0xff, 0xff, 0xf6]];
    let (a, b) = match aura.colours {
        Colours::CyanViolet => (CYAN, VIOLET),
        Colours::CyanMint => (CYAN, MINT),
        Colours::MintAmber => (MINT, AMBER),
        Colours::MintCyan => (MINT, CYAN),
        Colours::AmberCoral => (AMBER, CORAL),
        Colours::AmberWhite => (AMBER, WHITE),
        Colours::VioletMint => (VIOLET, MINT),
        Colours::VioletCoral => (VIOLET, CORAL),
    };
    let lean = f32::from(aura.shade) / 100.0;
    let mix = |a: [Rgb; 3], b: [Rgb; 3]| std::array::from_fn(|i| std::array::from_fn(|c| (f32::from(a[i][c]) * (1.0 - lean) + f32::from(b[i][c]) * lean) as u8));
    [mix(a, b), mix(b, a)]
}

/// Its soft light behind a buddy `size` points square standing on `foot`,
/// faint until it cheers. `bright`: an elder's.
pub(crate) fn paint_glow(painter: &Painter, aura: &Aura, foot: Pos2, size: f32, alpha: f32, bright: bool) {
    let flare = flare(since(painter.ctx(), aura));
    let [r, g, b] = steps(aura)[0][1];
    let strength = alpha * (if bright { 0.13 } else { 0.08 } + 0.3 * flare) * if crate::look().light { 0.6 } else { 1.0 };
    let (middle, reach) = (foot - vec2(0.0, 0.5 * size), 0.98 * size);
    const ROUND: u32 = 40;
    const RINGS: u32 = 7;
    let mut mesh = Mesh::default();
    let mut put = |at: Pos2, light: f32| {
        let color = Color32::from_rgb(r, g, b).gamma_multiply(light);
        mesh.vertices.push(Vertex { pos: at, uv: eframe::egui::epaint::WHITE_UV, color });
    };
    put(middle, strength);
    for ring in 1..=RINGS {
        let t = ring as f32 / RINGS as f32;
        for k in 0..ROUND {
            let (sin, cos) = (k as f32 / ROUND as f32 * TAU).sin_cos();
            put(pos2(middle.x + reach * t * cos, middle.y + reach * t * sin), strength * (1.0 - t) * ease(1.0 - t));
        }
    }
    let at = |ring: u32, k: u32| 1 + (ring - 1) * ROUND + k % ROUND;
    for k in 0..ROUND {
        mesh.add_triangle(0, at(1, k), at(1, k + 1));
        for ring in 1..RINGS {
            mesh.add_triangle(at(ring, k), at(ring + 1, k), at(ring + 1, k + 1));
            mesh.add_triangle(at(ring, k), at(ring + 1, k + 1), at(ring, k + 1));
        }
    }
    painter.add(Drawing::mesh(mesh));
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_core::aura::Shape;

    const AT: Stand = Stand { foot: pos2(100.0, 150.0), r: 30.0, h: 80.0 };

    fn picture(aura: &Aura, time: f64, since: Option<f64>) -> Vec<u8> {
        let l = lights(aura, AT, time, since, 1.0, false);
        let mut out = vec![0; 200 * 180 * 4];
        draw_into(&mut out, 200, &l.behind);
        draw_into(&mut out, 200, &l.front);
        out
    }

    fn lit(p: &[u8]) -> u64 {
        p.chunks(4).map(|p| u64::from(p[3])).sum()
    }

    /// Where the ribbon turns back beside a buddy only its thin line goes round:
    /// the band there would end in a straight upright edge next to the face.
    #[test]
    fn the_ribbon_has_no_band_where_it_turns() {
        let at = Stand { foot: pos2(0.0, 0.0), r: 100.0, h: 300.0 };
        let mut turns = 0;
        for sway in 0..20 {
            let place = |i: i32| ribbon_at(at, sway as f32 / 20.0 * TAU, i as f32 / 2000.0);
            for i in 1..2000 {
                let (before, here, after) = (place(i - 1).0.x, place(i), place(i + 1).0.x);
                if (here.0.x - before) * (after - here.0.x) < 0.0 {
                    turns += 1;
                    assert!(here.1 < 0.05, "{} of the band where it turns", here.1);
                }
            }
        }
        assert!(turns >= 40, "only {turns} turns looked at");
    }

    #[test]
    fn it_is_faint_at_rest_and_flares_on_a_cheer() {
        for &shape in Shape::ALL {
            let aura = Aura { shape, ..Aura::of("x") }.tidy();
            let (rest, awake) = (lit(&picture(&aura, STILL, None)), lit(&picture(&aura, STILL, Some(1.0))));
            assert!(rest > 0 && awake > rest * 3 / 2, "{shape:?}: {rest} at rest, {awake} awake");
            assert_eq!(flare(Some(CHEER)), 0.0);
        }
    }

    #[test]
    fn the_edge_is_faint_at_rest_and_strong_on_a_cheer() {
        let aura = Aura::of("x");
        let (rest, awake) = (Edge::of(&aura, None), Edge::of(&aura, Some(1.0)));
        assert!(rest.at(1.0, 4.0) < 0.3 && awake.at(1.0, 4.0) > 0.9);
        assert_eq!(rest.at(Edge::reach(4.0), 4.0), 0.0);
    }

    #[test]
    fn it_moves_even_after_weeks() {
        for &shape in Shape::ALL {
            let aura = Aura { shape, ..Aura::of("x") }.tidy();
            for from in [0.0, 1.0e7] {
                assert_ne!(picture(&aura, from, None), picture(&aura, from + 0.5, None), "{shape:?} stands still");
            }
        }
    }

    #[test]
    fn nothing_crosses_the_face() {
        for &shape in Shape::ALL {
            let aura = Aura { shape, ..Aura::of("x") }.tidy();
            for i in 0..200 {
                let time = f64::from(i) / 20.0;
                for since in [None, Some(f64::from(i % 120) / 20.0)] {
                    let front = lights(&aura, AT, time, since, 1.0, false).front;
                    let mut out = vec![0; 200 * 180 * 4];
                    draw_into(&mut out, 200, &front);
                    // The middle of the upper half of the buddy.
                    let face = (75..110).flat_map(|y| (85..115).map(|x| out[(y * 200 + x) * 4 + 3]).collect::<Vec<_>>()).max().unwrap_or(0);
                    assert!(face < 40, "{shape:?} at {time} {since:?}: {face}");
                }
            }
        }
    }

    #[test]
    fn it_fits_in_the_picture_around_every_buddy() {
        use banada_core::buddy::{Buddy, Species, Stage};
        let (mut n, mut cut) = (0, Vec::new());
        for &species in Species::ALL {
            for &shape in Shape::ALL {
                for stage in [Stage::Hatchling, Stage::Grown, Stage::Elder] {
                    n += 1;
                    let aura = Aura { shape, ..Aura::of(&n.to_string()) }.tidy();
                    let mut d = crate::buddy::Dressed::plain(Buddy { species, aura: Some(aura), ..Buddy::of("x") });
                    d.stage = stage;
                    if crate::buddy3d::cut_off(&d, f64::from(n) * 1.37) {
                        cut.push(format!("{species:?} {stage:?} {shape:?}"));
                    }
                }
            }
        }
        assert!(cut.is_empty(), "{cut:#?}");
    }
}
