//! Prestige camos: ten looks for cards and chips, one for each prestige, only
//! ever earned. The camo takes the outside and the owned set keeps the inside:
//! a card's back is the camo whole, its face only the six units round the
//! edge; a chip's rim and side are the camo's in the value's own colour, its
//! middle, ring and number the chip set's; the black chip stays black with one
//! line mark. Each camo is one moving material (`field`) shared by all of them,
//! worked out anew a few times a second and only for what is on screen.

use std::{
    collections::HashMap,
    sync::{mpsc, Arc},
};

use eframe::egui::{
    self,
    epaint::{mutex::Mutex, Vertex},
    pos2, vec2, Color32, ColorImage, Context, Id, Mesh, Painter, Pos2, Rect, Shape, TextureHandle, TextureId, TextureOptions,
};
use resvg::tiny_skia::Pixmap;

use crate::{
    smooth,
    sprite::{self, Pose},
};

mod back;
mod beast;
mod canvas;
mod field;
mod rim;

pub use back::BAND;
use canvas::{Canvas, Rgba};
use field::{Read, TALL, WIDE};
pub use rim::RIM;

pub const COUNT: usize = 10;
/// Seconds after which every camo's movement comes round.
const ROUND: f32 = 20.0;
/// How often a second a moving camo is drawn anew.
const RATE: f64 = 15.0;
/// The moment shown with the animations off.
const STILL: f32 = 0.6;
/// The five chip values' colours, as every chip set has them.
pub const VALUES: [u32; 5] = [0x5ef2c2, 0x62b8ff, 0xffb36b, 0xff8fc4, 0xb49cff];

/// The camos, in the order of the prestige that opens each.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Camo {
    Yeti,
    Mothman,
    Minotaur,
    Griffin,
    Cerberus,
    Kraken,
    Megalodon,
    FrostDragon,
    Fenrir,
    Walrus,
}

impl Camo {
    pub const ALL: [Camo; COUNT] = [Camo::Yeti, Camo::Mothman, Camo::Minotaur, Camo::Griffin, Camo::Cerberus, Camo::Kraken, Camo::Megalodon, Camo::FrostDragon, Camo::Fenrir, Camo::Walrus];

    /// Its word in saved files and on friends' cards. Never change one.
    pub fn word(self) -> &'static str {
        match self {
            Camo::Yeti => "yeti",
            Camo::Mothman => "mothman",
            Camo::Minotaur => "minotaur",
            Camo::Griffin => "griffin",
            Camo::Cerberus => "cerberus",
            Camo::Kraken => "kraken",
            Camo::Megalodon => "megalodon",
            Camo::FrostDragon => "frost_dragon",
            Camo::Fenrir => "fenrir",
            Camo::Walrus => "walrus",
        }
    }

    pub fn from_word(word: &str) -> Option<Camo> {
        Camo::ALL.into_iter().find(|c| c.word() == word)
    }

    pub fn label(self) -> &'static str {
        match self {
            Camo::Yeti => "Yeti",
            Camo::Mothman => "Mothman",
            Camo::Minotaur => "Minotaur",
            Camo::Griffin => "Griffin",
            Camo::Cerberus => "Cerberus",
            Camo::Kraken => "Kraken",
            Camo::Megalodon => "Megalodon",
            Camo::FrostDragon => "Frost dragon",
            Camo::Fenrir => "Fenrir",
            Camo::Walrus => "Mr. Walrus",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Camo::Yeti => "Glacier ice. He is frozen inside it.",
            Camo::Mothman => "Wing dust that shifts colour.",
            Camo::Minotaur => "Hammered bronze. Molten metal runs the maze.",
            Camo::Griffin => "Gold feathers. A gust goes through every one.",
            Camo::Cerberus => "Lava flowing under black rock.",
            Camo::Kraken => "The deep, with light webs and ink.",
            Camo::Megalodon => "Open sea. He comes at you, and bites.",
            Camo::FrostDragon => "Shifting ice scales. His breath freezes the card.",
            Camo::Fenrir => "Northern lights. The claw rips through.",
            Camo::Walrus => "Black, gold and ivory. The boss himself.",
        }
    }

    /// The prestige that opens it, 1 to 10 (the tenth is Master).
    pub fn prestige(self) -> u32 {
        self as u32 + 1
    }

    /// Has somebody at `prestige` earned it?
    pub fn earned(self, prestige: u32) -> bool {
        prestige >= self.prestige()
    }

    /// Its light: the line round a card, and the black chip's mark.
    fn light(self) -> Rgba {
        canvas::hex([0xbfe9ff, 0xb49cff, 0xffb36b, 0xffd27a, 0xff5a3a, 0xff8fc4, 0x62b8ff, 0x7ff0ff, 0x5ef2c2, 0xffd978][self as usize])
    }

    /// The edge spots on its chips.
    fn edge(self) -> Rgba {
        canvas::hex([0xe9f8ff, 0xff3b55, 0xffd9a0, 0xfff0c8, 0xffb070, 0xffd6ea, 0xf2fbff, 0xd6fbff, 0xeafff6, 0xffe9a8][self as usize])
    }
}

