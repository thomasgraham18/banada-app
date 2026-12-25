//! The level badges: a neon face in a square frame, one for each prestige. The
//! frame gets richer with the prestige and lights up with the level. A Master
//! who opened an envelope has a black one. Their colours are their own in
//! every theme.
//!
//! The faces are `assets/badges.txt`: `face <name>`, then its lines in order,
//! `m|s <colour> <width> <fill or -> <path>`. `m` is drawn again mirrored, and
//! a path has absolute M, L, Q, C and Z. The whole badge is 100 units across.

use std::{collections::HashMap, sync::LazyLock};

use banada_core::{
    buddy::Standing,
    ranks::{Branch, Envelope},
};
use eframe::egui::{pos2, vec2, Color32, Painter, Rect};
use resvg::tiny_skia::{FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Stroke, Transform};

use crate::{
    fit::LEAST_TEXT,
    fonts::mono_bold,
    sprite::{self, Pose},
};

/// The beast of each prestige, from none to the last (the Master's).
const BEASTS: [&str; 11] = ["ice", "yeti", "mothman", "minotaur", "griffin", "cerberus", "kraken", "megalodon", "dragon", "fenrir", "walrus"];

/// Under this many points only the face is drawn.
pub const SMALL: f32 = 40.0;

/// How far the glow reaches past the badge's square, in units.
const GLOW: f32 = 4.0;

/// Which badge it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Badge {
    face: &'static str,
    /// 0 to 10.
    prestige: u32,
    /// The level its lights came on at: 1, 10, 25 or 50.
    lights: u32,
}

impl Badge {
    /// The beast of `prestige` with the lights of `level`.
    pub fn new(prestige: u32, level: u32) -> Badge {
        let prestige = prestige.min(Standing::PRESTIGES);
        let lights = match level {
            _ if prestige == Standing::PRESTIGES => 50,
            50.. => 50,
            25.. => 25,
            10.. => 10,
            _ => 1,
        };
        Badge { face: BEASTS[prestige as usize], prestige, lights }
    }

    /// What `standing` has: for a Master with an opened envelope, the black
    /// badge of the unit in it.
    pub fn of(standing: &Standing, branch: Branch) -> Badge {
        let badge = Badge::new(standing.prestige, standing.level);
        let unit = standing.envelope.filter(|_| badge.prestige == Standing::PRESTIGES).map(|envelope| match (envelope, branch) {
            (Envelope::Maple, _) => "jtf2",
            (Envelope::Eagle, Branch::Army) => "delta",
            (Envelope::Eagle, Branch::Marines) => "recon",
            (Envelope::Eagle, Branch::Navy) => "seals",
            (Envelope::Eagle, Branch::AirForce) => "soar",
        });
        Badge { face: unit.unwrap_or(badge.face), ..badge }
    }

    fn black(self) -> bool {
        !BEASTS.contains(&self.face)
    }

    /// How rich the frame is, 0 to 3.
    fn frame(self) -> usize {
        match self.prestige {
            0..=3 => 0,
            4..=6 => 1,
            7..=9 => 2,
            _ => 3,
        }
    }

    /// The colour of its frame.
    fn color(self) -> Rgb {
        match self.prestige {
            0 => LINE,
            1 => [0x8f, 0xb6, 0xff],
            2 => [0xb4, 0x9c, 0xff],
            3 => [0xff, 0xb3, 0x6b],
            4 => [0xb9, 0xec, 0x7d],
            5 => [0xff, 0x6a, 0x5c],
            6 => [0xff, 0x7f, 0xb8],
            7 => [0x4f, 0x9b, 0xff],
            8 => [0x7f, 0xf0, 0xff],
            9 => [0x5e, 0xf2, 0xc2],
            _ => GOLD,
        }
    }

