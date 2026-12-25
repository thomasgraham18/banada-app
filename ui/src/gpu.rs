//! The 3D buddies drawn by the graphics card, right when the window is
//! painted, so they can move at the screen's own speed. The picture goes into
//! an ordinary texture of egui's, which `sprite` then places like any other.
//!
//! It follows `Model::render` step by step: flat colours by light, the dark
//! line as the far side of a fatter copy, drawn finer and averaged, then the
//! coloured border by distance from the shape. Where the card can't do it, the
//! processor draws as before (`works`).

use std::{
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
    sync::{
        atomic::{AtomicBool, AtomicU8, Ordering},
        Arc, Mutex,
    },
};

use eframe::{
    egui::{Rect, Shape, TextureId},
    egui_glow::{self, ShaderVersion},
    glow::{self, HasContext, PixelUnpackData},
};

use crate::{
    aura::Edge,
    drawn,
    lit::Lit,
    model::{Corner, Model, Rgb, Stroke, BORDER, COAT, LIGHT, STEPS, THINNEST},
    real,
};

/// One picture to draw.
pub(crate) struct Shot {
    /// The buddy and what it wears, from `Model::layers`.
    pub layers: Vec<(Arc<Model>, Vec<[f32; 4]>)>,
    pub px: [u32; 2],
    /// Pixels to a unit of the model, and where its feet are.
    pub scale: f32,
    pub foot: [f32; 2],
    pub border: Rgb,
    /// Its own colours drawn towards this one, by how much.
    pub tint: (Rgb, f32),
    /// An aura's light along the outline, in place of the border.
    pub edge: Option<Edge>,
    /// Worked out this much finer each way.
    pub fine: u32,
    /// Snow settled on what faces the sky (`Stance::snow`).
    pub snow: f32,
    pub kind: Kind,
    /// The third look's: its outline goes through the rainbow, this far round.
    pub rainbow: Option<f32>,
    /// Its stars and the lines between them, on top of it, in the picture's pixels.
    pub stars: Vec<Stroke>,
}

/// What is made of it.
pub(crate) enum Kind {
    /// Itself, as it always was.
    Plain,
    /// Itself in a scene's light (`lit`). `shadows`: it shades itself, and
    /// these throw theirs on it.
    Lit { lit: Lit, shadows: Option<Vec<Caster>> },
    /// Only its shadow on the ground. `lay`: how far it goes sideways and
    /// back for each unit of height.
    Ground { lay: [f32; 2], dark: f32 },
}

/// Another buddy, `at` and `grow` times as large in this one's units.
pub(crate) struct Caster {
    pub layers: Vec<(Arc<Model>, Vec<[f32; 4]>)>,
    pub grow: [f32; 3],
    pub at: [f32; 3],
}

/// 0: not tried yet, 1: it works, 2: it doesn't.
static STATE: AtomicU8 = AtomicU8::new(0);

static OFF: AtomicBool = AtomicBool::new(false);

/// Leave all of it to the processor, to compare the two (`examples/smooth.rs`).
pub fn switch_off(off: bool) {
    OFF.store(off, Ordering::Relaxed);
}

/// Can the card do it? Yes until it has failed.
pub(crate) fn works() -> bool {
    STATE.load(Ordering::Relaxed) != 2 && !OFF.load(Ordering::Relaxed)
}

/// Has it drawn one?
pub fn in_use() -> bool {
    STATE.load(Ordering::Relaxed) == 1 && works()
}

/// Finer than this many pixels a side is never drawn.
const LARGEST: u32 = 4096;

/// How fine a picture of this size is drawn: large ones need it less.
pub(crate) fn fineness([w, h]: [u32; 2], scale: f32) -> u32 {
    let fine = crate::smooth::graphics().fine();
    let fine = if scale > 7.0 { fine - 1 } else { fine };
    fine.min(LARGEST / w.max(h).max(1)).max(1)
}

/// Draws `shot` into the texture `to` just before what is added after this.
pub(crate) fn shape(rect: Rect, to: TextureId, shot: Shot) -> Shape {
    let ctx_failed = move |e: String| {
        STATE.store(2, Ordering::Relaxed);
        eprintln!("3D on the graphics card: {e}");
    };
    Shape::Callback(eframe::egui::PaintCallback {
        rect,
        callback: Arc::new(egui_glow::CallbackFn::new(move |_, painter| {
            static CARD: Mutex<Option<Card>> = Mutex::new(None);
            let Some(texture) = painter.texture(to).filter(|_| STATE.load(Ordering::Relaxed) != 2) else { return };
            let gl = painter.gl();
            let mut card = CARD.lock().unwrap_or_else(|e| e.into_inner());
            // A window opened anew has a card of its own.
            if card.as_ref().is_none_or(|c| c.of != Arc::as_ptr(gl) as usize) {
                // SAFETY: egui paints with this context current.
                match unsafe { Card::new(gl) } {
                    Ok(new) => *card = Some(new),
                    Err(e) => return ctx_failed(e),
                }
            }
            // SAFETY: as above; what it changes that egui doesn't set again
            // itself is put back.
            if let Some(Err(e)) = card.as_mut().map(|c| unsafe { c.draw(gl, to, texture, &shot) }) {
                ctx_failed(e);
            }
        })),
    })
}

/// Which way is right, up and towards the fire, for what it sees.
fn facing_fire(lit: &Lit) -> ([f32; 3], [f32; 3], [f32; 3]) {
    let unit = |v: [f32; 3]| {
        let l = v.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-6);
        v.map(|v| v / l)
    };
    let at = lit.fire.map_or([0.0, 10.0, 20.0], |f| f.at);
    // As if a little higher than the flames, or shadows would be endless.
    let w = unit([at[0], (at[1] - 10.0).max(0.0) + 8.0, at[2]]);
    let u = unit([w[2], 0.0, -w[0]]);
    let v = [w[1] * u[2] - w[2] * u[1], w[2] * u[0] - w[0] * u[2], w[0] * u[1] - w[1] * u[0]];
    (u, v, w)
}

/// Numbers in a row of the texture they are handed over in.
const ROW: i32 = 256;