/// The picture of one part of a camo.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Part {
    /// A card's back.
    Back,
    /// The band round a card's face.
    Band,
    /// A chip's rim, by value (0 to 4), the middle clear.
    Rim(usize),
    /// The strip once round a chip's side.
    Side(usize),
    /// The black chip's face and side.
    Black,
    BlackSide,
}

/// The strip's size in pixels.
const STRIP: [u32; 2] = [384, 32];

/// The camo's size in pixels: a card `px` wide, a chip face `px` across.
fn size(part: Part, px: u32) -> [u32; 2] {
    match part {
        Part::Back | Part::Band => [px, px * 118 / 84],
        Part::Rim(_) | Part::Black => [px, px],
        Part::Side(_) | Part::BlackSide => STRIP,
    }
}

/// One camo's field at one moment, and the materials read from it.
#[derive(Default)]
struct Material {
    tick: Option<u64>,
    a: Vec<f32>,
    b: Vec<f32>,
    tables: HashMap<Read, Arc<Vec<[u8; 4]>>>,
    read: HashMap<Read, Arc<Pixmap>>,
}

impl Material {
    fn at(&mut self, camo: Camo, tick: u64, t: f32) {
        if self.tick != Some(tick) {
            self.a.resize(WIDE * TALL, 0.0);
            self.b.resize(WIDE * TALL, 0.0);
            field::fill(camo, t, &mut self.a, &mut self.b);
            self.read.clear();
            self.tick = Some(tick);
        }
    }

    /// The whole card's material, or a chip's: the square from its middle.
    fn read(&mut self, camo: Camo, read: Read) -> Option<Arc<Pixmap>> {
        if let Some(found) = self.read.get(&read) {
            return Some(found.clone());
        }
        let (high, from) = if read == Read::Card { (TALL, 0) } else { (WIDE, (TALL - WIDE) / 2) };
        let mut picture = Pixmap::new(WIDE as u32, high as u32)?;
        let table = self.tables.entry(read).or_insert_with(|| Arc::new(field::table(camo, read))).clone();
        field::colour(&self.a, &self.b, &table, from, picture.data_mut());
        let picture = Arc::new(picture);
        self.read.insert(read, picture.clone());
        Some(picture)
    }

    /// `part` of `camo` at the moment the field was last worked out, `t`.
    fn draw(&mut self, camo: Camo, part: Part, t: f32, px: u32, beast: Option<&beast::Beast>) -> Option<Pixmap> {
        let read = match part {
            Part::Back | Part::Band => Read::Card,
            Part::Rim(v) | Part::Side(v) => Read::Chip(v.min(4)),
            Part::Black | Part::BlackSide => Read::Black,
        };
        let material = self.read(camo, read)?;
        let [w, h] = size(part, px);
        let mut c = match part {
            Part::Back | Part::Band => Canvas::new(w, h, w as f32 / 84.0, [0.0; 2])?,
            Part::Rim(_) | Part::Black => Canvas::new(w, h, w as f32 / 200.0, [-100.0; 2])?,
            Part::Side(_) | Part::BlackSide => Canvas::new(w, h, 1.0, [0.0; 2])?,
        };
        match part {
            Part::Back => back::back(&mut c, camo, t, &material, beast),
            Part::Band => back::band(&mut c, camo, t, &material),
            Part::Rim(v) => rim::face(&mut c, camo, t, &material, v.min(4)),
            Part::Black => rim::black(&mut c, camo, t, &material),
            Part::Side(v) => rim::side(&mut c, camo, t, &material, Some(v.min(4)), [w as f32, h as f32]),
            Part::BlackSide => rim::side(&mut c, camo, t, &material, None, [w as f32, h as f32]),
        }
        Some(c.pm)
    }
}

