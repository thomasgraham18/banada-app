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
    model::{Corner, Model, Rgb, BORDER, COAT, LIGHT, STEPS, THINNEST},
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
            if let Some(Err(e)) = card.as_mut().map(|c| unsafe { c.draw(gl, texture, &shot) }) {
                ctx_failed(e);
            }
        })),
    })
}

/// Numbers in a row of the texture they are handed over in.
const ROW: i32 = 256;

const BODY: &str = r"
in vec3 a_at; in vec3 a_facing; in vec4 a_joints; in vec4 a_weights; in vec3 a_kind; in vec4 a_own;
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
out float v_light;
out vec3 v_facing;
out vec3 v_at;
out vec4 v_own;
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
    v_coat = int(a_kind.x + 0.5);
    float line = a_kind.y;
    if (number(u_slots * 3 + v_coat * 9).a < 0.0 || (u_line == 1 && line <= 0.0) || (u_mask == 1 && a_kind.z < 0.5)) {
        gl_Position = vec4(2.0, 2.0, 2.0, 1.0);
        return;
    }
    float fat = u_line == 1 ? max(line * u_fat.x, u_fat.y * min(line / 0.25, 1.0)) : 0.0;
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
out vec4 color;

//FILL
void main() {
    if (u_mask == 1) { color = vec4(1.0); return; }
    int first = u_slots * 3 + v_coat * 9;
    if (u_line == 1) { color = vec4(row(first + 8).rgb, 1.0); return; }
    if (row(first + 7).a > 0.5) { color = vec4(fill(first), 1.0); return; }
    vec3 c = texelFetch(u_numbers, ivec2(first % 256, first / 256), 0).rgb;
    for (int i = first + 1; i < first + 4; i++) {
        vec4 step = texelFetch(u_numbers, ivec2(i % 256, i / 256), 0);
        if (v_light >= step.a) { c = step.rgb; }
    }
    color = vec4(c * v_own.rgb, 1.0);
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
out vec4 color;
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
    color = own + vec4(border, 1.0) * under * (1.0 - own.a);
}
";

struct Program {
    id: glow::Program,
    spots: HashMap<&'static str, glow::UniformLocation>,
}

const NAMES: &[&str] = &[
    "u_numbers", "u_slots", "u_size", "u_foot", "u_k", "u_deep", "u_fat", "u_line", "u_mask", "u_from", "u_sharp", "u_a", "u_b", "u_fine", "u_reach", "u_px", "u_wide", "u_border", "u_tint", "u_high", "u_edge",
];

impl Program {
    unsafe fn new(gl: &glow::Context, vertex: &str, fragment: &str) -> Result<Program, String> {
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
            for (i, name) in ["a_at", "a_facing", "a_joints", "a_weights", "a_kind", "a_own"].iter().enumerate() {
                gl.bind_attrib_location(id, i as u32, name);
            }
            gl.link_program(id);
            if !gl.get_program_link_status(id) {
                return Err(gl.get_program_info_log(id));
            }
            let spots = NAMES.iter().filter_map(|n| Some((*n, gl.get_uniform_location(id, n)?))).collect();
            Ok(Program { id, spots })
        }
    }

    fn at(&self, name: &str) -> Option<&glow::UniformLocation> {
        self.spots.get(name)
    }
}

struct Shaped {
    list: glow::VertexArray,
    count: i32,
}

/// What is kept on the graphics card.
struct Card {
    /// The context it belongs to.
    of: usize,
    body: Program,
    cover: Program,
    along: Program,
    near: Program,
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
                body: Program::new(gl, BODY, &FLAT.replace("//FILL", drawn::FILL))?,
                cover: Program::new(gl, ALL, COVER)?,
                along: Program::new(gl, ALL, ALONG)?,
                near: Program::new(gl, ALL, NEAR)?,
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
                models: HashMap::new(),
                drawn: HashMap::new(),
            };
            Ok(card)
        }
    }

    unsafe fn shaped(&mut self, gl: &glow::Context, model: &Arc<Model>) -> Result<(glow::VertexArray, i32), String> {
        // Models are kept as long as the program runs, so where one is names it.
        let key = Arc::as_ptr(model) as usize;
        if let Some(s) = self.models.get(&key) {
            return Ok((s.list, s.count));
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
            let count = baked.faces.len() as i32;
            self.models.insert(key, Shaped { list, count });
            Ok((list, count))
        }
    }

    unsafe fn draw(&mut self, gl: &glow::Context, to: glow::Texture, shot: &Shot) -> Result<(), String> {
        let mut hash = DefaultHasher::new();
        (shot.px, shot.scale.to_bits(), shot.foot.map(f32::to_bits), shot.border, shot.tint.0, shot.tint.1.to_bits(), shot.fine).hash(&mut hash);
        shot.edge.map(|e| (e.low, e.high, e.strength.to_bits())).hash(&mut hash);
        for (model, numbers) in &shot.layers {
            (Arc::as_ptr(model) as usize).hash(&mut hash);
            bytes(numbers).hash(&mut hash);
        }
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
            let mut layers = Vec::new();
            for (model, numbers) in &shot.layers {
                let (list, count) = self.shaped(gl, model)?;
                layers.push((list, count, model.baked().slots.len() as i32, numbers));
            }
            let at = |n: &str| self.body.at(n);
            for mask in [0, 1] {
                if mask == 1 {
                    onto(self.mask);
                    gl.disable(glow::DEPTH_TEST);
                    gl.clear(glow::COLOR_BUFFER_BIT);
                }
                gl.uniform_1_i32(at("u_mask"), mask);
                for (list, count, slots, numbers) in &layers {
                    if mask == 0 || layers.len() > 1 {
                        self.hand_over(gl, numbers);
                    }
                    gl.uniform_1_i32(at("u_slots"), *slots);
                    gl.bind_vertex_array(Some(*list));
                    for (line, hidden) in [(0, glow::BACK), (1, glow::FRONT)] {
                        gl.cull_face(hidden);
                        gl.uniform_1_i32(at("u_line"), line);
                        gl.draw_elements(glow::TRIANGLES, *count, glow::UNSIGNED_INT, 0);
                    }
                }
            }
            gl.front_face(glow::CCW);
            gl.cull_face(glow::BACK);
            gl.disable(glow::CULL_FACE);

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

            // The picture belongs to egui again.
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, None, 0);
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
const _: () = assert!(STEPS == 4 && COAT == 9 && ROW == 256 && size_of::<Corner>() == 72);
