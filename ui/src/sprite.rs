//! Small drawings from SVG: turned into pixels once per size, kept as a
//! texture, then placed (moved, turned, mirrored, faded) for free. This is
//! how the buddies and the scenes around them match their boards exactly,
//! glow included: the SVG renderer blurs and fills shapes, which egui can't.

use std::{
    collections::HashMap,
    sync::{Arc, LazyLock},
    time::{Duration, Instant},
};

use eframe::egui::{
    self,
    epaint::{Mesh, Vertex},
    mutex::Mutex,
    pos2, Color32, ColorImage, Context, Id, Painter, Rect, Shape, TextureHandle, TextureOptions, Vec2,
};
use resvg::{tiny_skia, usvg};

use crate::gpu;

/// How a drawing is placed. The default is upright, as drawn, fully visible.
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    /// Mirrored left to right.
    pub flip: bool,
    /// Turned clockwise, in radians, around the middle of its bottom edge.
    pub angle: f32,
    /// For a buddy turned over by `angle`: how far it is laid down on the ground,
    /// its top away from you, in radians. 0: it is as upright as its picture.
    pub lies: f32,
    /// Stretched around the middle of its bottom edge (squash and stretch).
    pub scale: Vec2,
    /// 0 = invisible, 1 = as drawn.
    pub alpha: f32,
    /// For a buddy: what it does, and how many seconds into it. `None`: it
    /// stands (and breathes, where its picture moves at all).
    pub play: Option<(Play, f64)>,
    /// For a buddy: it hangs from the hand that lifts it.
    pub lifted: bool,
    /// For a buddy: how far its feet are off the ground, in points. What its aura draws on the ground stays there.
    pub up: f32,
    /// For a buddy: how many beats into its dance (`dance`); it dances
    /// instead of what `play` says. Only where the graphics card draws it.
    pub dance: Option<f64>,
    /// For a buddy: the emote it does and how many seconds into it (`emote`),
    /// instead of `play` and `dance`, once it is worked out for this buddy
    /// (`buddy3d::emote_ready`).
    pub emote: Option<(crate::emote::Emote, f64)>,
    /// For a buddy: it only breathes, blinks and looks about; none of the
    /// small things it does by itself now and then (`living`).
    pub calm: bool,
    /// For a buddy in a room: it keeps in it with all that swings on it, its
    /// tail too, however it moves.
    pub room: Option<Room>,
    /// For a buddy: it is in the middle of something, with no time to stretch
    /// or look about.
    pub busy: bool,
}

/// The room a buddy has, on the screen.
#[derive(Clone, Copy, Debug)]
pub struct Room {
    pub walls: egui::Rangef,
    /// The buttons in its two lower corners: between which sides it is clear of
    /// them, and how high they begin.
    pub keys: Option<(egui::Rangef, f32)>,
}

/// A buddy's moves, as its model has them.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Play {
    Idle,
    Sleep,
    Wake,
    Walk,
    Wave,
    Happy,
    Shiver,
    /// The one only its species has.
    Special,
}

impl Play {
    pub const ALL: [Play; 8] = [Play::Idle, Play::Sleep, Play::Wake, Play::Walk, Play::Wave, Play::Happy, Play::Shiver, Play::Special];

    /// Its name in the model.
    pub fn clip(self) -> &'static str {
        match self {
            Play::Idle => "idle",
            Play::Sleep => "sleep",
            Play::Wake => "wake",
            Play::Walk => "walk",
            Play::Wave => "wave",
            Play::Happy => "happy",
            Play::Shiver => "shiver",
            Play::Special => "special",
        }
    }
}

impl Default for Pose {
    fn default() -> Self {
        Pose { flip: false, angle: 0.0, lies: 0.0, scale: Vec2::splat(1.0), alpha: 1.0, play: None, lifted: false, up: 0.0, dance: None, emote: None, calm: false, room: None, busy: false }
    }
}

/// What a drawing's SVG can use: how big a point is, and its glow.
pub struct Frame {
    /// SVG units per point on screen, so line widths and glows can be given
    /// in points whatever the size.
    pub unit: f32,
    region: [f32; 4],
}