/// `part` of `camo` as premultiplied pixels `px` wide, `t` seconds into its
/// round, waiting for the beast: for tests and pictures that don't move.
pub fn picture(camo: Camo, part: Part, t: f32, px: u32) -> Option<(Vec<u8>, [u32; 2])> {
    let mut material = Material::default();
    material.at(camo, 0, t);
    let beast = (part == Part::Back).then(|| beast::now(camo)).flatten();
    let picture = material.draw(camo, part, t, px, beast)?;
    let size = [picture.width(), picture.height()];
    Some((picture.take(), size))
}

/// The still frame of `part`.
pub fn still(camo: Camo, part: Part, px: u32) -> Option<ColorImage> {
    let (rgba, [w, h]) = picture(camo, part, STILL, px)?;
    Some(ColorImage::from_rgba_premultiplied([w as usize, h as usize], &rgba))
}

type Key = (Camo, Part, u32);

struct Held {
    /// The moment it was drawn at, and whether its beast was in it.
    tick: u64,
    whole: bool,
    /// A newer one is on its way.
    asked: bool,
    texture: TextureHandle,
}

/// A picture to draw, or drawn.
struct Job {
    key: Key,
    tick: u64,
    t: f32,
}

struct Drawn {
    key: Key,
    tick: u64,
    whole: bool,
    picture: Option<ColorImage>,
}

/// The clear pixels left round a card's picture. A card lies tilted, and a
/// mesh's edge is not smoothed: without them the edge comes out in steps.
const CLEAR: usize = 2;

fn framed(picture: &ColorImage) -> ColorImage {
    let [w, h] = picture.size;
    let mut out = ColorImage::filled([w + 2 * CLEAR, h + 2 * CLEAR], Color32::TRANSPARENT);
    for (y, row) in picture.pixels.chunks_exact(w).enumerate() {
        let from = (y + CLEAR) * (w + 2 * CLEAR) + CLEAR;
        out.pixels[from..from + w].copy_from_slice(row);
    }
    out
}

/// Where a `framed` card's corners go, for the card itself to lie at `tl`, `tr`
/// and `bl`; `px` wide as it was drawn.
fn around([tl, tr, bl]: [Pos2; 3], px: u32) -> [Pos2; 3] {
    let [w, h] = size(Part::Back, px);
    let across = (tr - tl) * (CLEAR as f32 / w as f32);
    let down = (bl - tl) * (CLEAR as f32 / h as f32);
    [tl - across - down, tr + across - down, bl - across + down]
}

/// Draws one picture with what is already worked out of its camo.
fn draw(materials: &mut HashMap<Camo, Material>, job: &Job) -> Drawn {
    let (camo, part, px) = job.key;
    let (beast, whole) = if part == Part::Back { beast::ready(camo) } else { (None, true) };
    let material = materials.entry(camo).or_default();
    material.at(camo, job.tick, job.t);
    let picture = material.draw(camo, part, job.t, px, beast).map(|p| {
        let picture = ColorImage::from_rgba_premultiplied([p.width() as usize, p.height() as usize], p.data());
        if matches!(part, Part::Back | Part::Band) { framed(&picture) } else { picture }
    });
    Drawn { key: job.key, tick: job.tick, whole, picture }
}

/// The thread that draws what moves, so that the window never waits for it.
struct Painting {
    ask: mpsc::Sender<Job>,
    done: mpsc::Receiver<Drawn>,
}

impl Painting {
    fn start() -> Option<Painting> {
        let (ask, asked) = mpsc::channel::<Job>();
        let (send, done) = mpsc::channel();
        std::thread::Builder::new()
            .name("camos".to_owned())
            .spawn(move || {
                let mut materials = HashMap::new();
                for job in asked {
                    if send.send(draw(&mut materials, &job)).is_err() {
                        break;
                    }
                }
            })
            .ok()?;
        Some(Painting { ask, done })
    }
}

#[derive(Default)]
struct Store {
    /// For what is drawn at once: the first of each.
    materials: HashMap<Camo, Material>,
    textures: HashMap<Key, Held>,
    painting: Option<Painting>,
}

