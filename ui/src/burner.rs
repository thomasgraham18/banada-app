//! Plinko's fires, by the graphics card: the slots burn as they pay, and the
//! player's chips burn round and up. A straight port of the two programs of the
//! approved web page: first their own neon, then gold, violet, and black with
//! a red edge. Only a look: heat never touches what a slot pays.
//!
//! Units are the board's own, from the picture's lower left corner. Where the
//! card can't do it nothing is drawn (`works`).

use std::sync::{
    atomic::{AtomicU8, Ordering},
    Arc, Mutex,
};

use eframe::{
    egui::{PaintCallback, Rect, Shape},
    egui_glow,
    glow::{self, HasContext},
};

use crate::gpu::Program;

/// Units round the slots that the fire has room in: up, down and to the sides.
pub const UP: f32 = 215.0;
pub const DOWN: f32 = 54.0;
pub const SIDE: f32 = 90.0;

/// One frame of either fire.
#[derive(Clone, Copy, Debug)]
pub struct Frame<const N: usize> {
    pub time: f32,
    /// Pixels to a unit.
    pub px: f32,
    /// Red, green, blue and heat of each.
    pub slot: [[f32; 4]; N],
    /// Where each stands, in units from the lower left (the chips only).
    pub at: [[f32; 2]; N],
}

/// The slots: thirteen of them, 80 units apart.
pub type Slots = Frame<13>;
/// The five chips.
pub type Chips = Frame<5>;

/// 0: not tried yet, 1: it works, 2: it doesn't.
static STATE: AtomicU8 = AtomicU8::new(0);

pub fn works() -> bool {
    STATE.load(Ordering::Relaxed) != 2
}

const VERTEX: &str = r"
void main() {
    vec2 p = vec2(gl_VertexID == 1 ? 2.0 : 0.0, gl_VertexID == 2 ? 2.0 : 0.0);
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
";

const NOISE: &str = r"
out vec4 color;
uniform vec2 size, origin;
uniform float t, px;
float hash(vec2 p) { p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
float noise(vec2 p) { vec2 i = floor(p), f = fract(p); f = f * f * (3. - 2. * f); return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + 1.), f.x), f.y); }
";

/// How hot decides the colours. `f` is how deep in the flame, `e` how soft its
/// edge.
const BANDS: &str = r"
    vec3 gold = vec3(1., .62, .16), violet = vec3(.62, .36, 1.), rim = own * .8, body = own, heart = mix(own, vec3(1), .65);
    float a = smoothstep(.85, 1.35, heat), b = smoothstep(1.7, 2.1, heat), c = smoothstep(2.5, 2.8, heat);
    rim = mix(rim, vec3(1., .3, .12), a); body = mix(body, gold, a); heart = mix(heart, vec3(1., .93, .62), a);
    rim = mix(rim, vec3(.36, .16, .85), b); body = mix(body, violet, b); heart = mix(heart, vec3(.93, .85, 1.), b);
    rim = mix(rim, vec3(1., .16, .2), c); body = mix(body, vec3(.07, .02, .08), c); heart = mix(heart, vec3(.02, .0, .03), c);
    float o = smoothstep(.0, e, f - .12); vec3 col = mix(rim, body, smoothstep(.0, e, f - mix(.36, .24, c))); col = mix(col, heart, smoothstep(.0, e, f - .72));
    vec2 q0 = (gl_FragCoord.xy - origin) / px; vec2 far = min(q0, size - q0); float s = min(.75, glow) * (1. - o) * smoothstep(0., 34., min(far.x, far.y)); vec3 light = lit / max(glow, .001);
    color = vec4(col * o + light * s, o * .96 + s * .35);
";