impl Frame {
    /// `inner` with a glow behind it, like CSS `drop-shadow(0 0 <blur>px <color>)`.
    pub fn glow(&self, blur: f32, color: Color32, inner: &str) -> String {
        // Ink on a light ground doesn't glow.
        if crate::look().glow <= 0.0 {
            return inner.to_owned();
        }
        let [x, y, w, h] = self.region;
        format!(
            r##"<filter id="glow" filterUnits="userSpaceOnUse" x="{x}" y="{y}" width="{w}" height="{h}" color-interpolation-filters="sRGB"><feDropShadow dx="0" dy="0" stdDeviation="{}" flood-color="{}" flood-opacity="{}"/></filter><g filter="url(#glow)">{inner}</g>"##,
            blur * self.unit,
            hex(color),
            crate::look().glow
        )
    }
}

/// The colours drawings are written in, and what each is inked in on a light
/// ground: the drawings are made for night, so there the light strokes turn
/// dark and the dark fills turn pale.
const INKED: [(&str, &str); 13] = [
    ("#fff3e0", "#0b1437"),
    ("#dfe8ff", "#0b1437"),
    ("#e8ecf8", "#1d2a50"),
    ("#dff6ff", "#3d5a80"),
    ("#cfefff", "#5b82a8"),
    ("#8a96c8", "#55607d"),
    ("#7ff0ff", "#007a94"),
    ("#b49cff", "#6a4fd0"),
    ("#5ef2c2", "#10805a"),
    ("#ffb36b", "#a85d00"),
    ("#ff8a7a", "#c23a30"),
    ("#ff6a5c", "#c23a30"),
    ("#0a0c1c", "#e6eef7"),
];

/// A drawing's colours as the running theme wants them: the boards' ground
/// becomes the theme's (so shapes filled with it still hide what is behind
/// them), and on a light ground every colour is inked.
pub fn themed(body: &str) -> String {
    let look = crate::look();
    let mut body = body.to_owned();
    if look.light {
        for (night, day) in INKED {
            body = body.replace(night, day);
        }
    }
    body.replace("#070b1f", &hex(look.ground))
}

/// `#rrggbb` for SVG.
pub fn hex(c: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}

/// Text in a drawing is set in the app's own fonts and nothing else, so a
/// picture comes out the same on every PC.
static FONTS: LazyLock<usvg::FontdbResolver> = LazyLock::new(|| {
    usvg::FontdbResolver::new(|| {
        let mut fonts = usvg::fontdb::Database::new();
        for face in crate::fonts::SANS.into_iter().chain(crate::fonts::MONO).chain([crate::fonts::YELLOWTAIL]) {
            fonts.load_font_data(face.to_vec());
        }
        fonts
    })
});

fn parse(svg: &str) -> Option<usvg::Tree> {
    let options = usvg::Options { font_family: "DM Sans".to_owned(), ..usvg::Options::default() };
    let resolvers = usvg::Resolvers { font: &*FONTS, ..usvg::Resolvers::default() };
    usvg::Tree::from_str(svg, &options, &resolvers).ok()
}

/// How wide `words` (not escaped yet) come out in SVG units, in one of the
/// app's families ("DM Sans", "DM Mono", "Yellowtail").
pub fn text_width(words: &str, family: &str, weight: u16, size: f32) -> f32 {
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="4000" height="400"><text x="0" y="200" font-family="{family}" font-weight="{weight}" font-size="{size}">{}</text></svg>"#,
        escape(words)
    );
    parse(&svg).and_then(|tree| tree.root().bounding_box()).map_or(0.0, |b| b.width())
}

/// The box round what an SVG draws: left, top, right, bottom.
pub(crate) fn ink_box(svg: &str) -> Option<[f32; 4]> {
    let tree = parse(svg)?;
    let b = tree.root().bounding_box()?;
    Some([b.left(), b.top(), b.right(), b.bottom()])
}

/// Text made safe for inside an SVG. Characters XML can't hold are dropped.
pub fn escape(words: &str) -> String {
    let mut out = String::with_capacity(words.len());
    for c in words.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if c.is_control() || matches!(c, '\u{fffe}' | '\u{ffff}') => {}
            c => out.push(c),
        }
    }
    out
}