const BODY: &str = r"
in vec3 a_at; in vec3 a_facing; in vec4 a_joints; in vec4 a_weights; in vec3 a_kind; in vec4 a_own; in vec2 a_sheet;
uniform sampler2D u_numbers;
uniform int u_slots;
uniform vec2 u_size;
uniform vec2 u_foot;
uniform float u_k;
uniform float u_deep;
uniform vec2 u_fat;
uniform int u_line;
uniform int u_mask;
uniform vec3 u_from;
uniform int u_lit;
uniform vec3 u_at;
uniform int u_pass;
uniform vec3 u_grow;
uniform vec3 u_place;
uniform vec3 u_su;
uniform vec3 u_sv;
uniform vec3 u_sw;
uniform vec3 u_lay;
out vec3 v_pos;
out vec3 v_sun;
out float v_light;
out vec3 v_facing;
out vec3 v_at;
out vec4 v_own;
out vec2 v_uv;
flat out int v_coat;
vec4 number(int i) { return texelFetch(u_numbers, ivec2(i % 256, i / 256), 0); }
void main() {
    vec4 r[3];
    for (int i = 0; i < 3; i++) {
        r[i] = vec4(0.0);
        for (int j = 0; j < 4; j++) {
            if (a_weights[j] > 0.0) { r[i] += a_weights[j] * number(int(a_joints[j] + 0.5) * 3 + i); }
        }
    }
    vec4 at = vec4(a_at, 1.0);
    vec3 p = vec3(dot(r[0], at), dot(r[1], at), dot(r[2], at));
    vec3 x = vec3(r[0].x, r[1].x, r[2].x), y = vec3(r[0].y, r[1].y, r[2].y), z = vec3(r[0].z, r[1].z, r[2].z);
    vec3 n = normalize(cross(y, z) * a_facing.x + cross(z, x) * a_facing.y + cross(x, y) * a_facing.z);
    v_light = dot(n, u_from) * 0.5 + 0.5;
    v_facing = n;
    v_at = a_at;
    v_own = a_own;
    v_uv = a_sheet;
    v_coat = int(a_kind.x + 0.5);
    float line = a_kind.y;
    if (number(u_slots * 3 + v_coat * 9).a < 0.0 || (u_line == 1 && line <= 0.0) || (u_mask == 1 && a_kind.z < 0.5)) {
        gl_Position = vec4(2.0, 2.0, 2.0, 1.0);
        return;
    }
    vec3 q = p * u_grow + u_place, from_mid = q - vec3(0.0, 10.0, 0.0);
    // The catchlight in an eye slides towards the fire, and trembles with it.
    if (u_lit == 1 && number(u_slots * 3 + v_coat * 9 + 7).z < 0.0) { q.xy += normalize(u_at.xy - q.xy) * 0.17; }
    v_pos = q;
    v_sun = vec3(dot(from_mid, u_su), dot(from_mid, u_sv), -dot(from_mid, u_sw)) / 26.0;
    if (u_pass == 1) { gl_Position = vec4(v_sun, 1.0); return; }
    if (u_pass == 2) {
        float h = max(q.y, 0.0);
        // Where it stands it goes as the picture sees it; what is higher up is
        // thrown along the ground, squeezed as seen from this low.
        vec2 on = vec2(u_foot.x + (q.x - u_lay.x * h) * u_k, u_foot.y + (q.z * 0.13 - u_lay.y * h * u_lay.z) * u_k);
        gl_Position = vec4(on * 2.0 / u_size - 1.0, 0.0, 1.0);
        return;
    }
    // Below 0: how thin a hair is; it is never drawn thinner than can be seen.
    float fat = u_line == 1 ? max(line * u_fat.x, u_fat.y * min(line / 0.25, 1.0)) : line < 0.0 ? max(u_fat.y * 0.85 + line * u_fat.x, 0.0) : 0.0;
    vec3 s = vec3(u_foot.x + p.x * u_k, u_foot.y - p.y * u_k, p.z * u_k) + vec3(n.x, -n.y, n.z) * fat;
    gl_Position = vec4(s.xy * 2.0 / u_size - 1.0, -s.z / u_deep, 1.0);
}
";

const FLAT: &str = r"
in float v_light;
in vec3 v_facing;
in vec3 v_at;
in vec4 v_own;
flat in int v_coat;
uniform sampler2D u_numbers;
uniform int u_slots;
uniform int u_line;
uniform int u_mask;
uniform vec3 u_from;
uniform float u_sharp;
uniform int u_pass;
uniform float u_snow;
out vec4 color;

//FILL
//SCENE
//REAL
//LOOKS
void main() {
    if (u_pass == 1) { color = vec4(1.0); return; }
    // The higher up, the fainter its shadow ends.
    if (u_pass == 2) { color = vec4(1.0 - 0.55 * clamp(v_pos.y / 24.0, 0.0, 1.0)); return; }
    if (u_mask == 1) { color = vec4(1.0); return; }
    int first = u_slots * 3 + v_coat * 9;
    // Below zero: painted over in one of the other looks (`look.rs`).
    int look = int(0.5 - row(first + 7).a);
    float t = row(first + 4).x;
    if (u_line == 1) {
        color = vec4(look > 0 ? look_line(look, t) : row(first + 8).rgb * mix(vec3(1.0), u_night, 0.6 * float(u_lit)), 1.0);
        return;
    }
    float wet = row(first + 7).z, gloss = max(row(first + 4).y, wet);
    if (row(first + 7).a > 1.5) {
        // As `model::snow_on` has it.
        float over = v_facing.y + 0.09 * sin(v_at.x * 2.3 + v_at.z) * sin(v_at.z * 1.9 - v_at.y) - 1.0 + 0.45 * u_snow;
        color = vec4(real(first, u_snow > 0.0 && wet <= 0.0 ? smoothstep(-0.03, 0.03, over) : 0.0), 1.0);
        return;
    }
    // As `model::snowy` has it.
    if (u_snow > 0.0 && wet <= 0.0 && v_facing.y + 0.09 * sin(v_at.x * 2.3 + v_at.z) * sin(v_at.z * 1.9 - v_at.y) > 1.0 - 0.45 * u_snow) {
        vec3 s = v_light > 0.6 ? vec3(236.0, 246.0, 255.0) / 255.0 : vec3(190.0, 214.0, 246.0) / 255.0;
        color = vec4(u_lit == 1 ? in_scene(s, 0.0, 0.0) : s, 1.0);
        return;
    }
    if (row(first + 7).a > 0.5) {
        vec3 f = fill(first);
        color = vec4(u_lit == 1 ? in_scene(f, gloss, wet) : f, 1.0);
        return;
    }
    vec3 c = texelFetch(u_numbers, ivec2(first % 256, first / 256), 0).rgb;
    for (int i = first + 1; i < first + 4; i++) {
        vec4 step = texelFetch(u_numbers, ivec2(i % 256, i / 256), 0);
        if (v_light >= step.a) { c = step.rgb; }
    }
    if (look > 0) {
        vec4 one = row(first + 4);
        color = vec4(look_fill(look, int(one.y + 0.5), t, vec3(one.zw, row(first + 5).x), c), 1.0);
        return;
    }
    color = vec4(u_lit == 1 ? in_scene(c * v_own.rgb, wet, wet) : c * v_own.rgb, 1.0);
}
";

/// The rainbow and the bands of `look.rs`.
const RAINBOW: &str = r"
vec3 rainbow(float f) {
    vec3 c[8] = vec3[8](vec3(95.0, 240.0, 184.0), vec3(89.0, 216.0, 255.0), vec3(125.0, 139.0, 255.0), vec3(192.0, 123.0, 255.0), vec3(255.0, 127.0, 200.0), vec3(255.0, 179.0, 122.0), vec3(255.0, 240.0, 138.0), vec3(157.0, 245.0, 143.0));
    float at = fract(f) * 8.0;
    int i = int(at) % 8;
    return mix(c[i], c[(i + 1) % 8], fract(at)) / 255.0;
}
float band(vec3 at, float facing, float t) {
    return 0.042 * at.y + 0.018 * at.x - 0.02 * at.z + 0.5 * facing + 0.07 * sin(0.55 * at.y + 0.35 * at.x + 6.2831853 * t) - t;
}
";

