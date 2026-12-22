//! The rank badges: low-poly heads of legend in a frame that grows with the
//! level, drawn on the processor at the exact pixel size and kept like every
//! other picture (`sprite::paint_pixels`). The shapes are `assets/badges.txt`,
//! made by a script; their colours are their own in every theme.
//!
//! A badge that stands still is drawn finely, once (a few hundred
//! milliseconds at 480 pixels). The one that moves keeps its frame and foot
//! as two such layers and draws only the head anew, a few milliseconds a time.
//!
//! The file, in tenths of a unit (x right, y down, z toward you), the whole
//! badge being 200 units across: `head <name> <glow> <scale> <dy>`,
//! `tiny <name>`, `frame <name> <tier>` and `foot <tier> <rim>`, each followed
//! by its polygons `L|F|G rrggbb x,y,z ...` (lit by its slope, flat, glowing),
//! drawn in order.

use std::{
    collections::HashMap,
    sync::{Arc, LazyLock, Mutex, PoisonError},
};

use eframe::egui::{vec2, Color32, Painter, Rect};
use resvg::tiny_skia::{self, FillRule, IntSize, LineJoin, PathBuilder, Pixmap, Transform};

use crate::sprite::{self, Pose};

/// The beast of each prestige, from none to the last (the Master's).
pub const BEASTS: [&str; 11] = ["ice", "yeti", "mothman", "minotaur", "griffin", "cerberus", "kraken", "megalodon", "dragon", "fenrir", "walrus"];

/// Under this many points only the head is drawn, with a rim in the tier's
/// colour.
pub const SMALL: f32 = 40.0;

/// Where the level goes in the big form, from the middle of the square, and
/// how tall its figures and how wide the foot's field are: all in units.
pub const NUMBER_AT: f32 = 0.515 * 200.0 + 62.0 - 100.0;
pub const NUMBER_TALL: f32 = 11.0;
pub const NUMBER_WIDE: f32 = 36.0;

/// What the level is written in, on a foot of `tier`.
pub fn number_color(tier: u32) -> Color32 {
    match tier {
        50 => Color32::from_rgb(255, 226, 130),
        1 => Color32::from_rgb(200, 240, 255),
        _ => Color32::from_rgb(240, 245, 255),
    }
}

/// Pictures a second while the Master's head turns, and how many a turn has.
pub const FRAMES: f64 = 12.0;
const LOOP: u64 = 48;

pub fn beast(prestige: u32) -> &'static str {
    BEASTS[(prestige as usize).min(BEASTS.len() - 1)]
}

/// The frame of a level: cracked ice, iron, steel, then gold, which a Master
/// always has. A tier is named by the level it starts at.
pub fn tier(level: u32, master: bool) -> u32 {
    match level {
        _ if master => 50,
        50.. => 50,
        25.. => 25,
        10.. => 10,
        _ => 1,
    }
}

type Rgb = [u8; 3];

const INK: Rgb = [12, 18, 48];
const LIGHT: [f32; 3] = [-0.42, -0.62, 0.66];

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Lit,
    Flat,
    Glow,
}

struct Face {
    points: Vec<[f32; 3]>,
    color: Rgb,
    kind: Kind,
}

#[derive(Default)]
struct Head {
    scale: f32,
    dy: f32,
    big: Vec<Face>,
    tiny: Vec<Face>,
    frames: HashMap<u32, Vec<Face>>,
}

#[derive(Default)]
struct Art {
    heads: HashMap<&'static str, Head>,
    /// Each tier's foot, and the rim of its small form.
    feet: HashMap<u32, (Rgb, Vec<Face>)>,
}

static ART: LazyLock<Art> = LazyLock::new(|| parse(include_str!("../assets/badges.txt")));