    /// Its number: where the middle is, how tall, how wide at most, and its
    /// colour.
    fn number(self) -> (f32, f32, f32, Rgb) {
        if self.black() {
            return (78.5, 22.0, 74.0, EDGE);
        }
        let color = match self.prestige {
            0 => SNOW,
            Standing::PRESTIGES.. => GOLD,
            _ => WARM,
        };
        match self.frame() {
            0 => (82.5, 24.0, 80.0, color),
            1 => (79.0, 22.0, 80.0, color),
            _ => (77.5, 22.0, 74.0, color),
        }
    }
}

type Rgb = [u8; 3];

const GROUND: Rgb = [0x07, 0x0b, 0x1f];
const LINE: Rgb = [0x5d, 0x67, 0x92];
const GOLD: Rgb = [0xff, 0xd3, 0x6b];
const WARM: Rgb = [0xff, 0xf3, 0xe0];
const SNOW: Rgb = [0xdf, 0xe8, 0xff];
/// The thin light round a black badge.
const EDGE: Rgb = [0xaa, 0xb6, 0xe0];

/// `a` over `b`, `t` of it.
fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| (f32::from(a[i]) * t + f32::from(b[i]) * (1.0 - t)).round() as u8)
}

struct Line {
    path: Path,
    mirrored: bool,
    color: Rgb,
    width: f32,
    fill: Option<Rgb>,
}

static FACES: LazyLock<HashMap<&'static str, Vec<Line>>> = LazyLock::new(|| {
    let mut faces: HashMap<_, Vec<Line>> = HashMap::new();
    let mut name = "";
    for line in include_str!("../assets/badges.txt").lines() {
        match line.strip_prefix("face ") {
            Some(next) => name = next,
            // A line that can't be read is left out.
            None => faces.entry(name).or_default().extend(read_line(line)),
        }
    }
    faces
});

fn read_line(line: &str) -> Option<Line> {
    let mut words = line.splitn(5, ' ');
    let color = |word: &str| {
        let n = u32::from_str_radix(word, 16).ok()?;
        Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
    };
    let mirrored = words.next()? == "m";
    let ink = color(words.next()?)?;
    let width = words.next()?.parse().ok()?;
    let fill = color(words.next()?);
    Some(Line { path: path(words.next()?)?, mirrored, color: ink, width, fill })
}

/// A path with a space between all its letters and numbers.
fn path(text: &str) -> Option<Path> {
    let mut to = PathBuilder::new();
    let mut words = text.split_ascii_whitespace();
    while let Some(letter) = words.next() {
        let mut next = || words.next()?.parse::<f32>().ok();
        match letter {
            "M" => to.move_to(next()?, next()?),
            "L" => to.line_to(next()?, next()?),
            "Q" => to.quad_to(next()?, next()?, next()?, next()?),
            "C" => to.cubic_to(next()?, next()?, next()?, next()?, next()?, next()?),
            "Z" => to.close(),
            _ => return None,
        }
    }
    to.finish()
}

/// A square with round corners, `edge` units inside the whole.
fn square(to: &mut PathBuilder, edge: f32, round: f32) {
    let (a, b) = (edge, 100.0 - edge);
    to.move_to(a + round, a);
    to.line_to(b - round, a);
    to.quad_to(b, a, b, a + round);
    to.line_to(b, b - round);
    to.quad_to(b, b, b - round, b);
    to.line_to(a + round, b);
    to.quad_to(a, b, a, b - round);
    to.line_to(a, a + round);
    to.quad_to(a, a, a + round, a);
    to.close();
}

fn squares(all: &[(f32, f32)]) -> Option<Path> {
    let mut to = PathBuilder::new();
    all.iter().for_each(|&(edge, round)| square(&mut to, edge, round));
    to.finish()
}

