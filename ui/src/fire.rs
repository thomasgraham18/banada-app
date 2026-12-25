//! Drawn fire, by the graphics card: a small grid of heat that rises, sways
//! and cools, fed by whatever burns, cut into flat bands with sharp edges. The
//! same picture carries a soft light round it and a neon outline. Igloo 21's
//! chips burn with it (`full_table/auras.rs` in the app decides when).
//!
//! What burns is a small picture, the mask, one point a cell, rows from the
//! top down: red where something solid is, green how strongly it burns, blue
//! what no flame may cover.
//!
//! Where the card can't do it nothing is drawn (`works`).

use std::sync::{
    atomic::{AtomicBool, AtomicU8, Ordering},
    Arc, Mutex,
};

use eframe::{
    egui::{PaintCallback, Rect, Shape},
    egui_glow,
    glow::{self, HasContext, PixelUnpackData},
};

use crate::gpu::{linear, Program};

/// How it looks just now. Colours are red, green and blue, 0 to 1.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Look {
    /// The bands from the outside in, and the outline.
    pub rim: [f32; 3],
    pub body: [f32; 3],
    pub heart: [f32; 3],
    pub line: [f32; 3],
    /// How much of it licks over what burns, 0 to 1.
    pub lick: f32,
    /// Northern lights instead of the colours, 0 to 1.
    pub lights: f32,
    /// A dark body with thin bright edges, 0 to 1.
    pub black: f32,
    /// The soft light round it.
    pub shine: f32,
    /// The outline, and how far round the light on it is (radians).
    pub edge: f32,
    pub lap: f32,
    pub flash: f32,
    /// All of it, 0 to 1.
    pub fade: f32,
    /// In cells: nothing burns above this row, and the outline's light circles
    /// this point.
    pub top: f32,
    pub middle: [f32; 2],
}

/// What burns.
#[derive(Clone, Debug, Default)]
pub struct Mask {
    /// Cells across and down.
    pub size: [usize; 2],
    pub cells: Vec<[u8; 4]>,
    /// Another number for each new picture.
    pub number: u64,
}

/// One frame of it.
#[derive(Clone, Debug)]
pub struct Frame {
    pub mask: Arc<Mask>,
    /// The time of each step to take before drawing, in seconds: 60 a second.
    pub steps: Vec<f32>,
    pub time: f32,
    /// Cells a step it rises, and what it cools by.
    pub rise: f32,
    pub cool: f32,
    pub feed: bool,
    pub look: Look,
}

static WANTED: AtomicBool = AtomicBool::new(true);

/// The player's choice: chips burn, or not.
pub fn set(wanted: bool) {
    WANTED.store(wanted, Ordering::Relaxed);
}

pub fn wanted() -> bool {
    WANTED.load(Ordering::Relaxed)
}

/// 0: not tried yet, 1: it works, 2: it doesn't.
static STATE: AtomicU8 = AtomicU8::new(0);

/// Can the card do it? Yes until it has failed.
pub fn works() -> bool {
    STATE.load(Ordering::Relaxed) != 2
}

/// Draws `frame` over `rect`.
pub fn shape(rect: Rect, frame: Frame) -> Shape {
    Shape::Callback(PaintCallback {
        rect,
        callback: Arc::new(egui_glow::CallbackFn::new(move |info, painter| {
            static HEARTH: Mutex<Option<Hearth>> = Mutex::new(None);
            if !works() {
                return;
            }
            let gl = painter.gl();
            let v = info.viewport_in_pixels();
            let view = [v.left_px, v.from_bottom_px, v.width_px, v.height_px];
            let mut hearth = HEARTH.lock().unwrap_or_else(|e| e.into_inner());
            // SAFETY: egui paints with this context current, and sets again
            // everything this changes, but for the framebuffer and the second
            // texture unit, which are put back.
            let done = unsafe {
                if hearth.as_ref().is_none_or(|h| h.of != Arc::as_ptr(gl) as usize) {
                    // A window opened anew has a card of its own.
                    Hearth::new(gl).map(|new| *hearth = Some(new))
                } else {
                    Ok(())
                }
                .and_then(|()| hearth.as_mut().map_or(Ok(()), |h| h.draw(gl, view, &frame)))
            };
            STATE.store(if done.is_ok() { 1 } else { 2 }, Ordering::Relaxed);
            if let Err(e) = done {
                eprintln!("Fire on the graphics card: {e}");
            }
        })),
    })
}