/// `LookAt::fill` and `line`, for the card. The kinds are `look::Kind`'s, in order.
const LOOKS: &str = r"
vec3 rgb(float r, float g, float b) { return vec3(r, g, b) / 255.0; }
vec3 look_fill(int look, int kind, float t, vec3 accent, vec3 plain) {
    bool coat = kind == 0, face = kind == 2, mark = kind == 3, scarf = kind == 4;
    if (kind == 7) return vec3(1.0);
    if (look == 1) {
        if (face) return rgb(27.0, 20.0, 60.0);
        if (mark) return vec3(1.0);
        if (scarf) return plain;
        float f = band(v_at, 1.0 - min(abs(v_facing.z), 1.0), t) + (coat ? 0.0 : 0.16);
        vec3 shade = v_light < 0.42 ? rgb(90.0, 79.0, 176.0) : v_light < 0.7 ? rgb(185.0, 178.0, 234.0) : vec3(1.0);
        return rainbow(floor(fract(f) * 16.0) / 16.0) * shade;
    }
    if (look == 2) {
        if (face || mark || scarf || kind == 6) return accent;
        if (kind == 5) return rgb(4.0, 5.0, 10.0);
        // A light that walks round it.
        vec3 l = normalize(vec3(0.8 * sin(6.2831853 * t), 0.55, 0.55 * (cos(6.2831853 * t) + 0.35)));
        float lit = 0.5 + 0.5 * dot(v_facing, l);
        return lit >= (coat ? 0.84 : 0.8) ? vec3(1.0) : rgb(4.0, 5.0, 10.0);
    }
    if (face) return vec3(1.0);
    if (mark) return rainbow(band(v_at, 0.0, t));
    if (scarf) return plain;
    int step = v_light < 0.42 ? 0 : v_light < 0.74 ? 1 : 2;
    if (coat) return step == 0 ? rgb(10.0, 16.0, 64.0) : step == 1 ? rgb(18.0, 27.0, 92.0) : rgb(30.0, 44.0, 134.0);
    return step == 0 ? rgb(26.0, 20.0, 88.0) : step == 1 ? rgb(42.0, 31.0, 124.0) : rgb(61.0, 47.0, 159.0);
}
vec3 look_line(int look, float t) {
    if (look == 1) return rgb(228.0, 226.0, 244.0);
    if (look == 2) return rgb(232.0, 232.0, 234.0);
    return mix(rgb(18.0, 27.0, 92.0), rainbow(band(v_at, 1.0, t)), 0.6);
}
";

/// The third look's stars and lines: a quad around each, cut to round ends.
const STROKE_BODY: &str = r"
in vec3 a_at; in vec3 a_facing; in vec4 a_joints;
uniform vec2 u_size;
out vec2 v_here;
flat out vec4 v_ends;
flat out float v_half;
flat out vec3 v_colour;
void main() {
    v_here = a_at.xy;
    v_ends = a_joints;
    v_half = a_at.z;
    v_colour = a_facing;
    gl_Position = vec4(a_at.xy * 2.0 / u_size - 1.0, 0.0, 1.0);
}
";
const STROKE: &str = r"
in vec2 v_here;
flat in vec4 v_ends;
flat in float v_half;
flat in vec3 v_colour;
out vec4 color;
void main() {
    vec2 along = v_ends.zw - v_ends.xy, from = v_here - v_ends.xy;
    float t = clamp(dot(from, along) / max(dot(along, along), 1e-6), 0.0, 1.0);
    if (length(from - along * t) > v_half) discard;
    color = vec4(v_colour, 1.0);
}
";

/// `lit`, for the card: warm from the fire in soft steps, blue where only the
/// night reaches, darker where it touches the ground, and glints.
const SCENE: &str = r"
in vec3 v_pos;
in vec3 v_sun;
uniform int u_lit;
uniform int u_shadows;
uniform sampler2D u_depth;
uniform vec3 u_night;
uniform vec3 u_at;
uniform vec4 u_fire;
uniform float u_reach_of;
float unshaded() {
    if (u_shadows == 0) return 1.0;
    vec3 s = v_sun * 0.5 + 0.5;
    vec2 size = vec2(textureSize(u_depth, 0));
    ivec2 at = ivec2(s.xy * size);
    float sum = 0.0;
    for (int y = -3; y <= 3; y += 2) for (int x = -3; x <= 3; x += 2) sum += step(s.z, texelFetch(u_depth, at + ivec2(x, y), 0).r + 0.012);
    return smoothstep(0.15, 0.85, sum / 16.0);
}
vec3 in_scene(vec3 written, float gloss, float wet) {
    vec3 c = lit_as(written), n = normalize(v_facing);
    vec3 to = u_at - v_pos;
    float far = max(length(to), 0.001);
    vec3 l = to / far;
    float near = clamp(1.0 - far * far / (u_reach_of * u_reach_of), 0.0, 1.0) * u_fire.a;
    float facing = dot(n, l), seen = 0.3 + 0.7 * unshaded();
    float band = 0.68 * smoothstep(-0.06, 0.14, facing) + 0.32 * smoothstep(0.52, 0.64, facing);
    float by = band * near * seen;
    vec3 fire = lit_as(u_fire.rgb);
    vec3 light = lit_as(u_night) + fire * (by * 1.9 + near * 0.2);
    light *= mix(0.62, 1.0, smoothstep(0.0, 4.5, v_pos.y));
    c = c * light + fire * by * 0.05;
    float rim = smoothstep(0.42, 0.68, 1.0 - abs(n.z));
    c = mix(c, fire, rim * smoothstep(0.05, 0.45, facing) * min(near * 1.3, 1.0) * seen * 0.6);
    float g = dot(n, normalize(l + vec3(0.0, 0.0, 1.0)));
    vec3 warm = lit_as(vec3(1.0, 0.86, 0.60));
    float tight = wet > 0.9 ? 0.982 : 0.94;
    c = mix(c, warm, smoothstep(tight, tight + 0.012, g) * gloss * min(near * 1.5, 1.0) * seen);
    return pow(clamp(c, 0.0, 1.0), vec3(1.0 / 2.2));
}
";

/// The shadow on the ground, made soft: along the row, then the column.
const BLUR: &str = r"
uniform sampler2D u_a;
uniform vec2 u_step;
uniform float u_map;
uniform float u_dark;
out vec4 color;
void main() {
    vec2 size = vec2(textureSize(u_a, 0)), at = gl_FragCoord.xy * u_map;
    float sum = 0.0, all = 0.0;
    for (int i = -6; i <= 6; i++) {
        float w = exp(-float(i * i) / 14.0);
        sum += w * texture(u_a, (at + u_step * float(i)) / size).r;
        all += w;
    }
    float v = sum / all;
    color = u_dark < 0.0 ? vec4(v) : vec4(vec3(0.02, 0.03, 0.11) * v * u_dark, v * u_dark);
}
";