/// Draw an SVG to `size` pixels: premultiplied RGBA, row by row.
pub fn render(view: [f32; 4], body: &str, size: [u32; 2]) -> Option<Vec<u8>> {
    let [x, y, w, h] = view;
    let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="{x} {y} {w} {h}">{body}</svg>"#);
    let tree = parse(&svg)?;
    let mut pixels = tiny_skia::Pixmap::new(size[0], size[1])?;
    let scale = tiny_skia::Transform::from_scale(size[0] as f32 / w, size[1] as f32 / h);
    resvg::render(&tree, scale, &mut pixels.as_mut());
    Some(pixels.take())
}

/// A drawing's key and its size in pixels.
type Key = (String, [u32; 2]);
type Cache = Arc<Mutex<HashMap<Key, Option<TextureHandle>>>>;

/// Bytes of pictures kept: enough for every drawing on a screen many times
/// over, a moving buddy's every pose included; a window dragged through many
/// sizes starts again rather than keeping them all.
const KEEP: usize = 128 << 20;

fn texture(ctx: &Context, key: &str, size: [u32; 2], make: impl FnOnce() -> Option<Vec<u8>>) -> Option<TextureHandle> {
    let cache: Cache = ctx.data_mut(|d| d.get_temp_mut_or_default::<Cache>(Id::unique("banada-sprites")).clone());
    let full_key = (key.to_owned(), size);
    if let Some(found) = cache.lock().get(&full_key) {
        return found.clone();
    }
    // A picture of the wrong size isn't shown; egui would close the app.
    let texture = make().filter(|rgba| rgba.len() == size[0] as usize * size[1] as usize * 4).map(|rgba| {
        let image = ColorImage::from_rgba_premultiplied([size[0] as usize, size[1] as usize], &rgba);
        ctx.load_texture(key, image, TextureOptions::LINEAR)
    });
    let mut cache = cache.lock();
    let held: usize = cache.keys().map(|(_, [w, h])| *w as usize * *h as usize * 4).sum();
    if held >= KEEP {
        cache.clear();
    }
    cache.insert(full_key, texture.clone());
    texture
}

/// Paint a drawing so its `view` (x, y, width, height in SVG units) fills
/// `rect`. `pad` is the room around it for its glow, in points. `key` must
/// name everything `body` depends on: `body` only runs the first time.
pub fn paint(painter: &Painter, key: &str, view: [f32; 4], pad: f32, rect: Rect, pose: Pose, body: impl FnOnce(&Frame) -> String) {
    // The theme's colours are part of the picture (see `themed`), so its
    // ground is part of the key: the theme can change while the app runs.
    let key = format!("{key}{}", hex(crate::look().ground));
    paint_fixed(painter, &key, view, pad, rect, pose, |f| themed(&body(f)));
}

/// `paint` for a drawing whose colours are its own and stay as written in
/// every theme (chess pieces: a side must not change with the look).
pub fn paint_fixed(painter: &Painter, key: &str, view: [f32; 4], pad: f32, rect: Rect, pose: Pose, body: impl FnOnce(&Frame) -> String) {
    paint_pixels(painter, key, pad, rect, pose, |size| {
        let unit = view[2] / rect.width();
        let p = pad * unit;
        let region = [view[0] - p, view[1] - p, view[2] + 2.0 * p, view[3] + 2.0 * p];
        let body = body(&Frame { unit, region });
        render(region, &body, size)
    });
}

fn blank_id() -> Id {
    Id::unique("banada-no-pictures")
}

/// Tests of how pages are laid out: from now on `ctx` draws no pictures (no
/// buddies, no stickers), which is where their time goes.
pub fn draw_no_pictures(ctx: &Context) {
    ctx.data_mut(|d| d.insert_temp(blank_id(), true));
}

pub(crate) fn blank(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(blank_id())).unwrap_or(false)
}