const ALL: &str = r"
out vec2 uv;
void main() {
    vec2 p = vec2(gl_VertexID == 1 ? 2.0 : 0.0, gl_VertexID == 2 ? 2.0 : 0.0);
    uv = p;
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
";

const NOISE: &str = r"
in vec2 uv;
out vec4 color;
uniform float u_time;
uniform vec2 u_size;
float hash(vec2 p) { p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), f.x), mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), f.x), f.y);
}
";

/// One step of the heat: up, swaying, cooler, and fed. Rows run down.
const STEP: &str = r"
uniform sampler2D u_heat, u_mask;
uniform float u_rise, u_cool, u_feed;
void main() {
    vec2 p = uv * u_size;
    float t = u_time;
    float sway = (noise(vec2(p.x * 0.10, p.y * 0.055 + t * 3.1)) - 0.5) * 2.6 + (noise(vec2(p.x * 0.24 + 9.0, p.y * 0.16 + t * 6.3)) - 0.5) * 1.7;
    vec2 from = (p + vec2(sway * 0.55, u_rise)) / u_size, e = vec2(0.8, 0.0) / u_size;
    float h = texture(u_heat, from).r * 0.72 + (texture(u_heat, from + e).r + texture(u_heat, from - e).r) * 0.14;
    float bite = 0.35 + 1.5 * pow(noise(vec2(p.x * 0.17, p.y * 0.075 + t * 4.2)), 1.6) + 0.35 * noise(vec2(p.x * 0.42, p.y * 0.2 + t * 8.0));
    vec4 m = texture(u_mask, uv);
    // Near what it may not reach it cools quicker, so it ends in points.
    h = max(0.0, h - u_cool * bite - u_rise * m.a * (0.5 + bite));
    float f = m.g * u_feed, lick = 0.55 + 0.6 * noise(vec2(p.x * 0.2, p.y * 0.2 + t * 3.0));
    color = vec4(max(h, min(1.0, f * lick)), 0.0, 0.0, 1.0);
}
";

const BLUR: &str = r"
in vec2 uv;
out vec4 color;
uniform sampler2D u_heat;
uniform vec2 u_dir;
void main() {
    vec4 c = vec4(0.0);
    float w = 0.0;
    for (int i = -6; i <= 6; i++) {
        float k = exp(-float(i * i) / 14.0);
        c += texture(u_heat, uv + u_dir * float(i)) * k;
        w += k;
    }
    color = c / w;
}
";

