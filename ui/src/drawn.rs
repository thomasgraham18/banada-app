//! The drawn look of the newer models: soft brushed steps of colour, baked
//! shade in the folds, light from the edge and from below, gloss, and woven
//! cloth. A material has it if its file says so (`drawn`); the others keep
//! their flat steps, to the pixel.
//!
//! Written twice, for the graphics card (`FILL`) and the processor
//! (`Drawn::fill`). Change one and the other has to follow.

use std::sync::LazyLock;

use crate::model::Rgb;

type V3 = [f32; 3];

/// A material's own numbers, in the order its file has them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Drawn {
    /// How soft the edge between two colours is, on the light scale.
    soft: f32,
    gloss: f32,
    tight: f32,
    spread: f32,
    rim: f32,
    bounce: f32,
    grade: f32,
    brush: f32,
    /// 0: no cloth, 1: threads round the body, less: a finer weave.
    cloth: f32,
    /// The check: how many lines go round, how strong, and its colour.
    often: f32,
    much: f32,
    weave: V3,
}

/// What a point has of its own: a tint its colour is multiplied by, and how
/// shaded it is (255: by `SHADE`).
pub(crate) type Own = [u8; 4];
pub(crate) const PLAIN: Own = [255, 255, 255, 0];

/// Rows of numbers a coat has for this, after its colours.
pub(crate) const ROWS: usize = 5;

const SHADE: f32 = 0.54;
const THREAD: f32 = 0.045;
// As light, see `light`: (1, .957, .902), (.878, .545, .69), (1, .886, .69), (1, .98, .949).
const PAPER: V3 = [1.0, 0.9078, 0.7970];
const BELOW: V3 = [0.7511, 0.2631, 0.4420];
const EDGE: V3 = [1.0, 0.7662, 0.4420];
const SHINE: V3 = [1.0, 0.9565, 0.8913];

/// How fine the tables are that stand in for `powf`.
const FINE: usize = 2048;
static AS_LIGHT: LazyLock<Vec<f32>> = LazyLock::new(|| (0..=FINE).map(|i| (i as f32 / FINE as f32).powf(2.2)).collect());
/// By the root of the light, so that the dark end is as fine as the rest.
static AS_COLOUR: LazyLock<Vec<u8>> = LazyLock::new(|| (0..=FINE).map(|i| ((i as f32 / FINE as f32).powf(2.0 / 2.2) * 255.0).round() as u8).collect());

fn part(c: Rgb) -> V3 {
    c.map(|v| f32::from(v) / 255.0)
}