/// A picture's texture alone, in the chosen finish, for a shape of the
/// caller's own. `None` while pictures are off.
pub(crate) fn pixels_texture(ctx: &Context, key: &str, size: [u32; 2], make: impl FnOnce([u32; 2]) -> Option<Vec<u8>>) -> Option<TextureHandle> {
    if blank(ctx) {
        return None;
    }
    let coat = crate::finish::current(ctx);
    let key = match coat {
        Some(coat) => format!("{key}~{}", coat.n),
        None => key.to_owned(),
    };
    texture(ctx, &key, size, || {
        let mut rgba = make(size)?;
        if let Some(coat) = coat {
            crate::finish::recolor_pixels(&mut rgba, size[0], coat.n);
        }
        Some(rgba)
    })
}

/// The same for a picture that isn't SVG: `make` gets the size in pixels of
/// `rect` with `pad` around it, and gives premultiplied RGBA.
pub(crate) fn paint_pixels(painter: &Painter, key: &str, pad: f32, rect: Rect, pose: Pose, make: impl FnOnce([u32; 2]) -> Option<Vec<u8>>) {
    let (outer, size) = area(painter, pad, rect);
    if blank(painter.ctx()) || pose.alpha <= 0.0 || rect.width() < 1.0 || rect.height() < 1.0 || !painter.clip_rect().intersects(outer) {
        return;
    }
    let coat = crate::finish::current(painter.ctx());
    let finished;
    let key = match coat {
        Some(coat) => {
            finished = format!("{key}~{}", coat.n);
            &finished
        }
        None => key,
    };
    let make = || {
        let mut rgba = make(size)?;
        if let Some(coat) = coat {
            crate::finish::recolor_pixels(&mut rgba, size[0], coat.n);
        }
        Some(rgba)
    };
    let Some(texture) = texture(painter.ctx(), key, size, make) else {
        return;
    };
    place(painter, &texture, size, pad, rect, pose);
    if let Some(time) = coat.filter(|c| c.n == crate::finish::MOST).and_then(|c| c.time) {
        glint(painter, &texture, pad, rect, pose, time);
    }
}

/// Banadium's passing light: the picture added to itself where the light is
/// (a vertex colour with no alpha adds).
fn glint(painter: &Painter, texture: &TextureHandle, pad: f32, rect: Rect, pose: Pose, time: f64) {
    const PARTS: u32 = 10;
    let outer = rect.expand(pad);
    let foot = rect.center_bottom();
    let turn = egui::emath::Rot2::from_angle(pose.angle);
    let place = |p: egui::Pos2| foot + turn * ((p - foot) * pose.scale);
    let mut mesh = Mesh::with_texture(texture.id());
    for i in 0..=PARTS {
        let u = i as f32 / PARTS as f32;
        let k = (200.0 * crate::finish::shimmer(u, time) * pose.alpha.clamp(0.0, 1.0)) as u8;
        let color = Color32::from_rgba_premultiplied(k, k, k, 0);
        let x = outer.left() + outer.width() * u;
        let tex = if pose.flip { 1.0 - u } else { u };
        mesh.vertices.push(Vertex { pos: place(pos2(x, outer.top())), uv: pos2(tex, 0.0), color });
        mesh.vertices.push(Vertex { pos: place(pos2(x, outer.bottom())), uv: pos2(tex, 1.0), color });
    }
    for i in 0..PARTS {
        let a = 2 * i;
        mesh.indices.extend([a, a + 1, a + 2, a + 2, a + 1, a + 3]);
    }
    painter.add(Shape::mesh(mesh));
}

/// How long the new pictures of one frame may take before the rest of the
/// moving ones wait for a later frame.
const PER_FRAME: Duration = Duration::from_millis(12);