/// One triangle over all of the picture.
const ALL: &str = r"
void main() {
    gl_Position = vec4(gl_VertexID == 1 ? 3.0 : -1.0, gl_VertexID == 2 ? 3.0 : -1.0, 0.0, 1.0);
}
";

/// How much of each pixel the shape covers.
const COVER: &str = r"
uniform sampler2D u_a;
uniform int u_fine;
out vec4 color;
void main() {
    ivec2 at = ivec2(gl_FragCoord.xy) * u_fine;
    float sum = 0.0;
    for (int y = 0; y < u_fine; y++) for (int x = 0; x < u_fine; x++) sum += texelFetch(u_a, at + ivec2(x, y), 0).r;
    color = vec4(sum / float(u_fine * u_fine));
}
";

/// How far the shape is along the row; `NEAR` then looks along the column.
/// Written in two parts, whole and rest: a texture holds only 0 to 1.
const ALONG: &str = r"
uniform sampler2D u_a;
uniform int u_reach;
uniform ivec2 u_px;
out vec4 color;
void main() {
    ivec2 at = ivec2(gl_FragCoord.xy);
    float best = 40000.0;
    for (int x = max(-u_reach, -at.x); x <= min(u_reach, u_px.x - 1 - at.x); x++) {
        float s = texelFetch(u_a, at + ivec2(x, 0), 0).r;
        if (s > 0.0) { best = min(best, float(x * x) + (1.0 - s) * (1.0 - s)); }
    }
    float far = sqrt(best);
    color = vec4(floor(far) / 255.0, fract(far), 0.0, 1.0);
}
";

const NEAR: &str = r"
uniform sampler2D u_a;
uniform sampler2D u_b;
uniform int u_fine;
uniform int u_reach;
uniform ivec2 u_px;
uniform float u_wide;
uniform vec3 u_border;
uniform vec4 u_tint;
uniform vec3 u_high;
uniform float u_edge;
uniform float u_rainbow;
uniform vec2 u_foot;
uniform float u_k;
out vec4 color;
//RAINBOW
void main() {
    ivec2 at = ivec2(gl_FragCoord.xy);
    vec4 own = vec4(0.0);
    for (int y = 0; y < u_fine; y++) for (int x = 0; x < u_fine; x++) own += texelFetch(u_a, at * u_fine + ivec2(x, y), 0);
    own /= float(u_fine * u_fine);
    own.rgb = mix(own.rgb, u_tint.rgb * own.a, u_tint.a);
    float best = 40000.0;
    for (int y = max(-u_reach, -at.y); y <= min(u_reach, u_px.y - 1 - at.y); y++) {
        vec2 v = texelFetch(u_b, at + ivec2(0, y), 0).rg;
        float far = floor(v.r * 255.0 + 0.5) + v.g;
        best = min(best, float(y * y) + far * far);
    }
    float far = sqrt(best);
    float under = clamp(u_wide + 0.5 - far, 0.0, 1.0);
    vec3 border = u_border;
    if (u_edge >= 0.0) {
        // An aura's edge, as `Edge::at`: u_border below, u_high above.
        float line = clamp(u_wide * (0.5 + 0.5 * u_edge) + 0.5 - far, 0.0, 1.0) * (0.22 + 0.78 * u_edge);
        float halo = pow(clamp(1.0 - far / (3.0 * u_wide), 0.0, 1.0), 2.0) * (0.08 + 0.55 * u_edge);
        under = max(line, halo);
        border = mix(u_high, u_border, (float(at.y) + 0.5) / float(u_px.y));
    }
    if (u_rainbow >= 0.0) {
        // Rows go down the picture, as in the processor's.
        vec3 here = vec3((float(at.x) - u_foot.x) / u_k, (u_foot.y - float(at.y)) / u_k, 0.0);
        border = rainbow(band(here, 1.0, u_rainbow));
    }
    color = own + vec4(border, 1.0) * under * (1.0 - own.a);
}
";

pub(crate) struct Program {
    pub id: glow::Program,
    spots: HashMap<&'static str, glow::UniformLocation>,
}

const NAMES: &[&str] = &[
    "u_numbers", "u_slots", "u_size", "u_foot", "u_k", "u_deep", "u_fat", "u_line", "u_mask", "u_from", "u_sharp", "u_snow", "u_a", "u_b", "u_fine", "u_reach", "u_px", "u_wide", "u_border", "u_tint",
    "u_pass", "u_grow", "u_place", "u_su", "u_sv", "u_sw", "u_lay", "u_lit", "u_shadows", "u_depth", "u_night", "u_at", "u_fire", "u_reach_of", "u_high", "u_edge", "u_step", "u_map", "u_dark", "u_rainbow", "u_sheet_a", "u_sheet_b",
];

impl Program {
    unsafe fn new(gl: &glow::Context, vertex: &str, fragment: &str) -> Result<Program, String> {
        // SAFETY: the caller's.
        unsafe { Program::named(gl, vertex, fragment, NAMES) }
    }