fn mix(a: V3, b: V3, t: f32) -> V3 {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// Colours are mixed as light, not as they are written.
fn light(c: V3) -> V3 {
    let table = &*AS_LIGHT;
    c.map(|v| table[(v.clamp(0.0, 1.0) * FINE as f32 + 0.5) as usize])
}

fn between(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(a: V3) -> V3 {
    let l = dot(a, a).sqrt().max(1e-6);
    a.map(|v| v / l)
}

/// The same numbers on every card and here: only small whole ones are multiplied.
fn chance([x, y, z]: [i32; 3]) -> f32 {
    let mut n = (x.wrapping_mul(1619)).wrapping_add(y.wrapping_mul(31337)).wrapping_add(z.wrapping_mul(6971)) as u32;
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    ((n ^ (n >> 16)) & 1023) as f32 / 1023.0
}

fn cloud(p: V3) -> f32 {
    let (whole, rest) = (p.map(f32::floor), p.map(|v| v - v.floor()));
    let [fx, fy, fz] = rest.map(|t| t * t * (3.0 - 2.0 * t));
    let at = |x: i32, y: i32, z: i32| chance([whole[0] as i32 + x, whole[1] as i32 + y, whole[2] as i32 + z]);
    let across = |y, z| at(0, y, z) + (at(1, y, z) - at(0, y, z)) * fx;
    let (low, high) = (across(0, 0) + (across(1, 0) - across(0, 0)) * fy, across(0, 1) + (across(1, 1) - across(0, 1)) * fy);
    low + (high - low) * fz
}

/// What a pixel of the shape knows.
pub(crate) struct Spot {
    /// Which way it faces, as seen, and how that meets the light (0 to 1).
    pub facing: V3,
    pub lit: f32,
    /// Where on the model it is, standing still.
    pub at: V3,
    /// `Own` as 0 to 1.
    pub own: [f32; 4],
}

impl Drawn {
    /// From a file's words. `None`: not such a material.
    pub(crate) fn read(numbers: &str, weave: Option<Rgb>) -> Option<Drawn> {
        let n: Vec<f32> = numbers.split(' ').map(|v| v.parse().ok().filter(|v: &f32| v.is_finite())).collect::<Option<_>>()?;
        let &[soft, gloss, tight, spread, rim, bounce, grade, brush, cloth, often, much] = n.as_slice() else { return None };
        let weave = weave.map_or([0.0; 3], part);
        Some(Drawn { soft: soft.max(1e-3), gloss, tight, spread: spread.max(1e-3), rim, bounce, grade, brush, cloth, often, much: if weave == [0.0; 3] { 0.0 } else { much }, weave })
    }

    /// Its rows for the card, with the colour of the dark line.
    pub(crate) fn rows(of: Option<&Drawn>, ink: Rgb) -> [[f32; 4]; ROWS] {
        let d = of.copied().unwrap_or_default();
        let ink = part(ink);
        [
            [d.soft, d.gloss, d.tight, d.spread],
            [d.rim, d.bounce, d.grade, d.brush],
            [d.weave[0], d.weave[1], d.weave[2], d.much],
            [d.cloth, d.often, 0.0, if of.is_some() { 1.0 } else { 0.0 }],
            [ink[0], ink[1], ink[2], 0.0],
        ]
    }

    /// The colour of a pixel. `sun`: where the light is, `sharp`: pixels to a unit of the model.
    pub(crate) fn fill(&self, ramp: &[(f32, Rgb)], s: &Spot, sun: V3, sharp: f32) -> Rgb {
        let ([x, y, z], [r, g, b, hidden], n) = (s.at, s.own, unit(s.facing));
        let round = x.atan2(z);
        let mut lit = s.lit - hidden * SHADE;
        let streak = [2.4 * x + 0.8 * y, 2.4 * z, 0.75 * y - 0.6 * x];
        lit += (0.65 * cloud(streak) + 0.35 * cloud(streak.map(|v| v * 2.1 + 7.0)) - 0.5) * self.brush;
        // Threads finer than a pixel would only flicker.
        let near = between(8.0, 16.0, sharp);
        let thread = match self.cloth {
            c if c >= 1.0 => (round * 120.0).sin() * (y * 21.0).sin() * near,
            c if c > 0.0 => (x * 34.0).sin() * (y * 34.0).sin() * near * c,
            _ => 0.0,
        };
        lit += thread * THREAD;
        let mut c = part(ramp[0].1);
        for (from, next) in &ramp[1..] {
            c = mix(c, part(*next), ((lit - from) / self.soft + 0.5).clamp(0.0, 1.0));
        }
        let mut c = light(c);
        let tint = light([r, g, b]);
        c = std::array::from_fn(|i| c[i] * tint[i]);
        if self.much > 0.0 {
            let (u, v) = (round * self.often, y * self.often / 5.6);
            let k = 1.0 - (u + v).sin().abs().min((u - v).sin().abs());
            let fine = between(2.5, 7.0, sharp);
            c = mix(c, light(self.weave), (0.14 + (between(0.84, 0.93, k) - 0.14) * fine) * self.much);
        }
        let soft: V3 = std::array::from_fn(|i| (1.0 - c[i]) * PAPER[i] * c[i] + c[i] * (1.0 - (1.0 - PAPER[i]) * (1.0 - c[i])));
        c = mix(c, soft, self.grade * between(0.0, 1.0, lit));
        if thread != 0.0 {
            c = mix(c, light(part(ramp[ramp.len() - 1].1)), 0.16 * between(0.1, 0.9, thread));
            c = mix(c, light(part(ramp[0].1)), 0.2 * between(0.1, 0.9, -thread));
        }
        c = mix(c, BELOW, self.bounce * between(0.25, 1.0, dot(n, [0.55, -0.78, 0.3])));
        c = mix(c, EDGE, self.rim * between(0.5, 0.8, 1.0 - n[2].abs()) * between(0.25, 0.7, dot(n, [0.868, 0.454, -0.202])) * (1.0 - hidden));
        let half = unit([sun[0], sun[1], sun[2] + 1.0]);
        c = mix(c, SHINE, self.gloss * between(self.tight - self.spread, self.tight + self.spread, dot(n, half)) * (1.0 - 0.5 * hidden));
        let table = &*AS_COLOUR;
        c.map(|v| table[(v.clamp(0.0, 1.0).sqrt() * FINE as f32 + 0.5) as usize])
    }
}

/// `Drawn::fill` for the card. `first` is where the coat's colours start.
pub(crate) const FILL: &str = r"
vec4 row(int i) { return texelFetch(u_numbers, ivec2(i % 256, i / 256), 0); }
vec3 lit_as(vec3 c) { return pow(max(c, vec3(0.0)), vec3(2.2)); }
float chance(ivec3 p) {
    uint n = uint(p.x * 1619 + p.y * 31337 + p.z * 6971);
    n = (n ^ (n >> 13u)) * 1274126177u;
    return float((n ^ (n >> 16u)) & 1023u) / 1023.0;
}
float cloud(vec3 p) {
    ivec3 i = ivec3(floor(p));
    vec3 f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    vec4 a = vec4(chance(i), chance(i + ivec3(0, 1, 0)), chance(i + ivec3(0, 0, 1)), chance(i + ivec3(0, 1, 1)));
    vec4 b = vec4(chance(i + ivec3(1, 0, 0)), chance(i + ivec3(1, 1, 0)), chance(i + ivec3(1, 0, 1)), chance(i + ivec3(1, 1, 1)));
    vec4 c = mix(a, b, f.x);
    vec2 d = mix(c.xz, c.yw, f.y);
    return mix(d.x, d.y, f.z);
}
vec3 fill(int first) {
    vec4 one = row(first + 4), two = row(first + 5), check = row(first + 6), cloth = row(first + 7);
    vec3 n = normalize(v_facing), p = v_at;
    float turn = atan(p.x, p.z);
    float lit = v_light - v_own.a * 0.54;
    vec3 streak = vec3(2.4 * p.x + 0.8 * p.y, 2.4 * p.z, 0.75 * p.y - 0.6 * p.x);
    lit += (0.65 * cloud(streak) + 0.35 * cloud(streak * 2.1 + 7.0) - 0.5) * two.w;
    float near = smoothstep(8.0, 16.0, u_sharp), thread = 0.0;
    if (cloth.x >= 1.0) { thread = sin(turn * 120.0) * sin(p.y * 21.0) * near; }
    else if (cloth.x > 0.0) { thread = sin(p.x * 34.0) * sin(p.y * 34.0) * near * cloth.x; }
    lit += thread * 0.045;
    vec3 low = row(first).rgb, c = low, high = low;
    for (int i = first + 1; i < first + 4; i++) {
        vec4 next = row(i);
        if (next.a < 9.0) { c = mix(c, next.rgb, clamp((lit - next.a) / one.x + 0.5, 0.0, 1.0)); high = next.rgb; }
    }
    c = lit_as(c) * lit_as(v_own.rgb);
    if (check.a > 0.0) {
        float u = turn * cloth.y, v = p.y * cloth.y / 5.6;
        float k = 1.0 - min(abs(sin(u + v)), abs(sin(u - v)));
        c = mix(c, lit_as(check.rgb), mix(0.14, smoothstep(0.84, 0.93, k), smoothstep(2.5, 7.0, u_sharp)) * check.a);
    }
    vec3 paper = lit_as(vec3(1.0, 0.957, 0.902));
    c = mix(c, (1.0 - c) * paper * c + c * (1.0 - (1.0 - paper) * (1.0 - c)), two.z * smoothstep(0.0, 1.0, lit));
    if (thread != 0.0) {
        c = mix(c, lit_as(high), 0.16 * smoothstep(0.1, 0.9, thread));
        c = mix(c, lit_as(low), 0.2 * smoothstep(0.1, 0.9, -thread));
    }
    c = mix(c, lit_as(vec3(0.878, 0.545, 0.690)), two.y * smoothstep(0.25, 1.0, dot(n, vec3(0.55, -0.78, 0.3))));
    c = mix(c, lit_as(vec3(1.0, 0.886, 0.690)), two.x * smoothstep(0.5, 0.8, 1.0 - abs(n.z)) * smoothstep(0.25, 0.7, dot(n, vec3(0.868, 0.454, -0.202))) * (1.0 - v_own.a));
    float shine = dot(n, normalize(u_from + vec3(0.0, 0.0, 1.0)));
    c = mix(c, lit_as(vec3(1.0, 0.980, 0.949)), one.y * smoothstep(one.z - one.w, one.z + one.w, shine) * (1.0 - 0.5 * v_own.a));
    return pow(clamp(c, 0.0, 1.0), vec3(1.0 / 2.2));
}
";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_with_other_words_has_no_such_material() {
        assert!(Drawn::read("", None).is_none());
        assert!(Drawn::read("1 2 3", None).is_none());
        assert!(Drawn::read("0.1 0 0.9 NaN 0 0 0 0 0 0 0", None).is_none());
        assert!(Drawn::read("0.1 0 0.9 0.1 0 0 0 0 0 0 0", None).is_some());
    }

    #[test]
    fn shade_darkens_and_a_tint_colours() {
        let d = Drawn::read("0.08 0.2 0.95 0.03 0.7 0.35 0.55 0.13 0 0 0", None).unwrap();
        let ramp = [(0.0, [40, 40, 90]), (0.4, [90, 90, 160]), (0.6, [150, 150, 210]), (0.84, [220, 220, 250])];
        let at = |own| d.fill(&ramp, &Spot { facing: [0.0, 0.0, 1.0], lit: 0.75, at: [1.0, 5.0, 4.0], own }, [-0.451, 0.661, 0.601], 12.0);
        let sum = |c: Rgb| c.iter().map(|v| u32::from(*v)).sum::<u32>();
        let plain = at([1.0, 1.0, 1.0, 0.0]);
        assert!(sum(at([1.0, 1.0, 1.0, 1.0])) + 60 < sum(plain));
        let pink = at([1.0, 0.6, 0.7, 0.0]);
        assert!(pink[1] + 20 < plain[1] && pink[0].abs_diff(plain[0]) < 8);
    }
}