fn store(ctx: &Context) -> Arc<Mutex<Store>> {
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Arc<Mutex<Store>>>(Id::unique("banada-camos")).clone())
}

/// The moment to draw: which step it is, and how many seconds into the round.
/// A chip's parts step half as often as a card's: they are small.
fn moment(ctx: &Context, part: Part) -> (u64, f32) {
    if !smooth::lively() {
        return (u64::MAX, STILL);
    }
    let every = if matches!(part, Part::Back | Part::Band) { 1 } else { 2 };
    let tick = (ctx.input(|i| i.time) * RATE) as u64 / every * every;
    (tick, (tick as f64 / RATE % f64::from(ROUND)) as f32)
}

/// `part` of `camo` as it is this moment (or the last one drawn), `px` wide.
/// `None` where no pictures are drawn (layout tests).
pub fn texture(ctx: &Context, camo: Camo, part: Part, px: u32) -> Option<TextureHandle> {
    if sprite::blank(ctx) {
        return None;
    }
    if smooth::lively() && smooth::watched(ctx) {
        smooth::next(ctx);
    }
    let (tick, t) = moment(ctx, part);
    let store = store(ctx);
    let mut store = store.lock();
    let Store { materials, textures, painting } = &mut *store;
    if let Some(painting) = painting {
        while let Ok(drawn) = painting.done.try_recv() {
            if let (Some(held), Some(picture)) = (textures.get_mut(&drawn.key), drawn.picture) {
                held.texture.set(picture, TextureOptions::LINEAR);
                (held.tick, held.whole, held.asked) = (drawn.tick, drawn.whole, false);
            }
        }
    }
    let job = Job { key: (camo, part, px), tick, t };
    if let Some(held) = textures.get_mut(&job.key) {
        if !held.asked && (held.tick != tick || !held.whole) {
            if painting.is_none() {
                *painting = Painting::start();
            }
            held.asked = painting.as_ref().is_some_and(|p| p.ask.send(job).is_ok());
            if !smooth::lively() {
                ctx.request_repaint_after(std::time::Duration::from_millis(60));
            }
        }
        return Some(held.texture.clone());
    }
    let drawn = draw(materials, &job);
    if !drawn.whole {
        ctx.request_repaint_after(std::time::Duration::from_millis(60));
    }
    let texture = ctx.load_texture(format!("camo-{}-{part:?}", camo.word()), drawn.picture?, TextureOptions::LINEAR);
    textures.insert(job.key, Held { tick, whole: drawn.whole, asked: false, texture: texture.clone() });
    Some(texture)
}

/// How wide to draw a card `points` wide: a few sizes only.
fn card_px(ctx: &Context, points: f32) -> u32 {
    match points * ctx.pixels_per_point() {
        px if px <= 96.0 => 84,
        px if px <= 200.0 => 168,
        px if px <= 300.0 => 252,
        _ => 336,
    }
}

fn card(painter: &Painter, rect: Rect, camo: Camo, part: Part, pose: Pose) {
    let ctx = painter.ctx();
    if pose.alpha <= 0.0 || rect.width() < 1.0 || !painter.clip_rect().intersects(rect) {
        return;
    }
    let px = card_px(ctx, rect.width() * pose.scale.x.abs().max(pose.scale.y.abs()));
    if let Some(texture) = texture(ctx, camo, part, px) {
        // The picture comes in a few sizes, so it is stretched to the card, not
        // laid down at its own size.
        let [w, h] = size(part, px);
        let out = vec2(rect.width() * CLEAR as f32 / w as f32, rect.height() * CLEAR as f32 / h as f32);
        // Turned about the card's own foot, not the clear edge's.
        painter.add(posed(texture.id(), rect, rect.expand2(out), pose));
    }
}

/// `rect` moved as `pose` says: turned and scaled about the middle of its foot.
fn posed(texture: TextureId, rect: Rect, drawn: Rect, pose: Pose) -> Shape {
    let foot = rect.center_bottom();
    let turn = eframe::egui::emath::Rot2::from_angle(pose.angle);
    let place = |p: Pos2| foot + turn * ((p - foot) * pose.scale);
    let (u0, u1) = if pose.flip { (1.0, 0.0) } else { (0.0, 1.0) };
    let color = Color32::WHITE.gamma_multiply(pose.alpha.min(1.0));
    let mut mesh = Mesh::with_texture(texture);
    for (at, uv) in [(drawn.left_top(), pos2(u0, 0.0)), (drawn.right_top(), pos2(u1, 0.0)), (drawn.right_bottom(), pos2(u1, 1.0)), (drawn.left_bottom(), pos2(u0, 1.0))] {
        mesh.vertices.push(Vertex { pos: place(at), uv, color });
    }
    mesh.indices = vec![0, 1, 2, 0, 2, 3];
    Shape::mesh(mesh)
}