    /// `names`: what it is told, those of them it has.
    pub(crate) unsafe fn named(gl: &glow::Context, vertex: &str, fragment: &str, names: &[&'static str]) -> Result<Program, String> {
        unsafe {
            let version = ShaderVersion::get(gl);
            if !version.is_new_shader_interface() {
                return Err(format!("too old: {version:?}"));
            }
            let head = format!("{}precision highp float;\nprecision highp int;\nprecision highp sampler2D;\n", version.version_declaration());
            let id = gl.create_program()?;
            for (kind, body) in [(glow::VERTEX_SHADER, vertex), (glow::FRAGMENT_SHADER, fragment)] {
                let shader = gl.create_shader(kind)?;
                gl.shader_source(shader, &format!("{head}{body}"));
                gl.compile_shader(shader);
                if !gl.get_shader_compile_status(shader) {
                    return Err(gl.get_shader_info_log(shader));
                }
                gl.attach_shader(id, shader);
                gl.delete_shader(shader);
            }
            for (i, name) in ["a_at", "a_facing", "a_joints", "a_weights", "a_kind", "a_own", "a_sheet"].iter().enumerate() {
                gl.bind_attrib_location(id, i as u32, name);
            }
            gl.link_program(id);
            if !gl.get_program_link_status(id) {
                return Err(gl.get_program_info_log(id));
            }
            let spots = names.iter().filter_map(|n| Some((*n, gl.get_uniform_location(id, n)?))).collect();
            Ok(Program { id, spots })
        }
    }

    pub(crate) fn at(&self, name: &str) -> Option<&glow::UniformLocation> {
        self.spots.get(name)
    }
}

#[derive(Clone, Copy)]
struct Shaped {
    list: glow::VertexArray,
    count: i32,
    lined: bool,
    bordered: bool,
    pictured: bool,
}

/// What is kept on the graphics card.
struct Card {
    /// The context it belongs to.
    of: usize,
    body: Program,
    cover: Program,
    along: Program,
    near: Program,
    stroke: Program,
    /// The stars' corners, filled anew for each picture.
    strokes: (glow::VertexArray, glow::Buffer),
    nothing: glow::VertexArray,
    frame: glow::Framebuffer,
    depth: glow::Renderbuffer,
    /// Fine: the colours, and what counts for the border.
    colours: glow::Texture,
    mask: glow::Texture,
    /// In real pixels: how much is covered, and how far along the row.
    covered: glow::Texture,
    rows: glow::Texture,
    fine: [i32; 2],
    real: [i32; 2],
    numbers: glow::Texture,
    blur: Program,
    /// The shadow on the ground, small: as drawn, and softened along the row.
    cast: glow::Texture,
    soft: glow::Texture,
    cast_size: [i32; 2],
    /// What the fire sees: how near the nearest thing is, for `Kind::Lit`.
    sunlit: glow::Texture,
    sunlit_colour: glow::Texture,
    /// Mr. Walrus's pictures (`real.rs`), once he is drawn.
    sheets: Option<[glow::Texture; 2]>,
    models: HashMap<usize, Shaped>,
    /// What each picture shows, so one that stands still isn't drawn again.
    drawn: HashMap<glow::Texture, u64>,
}

fn bytes<T: Copy>(of: &[T]) -> &[u8] {
    // SAFETY: only used on `Corner`, `u32` and `[f32; 4]`: numbers of four
    // bytes with nothing between them.
    unsafe { std::slice::from_raw_parts(of.as_ptr().cast(), std::mem::size_of_val(of)) }
}

unsafe fn texture(gl: &glow::Context) -> Result<glow::Texture, String> {
    unsafe {
        let t = gl.create_texture()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(t));
        for (what, how) in [
            (glow::TEXTURE_MIN_FILTER, glow::NEAREST),
            (glow::TEXTURE_MAG_FILTER, glow::NEAREST),
            (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
            (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, what, how as i32);
        }
        Ok(t)
    }
}

/// Where the stars' corners go: a place and a width, a colour, the line's ends.
unsafe fn stroke_list(gl: &glow::Context) -> Result<(glow::VertexArray, glow::Buffer), String> {
    unsafe {
        let list = gl.create_vertex_array()?;
        gl.bind_vertex_array(Some(list));
        let corners = gl.create_buffer()?;
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(corners));
        for (i, many, from) in [(0, 3, 0), (1, 3, 12), (2, 4, 24)] {
            gl.enable_vertex_attrib_array(i);
            gl.vertex_attrib_pointer_f32(i, many, glow::FLOAT, false, 40, from);
        }
        gl.bind_vertex_array(None);
        Ok((list, corners))
    }
}

pub(crate) unsafe fn linear(gl: &glow::Context) -> Result<glow::Texture, String> {
    unsafe {
        let t = texture(gl)?;
        for what in [glow::TEXTURE_MIN_FILTER, glow::TEXTURE_MAG_FILTER] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, what, glow::LINEAR as i32);
        }
        Ok(t)
    }
}

/// Pixels a side of what the fire sees.
const SUNLIT: i32 = 512;

unsafe fn room(gl: &glow::Context, t: glow::Texture, [w, h]: [i32; 2]) {
    unsafe {
        gl.bind_texture(glow::TEXTURE_2D, Some(t));
        gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, w, h, 0, glow::RGBA, glow::UNSIGNED_BYTE, PixelUnpackData::Slice(None));
    }
}

impl Card {
    unsafe fn new(gl: &Arc<glow::Context>) -> Result<Card, String> {
        unsafe {
            let card = Card {
                of: Arc::as_ptr(gl) as usize,
                body: Program::new(gl, BODY, &FLAT.replace("//FILL", drawn::FILL).replace("//SCENE", SCENE).replace("//REAL", real::FILL).replace("//LOOKS", &format!("{RAINBOW}{LOOKS}")))?,
                blur: Program::new(gl, ALL, BLUR)?,
                cast: linear(gl)?,
                soft: linear(gl)?,
                cast_size: [0; 2],
                sunlit: texture(gl)?,
                sunlit_colour: texture(gl)?,
                cover: Program::new(gl, ALL, COVER)?,
                along: Program::new(gl, ALL, ALONG)?,
                near: Program::new(gl, ALL, &NEAR.replace("//RAINBOW", RAINBOW))?,
                stroke: Program::new(gl, STROKE_BODY, STROKE)?,
                strokes: stroke_list(gl)?,
                nothing: gl.create_vertex_array()?,
                frame: gl.create_framebuffer()?,
                depth: gl.create_renderbuffer()?,
                colours: texture(gl)?,
                mask: texture(gl)?,
                covered: texture(gl)?,
                rows: texture(gl)?,
                fine: [0; 2],
                real: [0; 2],
                numbers: texture(gl)?,
                sheets: None,
                models: HashMap::new(),
                drawn: HashMap::new(),
            };
            Ok(card)
        }
    }