/// The heat as flames. The result is premultiplied, with light added.
const LOOK: &str = r"
uniform sampler2D u_heat, u_mask, u_near, u_glow;
uniform vec3 u_rim, u_body, u_heart, u_line;
uniform float u_lick, u_lights, u_black, u_shine, u_edge, u_lap, u_flash, u_fade, u_top;
uniform vec2 u_mid, u_px;
void main() {
    vec2 at = vec2(uv.x, 1.0 - uv.y), p = at * u_size;
    float t = u_time;
    float n = texture(u_near, at).r, soft = max(texture(u_glow, at).r, 0.0);
    // How steep the outline's softness is, in cells: from the picture itself,
    // so that it is the same at every size of the window.
    vec2 c1 = 1.0 / u_size;
    vec2 slope = vec2(texture(u_near, at + vec2(c1.x, 0.0)).r - texture(u_near, at - vec2(c1.x, 0.0)).r, texture(u_near, at + vec2(0.0, c1.y)).r - texture(u_near, at - vec2(0.0, c1.y)).r) * 0.5;
    if (n < 0.002 && soft < 0.002) {
        color = vec4(0.0);
        return;
    }
    vec2 wob = vec2(noise(p * 0.16 + vec2(0.0, t * 7.0)) - 0.5, noise(p * 0.16 + vec2(7.0, t * 7.0)) - 0.5) * 1.6 / u_size;
    float h = texture(u_heat, at + wob).r;
    h += (noise(vec2(p.x * 0.3, p.y * 0.17 + t * 9.0)) - 0.5) * 0.13 * smoothstep(0.02, 0.3, h);
    vec4 m = texture(u_mask, at);
    float w = max(fwidth(h), 0.004);
    vec3 r = u_rim, b = u_body, g = u_rim, ln = u_line;
    if (u_lights > 0.0) {
        float s = 0.5 + 0.5 * sin(p.x * 0.045 + sin(p.y * 0.03 + t * 0.7) * 1.4 - t * 0.8), u = 0.5 + 0.5 * sin(p.x * 0.03 - p.y * 0.05 + t * 1.1 + 2.0);
        vec3 mint = vec3(0.37, 0.95, 0.76), cyan = vec3(0.36, 0.82, 1.0), violet = vec3(0.62, 0.42, 1.0);
        vec3 sky = mix(mix(mint, cyan, smoothstep(0.1, 0.6, s)), violet, smoothstep(0.45, 0.95, u));
        r = mix(r, sky * 0.85, u_lights);
        b = mix(b, mix(sky, vec3(1.0), 0.38), u_lights);
        g = mix(g, sky, u_lights);
        ln = mix(ln, sky, u_lights);
    }
    float k2 = mix(0.30, 0.185, u_black), k3 = mix(0.70, 0.74, u_black);
    float a1 = smoothstep(0.10 - w, 0.10 + w, h), a2 = smoothstep(k2 - w, k2 + w, h), a3 = smoothstep(k3 - w, k3 + w, h);
    vec3 col = mix(mix(r, b, a2), u_heart, a3);
    // Over what burns there are only a few sharp tongues, so its colour reads.
    float tongue = noise(vec2(p.x * 0.23 + 3.0, p.y * 0.085 + t * 5.2)) * 0.62 + noise(vec2(p.x * 0.5, p.y * 0.19 + t * 8.0)) * 0.38;
    float lw = fwidth(tongue) + 0.01, hot = smoothstep(0.5, 1.0, h);
    float t1 = smoothstep(0.63 - lw, 0.63 + lw, tongue), t2 = smoothstep(0.71 - lw, 0.71 + lw, tongue);
    col = mix(col, mix(r, b, t2), m.r);
    float over = mix(1.0, (0.06 + 0.62 * t1 * u_lick) * hot, m.r), clear = (1.0 - m.b) * u_fade * smoothstep(u_top, u_top + 26.0, p.y);
    float a = a1 * over * mix(0.86, 0.95, a2) * clear;
    vec3 c = col * a + r * (1.0 - smoothstep(0.35, 0.95, n)) * m.r * 0.55 * hot * clear;
    // The soft light round it, added.
    c += g * pow(soft, 0.8) * u_shine * (1.0 - a * 0.8) * mix(1.0, 0.35, m.r) * clear;
    // The outline, with a light circling as on the keys.
    float d = (n - 0.30) / max(length(slope), 0.0008);
    float soften = max(u_px.x, 0.275);
    float ring = 1.0 - smoothstep(0.82 - soften, 0.82 + soften, abs(d)), out0 = smoothstep(0.0, 0.3, n) * (1.0 - m.r);
    float angle = atan(p.y - u_mid.y, (p.x - u_mid.x) * 1.8), go = pow(0.5 + 0.5 * cos(angle - u_lap), 7.0);
    float e = u_edge * u_fade * (1.0 - m.b * 0.8);
    c += mix(ln, vec3(1.0), 0.12 + 0.6 * go) * ring * e * (0.55 + 0.75 * go) * (1.0 - m.r) + ln * out0 * e * (0.20 + 0.55 * go);
    c += mix(ln, vec3(1.0), 0.55) * u_flash * (m.r * 0.55 + out0 * 0.9) * u_fade * (1.0 - m.b);
    color = vec4(c, clamp(a + ring * e * 0.5 * (1.0 - m.r), 0.0, 1.0));
}
";

const NAMES: &[&str] = &[
    "u_time", "u_size", "u_heat", "u_mask", "u_near", "u_glow", "u_rise", "u_cool", "u_feed", "u_dir", "u_rim", "u_body", "u_heart", "u_line", "u_lick", "u_lights", "u_black", "u_shine", "u_edge",
    "u_lap", "u_flash", "u_fade", "u_top", "u_mid", "u_px",
];