/// Six short lines on each side, from the outer line to `inner`: bricks.
fn bricks(inner: f32) -> Option<Path> {
    let mut to = PathBuilder::new();
    for i in 0..6 {
        let at = 14.0 + i as f32 * 14.4;
        for (a, b) in [(3.0, inner), (97.0, 100.0 - inner)] {
            to.move_to(at, a);
            to.line_to(at, b);
            to.move_to(a, at);
            to.line_to(b, at);
        }
    }
    to.finish()
}

/// The picture being drawn, and how its units go on the pixels.
struct Canvas {
    pixels: Pixmap,
    unit: Transform,
}

impl Canvas {
    fn paint(color: Rgb, alpha: f32) -> Paint<'static> {
        let mut paint = Paint::default();
        paint.set_color_rgba8(color[0], color[1], color[2], (alpha.clamp(0.0, 1.0) * 255.0).round() as u8);
        paint
    }

    fn fill(&mut self, path: &Path, color: Rgb, at: Transform) {
        self.pixels.fill_path(path, &Self::paint(color, 1.0), FillRule::EvenOdd, at.post_concat(self.unit), None);
    }

    fn line(&mut self, path: &Path, color: Rgb, width: f32, alpha: f32, at: Transform) {
        let stroke = Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
        self.pixels.stroke_path(path, &Self::paint(color, alpha), &stroke, at.post_concat(self.unit), None);
    }

    /// A line of light: two wider, fainter ones under it, `glow` strong.
    fn neon(&mut self, path: &Path, color: Rgb, width: f32, fill: Option<Rgb>, glow: f32, at: Transform) {
        if glow > 0.0 {
            self.line(path, color, width * 4.2, 0.07 * glow, at);
            self.line(path, color, width * 2.4, 0.15 * glow, at);
        }
        if let Some(fill) = fill {
            self.fill(path, fill, at);
        }
        self.line(path, color, width, 1.0, at);
    }

    /// The face `scale` large with its own middle (`from`) at `to`; its lines
    /// `bold` times as wide.
    fn face(&mut self, name: &str, from: f32, to: f32, scale: f32, bold: f32, glow: f32) {
        let at = Transform::from_translate(-50.0, -from).post_scale(scale, scale).post_translate(50.0, to);
        for line in FACES.get(name).into_iter().flatten() {
            let mirror = Transform::from_row(-1.0, 0.0, 0.0, 1.0, 100.0, 0.0);
            for side in [Some(Transform::identity()), line.mirrored.then_some(mirror)].into_iter().flatten() {
                self.neon(&line.path, line.color, line.width * bold, line.fill, glow, side.post_concat(at));
            }
        }
    }
}

/// How a badge is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Form {
    /// With room for a number in its foot.
    Numbered,
    /// The face alone in the frame, larger.
    Bare,
    /// The face without a frame, beside a name.
    Small,
    /// `Small` on a dark tile, for a light page.
    SmallOnLight,
}

/// `side` pixels square with the glow's room, premultiplied RGBA. The number is
/// not in it.
fn render(badge: Badge, form: Form, side: u32) -> Option<Vec<u8>> {
    // Drawn larger, so that thin lines come out smooth and even. A large one
    // is smooth by itself.
    let times = match side {
        0..=128 => 4,
        129..=320 => 2,
        _ => 1,
    };
    let large = side * times;
    let scale = large as f32 / (100.0 + 2.0 * GLOW);
    let mut canvas = Canvas { pixels: Pixmap::new(large, large)?, unit: Transform::from_translate(GLOW, GLOW).post_scale(scale, scale) };
    match form {
        Form::Small | Form::SmallOnLight => small(&mut canvas, badge, form == Form::SmallOnLight)?,
        _ if badge.black() => black(&mut canvas, badge, form == Form::Bare)?,
        _ => framed(&mut canvas, badge, form == Form::Bare)?,
    }
    Some(shrink(canvas.pixels.data(), side as usize, times as usize))
}