/// A card face down in `rect`: the camo whole.
pub fn paint_back(painter: &Painter, rect: Rect, camo: Camo, pose: Pose) {
    card(painter, rect, camo, Part::Back, pose);
}

/// The band round a face already painted in `rect`.
pub fn paint_band(painter: &Painter, rect: Rect, camo: Camo, pose: Pose) {
    card(painter, rect, camo, Part::Band, pose);
}

fn quad(texture: TextureId, [tl, tr, bl]: [Pos2; 3]) -> Shape {
    let mut mesh = Mesh::with_texture(texture);
    for (pos, uv) in [(tl, pos2(0.0, 0.0)), (tr, pos2(1.0, 0.0)), (tr + (bl - tl), pos2(1.0, 1.0)), (bl, pos2(0.0, 1.0))] {
        mesh.vertices.push(Vertex { pos, uv, color: Color32::WHITE });
    }
    mesh.indices = vec![0, 1, 2, 0, 2, 3];
    Shape::mesh(mesh)
}

/// The back or band laid flat on a slant: the card's top left, top right and
/// bottom left corners as they are seen.
pub fn on(ctx: &Context, camo: Camo, part: Part, corners: [Pos2; 3]) -> Option<Shape> {
    let [tl, tr, _] = corners;
    let px = card_px(ctx, (tr - tl).length());
    texture(ctx, camo, part, px).map(|t| quad(t.id(), around(corners, px)))
}

/// The camo on the chips of this window, the player's own (friends' chips are
/// drawn in the player's set, so in their camo too). Set every frame.
pub fn set_chips(ctx: &Context, camo: Option<Camo>) {
    ctx.data_mut(|d| d.insert_temp(Id::unique("banada-chip-camo"), camo));
}

pub fn chips(ctx: &Context) -> Option<Camo> {
    ctx.data(|d| d.get_temp::<Option<Camo>>(Id::unique("banada-chip-camo"))).flatten()
}

/// A chip face's picture size for an oval `rx` out.
fn chip_px(ctx: &Context, rx: f32) -> u32 {
    match 2.0 * rx * ctx.pixels_per_point() {
        px if px <= 72.0 => 72,
        px if px <= 144.0 => 144,
        _ => 256,
    }
}

/// What lies over (chip 0 to 4: the rim) or in place of (the big chip, 5) a
/// chip set's face, on an oval at `c`, `rx` and `ry` out.
pub fn chip_face(ctx: &Context, camo: Camo, chip: usize, c: Pos2, rx: f32, ry: f32) -> Option<Shape> {
    let part = if chip >= crate::chip_sets::BIG { Part::Black } else { Part::Rim(chip) };
    let texture = texture(ctx, camo, part, chip_px(ctx, rx))?;
    const STEPS: u32 = 48;
    let mut mesh = Mesh::with_texture(texture.id());
    mesh.vertices.push(Vertex { pos: c, uv: pos2(0.5, 0.5), color: Color32::WHITE });
    for i in 0..=STEPS {
        let (s, co) = (i as f32 / STEPS as f32 * std::f32::consts::TAU).sin_cos();
        mesh.vertices.push(Vertex { pos: c + vec2(co * rx, s * ry), uv: pos2(0.5 + co * 0.5, 0.5 + s * 0.5), color: Color32::WHITE });
    }
    for i in 0..STEPS {
        mesh.add_triangle(0, i + 1, i + 2);
    }
    Some(egui::Shape::mesh(mesh))
}

/// The strip once round a chip's side.
pub fn chip_side(ctx: &Context, camo: Camo, chip: usize) -> Option<TextureId> {
    let part = if chip >= crate::chip_sets::BIG { Part::BlackSide } else { Part::Side(chip) };
    texture(ctx, camo, part, 0).map(|t| t.id())
}

#[cfg(test)]
mod tests;