/// What is kept on the graphics card.
struct Hearth {
    /// The context it belongs to.
    of: usize,
    step: Program,
    blur: Program,
    look: Program,
    nothing: glow::VertexArray,
    frame: glow::Framebuffer,
    /// The heat now and before, the mask, the mask softened, the heat softened.
    heat: [glow::Texture; 2],
    mask: glow::Texture,
    near: [glow::Texture; 2],
    glow: [glow::Texture; 2],
    size: [i32; 2],
    number: u64,
    /// The card takes finer numbers than 0 to 255.
    fine: bool,
}

impl Hearth {
    unsafe fn new(gl: &Arc<glow::Context>) -> Result<Hearth, String> {
        unsafe {
            Ok(Hearth {
                of: Arc::as_ptr(gl) as usize,
                step: Program::named(gl, ALL, &format!("{NOISE}{STEP}"), NAMES)?,
                blur: Program::named(gl, ALL, BLUR, NAMES)?,
                look: Program::named(gl, ALL, &format!("{NOISE}{LOOK}"), NAMES)?,
                nothing: gl.create_vertex_array()?,
                frame: gl.create_framebuffer()?,
                heat: [linear(gl)?, linear(gl)?],
                mask: linear(gl)?,
                near: [linear(gl)?, linear(gl)?],
                glow: [linear(gl)?, linear(gl)?],
                size: [0; 2],
                number: 0,
                fine: true,
            })
        }
    }

    /// A third of the grid: enough for the soft light.
    fn small(&self) -> [i32; 2] {
        self.size.map(|v| (v + 2) / 3)
    }