/// `paint_pixels` for something that moves: `who` is it, `step` the moment it
/// is at. When a frame has drawn enough new pictures it shows the one it
/// showed last, so many of them starting at once don't make the app stutter.
pub(crate) fn paint_moving(painter: &Painter, who: &str, step: &str, pad: f32, rect: Rect, pose: Pose, make: impl FnOnce([u32; 2]) -> Option<Vec<u8>>) {
    type Last = Arc<Mutex<(u64, Duration, HashMap<Key, String>)>>;
    let ctx = painter.ctx();
    let last: Last = ctx.data_mut(|d| d.get_temp_mut_or_default::<Last>(Id::unique("banada-moving")).clone());
    let (_, size) = area(painter, pad, rect);
    let (key, frame) = ((who.to_owned(), size), ctx.cumulative_frame_nr());
    let mut step = format!("{who}/{step}");
    {
        let mut last = last.lock();
        if last.0 != frame {
            (last.0, last.1) = (frame, Duration::ZERO);
        }
        if last.1 >= PER_FRAME && !has(ctx, &step, size) {
            if let Some(shown) = last.2.get(&key).filter(|shown| has(ctx, shown, size)) {
                step = shown.clone();
                ctx.request_repaint_after(Duration::from_millis(30));
            }
        }
        if last.2.len() > 500 {
            last.2.clear();
        }
        last.2.insert(key, step.clone());
    }
    paint_pixels(painter, &step, pad, rect, pose, |size| {
        let began = Instant::now();
        let made = make(size);
        last.lock().1 += began.elapsed();
        made
    });
}

/// Each with the pass it was last used in.
type Canvases = Arc<Mutex<HashMap<Key, (TextureHandle, u64)>>>;

/// `paint_pixels` for what the graphics card draws anew whenever it moves.
/// `shot` gets the size in pixels, and how far the picture is off the whole
/// pixels it is placed on, for the drawing to make up for: so a slow walk
/// glides instead of going pixel by pixel.
pub(crate) fn live_shapes(painter: &Painter, key: &str, pad: f32, rect: Rect, pose: Pose, shot: impl FnOnce([u32; 2], [f32; 2]) -> gpu::Shot) -> Option<[Shape; 2]> {
    let (outer, size) = area(painter, pad, rect);
    if blank(painter.ctx()) || pose.alpha <= 0.0 || rect.width() < 1.0 || rect.height() < 1.0 || !painter.clip_rect().intersects(outer) {
        return None;
    }
    let (ctx, ppp) = (painter.ctx(), painter.ctx().pixels_per_point());
    let canvases: Canvases = ctx.data_mut(|d| d.get_temp_mut_or_default::<Canvases>(Id::unique("banada-live")).clone());
    let pass = ctx.cumulative_pass_nr();
    let known = canvases.lock().get_mut(&(key.to_owned(), size)).map(|(t, used)| {
        *used = pass;
        t.clone()
    });
    let texture = known.unwrap_or_else(|| {
        let empty = ColorImage::filled([size[0] as usize, size[1] as usize], Color32::TRANSPARENT);
        let texture = ctx.load_texture(key, empty, TextureOptions::LINEAR);
        let mut canvases = canvases.lock();
        canvases.retain(|_, (_, used)| pass - *used < 120);
        canvases.insert((key.to_owned(), size), (texture.clone(), pass));
        texture
    });
    let off = if upright(pose) {
        let off = |v: f32| v * ppp - (v * ppp).round();
        [if pose.flip { -off(outer.left()) } else { off(outer.left()) }, off(outer.top())]
    } else {
        [0.0; 2]
    };
    Some([gpu::shape(outer, texture.id(), shot(size, off)), placed(painter, &texture, size, pad, rect, pose)])
}

pub(crate) fn paint_live(painter: &Painter, key: &str, pad: f32, rect: Rect, pose: Pose, shot: impl FnOnce([u32; 2], [f32; 2]) -> gpu::Shot) {
    for shape in live_shapes(painter, key, pad, rect, pose, shot).into_iter().flatten() {
        painter.add(shape);
    }
}

/// `paint_live`'s picture for a caller that lays it down itself.
pub(crate) fn live_texture(painter: &Painter, key: &str, rect: Rect, shot: impl FnOnce([u32; 2], [f32; 2]) -> gpu::Shot) -> Option<eframe::egui::TextureId> {
    let pose = Pose { alpha: 1.0 / 512.0, ..Pose::default() };
    let before = painter.ctx().data_mut(|d| d.get_temp_mut_or_default::<Canvases>(Id::unique("banada-live")).clone());
    paint_live(painter, key, 0.0, rect, pose, shot);
    let size = area(painter, 0.0, rect).1;
    let found = before.lock().get(&(key.to_owned(), size)).map(|(t, _)| t.id());
    found
}