    unsafe fn shaped(&mut self, gl: &glow::Context, model: &Arc<Model>) -> Result<Shaped, String> {
        // Models are kept as long as the program runs, so where one is names it.
        let key = Arc::as_ptr(model) as usize;
        if let Some(s) = self.models.get(&key) {
            return Ok(*s);
        }
        let baked = model.baked();
        unsafe {
            let list = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(list));
            let corners = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(corners));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes(&baked.corners), glow::STATIC_DRAW);
            let faces = gl.create_buffer()?;
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(faces));
            gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, bytes(&baked.faces), glow::STATIC_DRAW);
            let mut from = 0;
            for (i, many) in [3, 3, 4, 4, 3].into_iter().enumerate() {
                gl.enable_vertex_attrib_array(i as u32);
                gl.vertex_attrib_pointer_f32(i as u32, many, glow::FLOAT, false, size_of::<Corner>() as i32, from);
                from += many * 4;
            }
            gl.enable_vertex_attrib_array(5);
            gl.vertex_attrib_pointer_f32(5, 4, glow::UNSIGNED_BYTE, true, size_of::<Corner>() as i32, from);
            gl.enable_vertex_attrib_array(6);
            gl.vertex_attrib_pointer_f32(6, 2, glow::FLOAT, false, size_of::<Corner>() as i32, from + 4);
            let shaped = Shaped { list, count: baked.faces.len() as i32, lined: baked.lined, bordered: baked.bordered, pictured: baked.pictured };
            self.models.insert(key, shaped);
            Ok(shaped)
        }
    }

    unsafe fn draw(&mut self, gl: &glow::Context, picture: TextureId, to: glow::Texture, shot: &Shot) -> Result<(), String> {
        let mut hash = DefaultHasher::new();
        (shot.px, shot.scale.to_bits(), shot.foot.map(f32::to_bits), shot.border, shot.tint.0, shot.tint.1.to_bits(), shot.fine, shot.snow.to_bits()).hash(&mut hash);
        shot.edge.map(|e| (e.low, e.high, e.strength.to_bits())).hash(&mut hash);
        for (model, numbers) in &shot.layers {
            (Arc::as_ptr(model) as usize).hash(&mut hash);
            bytes(numbers).hash(&mut hash);
        }
        match &shot.kind {
            Kind::Plain => 0.hash(&mut hash),
            Kind::Lit { lit, shadows } => {
                format!("{lit:?}").hash(&mut hash);
                for c in shadows.iter().flatten() {
                    (c.at.map(f32::to_bits), c.grow.map(f32::to_bits)).hash(&mut hash);
                    c.layers.iter().for_each(|(_, n)| bytes(n).hash(&mut hash));
                }
                shadows.is_some().hash(&mut hash);
            }
            Kind::Ground { lay, dark } => (lay.map(f32::to_bits), dark.to_bits()).hash(&mut hash),
        }
        shot.rainbow.map(f32::to_bits).hash(&mut hash);
        for s in &shot.stars {
            (s.a.map(f32::to_bits), s.b.map(f32::to_bits), s.half.to_bits(), s.colour).hash(&mut hash);
        }
        // The card gives a dropped picture's texture to the next one: without
        // this, a buddy drawn there again looked already drawn and stayed blank.
        picture.hash(&mut hash);
        let hash = hash.finish();
        if self.drawn.get(&to) == Some(&hash) {
            return Ok(());
        }
        let Some((first, _)) = shot.layers.first() else { return Ok(()) };
        let size = first.size;
        unsafe {
            let before = gl.get_parameter_framebuffer(glow::DRAW_FRAMEBUFFER_BINDING);
            let [w, h] = shot.px.map(|v| v as i32);
            let fine = shot.fine as i32;
            let (fw, fh) = (w * fine, h * fine);
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::BLEND);
            if let Kind::Ground { lay, dark } = &shot.kind {
                self.ground(gl, to, shot, *lay, *dark)?;
                return self.done(gl, to, hash, before);
            }
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, None);
            gl.active_texture(glow::TEXTURE0);
            if self.fine[0] < fw || self.fine[1] < fh {
                self.fine = [self.fine[0].max(fw), self.fine[1].max(fh)];
                room(gl, self.colours, self.fine);
                room(gl, self.mask, self.fine);
                gl.bind_renderbuffer(glow::RENDERBUFFER, Some(self.depth));
                gl.renderbuffer_storage(glow::RENDERBUFFER, glow::DEPTH_COMPONENT24, self.fine[0], self.fine[1]);
            }
            if self.real[0] < w || self.real[1] < h {
                self.real = [self.real[0].max(w), self.real[1].max(h)];
                room(gl, self.covered, self.real);
                room(gl, self.rows, self.real);
            }
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.frame));
            let fire = match &shot.kind {
                Kind::Lit { lit, shadows } => {
                    let (su, sv, sw) = facing_fire(lit);
                    if let (Some(casters), Some(_)) = (shadows, lit.fire) {
                        self.fire_view(gl, shot, casters, [su, sv, sw])?;
                    }
                    Some((*lit, shadows.is_some() && lit.fire.is_some(), [su, sv, sw]))
                }
                _ => None,
            };
            let onto = |t: glow::Texture| gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(t), 0);

            // Itself, then what counts for its border.
            gl.framebuffer_renderbuffer(glow::FRAMEBUFFER, glow::DEPTH_ATTACHMENT, glow::RENDERBUFFER, Some(self.depth));
            onto(self.colours);
            let whole = gl.check_framebuffer_status(glow::FRAMEBUFFER);
            if whole != glow::FRAMEBUFFER_COMPLETE {
                gl.bind_framebuffer(glow::FRAMEBUFFER, before);
                return Err(format!("no picture to draw on: {whole:#x}"));
            }
            gl.viewport(0, 0, fw, fh);
            gl.clear_color(0.0, 0.0, 0.0, 0.0);
            gl.clear_depth_f32(1.0);
            gl.depth_mask(true);
            gl.depth_func(glow::LESS);
            // Rows go down the picture, so what faces us goes the other way round.
            gl.front_face(glow::CW);
            gl.enable(glow::CULL_FACE);
            gl.enable(glow::DEPTH_TEST);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
            let k = shot.scale * fine as f32;
            let part = |c: Rgb| c.map(|v| f32::from(v) / 255.0);
            gl.use_program(Some(self.body.id));
            let at = |n: &str| self.body.at(n);
            gl.uniform_1_i32(at("u_numbers"), 0);
            gl.uniform_2_f32(at("u_size"), fw as f32, fh as f32);
            gl.uniform_2_f32(at("u_foot"), shot.foot[0] * fine as f32, shot.foot[1] * fine as f32);
            gl.uniform_1_f32(at("u_k"), k);
            gl.uniform_1_f32(at("u_deep"), 60.0 * size * k);
            gl.uniform_2_f32(at("u_fat"), size * k, THINNEST * fine as f32);
            gl.uniform_3_f32(at("u_from"), LIGHT[0], LIGHT[1], LIGHT[2]);
            gl.uniform_1_f32(at("u_sharp"), shot.scale);
            gl.uniform_1_f32(at("u_snow"), shot.snow);
            gl.uniform_1_i32(at("u_pass"), 0);
            gl.uniform_3_f32(at("u_grow"), 1.0, 1.0, 1.0);
            gl.uniform_3_f32(at("u_place"), 0.0, 0.0, 0.0);
            gl.uniform_1_i32(at("u_depth"), 1);
            gl.uniform_1_i32(at("u_sheet_a"), 2);
            gl.uniform_1_i32(at("u_sheet_b"), 3);
            gl.uniform_1_i32(at("u_lit"), i32::from(fire.is_some()));
            gl.uniform_1_i32(at("u_shadows"), i32::from(fire.is_some_and(|f| f.1)));
            if let Some((lit, shadows, [su, sv, sw])) = fire {
                for (name, v) in [("u_su", su), ("u_sv", sv), ("u_sw", sw), ("u_night", part(lit.night))] {
                    gl.uniform_3_f32(at(name), v[0], v[1], v[2]);
                }
                let (where_, colour, strength, reach) = lit.fire.map_or(([0.0, 0.0, 1.0], [0.0; 3], 0.0, 1.0), |f| (f.at, part(f.colour), f.strength, f.reach));
                gl.uniform_3_f32(at("u_at"), where_[0], where_[1], where_[2]);
                gl.uniform_4_f32(at("u_fire"), colour[0], colour[1], colour[2], strength);
                gl.uniform_1_f32(at("u_reach_of"), reach);
                if shadows {
                    gl.active_texture(glow::TEXTURE1);
                    gl.bind_texture(glow::TEXTURE_2D, Some(self.sunlit));
                    gl.active_texture(glow::TEXTURE0);
                }
            }
            let mut layers = Vec::new();
            for (model, numbers) in &shot.layers {
                layers.push((self.shaped(gl, model)?, model.baked().slots.len() as i32, numbers));
            }
            if layers.iter().any(|(s, ..)| s.pictured) {
                self.pictures(gl)?;
            }
            let at = |n: &str| self.body.at(n);
            for mask in [0, 1] {
                if mask == 1 {
                    onto(self.mask);
                    gl.disable(glow::DEPTH_TEST);
                    gl.clear(glow::COLOR_BUFFER_BIT);
                }
                gl.uniform_1_i32(at("u_mask"), mask);
                for (shaped, slots, numbers) in layers.iter().filter(|(s, ..)| mask == 0 || s.bordered) {
                    if mask == 0 || layers.len() > 1 {
                        self.hand_over(gl, numbers);
                    }
                    gl.uniform_1_i32(at("u_slots"), *slots);
                    gl.bind_vertex_array(Some(shaped.list));
                    for (line, hidden) in [(0, glow::BACK), (1, glow::FRONT)] {
                        if line == 1 && !shaped.lined {
                            continue;
                        }
                        gl.cull_face(hidden);
                        gl.uniform_1_i32(at("u_line"), line);
                        gl.draw_elements(glow::TRIANGLES, shaped.count, glow::UNSIGNED_INT, 0);
                    }
                }
            }
            gl.front_face(glow::CCW);
            gl.cull_face(glow::BACK);
            gl.disable(glow::CULL_FACE);
            if !shot.stars.is_empty() {
                onto(self.colours);
                self.stars(gl, &shot.stars, fine as f32, [fw, fh]);
            }
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, None);
            gl.active_texture(glow::TEXTURE0);

            // Down to real pixels, with the border around it.
            gl.framebuffer_renderbuffer(glow::FRAMEBUFFER, glow::DEPTH_ATTACHMENT, glow::RENDERBUFFER, None);
            gl.viewport(0, 0, w, h);
            gl.bind_vertex_array(Some(self.nothing));
            let wide = (BORDER * size * shot.scale).max(2.0 * THINNEST);
            let reach = (shot.edge.map_or(wide, |_| Edge::reach(wide)) + 1.5).ceil() as i32;
            let pass = |p: &Program, from: glow::Texture, onto_this: glow::Texture| {
                // Unbound first: a texture can't be read and drawn on at once.
                gl.bind_texture(glow::TEXTURE_2D, Some(from));
                onto(onto_this);
                gl.use_program(Some(p.id));
                gl.uniform_1_i32(p.at("u_a"), 0);
                gl.uniform_1_i32(p.at("u_b"), 1);
                gl.uniform_1_i32(p.at("u_fine"), fine);
                gl.uniform_1_i32(p.at("u_reach"), reach);
                gl.uniform_2_i32(p.at("u_px"), w, h);
                gl.uniform_1_f32(p.at("u_wide"), wide);
                let (b, (t, mix)) = (part(shot.edge.map_or(shot.border, |e| e.low)), (part(shot.tint.0), shot.tint.1));
                let high = part(shot.edge.map_or(shot.border, |e| e.high));
                gl.uniform_3_f32(p.at("u_high"), high[0], high[1], high[2]);
                gl.uniform_1_f32(p.at("u_edge"), shot.edge.map_or(-1.0, |e| e.strength));
                gl.uniform_1_f32(p.at("u_rainbow"), shot.rainbow.unwrap_or(-1.0));
                gl.uniform_2_f32(p.at("u_foot"), shot.foot[0], shot.foot[1]);
                gl.uniform_1_f32(p.at("u_k"), shot.scale);
                gl.uniform_3_f32(p.at("u_border"), b[0], b[1], b[2]);
                gl.uniform_4_f32(p.at("u_tint"), t[0], t[1], t[2], mix);
                gl.draw_arrays(glow::TRIANGLES, 0, 3);
            };
            pass(&self.cover, self.mask, self.covered);
            pass(&self.along, self.covered, self.rows);
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.rows));
            gl.active_texture(glow::TEXTURE0);
            pass(&self.near, self.colours, to);

            self.done(gl, to, hash, before)
        }
    }

    /// The picture belongs to egui again.
    unsafe fn done(&mut self, gl: &glow::Context, to: glow::Texture, hash: u64, before: Option<glow::Framebuffer>) -> Result<(), String> {
        unsafe {
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, None, 0);
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::DEPTH_ATTACHMENT, glow::TEXTURE_2D, None, 0);
            gl.bind_framebuffer(glow::FRAMEBUFFER, before);
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, None);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_vertex_array(None);
            let error = gl.get_error();
            if error != glow::NO_ERROR {
                return Err(format!("error {error:#x}"));
            }
        }
        STATE.store(1, Ordering::Relaxed);
        if self.drawn.len() > 500 {
            self.drawn.clear();
        }
        self.drawn.insert(to, hash);
        Ok(())
    }

    /// `strokes`, over what is drawn, `fine` times as fine as they are given.
    unsafe fn stars(&mut self, gl: &glow::Context, strokes: &[Stroke], fine: f32, [w, h]: [i32; 2]) {
        let mut corners: Vec<[f32; 10]> = Vec::with_capacity(strokes.len() * 6);
        for s in strokes {
            let ([ax, ay], [bx, by], half) = (s.a.map(|v| v * fine), s.b.map(|v| v * fine), s.half * fine);
            let [r, g, b] = s.colour.map(|v| f32::from(v) / 255.0);
            let long = (bx - ax).hypot(by - ay);
            // Along the line and across it; a dot is a square.
            let [ux, uy] = if long > 1e-3 { [(bx - ax) / long, (by - ay) / long] } else { [1.0, 0.0] };
            let reach = half + 1.0;
            let corner = |end: [f32; 2], on: f32, over: f32| [end[0] + (ux * on - uy * over) * reach, end[1] + (uy * on + ux * over) * reach, half, r, g, b, ax, ay, bx, by];
            let (p, q, t, v) = (corner([ax, ay], -1.0, -1.0), corner([bx, by], 1.0, -1.0), corner([bx, by], 1.0, 1.0), corner([ax, ay], -1.0, 1.0));
            corners.extend([p, q, t, p, t, v]);
        }
        unsafe {
            gl.disable(glow::DEPTH_TEST);
            gl.use_program(Some(self.stroke.id));
            gl.uniform_2_f32(self.stroke.at("u_size"), w as f32, h as f32);
            gl.bind_vertex_array(Some(self.strokes.0));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.strokes.1));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes(&corners), glow::STREAM_DRAW);
            gl.draw_arrays(glow::TRIANGLES, 0, corners.len() as i32);
        }
    }

    /// Hand him his pictures: once onto the card, then each time to the drawing.
    unsafe fn pictures(&mut self, gl: &glow::Context) -> Result<(), String> {
        unsafe {
            if self.sheets.is_none() {
                let from = real::sheets().ok_or("his pictures don't open")?;
                let one = |which: usize, kind: u32| -> Result<glow::Texture, String> {
                    let t = linear(gl)?;
                    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR as i32);
                    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAX_LEVEL, from.levels.len() as i32 - 1);
                    for (level, sheets) in from.levels.iter().enumerate() {
                        let side = (from.side >> level) as i32;
                        gl.tex_image_2d(glow::TEXTURE_2D, level as i32, kind as i32, side, side, 0, glow::RGBA, glow::UNSIGNED_BYTE, PixelUnpackData::Slice(Some(sheets[which].as_flattened())));
                    }
                    Ok(t)
                };
                self.sheets = Some([one(0, glow::SRGB8_ALPHA8)?, one(1, glow::RGBA8)?]);
            }
            for (i, sheet) in self.sheets.iter().flatten().enumerate() {
                gl.active_texture(glow::TEXTURE2 + i as u32);
                gl.bind_texture(glow::TEXTURE_2D, Some(*sheet));
            }
            gl.active_texture(glow::TEXTURE0);
        }
        Ok(())
    }

    /// Every triangle of `layers`, both sides, for a shadow.
    unsafe fn flatten(&mut self, gl: &glow::Context, layers: &[(Arc<Model>, Vec<[f32; 4]>)]) -> Result<(), String> {
        for (model, numbers) in layers {
            unsafe {
                let Shaped { list, count, .. } = self.shaped(gl, model)?;
                self.hand_over(gl, numbers);
                gl.uniform_1_i32(self.body.at("u_slots"), model.baked().slots.len() as i32);
                gl.bind_vertex_array(Some(list));
                gl.draw_elements(glow::TRIANGLES, count, glow::UNSIGNED_INT, 0);
            }
        }
        Ok(())
    }

    /// How near the fire everything is, into `sunlit`: the buddy and the others.
    unsafe fn fire_view(&mut self, gl: &glow::Context, shot: &Shot, casters: &[Caster], [su, sv, sw]: [[f32; 3]; 3]) -> Result<(), String> {
        unsafe {
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.sunlit));
            gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::DEPTH_COMPONENT24 as i32, SUNLIT, SUNLIT, 0, glow::DEPTH_COMPONENT, glow::UNSIGNED_INT, PixelUnpackData::Slice(None));
            room(gl, self.sunlit_colour, [SUNLIT; 2]);
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(self.sunlit_colour), 0);
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::DEPTH_ATTACHMENT, glow::TEXTURE_2D, Some(self.sunlit), 0);
            gl.viewport(0, 0, SUNLIT, SUNLIT);
            gl.enable(glow::DEPTH_TEST);
            gl.depth_mask(true);
            gl.depth_func(glow::LESS);
            gl.clear_depth_f32(1.0);
            gl.clear(glow::DEPTH_BUFFER_BIT);
            gl.disable(glow::CULL_FACE);
            gl.use_program(Some(self.body.id));
            let at = |n: &str| self.body.at(n);
            gl.uniform_1_i32(at("u_numbers"), 0);
            gl.uniform_1_i32(at("u_pass"), 1);
            gl.uniform_1_i32(at("u_line"), 0);
            gl.uniform_1_i32(at("u_mask"), 0);
            for (name, v) in [("u_su", su), ("u_sv", sv), ("u_sw", sw), ("u_grow", [1.0; 3]), ("u_place", [0.0; 3])] {
                gl.uniform_3_f32(at(name), v[0], v[1], v[2]);
            }
            self.flatten(gl, &shot.layers)?;
            for c in casters {
                gl.uniform_3_f32(self.body.at("u_grow"), c.grow[0], c.grow[1], c.grow[2]);
                gl.uniform_3_f32(self.body.at("u_place"), c.at[0], c.at[1], c.at[2]);
                self.flatten(gl, &c.layers)?;
            }
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::DEPTH_ATTACHMENT, glow::TEXTURE_2D, None, 0);
        }
        Ok(())
    }

    /// Its shape laid flat on the ground, a quarter as fine, then softened.
    unsafe fn ground(&mut self, gl: &glow::Context, to: glow::Texture, shot: &Shot, lay: [f32; 2], dark: f32) -> Result<(), String> {
        unsafe {
            let [w, h] = shot.px.map(|v| v as i32);
            let (sw, sh) = ((w / 4).max(1), (h / 4).max(1));
            gl.active_texture(glow::TEXTURE0);
            if self.cast_size[0] < sw || self.cast_size[1] < sh {
                self.cast_size = [self.cast_size[0].max(sw), self.cast_size[1].max(sh)];
                room(gl, self.cast, self.cast_size);
                room(gl, self.soft, self.cast_size);
            }
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.frame));
            let onto = |t: glow::Texture| gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(t), 0);
            gl.clear_color(0.0, 0.0, 0.0, 0.0);
            gl.bind_texture(glow::TEXTURE_2D, None);
            onto(self.soft);
            gl.clear(glow::COLOR_BUFFER_BIT);
            onto(self.cast);
            gl.clear(glow::COLOR_BUFFER_BIT);
            gl.viewport(0, 0, sw, sh);
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);
            gl.enable(glow::BLEND);
            gl.blend_equation(glow::MAX);
            gl.blend_func(glow::ONE, glow::ONE);
            gl.use_program(Some(self.body.id));
            let at = |n: &str| self.body.at(n);
            let k = shot.scale / 4.0;
            gl.uniform_1_i32(at("u_numbers"), 0);
            gl.uniform_1_i32(at("u_depth"), 1);
            gl.uniform_1_i32(at("u_pass"), 2);
            gl.uniform_1_i32(at("u_line"), 0);
            gl.uniform_1_i32(at("u_mask"), 0);
            gl.uniform_1_i32(at("u_lit"), 0);
            gl.uniform_1_i32(at("u_shadows"), 0);
            gl.uniform_2_f32(at("u_size"), sw as f32, sh as f32);
            gl.uniform_2_f32(at("u_foot"), shot.foot[0] / 4.0, shot.foot[1] / 4.0);
            gl.uniform_1_f32(at("u_k"), k);
            gl.uniform_3_f32(at("u_grow"), 1.0, 1.0, 1.0);
            gl.uniform_3_f32(at("u_place"), 0.0, 0.0, 0.0);
            // Seen from this low, the ground is squeezed to about a third.
            gl.uniform_3_f32(at("u_lay"), lay[0], lay[1], 0.52);
            self.flatten(gl, &shot.layers)?;
            gl.blend_equation(glow::FUNC_ADD);
            gl.disable(glow::BLEND);
            gl.bind_vertex_array(Some(self.nothing));
            gl.use_program(Some(self.blur.id));
            gl.uniform_1_i32(self.blur.at("u_a"), 0);
            let soft = (shot.scale * 0.05).clamp(0.4, 1.5);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.cast));
            onto(self.soft);
            gl.uniform_2_f32(self.blur.at("u_step"), soft, 0.0);
            gl.uniform_1_f32(self.blur.at("u_map"), 1.0);
            gl.uniform_1_f32(self.blur.at("u_dark"), -1.0);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.soft));
            onto(to);
            gl.viewport(0, 0, w, h);
            gl.uniform_2_f32(self.blur.at("u_step"), 0.0, soft);
            gl.uniform_1_f32(self.blur.at("u_map"), 0.25);
            gl.uniform_1_f32(self.blur.at("u_dark"), dark);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
        }
        Ok(())
    }

    unsafe fn hand_over(&self, gl: &glow::Context, numbers: &[[f32; 4]]) {
        let rows = (numbers.len() as i32 + ROW - 1) / ROW;
        let mut all = numbers.to_vec();
        all.resize((rows * ROW) as usize, [0.0; 4]);
        unsafe {
            gl.bind_texture(glow::TEXTURE_2D, Some(self.numbers));
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
            gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA32F as i32, ROW, rows, 0, glow::RGBA, glow::FLOAT, PixelUnpackData::Slice(Some(bytes(&all))));
        }
    }
}

// The shaders count on these.
const _: () = assert!(STEPS == 4 && COAT == 9 && ROW == 256 && size_of::<Corner>() == 80);