fn small(canvas: &mut Canvas, badge: Badge, light: bool) -> Option<()> {
    let still = Transform::identity();
    if badge.black() || light {
        let tile = squares(&[(1.8, 14.0)])?;
        canvas.fill(&tile, if badge.black() { [0; 3] } else { GROUND }, still);
        canvas.line(&tile, if badge.black() { EDGE } else { badge.color() }, 3.6, 1.0, still);
        canvas.face(badge.face, 40.0, 50.0, 1.12, 1.4, 0.0);
    } else {
        canvas.face(badge.face, 40.0, 50.0, 1.42, 1.5, 0.0);
    }
    Some(())
}

/// Mr. Walrus in the dark, with one thing lit.
fn black(canvas: &mut Canvas, badge: Badge, bare: bool) -> Option<()> {
    let still = Transform::identity();
    let outer = squares(&[(3.0, 11.0)])?;
    canvas.fill(&outer, [0; 3], still);
    canvas.line(&bricks(9.0)?, EDGE, 0.8, 0.3, still);
    canvas.line(&squares(&[(9.0, 7.0)])?, EDGE, 0.8, 0.4, still);
    canvas.line(&outer, EDGE, 3.6, 0.12, still);
    canvas.line(&outer, EDGE, 1.1, 1.0, still);
    let (at, scale) = if bare { (50.0, 1.04) } else { (38.0, 0.84) };
    canvas.face(badge.face, 39.5, at, scale, 1.0, 1.0);
    Some(())
}

fn framed(canvas: &mut Canvas, badge: Badge, bare: bool) -> Option<()> {
    let still = Transform::identity();
    let (frame, color) = (badge.frame(), badge.color());
    let gold = frame == 3;
    let outer = squares(&[(3.0, 11.0)])?;
    canvas.fill(&outer, mix(color, GROUND, if gold { 0.13 } else { 0.07 }), still);
    if frame > 0 {
        let inner = if frame == 1 { 7.5 } else { 9.0 };
        let round = 11.0 - (inner - 3.0) * 0.6;
        if frame > 1 {
            canvas.fill(&squares(&[(3.0, 11.0), (inner, round)])?, mix(color, GROUND, if gold { 0.62 } else { 0.3 }), still);
            let (ink, width) = if gold { (GROUND, 1.6) } else { (color, 1.2) };
            canvas.line(&bricks(inner)?, ink, width, 1.0, still);
        }
        canvas.line(&squares(&[(inner, round)])?, color, 1.2, 1.0, still);
    }
    let (width, glow) = if frame == 0 { (1.8, 0.6) } else { (2.2, 1.0 + frame as f32 * 0.4) };
    canvas.neon(&outer, color, width, None, glow, still);

    // Level 10 lights the lower corners, 25 all four, and 50 puts a stud on
    // every side.
    let corner = path("M 3 21 L 3 14 Q 3 3 14 3 L 21 3")?;
    let lit = if gold { WARM } else { mix(WARM, color, 0.75) };
    for (from, right, down) in [(10, false, true), (10, true, true), (25, false, false), (25, true, false)] {
        if badge.lights >= from {
            let turn = |other: bool| if other { (-1.0, 100.0) } else { (1.0, 0.0) };
            let ((sx, x), (sy, y)) = (turn(right), turn(down));
            canvas.neon(&corner, lit, 3.4, None, 1.0, Transform::from_row(sx, 0.0, 0.0, sy, x, y));
        }
    }
    if badge.lights >= 50 {
        let stud = path("M -5 0 L 0 -5 L 5 0 L 0 5 Z")?;
        for (x, y) in [(50.0, 3.0), (50.0, 97.0), (3.0, 50.0), (97.0, 50.0)] {
            let at = Transform::from_translate(x, y);
            canvas.fill(&stud, WARM, at);
            canvas.line(&stud, GROUND, 1.4, 1.0, at);
        }
    }
    let (at, scale) = match (bare, frame) {
        (true, 0 | 1) => (50.0, 1.1),
        (true, _) => (50.0, 1.04),
        (false, 0) => (39.0, 0.93),
        (false, 1) => (38.0, 0.86),
        (false, _) => (38.0, 0.84),
    };
    canvas.face(badge.face, 39.0, at, scale, 1.0, 1.0);
    Some(())
}