const SLOTS: &str = r"
uniform vec4 slot[13];
void main() {
    vec2 p = (gl_FragCoord.xy - origin) / px - vec2(90., 54.); float heat = 0., all = 0., glow = 0.; vec3 own = vec3(0), lit = vec3(0);
    float sway = (noise(vec2(p.x * .018, p.y * .016 - t * 1.5)) - .5) * 44. * smoothstep(-10., 90., p.y);
    for (int k = 0; k < 13; k++) { float d = abs(p.x + sway - (float(k) * 80. + 36.)), w = smoothstep(62., 22., d), h = slot[k].a; heat = max(heat, h * w); own += slot[k].rgb * (w + .001) * (h + .01); all += (w + .001) * (h + .01); float q = length(vec2(max(0., abs(p.x - (float(k) * 80. + 36.)) - 30.), max(0., abs(p.y + 22.) - 16.))); float g = h * exp(-q / (13. + 5. * h)) * .24; glow += g; vec3 c = mix(mix(slot[k].rgb, vec3(1., .62, .16), smoothstep(.85, 1.35, h)), mix(vec3(.62, .36, 1.), vec3(1., .16, .25), smoothstep(2.5, 2.8, h)), smoothstep(1.7, 2.1, h)); lit += c * g; }
    own /= max(all, .001);
    float tall = 18. + 52. * pow(heat, .8), y = max(0., p.y + 8.) / tall;
    float n = noise(vec2(p.x * .05, p.y * .026 - t * 2.3)) * .62 + noise(vec2(p.x * .11 + 7., p.y * .055 - t * 4.1)) * .38;
    float f = (n * 1.55 + .28 - y) * smoothstep(.1, .45, heat) - 2. * smoothstep(-2., -26., p.y), e = 1.6 / tall;
";

const CHIPS: &str = r"
uniform vec4 slot[5];
uniform vec2 at[5];
void main() {
    vec2 p = (gl_FragCoord.xy - origin) / px; float heat = 0., all = 0., glow = 0., f = -9., tall = 30.; vec3 own = vec3(0), lit = vec3(0); float n = noise(vec2(p.x * .06, p.y * .032 - t * 2.4)) * .62 + noise(vec2(p.x * .13 + 7., p.y * .065 - t * 4.3)) * .38;
    for (int k = 0; k < 5; k++) { float h = slot[k].a; vec2 d = p - at[k]; d.x += (noise(vec2(p.x * .02 + float(k) * 5., p.y * .02 - t * 1.6)) - .5) * 26. * smoothstep(10., 80., d.y); float up = smoothstep(-20., 40., d.y), r = length(vec2(d.x * mix(1., 1. + max(0., d.y - 20.) * .006, up), d.y)) - 40., reach = 5. + 11. * min(h, 1.6) + up * (8. + 20. * pow(h, .8)), g = (n * 1.45 + .22 - max(0., r) / reach) * smoothstep(.1, .5, h);
      if (g > f) { f = g; heat = h; tall = reach; } float w = exp(-max(0., r) * .08); own += slot[k].rgb * w; all += w; float s = h * exp(-max(0., r) / (15. + 6. * h)) * .3; glow += s; lit += mix(mix(slot[k].rgb, vec3(1., .62, .16), smoothstep(.85, 1.35, h)), mix(vec3(.62, .36, 1.), vec3(1., .16, .25), smoothstep(2.5, 2.8, h)), smoothstep(1.7, 2.1, h)) * s; }
    own /= max(all, .0001); float e = 1.6 / tall;
";

const NAMES: &[&str] = &["t", "px", "size", "origin", "slot", "at"];

/// The two programs, kept on the card.
struct Hearth {
    /// The context they belong to.
    of: usize,
    slots: Program,
    chips: Program,
    nothing: glow::VertexArray,
}

impl Hearth {
    unsafe fn new(gl: &Arc<glow::Context>) -> Result<Hearth, String> {
        unsafe {
            Ok(Hearth {
                of: Arc::as_ptr(gl) as usize,
                slots: Program::named(gl, VERTEX, &format!("{NOISE}{SLOTS}{BANDS}}}"), NAMES)?,
                chips: Program::named(gl, VERTEX, &format!("{NOISE}{CHIPS}{BANDS}}}"), NAMES)?,
                nothing: gl.create_vertex_array()?,
            })
        }
    }
}

/// The slots' fire over `rect`.
pub fn slots(rect: Rect, frame: Slots) -> Shape {
    shape(rect, frame, false)
}

/// The chips' fire over `rect`.
pub fn chips(rect: Rect, frame: Chips) -> Shape {
    shape(rect, frame, true)
}

fn shape<const N: usize>(rect: Rect, f: Frame<N>, chips: bool) -> Shape {
    Shape::Callback(PaintCallback {
        rect,
        callback: Arc::new(egui_glow::CallbackFn::new(move |info, painter| {
            static HEARTH: Mutex<Option<Hearth>> = Mutex::new(None);
            if !works() {
                return;
            }
            let gl = painter.gl();
            // Its own corner, also past the window's edge: egui's viewport ends
            // there, which would shift the flames.
            let k = info.pixels_per_point;
            let origin = [(info.viewport.left() * k).round(), info.screen_size_px[1] as f32 - (info.viewport.bottom() * k).round()];
            let size = info.viewport.size() * k / f.px;
            let mut hearth = HEARTH.lock().unwrap_or_else(|e| e.into_inner());
            if hearth.as_ref().is_none_or(|h| h.of != Arc::as_ptr(gl) as usize) {
                // SAFETY: egui paints with this context current.
                match unsafe { Hearth::new(gl) } {
                    Ok(new) => *hearth = Some(new),
                    Err(e) => {
                        STATE.store(2, Ordering::Relaxed);
                        eprintln!("Plinko's fire: {e}");
                        return;
                    }
                }
            }
            let Some(h) = hearth.as_ref() else { return };
            let p = if chips { &h.chips } else { &h.slots };
            // SAFETY: as above; egui sets again everything this changes. The
            // viewport is egui's for this rect, and so is the scissor.
            unsafe {
                gl.use_program(Some(p.id));
                gl.bind_vertex_array(Some(h.nothing));
                gl.blend_equation(glow::FUNC_ADD);
                gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
                gl.uniform_1_f32(p.at("t"), f.time);
                gl.uniform_1_f32(p.at("px"), f.px);
                gl.uniform_2_f32(p.at("size"), size.x, size.y);
                gl.uniform_2_f32(p.at("origin"), origin[0], origin[1]);
                gl.uniform_4_f32_slice(p.at("slot"), f.slot.as_flattened());
                if chips {
                    gl.uniform_2_f32_slice(p.at("at"), f.at.as_flattened());
                }
                gl.draw_arrays(glow::TRIANGLES, 0, 3);
                gl.bind_vertex_array(None);
            }
            STATE.store(1, Ordering::Relaxed);
        })),
    })
}