    unsafe fn onto(&self, gl: &glow::Context, t: glow::Texture, [w, h]: [i32; 2]) {
        unsafe {
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(t), 0);
            gl.viewport(0, 0, w, h);
        }
    }

    /// Room for a grid of this size, cold.
    unsafe fn fit(&mut self, gl: &glow::Context, size: [i32; 2]) -> Result<(), String> {
        unsafe {
            if self.size == size {
                return Ok(());
            }
            (self.size, self.number) = (size, 0);
            loop {
                let small = self.small();
                let (within, kind) = if self.fine { (glow::RGBA16F, glow::FLOAT) } else { (glow::RGBA8, glow::UNSIGNED_BYTE) };
                let all = self.heat.iter().chain(&self.near).map(|t| (*t, size)).chain(self.glow.iter().map(|t| (*t, small)));
                let mut fits = true;
                for (t, [w, h]) in all {
                    gl.bind_texture(glow::TEXTURE_2D, Some(t));
                    gl.tex_image_2d(glow::TEXTURE_2D, 0, within as i32, w, h, 0, glow::RGBA, kind, PixelUnpackData::Slice(None));
                    self.onto(gl, t, [w, h]);
                    fits &= gl.check_framebuffer_status(glow::FRAMEBUFFER) == glow::FRAMEBUFFER_COMPLETE;
                    gl.clear_color(0.0, 0.0, 0.0, 0.0);
                    gl.clear(glow::COLOR_BUFFER_BIT);
                }
                match (fits, self.fine) {
                    (true, _) => return Ok(()),
                    (false, true) => self.fine = false,
                    (false, false) => return Err("no pictures to draw into".into()),
                }
            }
        }
    }

    unsafe fn draw(&mut self, gl: &glow::Context, view: [i32; 4], f: &Frame) -> Result<(), String> {
        unsafe {
            let before = gl.get_parameter_framebuffer(glow::FRAMEBUFFER_BINDING);
            gl.bind_vertex_array(Some(self.nothing));
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.frame));
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::BLEND);
            gl.active_texture(glow::TEXTURE0);
            let size = f.mask.size.map(|v| v as i32);
            let fits = self.fit(gl, size);
            if fits.is_ok() {
                self.burn(gl, f);
            }
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, None, 0);
            gl.bind_framebuffer(glow::FRAMEBUFFER, before);
            gl.enable(glow::SCISSOR_TEST);
            gl.enable(glow::BLEND);
            if fits.is_ok() {
                self.show(gl, view, f);
            }
            for unit in [glow::TEXTURE3, glow::TEXTURE2, glow::TEXTURE1] {
                gl.active_texture(unit);
                gl.bind_texture(glow::TEXTURE_2D, None);
            }
            gl.active_texture(glow::TEXTURE0);
            gl.bind_vertex_array(None);
            fits?;
            match gl.get_error() {
                glow::NO_ERROR => Ok(()),
                error => Err(format!("error {error:#x}")),
            }
        }
    }

    unsafe fn see(&self, gl: &glow::Context, p: &Program, seen: &[(&'static str, glow::Texture)]) {
        unsafe {
            gl.use_program(Some(p.id));
            for (i, (name, t)) in seen.iter().enumerate() {
                gl.active_texture(glow::TEXTURE0 + i as u32);
                gl.bind_texture(glow::TEXTURE_2D, Some(*t));
                gl.uniform_1_i32(p.at(name), i as i32);
            }
            gl.active_texture(glow::TEXTURE0);
        }
    }

    unsafe fn soften(&self, gl: &glow::Context, from: glow::Texture, through: [glow::Texture; 2], size: [i32; 2], far: f32) {
        unsafe {
            for (i, seen) in [from, through[0]].into_iter().enumerate() {
                self.see(gl, &self.blur, &[("u_heat", seen)]);
                self.onto(gl, through[i], size);
                let [w, h] = size.map(|v| far / v as f32);
                gl.uniform_2_f32(self.blur.at("u_dir"), if i == 0 { w } else { 0.0 }, if i == 0 { 0.0 } else { h });
                gl.draw_arrays(glow::TRIANGLES, 0, 3);
            }
        }
    }

    /// The new mask, the steps and the soft light, none of it seen yet.
    unsafe fn burn(&mut self, gl: &glow::Context, f: &Frame) {
        unsafe {
            let [w, h] = self.size;
            if self.number != f.mask.number {
                self.number = f.mask.number;
                gl.bind_texture(glow::TEXTURE_2D, Some(self.mask));
                gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
                gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, w, h, 0, glow::RGBA, glow::UNSIGNED_BYTE, PixelUnpackData::Slice(Some(f.mask.cells.as_flattened())));
                self.soften(gl, self.mask, self.near, self.size, 0.62);
            }
            for &time in &f.steps {
                let p = &self.step;
                self.see(gl, p, &[("u_heat", self.heat[0]), ("u_mask", self.mask)]);
                self.onto(gl, self.heat[1], self.size);
                gl.uniform_1_f32(p.at("u_time"), time);
                gl.uniform_2_f32(p.at("u_size"), w as f32, h as f32);
                gl.uniform_1_f32(p.at("u_rise"), f.rise);
                gl.uniform_1_f32(p.at("u_cool"), f.cool);
                gl.uniform_1_f32(p.at("u_feed"), f32::from(u8::from(f.feed)));
                gl.draw_arrays(glow::TRIANGLES, 0, 3);
                self.heat.swap(0, 1);
            }
            self.soften(gl, self.heat[0], self.glow, self.small(), 1.0);
        }
    }

    unsafe fn show(&self, gl: &glow::Context, [x, y, w, h]: [i32; 4], f: &Frame) {
        unsafe {
            let (p, l) = (&self.look, &f.look);
            gl.viewport(x, y, w, h);
            gl.blend_equation(glow::FUNC_ADD);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            self.see(gl, p, &[("u_heat", self.heat[0]), ("u_mask", self.mask), ("u_near", self.near[1]), ("u_glow", self.glow[1])]);
            let size = self.size.map(|v| v as f32);
            gl.uniform_2_f32(p.at("u_size"), size[0], size[1]);
            gl.uniform_2_f32(p.at("u_px"), size[0] / w.max(1) as f32, size[1] / h.max(1) as f32);
            gl.uniform_2_f32(p.at("u_mid"), l.middle[0], l.middle[1]);
            for (name, [r, g, b]) in [("u_rim", l.rim), ("u_body", l.body), ("u_heart", l.heart), ("u_line", l.line)] {
                gl.uniform_3_f32(p.at(name), r, g, b);
            }
            for (name, v) in [
                ("u_time", f.time),
                ("u_lick", l.lick),
                ("u_lights", l.lights),
                ("u_black", l.black),
                ("u_shine", l.shine),
                ("u_edge", l.edge),
                ("u_lap", l.lap),
                ("u_flash", l.flash),
                ("u_fade", l.fade),
                ("u_top", l.top),
            ] {
                gl.uniform_1_f32(p.at(name), v);
            }
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
        }
    }
}