/// Each `times` by `times` pixels as one.
fn shrink(large: &[u8], side: usize, times: usize) -> Vec<u8> {
    let mut sums = vec![0u32; side * side * 4];
    for (y, row) in large.chunks_exact(side * times * 4).enumerate() {
        let to = &mut sums[y / times * side * 4..][..side * 4];
        for (to, from) in to.as_chunks_mut::<4>().0.iter_mut().zip(row.chunks_exact(times * 4)) {
            for pixel in from.as_chunks::<4>().0 {
                to.iter_mut().zip(pixel).for_each(|(to, from)| *to += u32::from(*from));
            }
        }
    }
    let all = (times * times) as u32;
    sums.into_iter().map(|sum| ((sum + all / 2) / all) as u8).collect()
}

/// Paint the badge in the middle of `rect`, as large as fits. `number` stands
/// in its foot; leave it out where the level is said beside the badge, and the
/// face fills the frame.
pub fn paint(painter: &Painter, rect: Rect, badge: Badge, number: Option<u32>) {
    let size = rect.width().min(rect.height());
    let rect = Rect::from_center_size(rect.center(), vec2(size, size));
    if size < 1.0 || !painter.clip_rect().intersects(rect) {
        return;
    }
    // A Master's number can be long. It shrinks to fit, and is left out where
    // that would be too small to read.
    let (middle, tall, wide, color) = badge.number();
    let unit = size / 100.0;
    let color = Color32::from_rgb(color[0], color[1], color[2]);
    let number = number.filter(|_| size >= SMALL).and_then(|n| {
        let lay = |tall: f32| painter.layout_no_wrap(n.to_string(), mono_bold(tall), color);
        let whole = lay(tall * unit);
        let tall = tall * unit * (wide * unit / whole.size().x).min(1.0);
        (tall >= LEAST_TEXT).then(|| lay(tall))
    });
    let form = match number {
        _ if size < SMALL && crate::look().light => Form::SmallOnLight,
        _ if size < SMALL => Form::Small,
        Some(_) => Form::Numbered,
        None => Form::Bare,
    };
    let key = format!("badge/{}/{}/{form:?}", badge.face, badge.lights);
    sprite::paint_pixels(painter, &key, GLOW * unit, rect, Pose::default(), |[side, _]| render(badge, form, side));
    if let Some(number) = number {
        let at = pos2(rect.center().x, rect.top() + middle * unit);
        painter.galley(at - number.size() / 2.0, number, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEVELS: [u32; 4] = [1, 10, 25, 50];

    fn units() -> Vec<Badge> {
        let master = |envelope| Standing { level: 50, prestige: 10, envelope: Some(envelope), ..Standing::default() };
        let mut all: Vec<_> = Branch::ALL.into_iter().map(|branch| Badge::of(&master(Envelope::Eagle), branch)).collect();
        all.push(Badge::of(&master(Envelope::Maple), Branch::Navy));
        all
    }

    fn all() -> Vec<Badge> {
        (0..=Standing::PRESTIGES).flat_map(|p| LEVELS.map(|level| Badge::new(p, level))).chain(units()).collect()
    }

    #[test]
    fn every_badge_draws_whole_and_even() {
        for badge in all() {
            for (form, side) in [(Form::Numbered, 160), (Form::Bare, 97), (Form::Small, 19), (Form::SmallOnLight, 28)] {
                let pixels = render(badge, form, side).unwrap();
                assert_eq!(pixels.len(), (side * side * 4) as usize);
                assert!(pixels.as_chunks::<4>().0.iter().all(|p| p[..3].iter().all(|c| *c <= p[3])), "premultiplied");
                let alpha = |x: u32, y: u32| pixels[((y * side + x) * 4 + 3) as usize];
                let solid = pixels.as_chunks::<4>().0.iter().filter(|p| p[3] > 90).count();
                assert!(solid > (side * side / 10) as usize, "{badge:?} {form:?}: {solid}");
                if matches!(form, Form::Numbered | Form::Bare) {
                    for i in 0..side {
                        for (x, y) in [(i, 0), (i, side - 1), (0, i), (side - 1, i)] {
                            assert!(alpha(x, y) < 20, "{badge:?} {form:?}: cut off at {x},{y}");
                        }
                        // The frame stands in the middle of its square.
                        let (left, right) = (alpha(i, side / 2), alpha(side - 1 - i, side / 2));
                        assert!(left.abs_diff(right) < 8, "{badge:?} {form:?} at {i}");
                    }
                }
            }
        }
    }

    #[test]
    fn who_has_which() {
        assert_eq!([1, 9, 10, 24, 25, 49, 50].map(|l| Badge::new(3, l).lights), [1, 1, 10, 10, 25, 25, 50]);
        assert_eq!(Badge::new(10, 1).lights, 50, "a Master has every light");
        assert_eq!([0, 9, 10, 99].map(|p| Badge::new(p, 1).face), ["ice", "fenrir", "walrus", "walrus"]);
        assert_eq!(units().iter().map(|b| b.face).collect::<Vec<_>>(), ["delta", "recon", "seals", "soar", "jtf2"]);
        // An envelope counts for a Master only.
        let early = Standing { level: 50, prestige: 9, envelope: Some(Envelope::Eagle), ..Standing::default() };
        assert_eq!(Badge::of(&early, Branch::Army), Badge::new(9, 50));
    }

    #[test]
    fn the_file_has_every_line_of_every_face() {
        let lines = include_str!("../assets/badges.txt").lines().filter(|l| !l.starts_with("face ")).count();
        assert_eq!(FACES.values().map(Vec::len).sum::<usize>(), lines);
        assert!(all().iter().all(|b| FACES.contains_key(b.face)));
    }

    /// A sheet of them, to look at: `BANADA_BADGE_SHEET=<file.png>`. With it
    /// comes how long they took.
    #[test]
    #[ignore = "writes a picture"]
    fn badge_sheet() {
        let Ok(path) = std::env::var("BANADA_BADGE_SHEET") else { return };
        let (rows, cell) = (all(), 320);
        let forms = [(Form::Numbered, 300), (Form::Bare, 300), (Form::Numbered, 84), (Form::Bare, 84), (Form::Bare, 55), (Form::Small, 28), (Form::Small, 19), (Form::SmallOnLight, 19)];
        let mut sheet = Pixmap::new(cell * forms.len() as u32, cell * rows.len() as u32).unwrap();
        sheet.fill(resvg::tiny_skia::Color::from_rgba8(GROUND[0], GROUND[1], GROUND[2], 255));
        let start = std::time::Instant::now();
        for (y, badge) in rows.iter().enumerate() {
            for (x, (form, side)) in forms.into_iter().enumerate() {
                let picture = Pixmap::from_vec(render(*badge, form, side).unwrap(), resvg::tiny_skia::IntSize::from_wh(side, side).unwrap()).unwrap();
                let at = [x, y].map(|n| n as i32 * cell as i32 + (cell - side) as i32 / 2);
                sheet.draw_pixmap(at[0], at[1], picture.as_ref(), &Default::default(), Transform::identity(), None);
            }
        }
        println!("{} pictures in {:?}", rows.len() * forms.len(), start.elapsed());
        let start = std::time::Instant::now();
        assert!(render(Badge::new(10, 50), Form::Numbered, 920).is_some());
        println!("one at 920 pixels in {:?}", start.elapsed());
        sheet.save_png(path).unwrap();
    }
}
