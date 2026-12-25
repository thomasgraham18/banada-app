//! The real look, for a model with pictures of its own instead of flat colours
//! and a dark line: Mr. Walrus. Each point has a colour, a way it faces finer
//! than the shape itself, how much light reaches it (worked out once by ray
//! tracing in Blender), how rough it is and whether it is metal; here that
//! meets a warm lamp, two neon lights behind him and the room around him.
//!
//! Written twice, for the graphics card (`FILL`) and the processor
//! (`Real::fill`). Change one and the other has to follow.

use std::sync::OnceLock;

use crate::model::Rgb;

type V3 = [f32; 3];

/// What a material does with light, on top of what the pictures say.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Real {
    /// A clear coat over it, and how rough that is.
    coat: f32,
    coat_rough: f32,
    /// Soft light along its edges, as on fur and cloth, and how wide.
    sheen: f32,
    sheen_wide: f32,
    /// How far light runs through it into the shade, for red, green and blue.
    under: V3,
    /// Its own light.
    glow: f32,
}

/// The lamp's colour, and the two neon lights: where they are and their colours.
const LAMP: V3 = [1.32, 1.16, 0.96];
const CYAN: (V3, V3) = ([-0.8546, 0.2514, -0.4544], [0.12, 0.60, 0.85]);
const PINK: (V3, V3) = ([0.8765, 0.2191, -0.4286], [0.80, 0.20, 0.48]);
/// The room's light from above and from below, and what comes from in front.
const ABOVE: V3 = [0.28, 0.29, 0.40];
const BELOW: V3 = [0.13, 0.09, 0.16];
const FRONT: f32 = 0.13;
/// The lamp as seen in something polished: which way it is, and its sides.
const WINDOW: V3 = [-0.4498, 0.6592, 0.6026];
const WINDOW_U: V3 = [0.8014, 0.0, 0.5982];
const WINDOW_V: V3 = [-0.3943, -0.7519, 0.5283];
/// How much of the picture's folds is used: all of it looks scratched at the sizes he is shown.
const FOLDS: f32 = 0.75;
const EXPOSED: f32 = 1.08;

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(a: V3) -> V3 {
    let l = dot(a, a).sqrt().max(1e-6);
    a.map(|v| v / l)
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn each(f: impl Fn(usize) -> f32) -> V3 {
    std::array::from_fn(f)
}

fn between(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The room, seen that way.
fn room(way: V3, rough: f32) -> V3 {
    let up = 0.5 + 0.5 * way[1];
    let e = 0.05 + 0.75 * rough;
    let inside = |far: f32, wide: f32| between(-e, e, wide - far.abs());
    let window = if dot(way, WINDOW) > 0.0 { inside(dot(way, WINDOW_U), 0.26) * inside(dot(way, WINDOW_V), 0.20) } else { 0.0 };
    let tube = |side: f32| between(0.82 - e, 0.82 + e, side * way[0]) * between(-0.75 - e, -0.75 + e, way[1]);
    let (cyan, pink, wall) = (tube(-1.0), tube(1.0), dot(way, WINDOW).max(0.0));
    each(|i| BELOW[i] + (ABOVE[i] - BELOW[i]) * up + FRONT * way[2].max(0.0) + LAMP[i] * (1.6 * window + 0.35 * wall) + CYAN.1[i] * 0.4 * cyan + PINK.1[i] * 0.4 * pink)
}

/// How much of the room something of this roughness mirrors: for its own
/// colour, and on top of that at its edges.
fn mirrored(rough: f32, seen: f32) -> [f32; 2] {
    let r = [1.0 - rough, 0.0425 - 0.0275 * rough, 1.04 - 0.572 * rough, 0.022 * rough - 0.04];
    let a = (r[0] * r[0]).min((-9.28 * seen).exp2()) * r[0] + r[1];
    [r[2] - 1.04 * a, r[3] + 1.04 * a]
}

/// The glint of a small light at `l`, for each part of its colour.
fn glint(n: V3, l: V3, seen: f32, rough: f32, own: V3) -> V3 {
    let facing = dot(n, l);
    if facing <= 0.0 {
        return [0.0; 3];
    }
    let h = unit([l[0], l[1], l[2] + 1.0]);
    let (nh, vh) = (dot(n, h).max(0.0), h[2].max(0.0));
    let a = rough * rough;
    let a2 = a * a;
    let d = nh * nh * (a2 - 1.0) + 1.0;
    let k = (rough + 1.0) * (rough + 1.0) / 8.0;
    let much = a2 / (d * d) / (4.0 * (seen * (1.0 - k) + k) * (facing * (1.0 - k) + k)) * facing;
    let edge = (1.0 - vh).powi(5);
    own.map(|f| (f + (1.0 - f) * edge) * much)
}

/// Bright colours stay the colour they are (Khronos' "PBR Neutral").
fn shown(c: V3) -> V3 {
    let low = c[0].min(c[1]).min(c[2]);
    let off = if low < 0.08 { low - 6.25 * low * low } else { 0.04 };
    let c = c.map(|v| v - off);
    let peak = c[0].max(c[1]).max(c[2]);
    if peak < 0.76 {
        return c;
    }
    let new = 1.0 - 0.0576 / (peak + 0.24 - 0.76);
    let g = 1.0 - 1.0 / (0.15 * (peak - new) + 1.0);
    c.map(|v| v * new / peak * (1.0 - g) + new * g)
}

/// What a pixel of the shape knows.
pub(crate) struct Spot {
    /// Which way the shape faces, as seen, and with the picture's finer folds.
    pub shape: V3,
    pub facing: V3,
    /// How much snow lies there, 0 to 1.
    pub snow: f32,
    pub own: Texel,
}

/// One point of the pictures: colour (as light) and metal, light that reaches it, rough.
#[derive(Clone, Copy, Default)]
pub(crate) struct Texel {
    pub colour: V3,
    pub metal: f32,
    /// Which way it faces on the sheet: right and up.
    pub tilt: [f32; 2],
    pub open: f32,
    pub rough: f32,
}

impl Real {
    /// From a file's words. `None`: not such a material.
    pub(crate) fn read(numbers: &str) -> Option<Real> {
        let n: Vec<f32> = numbers.split(' ').map(|v| v.parse().ok().filter(|v: &f32| v.is_finite())).collect::<Option<_>>()?;
        let &[coat, coat_rough, sheen, sheen_wide, r, g, b, glow] = n.as_slice() else { return None };
        Some(Real { coat, coat_rough, sheen, sheen_wide, under: [r, g, b], glow })
    }

    /// Its rows for the card, in the places `Drawn` has its own.
    pub(crate) fn rows(&self) -> [[f32; 4]; crate::drawn::ROWS] {
        let [r, g, b] = self.under;
        [[self.coat, self.coat_rough, self.sheen, self.sheen_wide], [r, g, b, self.glow], [0.0; 4], [0.0, 0.0, 0.0, 2.0], [0.0; 4]]
    }

    /// The colour of a pixel. `sun`: where the lamp is.
    pub(crate) fn fill(&self, s: &Spot, sun: V3) -> Rgb {
        let (n, shape, own) = (s.facing, s.shape, &s.own);
        let base = each(|i| own.colour[i] + ([0.80, 0.88, 1.0][i] - own.colour[i]) * s.snow);
        let rough = (own.rough + (0.85 - own.rough) * s.snow).clamp(0.12, 1.0);
        let metal = own.metal * (1.0 - s.snow);
        let shade = 0.38 + 0.62 * (own.open / 0.95).min(1.0);
        let shade = [shade, shade.powf(1.12), shade.powf(0.85)];
        // Deep in a fold the lamp doesn't reach.
        let deep = between(0.08, 0.62, own.open);
        let seen = n[2].clamp(0.02, 1.0);
        let mirror = each(|i| 0.04 + (base[i] - 0.04) * metal);
        let plain = base.map(|v| v * (1.0 - metal));

        let ambient = each(|i| BELOW[i] + (ABOVE[i] - BELOW[i]) * (0.5 + 0.5 * n[1]) + FRONT * n[2].max(0.0));
        let mut soft = ambient;
        let mut hard = [0.0f32; 3];
        for (l, colour, reach) in [(sun, LAMP, deep), (CYAN.0, CYAN.1, deep), (PINK.0, PINK.1, deep)] {
            let g = glint(n, l, seen, rough, mirror);
            let facing = dot(n, l);
            for i in 0..3 {
                let w = self.under[i];
                let x = ((facing + w) / (1.0 + w)).clamp(0.0, 1.0);
                soft[i] += colour[i] * reach * x * (1.0 + w * (x - 1.0));
                hard[i] += colour[i] * reach * g[i];
            }
        }
        let [a, b] = mirrored(rough, seen);
        let back = |n: V3| [2.0 * n[2] * n[0], 2.0 * n[2] * n[1], 2.0 * n[2] * n[2] - 1.0];
        let around = room(back(n), rough);
        let rim = self.sheen * (1.0 - seen).powf(6.0 - 4.0 * self.sheen_wide);
        let mut c = each(|i| plain[i] * shade[i] * soft[i] + (hard[i] + around[i] * (mirror[i] * a + b)) * shade[i] + rim * (0.35 + 0.65 * base[i]) * (ambient[i] + 0.35 * soft[i]) * shade[i]);
        if self.coat > 0.0 {
            // A thick clear coat lies smooth over what is under it.
            let n = if self.coat > 0.9 { shape } else { n };
            let seen = n[2].clamp(0.02, 1.0);
            let f = self.coat * (0.04 + 0.96 * (1.0 - seen).powi(5));
            let g = glint(n, sun, seen, self.coat_rough.max(0.12), [0.04; 3]);
            let around = room(back(n), self.coat_rough);
            c = each(|i| c[i] * (1.0 - f) + (LAMP[i] * g[i] * self.coat * deep + around[i] * f) * shade[i]);
        }
        let c = shown(each(|i| (c[i] + base[i] * self.glow) * EXPOSED));
        c.map(|v| (v.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8)
    }
}

/// `n` tilted by what the picture says, given two sides of a triangle as seen and on the sheet.
pub(crate) fn tilted(n: V3, [p, q]: [V3; 2], [u, v]: [[f32; 2]; 2], [x, y]: [f32; 2]) -> V3 {
    let (across_q, across_p) = (cross(q, n), cross(n, p));
    let t = each(|i| across_q[i] * u[0] + across_p[i] * v[0]);
    let b = each(|i| across_q[i] * u[1] + across_p[i] * v[1]);
    let big = dot(t, t).max(dot(b, b));
    if big <= 1e-20 {
        return n;
    }
    let k = if dot(cross(p, q), n) < 0.0 { -1.0 } else { 1.0 } / big.sqrt();
    let z = (1.0 - x * x - y * y).max(0.0).sqrt();
    unit(each(|i| t[i] * k * x + b[i] * k * y + n[i] * z))
}

/// `Real::fill` for the card, after `drawn::FILL` and `gpu`'s `SCENE`. In a
/// scene's light the room is as dark as the night there, and its fire is one more lamp.
pub(crate) const FILL: &str = r"
in vec2 v_uv;
uniform sampler2D u_sheet_a;
uniform sampler2D u_sheet_b;
const vec3 LAMP = vec3(1.32, 1.16, 0.96), CYAN = vec3(0.12, 0.60, 0.85), PINK = vec3(0.80, 0.20, 0.48);
const vec3 ABOVE = vec3(0.28, 0.29, 0.40), BELOW = vec3(0.13, 0.09, 0.16);
float inside(float far, float wide, float e) { return smoothstep(-e, e, wide - abs(far)); }
vec3 room(vec3 way, float rough) {
    float e = 0.05 + 0.75 * rough;
    float window = dot(way, vec3(-0.4498, 0.6592, 0.6026)) > 0.0 ? inside(dot(way, vec3(0.8014, 0.0, 0.5982)), 0.26, e) * inside(dot(way, vec3(-0.3943, -0.7519, 0.5283)), 0.20, e) : 0.0;
    float low = smoothstep(-0.75 - e, -0.75 + e, way.y);
    float cyan = smoothstep(0.82 - e, 0.82 + e, -way.x) * low, pink = smoothstep(0.82 - e, 0.82 + e, way.x) * low;
    return mix(BELOW, ABOVE, 0.5 + 0.5 * way.y) + 0.13 * max(way.z, 0.0) + LAMP * (1.6 * window + 0.35 * max(dot(way, vec3(-0.4498, 0.6592, 0.6026)), 0.0)) + CYAN * 0.4 * cyan + PINK * 0.4 * pink;
}
vec2 mirrored(float rough, float seen) {
    vec4 r = vec4(1.0 - rough, 0.0425 - 0.0275 * rough, 1.04 - 0.572 * rough, 0.022 * rough - 0.04);
    float a = min(r.x * r.x, exp2(-9.28 * seen)) * r.x + r.y;
    return vec2(r.z - 1.04 * a, r.w + 1.04 * a);
}
vec3 glint(vec3 n, vec3 l, float seen, float rough, vec3 own) {
    float facing = dot(n, l);
    if (facing <= 0.0) return vec3(0.0);
    vec3 h = normalize(l + vec3(0.0, 0.0, 1.0));
    float nh = max(dot(n, h), 0.0), a = rough * rough, a2 = a * a, d = nh * nh * (a2 - 1.0) + 1.0, k = (rough + 1.0) * (rough + 1.0) / 8.0;
    float much = a2 / (d * d) / (4.0 * (seen * (1.0 - k) + k) * (facing * (1.0 - k) + k)) * facing;
    return (own + (1.0 - own) * pow(1.0 - max(h.z, 0.0), 5.0)) * much;
}
vec3 shown(vec3 c) {
    float low = min(c.r, min(c.g, c.b));
    c -= low < 0.08 ? low - 6.25 * low * low : 0.04;
    float peak = max(c.r, max(c.g, c.b));
    if (peak < 0.76) return c;
    float up = 1.0 - 0.0576 / (peak + 0.24 - 0.76);
    return mix(c * up / peak, vec3(up), 1.0 - 1.0 / (0.15 * (peak - up) + 1.0));
}
void lamp(vec3 n, vec3 l, vec3 colour, vec3 under, float seen, float rough, vec3 mirror, inout vec3 soft, inout vec3 hard) {
    vec3 x = clamp((dot(n, l) + under) / (1.0 + under), 0.0, 1.0);
    soft += colour * x * (1.0 + under * (x - 1.0));
    hard += colour * glint(n, l, seen, rough, mirror);
}
vec3 real(int first, float snow) {
    vec4 one = row(first + 4), two = row(first + 5);
    vec2 on = vec2(v_uv.x, 1.0 - v_uv.y);
    vec4 sa = texture(u_sheet_a, on), sb = texture(u_sheet_b, on);
    vec3 shape = normalize(v_facing), n = shape;
    vec3 p = dFdx(v_pos), q = dFdy(v_pos);
    vec2 u = dFdx(v_uv), v = dFdy(v_uv);
    vec3 aq = cross(q, n), ap = cross(n, p), t = aq * u.x + ap * v.x, b = aq * u.y + ap * v.y;
    float big = max(dot(t, t), dot(b, b));
    if (big > 1e-20) {
        vec2 xy = (sb.xy * 2.0 - 1.0) * 0.75;
        float k = (dot(cross(p, q), n) < 0.0 ? -1.0 : 1.0) * inversesqrt(big);
        n = normalize(t * k * xy.x + b * k * xy.y + n * sqrt(max(1.0 - dot(xy, xy), 0.0)));
    }
    vec3 base = mix(sa.rgb, vec3(0.80, 0.88, 1.0), snow);
    float rough = clamp(mix(sb.a, 0.85, snow), 0.12, 1.0), metal = sa.a * (1.0 - snow);
    vec3 shade = pow(vec3(0.38 + 0.62 * min(sb.z / 0.95, 1.0)), vec3(1.0, 1.12, 0.85));
    float deep = smoothstep(0.08, 0.62, sb.z), seen = clamp(n.z, 0.02, 1.0);
    vec3 mirror = mix(vec3(0.04), base, metal), plain = base * (1.0 - metal);
    vec3 ambient = mix(BELOW, ABOVE, 0.5 + 0.5 * n.y) + 0.13 * max(n.z, 0.0), soft = ambient, hard = vec3(0.0);
    lamp(n, u_from, LAMP * deep, two.rgb, seen, rough, mirror, soft, hard);
    lamp(n, vec3(-0.8546, 0.2514, -0.4544), CYAN * deep, two.rgb, seen, rough, mirror, soft, hard);
    lamp(n, vec3(0.8765, 0.2191, -0.4286), PINK * deep, two.rgb, seen, rough, mirror, soft, hard);
    vec3 around = room(reflect(vec3(0.0, 0.0, -1.0), n), rough);
    vec3 night = vec3(1.0), l = u_from, fire = vec3(0.0);
    if (u_lit == 1) {
        vec3 to = u_at - v_pos;
        float far = max(length(to), 0.001), near = clamp(1.0 - far * far / (u_reach_of * u_reach_of), 0.0, 1.0) * u_fire.a;
        l = to / far;
        fire = lit_as(u_fire.rgb) * near * (0.25 + 0.75 * unshaded()) * 2.2;
        // The lamp of the pages isn't there: some of it stays, or he would be flat.
        night = lit_as(u_night) * 0.85 * mix(0.62, 1.0, smoothstep(0.0, 4.5, v_pos.y));
        soft *= night; hard *= night; around *= night; ambient *= night;
        lamp(n, l, fire * mix(0.35, 1.0, deep), two.rgb, seen, rough, mirror, soft, hard);
        soft += fire * 0.06;
    }
    vec2 ab = mirrored(rough, seen);
    float rim = one.z * pow(1.0 - seen, 6.0 - 4.0 * one.w);
    vec3 c = (plain * soft + hard + around * (mirror * ab.x + ab.y) + rim * (0.35 + 0.65 * base) * (ambient + 0.35 * soft)) * shade;
    if (one.x > 0.0) {
        vec3 m = one.x > 0.9 ? shape : n;
        float s = clamp(m.z, 0.02, 1.0), f = one.x * (0.04 + 0.96 * pow(1.0 - s, 5.0)), r = max(one.y, 0.12);
        vec3 g = LAMP * night * deep * glint(m, u_from, s, r, vec3(0.04)) + fire * glint(m, l, s, r, vec3(0.04));
        c = c * (1.0 - f) + (g * one.x + room(reflect(vec3(0.0, 0.0, -1.0), m), one.y) * night * f) * shade;
    }
    return pow(clamp(shown((c + base * two.a * mix(vec3(1.0), night, 0.7)) * 1.08), 0.0, 1.0), vec3(1.0 / 2.2));
}
";

/// A picture `side` points wide and as high, and each half as fine as the one before.
pub(crate) struct Sheets {
    pub side: usize,
    /// Red, green, blue and metal; then right, up, light and rough: rows from the top.
    pub levels: Vec<[Vec<[u8; 4]>; 2]>,
}

static SHEETS: OnceLock<Option<Sheets>> = OnceLock::new();

/// Get the pictures ready while nobody waits for them.
pub fn warm() {
    std::thread::spawn(sheets);
}

/// His pictures, unpacked once.
pub(crate) fn sheets() -> Option<&'static Sheets> {
    SHEETS
        .get_or_init(|| {
            let shape = std::thread::spawn(|| Some(image::load_from_memory_with_format(include_bytes!("../models/walrus-shape.webp"), image::ImageFormat::WebP).ok()?.into_luma8()));
            let colour = image::load_from_memory_with_format(include_bytes!("../models/walrus-colour.webp"), image::ImageFormat::WebP).ok()?.into_rgb8();
            let shape = shape.join().ok()??;
            let side = colour.width() as usize;
            // Right, up, light, rough and metal, one under the other.
            (colour.height() as usize == side && shape.width() as usize == side && shape.height() as usize == 5 * side && side.is_power_of_two()).then_some(())?;
            let part = side * side;
            let grey = |which: usize| &shape.as_raw()[which * part..(which + 1) * part];
            let (x, y, open, rough, metal) = (grey(0), grey(1), grey(2), grey(3), grey(4));
            let a: Vec<[u8; 4]> = colour.as_raw().as_chunks::<3>().0.iter().zip(metal).map(|([r, g, b], m)| [*r, *g, *b, *m]).collect();
            let b: Vec<[u8; 4]> = (0..part).map(|i| [x[i], y[i], open[i], rough[i]]).collect();
            let mut levels = vec![[a, b]];
            let mut wide = side;
            while wide > 1 {
                let next = levels.last()?.each_ref().map(|of| half(of, wide));
                levels.push(next);
                wide /= 2;
            }
            Some(Sheets { side, levels })
        })
        .as_ref()
}

fn half(of: &[[u8; 4]], wide: usize) -> Vec<[u8; 4]> {
    let next = wide / 2;
    (0..next * next)
        .map(|i| {
            let at = i / next * 2 * wide + i % next * 2;
            std::array::from_fn(|k| ([at, at + 1, at + wide, at + wide + 1].iter().map(|n| u16::from(of[*n][k])).sum::<u16>() + 2).div_euclid(4) as u8)
        })
        .collect()
}

/// Written colours as light.
fn as_light() -> &'static [f32; 256] {
    static TABLE: OnceLock<[f32; 256]> = OnceLock::new();
    TABLE.get_or_init(|| std::array::from_fn(|i| (i as f32 / 255.0).powf(2.2)))
}

impl Sheets {
    /// The level at which one of its points is about as big as a pixel, `wide` of the sheet across.
    pub(crate) fn level(&self, wide: f32) -> usize {
        ((wide * self.side as f32).max(1.0).log2().round() as usize).min(self.levels.len() - 1)
    }

    pub(crate) fn at(&self, level: usize, [u, v]: [f32; 2]) -> Texel {
        let wide = self.side >> level;
        let end = wide - 1;
        let (x, y) = ((u * wide as f32 - 0.5).clamp(0.0, end as f32), ((1.0 - v) * wide as f32 - 0.5).clamp(0.0, end as f32));
        let (x0, y0) = (x as usize, y as usize);
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let (x1, y1) = ((x0 + 1).min(end), (y0 + 1).min(end));
        let [a, b] = &self.levels[level];
        let light = as_light();
        let mut out = [0.0f32; 8];
        for (n, w) in [(y0 * wide + x0, (1.0 - fx) * (1.0 - fy)), (y0 * wide + x1, fx * (1.0 - fy)), (y1 * wide + x0, (1.0 - fx) * fy), (y1 * wide + x1, fx * fy)] {
            let ([r, g, bl, m], q) = (a[n], b[n]);
            for (to, v) in out.iter_mut().zip([light[usize::from(r)], light[usize::from(g)], light[usize::from(bl)], f32::from(m) / 255.0]) {
                *to += v * w;
            }
            for (to, v) in out[4..].iter_mut().zip(q) {
                *to += f32::from(v) / 255.0 * w;
            }
        }
        Texel { colour: [out[0], out[1], out[2]], metal: out[3], tilt: [out[4] * 2.0 - 1.0, out[5] * 2.0 - 1.0].map(|v| v * FOLDS), open: out[6], rough: out[7] }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_with_other_words_has_no_such_material() {
        assert!(Real::read("").is_none());
        assert!(Real::read("0 0 0 0 0 0 0 NaN").is_none());
        assert!(Real::read(".1 .35 .22 .45 .38 .2 .26 0").is_some());
    }

    #[test]
    fn the_pictures_unpack_and_get_smaller() {
        let s = sheets().unwrap();
        assert_eq!(s.levels.len(), s.side.ilog2() as usize + 1);
        for (i, level) in s.levels.iter().enumerate() {
            assert!(level.iter().all(|l| l.len() == (s.side >> i) * (s.side >> i)));
        }
        assert_eq!((s.level(0.0), s.level(2.0)), (0, s.levels.len() - 1));
    }

    #[test]
    fn a_fold_is_darker_and_gold_is_golden() {
        let m = Real::read("0 .5 0 .5 0 0 0 0").unwrap();
        let at = |open, metal| m.fill(&Spot { shape: [0.0, 0.0, 1.0], facing: [0.0, 0.0, 1.0], snow: 0.0, own: Texel { colour: [0.8, 0.5, 0.1], metal, tilt: [0.0; 2], open, rough: 0.4 } }, [-0.451, 0.661, 0.601]);
        let sum = |c: Rgb| c.iter().map(|v| u32::from(*v)).sum::<u32>();
        assert!(sum(at(0.1, 0.0)) + 60 < sum(at(1.0, 0.0)));
        let gold = at(1.0, 1.0);
        assert!(gold[0] > gold[1] && gold[1] > gold[2]);
    }

    /// Thomas, December 25: no stickers. Nothing of him has a dark line or an edge cut round it.
    #[test]
    fn mr_walrus_is_no_sticker() {
        let f = crate::model_files::villager(crate::model_files::Villager::Walrus).unwrap();
        let b = f.model.baked();
        assert!(b.pictured && !b.lined && !b.bordered);
        let paint = crate::model::Paint { border: [0, 255, 0], glow: [0; 3], accent: [0; 3], accent_steps: [[0; 3]; 3] };
        let px = f.model.render(&paint, &crate::model::Stance::default(), [120, 120], 4.5, [60.0, 112.0]);
        let seen = px.as_chunks::<4>().0;
        assert!(seen.iter().filter(|p| p[3] == 255).count() > 4000);
        assert!(!seen.iter().any(|p| p[3] > 200 && p[1] > 200 && p[0] < 60 && p[2] < 60), "a green edge");
    }
}