fn upright(pose: Pose) -> bool {
    pose.angle == 0.0 && pose.scale == Vec2::splat(1.0)
}

/// `rect` with `pad` around it, and its size in pixels.
fn area(painter: &Painter, pad: f32, rect: Rect) -> (Rect, [u32; 2]) {
    let outer = rect.expand(pad);
    (outer, in_pixels(outer.size(), painter.ctx().pixels_per_point()))
}

/// `size` in whole pixels, and a square stays one. Where a rectangle sits
/// decides the last bits of its width and height, so at some display scales
/// one side of a square rounded up and the other down, and a picture drawn
/// square didn't fit its texture: that closed the app.
fn in_pixels(size: Vec2, ppp: f32) -> [u32; 2] {
    let pixels = |v: f32| (v * ppp).round().max(1.0) as u32;
    let width = pixels(size.x);
    [width, if (size.x - size.y).abs() < 0.01 { width } else { pixels(size.y) }]
}

/// The size in pixels that a picture in `rect` is made at.
pub(crate) fn has(ctx: &Context, key: &str, size: [u32; 2]) -> bool {
    let cache: Cache = ctx.data_mut(|d| d.get_temp_mut_or_default::<Cache>(Id::unique("banada-sprites")).clone());
    let has = cache.lock().contains_key(&(key.to_owned(), size));
    has
}

fn placed(painter: &Painter, texture: &TextureHandle, size: [u32; 2], pad: f32, rect: Rect, pose: Pose) -> Shape {
    let (outer, ppp) = (rect.expand(pad), painter.ctx().pixels_per_point());
    // Whole pixels when standing upright, so the lines stay crisp.
    let outer = if upright(pose) {
        let corner = pos2((outer.left() * ppp).round(), (outer.top() * ppp).round()) / ppp;
        Rect::from_min_size(corner, Vec2::new(size[0] as f32, size[1] as f32) / ppp)
    } else {
        outer
    };
    let foot = rect.center_bottom();
    let turn = egui::emath::Rot2::from_angle(pose.angle);
    let place = |p: egui::Pos2| foot + turn * ((p - foot) * pose.scale);
    let (u0, u1) = if pose.flip { (1.0, 0.0) } else { (0.0, 1.0) };
    let color = Color32::WHITE.gamma_multiply(pose.alpha.min(1.0));
    let mut mesh = Mesh::with_texture(texture.id());
    for (p, uv) in [
        (outer.left_top(), pos2(u0, 0.0)),
        (outer.right_top(), pos2(u1, 0.0)),
        (outer.right_bottom(), pos2(u1, 1.0)),
        (outer.left_bottom(), pos2(u0, 1.0)),
    ] {
        mesh.vertices.push(Vertex { pos: place(p), uv, color });
    }
    mesh.indices = vec![0, 1, 2, 0, 2, 3];
    Shape::mesh(mesh)
}

fn place(painter: &Painter, texture: &TextureHandle, size: [u32; 2], pad: f32, rect: Rect, pose: Pose) {
    painter.add(placed(painter, texture, size, pad, rect, pose));
}

#[cfg(test)]
mod pixel_tests {
    use super::*;

    #[test]
    fn a_square_is_square_in_pixels_wherever_it_sits() {
        for ppp in [1.0, 1.1, 1.25, 1.5, 1.75, 2.0] {
            for tenth in 0..4000 {
                let at = tenth as f32 * 0.37;
                for side in [18.0, 22.0, 26.0, 34.0, 40.0, 72.0] {
                    let rect = Rect::from_min_size(pos2(at, at * 3.1), Vec2::splat(side));
                    for pad in [0.0, side * 0.3, side * 0.4] {
                        let [w, h] = in_pixels(rect.expand(pad).size(), ppp);
                        assert_eq!(w, h, "{side} at {at}, {ppp}x, pad {pad}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_picture_of_the_wrong_size_is_left_out() {
        let ctx = Context::default();
        assert!(texture(&ctx, "short", [3, 4], || Some(vec![0; 3 * 3 * 4])).is_none());
    }
}