fn color(word: &str) -> Option<Rgb> {
    let n = u32::from_str_radix(word, 16).ok().filter(|_| word.len() == 6)?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

/// A line that can't be read is left out.
fn parse(text: &'static str) -> Art {
    enum Into {
        Nothing,
        Big(&'static str),
        Tiny(&'static str),
        Frame(&'static str, u32),
        Foot(u32),
    }
    let mut art = Art::default();
    let mut into = Into::Nothing;
    for line in text.lines() {
        let mut words = line.split_ascii_whitespace();
        let Some(first) = words.next() else { continue };
        let kind = match first {
            "L" => Kind::Lit,
            "F" => Kind::Flat,
            "G" => Kind::Glow,
            _ => {
                let name = words.next().unwrap_or_default();
                into = match first {
                    "head" => {
                        let mut numbers = words.skip(1).map(|w| w.parse::<f32>().ok());
                        let head = art.heads.entry(name).or_default();
                        (head.scale, head.dy) = (numbers.next().flatten().unwrap_or(1.0), numbers.next().flatten().unwrap_or(0.0));
                        Into::Big(name)
                    }
                    "tiny" => Into::Tiny(name),
                    "frame" => words.next().and_then(|t| t.parse().ok()).map_or(Into::Nothing, |t| Into::Frame(name, t)),
                    "foot" => match (name.parse().ok(), words.next().and_then(color)) {
                        (Some(tier), Some(rim)) => {
                            art.feet.insert(tier, (rim, Vec::new()));
                            Into::Foot(tier)
                        }
                        _ => Into::Nothing,
                    },
                    _ => Into::Nothing,
                };
                continue;
            }
        };
        let Some(color) = words.next().and_then(color) else { continue };
        let points = words
            .filter_map(|w| {
                let mut v = w.split(',').map(|n| n.parse::<f32>().ok().map(|n| n / 10.0));
                Some([v.next()??, v.next()??, v.next()??])
            })
            .collect();
        let face = Face { points, color, kind };
        let to = match into {
            Into::Nothing => None,
            Into::Big(name) => art.heads.get_mut(name).map(|h| &mut h.big),
            Into::Tiny(name) => art.heads.get_mut(name).map(|h| &mut h.tiny),
            Into::Frame(name, tier) => art.heads.get_mut(name).map(|h| h.frames.entry(tier).or_default()),
            Into::Foot(tier) => art.feet.get_mut(&tier).map(|f| &mut f.1),
        };
        if let Some(to) = to {
            to.push(face);
        }
    }
    art
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| (f32::from(a[i]) * (1.0 - t) + f32::from(b[i]) * t).round() as u8)
}

/// A lit face's colour, by how it slopes to the light.
fn shade(c: Rgb, points: &[[f32; 3]]) -> Rgb {
    let mut n = [0.0f32; 3];
    for (i, a) in points.iter().enumerate() {
        let b = points[(i + 1) % points.len()];
        n[0] += (a[1] - b[1]) * (a[2] + b[2]);
        n[1] += (a[2] - b[2]) * (a[0] + b[0]);
        n[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    if n[2] < 0.0 {
        n = n.map(|v| -v);
    }
    let long = n.iter().map(|v| v * v).sum::<f32>().sqrt();
    let long = if long > 0.0 { long } else { 1.0 };
    let t = ((0..3).map(|i| n[i] * LIGHT[i]).sum::<f32>() / long - 0.62) * 1.25;
    if t > 0.0 {
        let most = 255.0 / f32::from(c.into_iter().max().unwrap_or(0).max(1));
        let up = (1.0 + (t * 1.2).min(0.45)).min(most);
        mix(c.map(|v| (f32::from(v) * up).round() as u8), [255; 3], (t * 0.75).min(0.42))
    } else {
        mix(c, INK, (-t * 0.95).min(0.72))
    }
}

// ----------------------------------------------------------- Pixels ---

/// A square picture, straight (not premultiplied) RGBA.
#[derive(Clone)]
struct Image {
    side: usize,
    px: Vec<[u8; 4]>,
}

impl Image {
    fn new(side: usize) -> Image {
        Image { side, px: vec![[0; 4]; side * side] }
    }

    /// Fill a polygon, concave or not: a pixel whose middle is inside takes
    /// `color` as it is.
    fn fill(&mut self, points: &[[f32; 2]], color: Rgb) {
        let side = self.side as f32;
        let (top, bottom) = points.iter().fold((side, 0.0f32), |(a, b), p| (a.min(p[1]), b.max(p[1])));
        let mut crossings = Vec::with_capacity(8);
        for y in (top - 0.5).ceil().max(0.0) as usize..(bottom - 0.5).ceil().clamp(0.0, side) as usize {
            let at = y as f32 + 0.5;
            crossings.clear();
            for (i, a) in points.iter().enumerate() {
                let b = points[(i + 1) % points.len()];
                if (a[1] <= at) != (b[1] <= at) {
                    crossings.push(a[0] + (at - a[1]) / (b[1] - a[1]) * (b[0] - a[0]));
                }
            }
            crossings.sort_by(f32::total_cmp);
            for span in crossings.as_chunks::<2>().0 {
                let from = (span[0] - 0.5).ceil().clamp(0.0, side) as usize;
                let to = (span[1] - 0.5).ceil().clamp(0.0, side) as usize;
                if from < to {
                    self.px[y * self.side + from..y * self.side + to].fill([color[0], color[1], color[2], 255]);
                }
            }
        }
    }

    /// `top` over this, moved `down` pixels.
    fn over(&mut self, top: &Image, down: usize) {
        let skip = down.min(self.side) * self.side;
        for (to, from) in self.px[skip..].iter_mut().zip(&top.px) {
            match from[3] {
                0 => {}
                255 => *to = *from,
                a => {
                    let (a, b) = (f32::from(a) / 255.0, f32::from(to[3]) / 255.0);
                    let all = a + b * (1.0 - a);
                    for i in 0..3 {
                        to[i] = ((f32::from(from[i]) * a + f32::from(to[i]) * b * (1.0 - a)) / all).round() as u8;
                    }
                    to[3] = (all * 255.0).round() as u8;
                }
            }
        }
    }

    fn alpha(&self) -> Vec<f32> {
        self.px.iter().map(|p| f32::from(p[3])).collect()
    }

    /// Premultiplied, one plane for each channel.
    fn planes(&self) -> [Vec<f32>; 4] {
        std::array::from_fn(|c| self.px.iter().map(|p| if c == 3 { f32::from(p[3]) } else { f32::from(p[c]) * f32::from(p[3]) / 255.0 }).collect())
    }

    fn from_planes(side: usize, planes: &[Vec<f32>; 4]) -> Image {
        let px = (0..side * side)
            .map(|i| {
                let a = planes[3][i].clamp(0.0, 255.0);
                let c = |n: usize| if a > 0.0 { (planes[n][i] * 255.0 / a).round().clamp(0.0, 255.0) as u8 } else { 0 };
                [c(0), c(1), c(2), a.round() as u8]
            })
            .collect();
        Image { side, px }
    }
}

/// A plane of `side`, made `side / by` by averaging.
fn shrink(plane: &[f32], side: usize, by: usize) -> Vec<f32> {
    let small = side / by;
    let mut out = vec![0.0; small * small];
    for y in 0..small * by {
        for x in 0..small * by {
            out[y / by * small + x / by] += plane[y * side + x];
        }
    }
    out.iter_mut().for_each(|v| *v /= (by * by) as f32);
    out
}

/// A plane of `from` square made `to` square, between its pixels.
fn grow(plane: &[f32], from: usize, to: usize) -> Vec<f32> {
    let step = from as f32 / to as f32;
    let at: Vec<(usize, usize, f32)> = (0..to)
        .map(|i| {
            let p = ((i as f32 + 0.5) * step - 0.5).clamp(0.0, (from - 1) as f32);
            (p as usize, (p as usize + 1).min(from - 1), p.fract())
        })
        .collect();
    let mut out = Vec::with_capacity(to * to);
    for &(y0, y1, fy) in &at {
        for &(x0, x1, fx) in &at {
            let row = |y: usize| plane[y * from + x0] * (1.0 - fx) + plane[y * from + x1] * fx;
            out.push(row(y0) * (1.0 - fy) + row(y1) * fy);
        }
    }
    out
}

/// Weigh each pixel's neighbours along both ways. Past the edge the edge
/// pixel goes on.
fn blur(plane: &mut [f32], side: usize, weights: &[f32]) {
    let reach = weights.len() / 2;
    let mut line = vec![0.0; side];
    for down in [false, true] {
        for i in 0..side {
            let index = |j: usize| if down { j * side + i } else { i * side + j };
            for (j, v) in line.iter_mut().enumerate() {
                *v = plane[index(j)];
            }
            for j in 0..side {
                let sum = weights.iter().enumerate().map(|(k, w)| w * line[(j + k).saturating_sub(reach).min(side - 1)]).sum();
                plane[index(j)] = sum;
            }
        }
    }
}

fn gauss(sigma: f32) -> Vec<f32> {
    let reach = (sigma * 2.5).ceil().max(1.0) as i32;
    let w: Vec<f32> = (-reach..=reach).map(|i| (-((i * i) as f32) / (2.0 * sigma * sigma).max(1e-6)).exp()).collect();
    let sum: f32 = w.iter().sum();
    w.into_iter().map(|v| v / sum).collect()
}

/// How a shape is put on the picture.
struct Place {
    scale: f32,
    middle: [f32; 2],
    /// An outline round the whole shape, this many pixels.
    line: f32,
    line_color: Rgb,
}

fn draw(faces: &[Face], side: usize, at: &Place) -> Image {
    let mut image = Image::new(side);
    let mut glow = Image::new(side);
    let mut glowing = Vec::new();
    for face in faces {
        let flat: Vec<[f32; 2]> = face.points.iter().map(|p| [at.middle[0] + p[0] * at.scale, at.middle[1] + p[1] * at.scale]).collect();
        let color = if face.kind == Kind::Lit { shade(face.color, &face.points) } else { face.color };
        image.fill(&flat, color);
        if face.kind == Kind::Glow {
            glow.fill(&flat, face.color);
            glowing.push((flat, face.color));
        }
    }
    if at.line > 0.0 {
        let half = side / 2;
        let mut alpha = shrink(&image.alpha(), side, 2);
        blur(&mut alpha, half, &gauss(at.line / 2.0 / 1.6));
        alpha.iter_mut().for_each(|v| *v = ((*v - 14.0) * 20.0).clamp(0.0, 255.0));
        let [r, g, b] = at.line_color;
        let mut outline = Image { side, px: grow(&alpha, half, side).into_iter().map(|a| [r, g, b, a.round() as u8]).collect() };
        outline.over(&image, 0);
        image = outline;
    }
    if !glowing.is_empty() {
        let quarter = side / 4;
        let small = Image::from_planes(quarter, &glow.planes().map(|p| shrink(&p, side, 4)));
        for (reach, strength) in [(side as f32 * 0.012, 1.0), (side as f32 * 0.03, 0.8)] {
            // Each channel by itself, so that the glow darkens as it thins.
            let weights = gauss(reach / 4.0);
            let mut channels: [Vec<f32>; 4] = std::array::from_fn(|c| small.px.iter().map(|p| f32::from(p[c])).collect());
            channels.iter_mut().for_each(|p| blur(p, quarter, &weights));
            let blurred = Image { side: quarter, px: (0..quarter * quarter).map(|i| std::array::from_fn(|c| channels[c][i].round() as u8)).collect() };
            let mut light = Image::from_planes(side, &blurred.planes().map(|p| grow(&p, quarter, side)));
            light.px.iter_mut().for_each(|p| p[3] = (f32::from(p[3]) * strength).min(255.0) as u8);
            image.over(&light, 0);
        }
        for (flat, color) in glowing {
            image.fill(&flat, mix(color, [255; 3], 0.35));
        }
    }
    image
}

/// Lanczos (3 lobes) down to `to` square, as premultiplied bytes.
fn finish(image: &Image, to: usize) -> Vec<u8> {
    let from = image.side;
    let ratio = from as f32 / to as f32;
    let sinc = |x: f32| if x == 0.0 { 1.0 } else { (std::f32::consts::PI * x).sin() / (std::f32::consts::PI * x) };
    let taps: Vec<(usize, Vec<f32>)> = (0..to)
        .map(|i| {
            let middle = (i as f32 + 0.5) * ratio;
            let first = (middle - 3.0 * ratio).floor().max(0.0) as usize;
            let last = ((middle + 3.0 * ratio).ceil() as usize).min(from);
            let mut w: Vec<f32> = (first..last)
                .map(|j| {
                    let x = (j as f32 + 0.5 - middle) / ratio;
                    if x.abs() < 3.0 { sinc(x) * sinc(x / 3.0) } else { 0.0 }
                })
                .collect();
            let sum: f32 = w.iter().sum();
            w.iter_mut().for_each(|v| *v /= sum);
            (first, w)
        })
        .collect();
    let planes = image.planes().map(|plane| {
        let mut across = vec![0.0; to * from];
        for y in 0..from {
            for (x, (first, w)) in taps.iter().enumerate() {
                across[y * to + x] = w.iter().zip(&plane[y * from + first..]).map(|(w, v)| w * v).sum();
            }
        }
        let mut out = vec![0.0; to * to];
        for (y, (first, w)) in taps.iter().enumerate() {
            for (k, w) in w.iter().enumerate() {
                for x in 0..to {
                    out[y * to + x] += w * across[(first + k) * to + x];
                }
            }
        }
        out
    });
    let mut out = Vec::with_capacity(to * to * 4);
    let [r, g, b, a] = &planes;
    for (((r, g), b), a) in r.iter().zip(g).zip(b).zip(a) {
        let a = a.round().clamp(0.0, 255.0);
        out.extend([r, g, b].map(|c| c.round().clamp(0.0, a) as u8));
        out.push(a as u8);
    }
    out
}

/// A moment of the Master's turn: how far round the head is (radians) and how
/// bright its eyes.
fn moment(step: u64) -> (f32, f32) {
    let way = step as f32 / LOOP as f32 * std::f32::consts::TAU;
    (12.0_f32.to_radians() * way.sin(), 1.0 + 0.35 * (way * 2.0).sin())
}

/// The badge of the beast `name` in the frame of `tier`, `px` pixels square,
/// premultiplied RGBA, standing still. `small`: the head alone, rimmed. The
/// level is not in it: it goes on top, in the foot.
fn render(name: &str, tier: u32, px: u32, small: bool) -> Option<Vec<u8>> {
    let art = &*ART;
    let head = art.heads.get(name)?;
    let (rim, _) = art.feet.get(&tier)?;
    let px = px as usize;
    if small {
        let side = px * (512 / px.max(1)).clamp(4, 16) / 4 * 4;
        let points = head.tiny.iter().flat_map(|f| &f.points);
        let (x0, x1, y0, y1) = points.fold((f32::MAX, f32::MIN, f32::MAX, f32::MIN), |b, p| (b.0.min(p[0]), b.1.max(p[0]), b.2.min(p[1]), b.3.max(p[1])));
        let line = side as f32 / px as f32 * 1.1;
        let scale = (side as f32 - 2.0 * line) / (x1 - x0).max(y1 - y0).max(1.0);
        let middle = [side as f32 / 2.0 - (x0 + x1) / 2.0 * scale, side as f32 / 2.0 - (y0 + y1) / 2.0 * scale];
        let at = Place { scale, middle, line: line * 1.2, line_color: *rim };
        return Some(finish(&draw(&head.tiny, side, &at), px));
    }
    let Parts { side, mut under, face, foot } = parts(name, tier, px)?;
    under.over(&face, 0);
    under.over(&foot, 0);
    debug_assert_eq!(under.side, side);
    Some(finish(&under, px))
}

/// The big badge's layers, drawn several times its size: the frame with the
/// head's soft shadow on it, the head, and the foot.
struct Parts {
    side: usize,
    under: Image,
    face: Image,
    foot: Image,
}

/// Where the big badge's shapes go on a picture `side` square: a unit's
/// pixels, and the middle of the frame.
fn layout(side: usize) -> (f32, [f32; 2]) {
    (side as f32 / 200.0, [side as f32 / 2.0, side as f32 * 0.515])
}

/// And the head on it, a little off the frame's middle.
fn head_place(head: &Head, side: usize) -> (f32, [f32; 2]) {
    let (unit, [x, y]) = layout(side);
    (unit * head.scale, [x, y + (head.dy - 4.0) * unit])
}

fn parts(name: &str, tier: u32, px: usize) -> Option<Parts> {
    let art = &*ART;
    let head = art.heads.get(name)?;
    let (_, foot) = art.feet.get(&tier)?;
    let side = px * (1024 / px.max(1)).clamp(2, 4) / 4 * 4;
    let (unit, middle) = layout(side);
    let place = |(scale, middle), line: f32| Place { scale, middle, line: side as f32 * line, line_color: INK };
    let mut under = draw(head.frames.get(&tier)?, side, &place((unit, middle), 0.012));
    let face = draw(&head.big, side, &place(head_place(head, side), 0.012));
    // Its soft shadow on the frame.
    let mut alpha = face.alpha();
    let reach = unit.round().max(1.0) as usize;
    blur(&mut alpha, side, &vec![1.0 / (2 * reach + 1) as f32; 2 * reach + 1]);
    let shadow = Image { side, px: alpha.into_iter().map(|a| [INK[0], INK[1], INK[2], (a * 0.6) as u8]).collect() };
    under.over(&shadow, (unit * 3.0) as usize);
    let foot = draw(foot, side, &place((unit, middle), 0.008));
    Some(Parts { side, under, face, foot })
}

// ----------------------------------------------------------- Moving ---

/// What doesn't move under the Master's head and over it, at its final size.
struct Still {
    under: Vec<u8>,
    foot: Vec<u8>,
}

type Kept = Option<((String, u32, u32), Arc<Still>)>;
static KEPT: Mutex<Kept> = Mutex::new(None);

fn still_kept(name: &str, tier: u32, px: u32) -> bool {
    let kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    kept.as_ref().is_some_and(|(k, _)| (k.0.as_str(), k.1, k.2) == (name, tier, px))
}

/// The layers of the moving badge, made once and kept for the last one drawn.
fn still(name: &str, tier: u32, px: u32) -> Option<Arc<Still>> {
    let key = (name.to_owned(), tier, px);
    if let Some((_, layers)) = KEPT.lock().unwrap_or_else(PoisonError::into_inner).as_ref().filter(|(k, _)| *k == key) {
        return Some(layers.clone());
    }
    let parts = parts(name, tier, px as usize)?;
    let layers = Arc::new(Still { under: finish(&parts.under, px as usize), foot: finish(&parts.foot, px as usize) });
    *KEPT.lock().unwrap_or_else(PoisonError::into_inner) = Some((key, layers.clone()));
    Some(layers)
}

fn paint_of(color: Rgb, alpha: f32) -> tiny_skia::Paint<'static> {
    let mut paint = tiny_skia::Paint::default();
    paint.set_color_rgba8(color[0], color[1], color[2], (alpha * 255.0).clamp(0.0, 255.0) as u8);
    paint.anti_alias = true;
    paint
}

/// One moment of the big badge turning: the kept layers, and between them the
/// head drawn straight at its size.
fn frame(name: &str, tier: u32, px: u32, (turn, shine): (f32, f32)) -> Option<Vec<u8>> {
    let head = ART.heads.get(name)?;
    let layers = still(name, tier, px)?;
    let size = IntSize::from_wh(px, px)?;
    let mut picture = Pixmap::from_vec(layers.under.clone(), size)?;
    let side = px as usize;
    let (scale, middle) = head_place(head, side);
    let (sin, cos) = turn.sin_cos();
    let faces: Vec<_> = head
        .big
        .iter()
        .filter_map(|face| {
            let turned: Vec<[f32; 3]> = face.points.iter().map(|&[x, y, z]| [x * cos + z * sin, y, z * cos - x * sin]).collect();
            let mut path = PathBuilder::new();
            for (i, p) in turned.iter().enumerate() {
                let (x, y) = (middle[0] + p[0] * scale, middle[1] + p[1] * scale);
                if i == 0 {
                    path.move_to(x, y);
                } else {
                    path.line_to(x, y);
                }
            }
            path.close();
            let color = if face.kind == Kind::Lit { shade(face.color, &turned) } else { face.color };
            Some((path.finish()?, color, face.kind == Kind::Glow))
        })
        .collect();
    let stroke = |width: f32| tiny_skia::Stroke { width, line_join: LineJoin::Bevel, ..Default::default() };
    let on = Transform::identity();
    // The outline: every face's edge in ink, under all of them.
    let ink = paint_of(INK, 1.0);
    let line = stroke(px as f32 * 0.012 * 1.6);
    let mut all = PathBuilder::new();
    for (path, ..) in &faces {
        all.push_path(path);
    }
    picture.stroke_path(&all.finish()?, &ink, &line, on, None);
    // A hair of each face's own colour closes the seam to its neighbour.
    let seam = stroke(0.8);
    for (path, color, _) in &faces {
        let paint = paint_of(*color, 1.0);
        picture.fill_path(path, &paint, FillRule::EvenOdd, on, None);
        picture.stroke_path(path, &paint, &seam, on, None);
    }
    for (path, color, _) in faces.iter().filter(|f| f.2) {
        for (reach, strength) in [(0.05, 0.12), (0.028, 0.2), (0.012, 0.35)] {
            picture.stroke_path(path, &paint_of(*color, strength * shine), &stroke(px as f32 * reach), on, None);
        }
        picture.fill_path(path, &paint_of(mix(*color, [255; 3], (0.35 * shine).clamp(0.0, 1.0)), 1.0), FillRule::EvenOdd, on, None);
    }
    let mut out = picture.take();
    for (to, from) in out.as_chunks_mut::<4>().0.iter_mut().zip(layers.foot.as_chunks::<4>().0) {
        let rest = 255 - u16::from(from[3]);
        if rest < 255 {
            for (t, f) in to.iter_mut().zip(from) {
                *t = (u16::from(*f) + (u16::from(*t) * rest + 127) / 255).min(255) as u8;
            }
        }
    }
    Some(out)
}

/// What a badge's first drawing came to, by what and how large. `None`: a
/// thread is at it. Taken out once it is a texture.
type Ahead = HashMap<(String, u32), Option<Vec<u8>>>;
static AHEAD: LazyLock<Mutex<Ahead>> = LazyLock::new(Mutex::default);

/// Do `make` on a thread of its own, once, and draw again when it is there: a
/// large badge takes a few hundred ms, too long to hold up a frame.
fn ahead(ctx: &eframe::egui::Context, key: &str, side: u32, make: impl FnOnce() -> Option<Vec<u8>> + Send + 'static) -> Option<Vec<u8>> {
    let id = (key.to_owned(), side);
    let mut all = AHEAD.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(known) = all.get_mut(&id) {
        known.as_ref()?;
        return all.remove(&id).flatten();
    }
    all.insert(id.clone(), None);
    drop(all);
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let made = make().unwrap_or_default();
        AHEAD.lock().unwrap_or_else(PoisonError::into_inner).insert(id, Some(made));
        ctx.request_repaint();
    });
    None
}

/// Paint the badge in the square `rect`; nothing for the moment its first
/// drawing takes. `time`: the big one's head turns and its eyes glow up and
/// down (only the Master's should).
pub fn paint(painter: &Painter, rect: Rect, name: &'static str, tier: u32, time: Option<f64>) {
    let size = rect.width().min(rect.height());
    let rect = Rect::from_center_size(rect.center(), vec2(size, size));
    if size < 1.0 || !painter.clip_rect().intersects(rect) {
        return;
    }
    let small = size < SMALL;
    let key = format!("badge/{name}/{tier}/{small}");
    let ctx = painter.ctx();
    let side = sprite::pixels(painter, rect)[0];
    match time.filter(|_| !small) {
        Some(time) => {
            if !still_kept(name, tier, side) {
                ahead(ctx, &format!("{key}/still"), side, move || still(name, tier, side).map(|_| Vec::new()));
                return;
            }
            let step = (time.max(0.0) * FRAMES) as u64 % LOOP;
            sprite::paint_moving(painter, &key, &step.to_string(), 0.0, rect, Pose::default(), |[side, _]| frame(name, tier, side, moment(step)));
        }
        None => {
            let mut made = None;
            if !sprite::has(ctx, &key, [side, side]) {
                made = ahead(ctx, &key, side, move || render(name, tier, side, small));
                if made.is_none() {
                    return;
                }
            }
            sprite::paint_pixels(painter, &key, 0.0, rect, Pose::default(), |[side, _]| made.or_else(|| render(name, tier, side, small)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TIERS: [u32; 4] = [1, 10, 25, 50];

    #[test]
    fn every_beast_and_tier_draws_at_every_size_the_same_each_time() {
        for name in BEASTS {
            for tier in TIERS {
                for side in [16u32, 20, 24, 160, 320] {
                    let small = (side as f32) < SMALL;
                    let draw = || render(name, tier, side, small).unwrap();
                    let pixels = draw();
                    assert_eq!(pixels.len(), (side * side * 4) as usize);
                    let solid = pixels.as_chunks::<4>().0.iter().filter(|p| p[3] > 200).count();
                    assert!(solid * 4 > (side * side) as usize, "{name} {tier} {side}: {solid}");
                    assert!(pixels.as_chunks::<4>().0.iter().all(|p| p[..3].iter().all(|c| *c <= p[3])), "premultiplied");
                    // The big one is inside its square: nothing is cut off at an edge.
                    if !small {
                        let last = side - 1;
                        let edge = (0..side).flat_map(|i| [(i, 0), (i, last), (0, i), (last, i)]);
                        for (x, y) in edge {
                            let a = pixels[((y * side + x) * 4 + 3) as usize];
                            assert!(a < 128, "{name} {tier} {side}: cut off at {x},{y}");
                        }
                    }
                    // Twice for the sizes beside names; the big ones take longer.
                    if small {
                        assert!(draw() == pixels, "{name} {tier} {side}");
                    }
                }
            }
        }
        assert!(render("fenrir", 50, 160, false) == render("fenrir", 50, 160, false));
    }

    #[test]
    fn the_head_turns_and_comes_round_again() {
        let at = |step| frame("walrus", 50, 160, moment(step)).unwrap();
        assert!(at(0) != at(12) && at(12) == at(12));
        assert!(moment(LOOP).0.abs() < 1e-5 && moment(0).0 == 0.0);
    }

    #[test]
    fn levels_have_their_frames_and_the_file_has_them_all() {
        assert_eq!([1, 9, 10, 24, 25, 49, 50].map(|l| tier(l, false)), [1, 1, 10, 10, 25, 25, 50]);
        assert_eq!(tier(1, true), 50);
        assert_eq!((beast(0), beast(9), beast(10), beast(99)), ("ice", "fenrir", "walrus", "walrus"));
        assert!(TIERS.iter().all(|t| !ART.feet[t].1.is_empty()));
        for (name, head) in &ART.heads {
            assert!(!head.big.is_empty() && !head.tiny.is_empty() && TIERS.iter().all(|t| head.frames.contains_key(t)), "{name}");
        }
    }

    #[test]
    fn no_beast_is_missing_its_drawing() {
        let missing: Vec<_> = BEASTS.into_iter().filter(|b| !ART.heads.contains_key(b)).collect();
        assert!(missing.is_empty(), "no drawing yet: {missing:?}");
    }

    /// A sheet of them, to look at: `BANADA_BADGE_SHEET=<file.png>`.
    #[test]
    #[ignore = "writes a picture"]
    fn badge_sheet() {
        let Ok(path) = std::env::var("BANADA_BADGE_SHEET") else { return };
        let names = BEASTS;
        let (cell, wide) = (320, 320 * 4 + 160);
        let high = cell * names.len();
        let mut sheet = vec![[7u8, 11, 31, 255]; wide * high];
        let mut put = |pixels: Vec<u8>, side: usize, left: usize, top: usize| {
            for (i, p) in pixels.as_chunks::<4>().0.iter().enumerate() {
                let to = &mut sheet[(top + i / side) * wide + left + i % side];
                for c in 0..3 {
                    to[c] = (u16::from(p[c]) + u16::from(to[c]) * u16::from(255 - p[3]) / 255).min(255) as u8;
                }
            }
        };
        for (row, name) in names.iter().enumerate() {
            for (column, tier) in TIERS.into_iter().enumerate() {
                put(render(name, tier, 320, false).unwrap(), 320, column * cell, row * cell);
                for (n, side) in [16u32, 20, 24].into_iter().enumerate() {
                    put(render(name, tier, side, true).unwrap(), side as usize, cell * 4 + 20 + n * 40, row * cell + 20 + column * 40);
                }
            }
        }
        if let Ok(path) = std::env::var("BANADA_BADGE_TURN") {
            let pictures = [render("walrus", 50, 480, false), frame("walrus", 50, 480, moment(0)), frame("walrus", 50, 480, moment(12))];
            let mut strip = vec![[7u8, 11, 31, 255]; 1440 * 480];
            for (n, pixels) in pictures.into_iter().enumerate() {
                for (i, p) in pixels.unwrap().as_chunks::<4>().0.iter().enumerate() {
                    let to = &mut strip[i / 480 * 1440 + n * 480 + i % 480];
                    for c in 0..3 {
                        to[c] = (u16::from(p[c]) + u16::from(to[c]) * u16::from(255 - p[3]) / 255).min(255) as u8;
                    }
                }
            }
            let file = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
            let mut png = png::Encoder::new(file, 1440, 480);
            png.set_color(png::ColorType::Rgba);
            png.set_depth(png::BitDepth::Eight);
            png.write_header().unwrap().write_image_data(strip.as_flattened()).unwrap();
        }
        let file = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
        let mut png = png::Encoder::new(file, wide as u32, high as u32);
        png.set_color(png::ColorType::Rgba);
        png.set_depth(png::BitDepth::Eight);
        png.write_header().unwrap().write_image_data(sheet.as_flattened()).unwrap();
    }

    /// How long a badge takes, in a release build:
    /// `cargo test --release -p banada-ui badge_speed -- --ignored --nocapture`.
    #[test]
    #[ignore = "a measurement"]
    fn badge_speed() {
        let time = |draw: &dyn Fn(u64)| {
            let start = std::time::Instant::now();
            (0..LOOP).for_each(draw);
            start.elapsed().as_secs_f64() * 1000.0 / LOOP as f64
        };
        LazyLock::force(&ART);
        for name in BEASTS {
            let first = std::time::Instant::now();
            assert!(render(name, 50, 480, false).is_some());
            println!("{name}: first draw at 480 px {:.1} ms", first.elapsed().as_secs_f64() * 1000.0);
        }
        let first = std::time::Instant::now();
        assert!(frame("walrus", 50, 480, moment(0)).is_some());
        println!("the Master's first frame at 480 px, its still layers with it: {:.1} ms", first.elapsed().as_secs_f64() * 1000.0);
        println!("a Master frame at 480 px: {:.2} ms", time(&|step| assert!(frame("walrus", 50, 480, moment(step)).is_some())));
    }
}
