//! The Mods page's things, painted as flat stickers: a crate for a mod, a
//! cartridge for a game and the toolbox the crates go into. Mods and games have
//! no pictures of their own, so each takes its colour from its id.
//!
//! Points are written on the drawings' own boards (260 or 200 square). Like a
//! sticker's pixels they keep their colours in every theme.

use eframe::egui::{
    emath::Rot2, epaint::TextShape, vec2, Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, Vec2,
};

use crate::script;

const NAVY: Color32 = Color32::from_rgb(0x1d, 0x2a, 0x5e);
const INK: Color32 = Color32::from_rgb(0x14, 0x20, 0x4f);
const CREAM: Color32 = Color32::from_rgb(0xff, 0xf3, 0xe0);
/// The rim of a crate that isn't in the game, and of a game not picked.
const RESTING: Color32 = Color32::from_rgb(0x78, 0x86, 0xc4);
const RESTING_CART: Color32 = Color32::from_rgb(0x5a, 0x68, 0xa8);
const IN: Color32 = Color32::from_rgb(0x5e, 0xf2, 0xb8);
const NEWER: Color32 = Color32::from_rgb(0xff, 0xb4, 0x6b);

/// Top, left side and right side of each colour a crate comes in.
const CRATES: [[Color32; 3]; 6] = [
    [rgb(0xc9b8ff), rgb(0xa48bf5), rgb(0x8266da)],
    [rgb(0xffc2dd), rgb(0xff8fbd), rgb(0xd9679a)],
    [rgb(0xffdca8), rgb(0xf7b267), rgb(0xd98f45)],
    [rgb(0xb8f3ff), rgb(0x74cfe8), rgb(0x4fa6cc)],
    [rgb(0xc8f5c0), rgb(0x86d989), rgb(0x5db56b)],
    [rgb(0xffc4b5), rgb(0xff9580), rgb(0xdb6f5f)],
];
const GAMES: [Color32; 6] = [rgb(0x7ff0ff), rgb(0xff7fc0), rgb(0xffb36b), rgb(0x5ef2b8), rgb(0xc9b8ff), rgb(0xffd98a)];

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// The same for the same id in every run and version (FNV-1a).
fn pick(id: &str) -> usize {
    let hash = id.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193));
    hash as usize % 6
}

/// A game's colour: its cartridge, its sign.
pub fn game_color(id: &str) -> Color32 {
    GAMES[pick(id)]
}

/// The light colour of a mod's crate.
pub fn crate_color(id: &str) -> Color32 {
    CRATES[pick(id)][0]
}

/// Where and how a drawing goes on screen.
#[derive(Clone, Copy)]
pub struct Stand {
    /// Where the board's middle goes.
    pub center: Pos2,
    /// The board's width on screen.
    pub width: f32,
    /// Wider and taller than it is, for a thud.
    pub squash: Vec2,
    /// Turned about its middle, radians.
    pub turn: f32,
    pub alpha: f32,
}

impl Stand {
    /// Filling `rect` as it is.
    pub fn in_rect(rect: Rect) -> Self {
        Stand { center: rect.center(), width: rect.width().min(rect.height()), squash: Vec2::splat(1.0), turn: 0.0, alpha: 1.0 }
    }

    fn board<'a>(self, painter: &'a Painter, size: f32) -> Board<'a> {
        Board { painter, stand: self, size, k: self.width / size }
    }
}

struct Board<'a> {
    painter: &'a Painter,
    stand: Stand,
    size: f32,
    k: f32,
}

impl Board<'_> {
    fn at(&self, x: f32, y: f32) -> Pos2 {
        let half = self.size / 2.0;
        let v = vec2(x - half, y - half) * self.k * self.stand.squash;
        self.stand.center + Rot2::from_angle(self.stand.turn) * v
    }

    fn points(&self, points: &[(f32, f32)]) -> Vec<Pos2> {
        points.iter().map(|&(x, y)| self.at(x, y)).collect()
    }

    fn ink(&self, color: Color32) -> Color32 {
        color.gamma_multiply(self.stand.alpha)
    }

    /// A line with round ends and joins, `width` board units wide.
    fn stroke(&self, points: &[(f32, f32)], closed: bool, width: f32, color: Color32) {
        let mut points = self.points(points);
        if closed {
            points.push(points[0]);
        }
        let (width, color) = (width * self.k, self.ink(color));
        for pair in points.windows(2) {
            self.painter.line_segment([pair[0], pair[1]], Stroke::new(width, color));
        }
        for &p in &points {
            self.painter.circle_filled(p, width / 2.0, color);
        }
    }

    /// A filled shape, which may have corners that point inwards.
    fn fill(&self, points: &[(f32, f32)], color: Color32) {
        let mut mesh = Mesh::default();
        let color = self.ink(color);
        for p in self.points(points) {
            mesh.colored_vertex(p, color);
        }
        for [a, b, c] in triangles(points) {
            mesh.add_triangle(a, b, c);
        }
        self.painter.add(Shape::mesh(mesh));
    }

    /// Filled, with a thin line round it that also smooths its edge.
    fn shape(&self, points: &[(f32, f32)], color: Color32, edge: Color32, width: f32) {
        self.fill(points, color);
        self.stroke(points, true, width, edge);
    }

    fn circle(&self, x: f32, y: f32, r: f32, fill: Color32, edge: Color32, width: f32) {
        self.painter.circle(self.at(x, y), r * self.k, self.ink(fill), Stroke::new(width * self.k, self.ink(edge)));
    }
}

/// Ear clipping: the triangles of a simple polygon.
fn triangles(points: &[(f32, f32)]) -> Vec<[u32; 3]> {
    let cross = |a: (f32, f32), b: (f32, f32), c: (f32, f32)| (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
    let area: f32 = (0..points.len()).map(|i| {
        let (a, b) = (points[i], points[(i + 1) % points.len()]);
        a.0 * b.1 - b.0 * a.1
    }).sum();
    let turn = area.signum();
    let mut left: Vec<usize> = (0..points.len()).collect();
    let mut out = Vec::new();
    while left.len() > 2 {
        let n = left.len();
        let ear = (0..n).find(|&i| {
            let (a, b, c) = (left[(i + n - 1) % n], left[i], left[(i + 1) % n]);
            let (pa, pb, pc) = (points[a], points[b], points[c]);
            cross(pa, pb, pc) * turn > 0.0
                && left.iter().filter(|&&p| p != a && p != b && p != c).all(|&p| {
                    let p = points[p];
                    cross(pa, pb, p) * turn < 0.0 || cross(pb, pc, p) * turn < 0.0 || cross(pc, pa, p) * turn < 0.0
                })
        });
        // A shape that crosses itself has no ear: give up on the rest.
        let Some(i) = ear else { break };
        out.push([left[(i + n - 1) % n] as u32, left[i] as u32, left[(i + 1) % n] as u32]);
        left.remove(i);
    }
    out
}

/// Points along a cubic curve, its end left to what follows.
fn curve(from: (f32, f32), a: (f32, f32), b: (f32, f32), to: (f32, f32)) -> impl Iterator<Item = (f32, f32)> {
    (0..10).map(move |i| {
        let t = i as f32 / 10.0;
        let u = 1.0 - t;
        let along = |p: f32, q: f32, r: f32, s: f32| u * u * u * p + 3.0 * u * u * t * q + 3.0 * u * t * t * r + t * t * t * s;
        (along(from.0, a.0, b.0, to.0), along(from.1, a.1, b.1, to.1))
    })
}

fn arc(cx: f32, cy: f32, r: f32, from: f32, to: f32) -> impl Iterator<Item = (f32, f32)> {
    (0..=6).map(move |i| {
        let a = (from + (to - from) * i as f32 / 6.0).to_radians();
        (cx + r * a.cos(), cy + r * a.sin())
    })
}

/// A rectangle with round corners, as points.
fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> Vec<(f32, f32)> {
    arc(x + w - r, y + r, r, 270.0, 360.0)
        .chain(arc(x + w - r, y + h - r, r, 0.0, 90.0))
        .chain(arc(x + r, y + h - r, r, 90.0, 180.0))
        .chain(arc(x + r, y + r, r, 180.0, 270.0))
        .collect()
}

/// What a crate shows: shut while its mod isn't in the game, open with a tick
/// once it is, open with an arrow when a newer one waits.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Crate {
    Shut,
    In,
    Newer,
}

/// A mod's crate on a board of 260.
pub fn paint_crate(painter: &Painter, stand: Stand, id: &str, what: Crate) {
    let b = stand.board(painter, 260.0);
    let [top, left, right] = CRATES[pick(id)];
    let glow = match what {
        Crate::Shut => RESTING,
        Crate::In => IN,
        Crate::Newer => NEWER,
    };
    let lid = if what == Crate::Shut { 58.0 } else { 46.0 };
    let outline = [(130.0, lid), (226.0, 92.0), (226.0, 190.0), (130.0, 230.0), (34.0, 190.0), (34.0, 92.0)];
    for (width, color) in [(26.0, glow), (13.0, NAVY)] {
        b.stroke(&outline, true, width, color);
        b.fill(&outline, color);
    }
    let sides = |b: &Board| {
        b.fill(&[(34.0, 92.0), (130.0, 128.0), (130.0, 230.0), (34.0, 190.0)], left);
        b.fill(&[(226.0, 92.0), (130.0, 128.0), (130.0, 230.0), (226.0, 190.0)], right);
    };
    sides(&b);
    if what == Crate::Shut {
        b.fill(&[(34.0, 92.0), (130.0, 58.0), (226.0, 92.0), (130.0, 128.0)], top);
        b.fill(&[(78.0, 76.0), (98.0, 69.0), (192.0, 104.0), (172.0, 112.0)], Color32::WHITE.gamma_multiply(0.75));
        // Snow that has settled on the lid.
        let snow: Vec<_> = curve((40.0, 90.0), (44.0, 74.0), (70.0, 70.0), (84.0, 76.0))
            .chain(curve((84.0, 76.0), (100.0, 60.0), (124.0, 58.0), (136.0, 64.0)))
            .chain(curve((136.0, 64.0), (118.0, 76.0), (100.0, 76.0), (92.0, 84.0)))
            .chain(curve((92.0, 84.0), (74.0, 80.0), (56.0, 92.0), (40.0, 90.0)))
            .collect();
        b.shape(&snow, Color32::WHITE, Color32::WHITE, 1.5);
    } else {
        b.fill(&[(34.0, 92.0), (130.0, 58.0), (226.0, 92.0), (130.0, 128.0)], rgb(0x26347a));
        b.circle(130.0, 78.0, 33.0, glow, NAVY, 6.0);
        if what == Crate::Newer {
            b.stroke(&[(130.0, 94.0), (130.0, 64.0)], false, 8.0, INK);
            b.stroke(&[(117.0, 76.0), (130.0, 63.0), (143.0, 76.0)], false, 8.0, INK);
        } else {
            b.stroke(&[(115.0, 79.0), (126.0, 90.0), (146.0, 68.0)], false, 8.0, INK);
        }
        sides(&b);
    }
    b.stroke(&[(34.0, 92.0), (130.0, 128.0), (226.0, 92.0)], false, 4.0, NAVY);
    b.stroke(&[(130.0, 128.0), (130.0, 230.0)], false, 4.0, NAVY);
    b.fill(&[(50.0, 150.0), (86.0, 164.0), (86.0, 184.0), (50.0, 170.0)], CREAM);
}

/// A game's cartridge on a board of 200, `letter` on its label; `lit` when
/// it is the one picked.
pub fn paint_cartridge(painter: &Painter, stand: Stand, id: &str, letter: char, lit: bool) {
    let b = stand.board(painter, 200.0);
    let color = game_color(id);
    let body: Vec<_> = arc(156.0, 42.0, 12.0, 270.0, 360.0)
        .chain([(168.0, 150.0), (150.0, 172.0), (50.0, 172.0), (32.0, 150.0)])
        .chain(arc(44.0, 42.0, 12.0, 180.0, 270.0))
        .collect();
    let glow = if lit { color } else { RESTING_CART };
    b.stroke(&body, true, 20.0, glow);
    b.stroke(&body, true, 9.0, NAVY);
    b.fill(&body, rgb(0xdfe6fb));
    b.fill(&[(150.0, 34.0), (164.0, 34.0), (164.0, 148.0), (150.0, 168.0)], rgb(0xa9b6e0));
    b.shape(&rounded(48.0, 50.0, 96.0, 78.0, 9.0), color, NAVY, 5.0);
    b.stroke(&[(56.0, 58.0), (108.0, 58.0)], false, 7.0, Color32::WHITE.gamma_multiply(0.7));
    for x in [64.0, 84.0, 104.0, 124.0] {
        b.stroke(&[(x, 146.0), (x, 164.0)], false, 6.0, NAVY);
    }
    let galley = painter.layout_no_wrap(letter.to_uppercase().collect(), script(56.0 * b.k), b.ink(INK));
    let angle = stand.turn;
    let at = b.at(96.0, 93.0) - Rot2::from_angle(angle) * (galley.size() / 2.0);
    painter.add(TextShape::new(at, galley, b.ink(INK)).with_angle(angle));
}

/// The toolbox on a board of 260.
pub fn paint_toolbox(painter: &Painter, stand: Stand) {
    let b = stand.board(painter, 260.0);
    let case = rounded(34.0, 118.0, 192.0, 104.0, 14.0);
    let grip: Vec<_> = [(92.0, 118.0)]
        .into_iter()
        .chain(arc(106.0, 96.0, 14.0, 180.0, 270.0))
        .chain(arc(154.0, 96.0, 14.0, 270.0, 360.0))
        .chain([(168.0, 118.0)])
        .collect();
    // The spanner standing in it: a handle and an open head.
    let spanner: Vec<_> = [(176.0, 122.0), (196.0, 66.0), (189.0, 56.0), (188.0, 42.0), (193.0, 30.0), (206.0, 22.0), (202.0, 46.0), (216.0, 52.0), (232.0, 34.0), (232.0, 48.0), (228.0, 58.0), (218.0, 67.0), (212.0, 70.0), (194.0, 122.0)].into();
    for (width, color) in [(26.0, rgb(0xffb36b)), (13.0, NAVY)] {
        for part in [&case, &grip, &spanner] {
            b.stroke(part, true, width, color);
            b.fill(part, color);
        }
    }
    let steel = rgb(0xc7d2ee);
    b.shape(&spanner, steel, steel, 1.0);
    b.stroke(&[(190.0, 116.0), (206.0, 70.0)], false, 5.0, rgb(0xf3f8ff));
    b.stroke(
        &[(98.0, 118.0), (98.0, 98.0), (101.0, 91.0), (108.0, 88.0), (152.0, 88.0), (159.0, 91.0), (162.0, 98.0), (162.0, 118.0)],
        false,
        13.0,
        steel,
    );
    b.shape(&case, rgb(0xff8a7a), rgb(0xff8a7a), 1.0);
    let lid: Vec<_> = arc(48.0, 132.0, 14.0, 180.0, 270.0).chain(arc(212.0, 132.0, 14.0, 270.0, 360.0)).chain([(226.0, 158.0), (34.0, 158.0)]).collect();
    b.fill(&lid, rgb(0xffab98));
    b.stroke(&[(50.0, 130.0), (120.0, 130.0)], false, 7.0, Color32::WHITE.gamma_multiply(0.75));
    b.stroke(&[(34.0, 158.0), (226.0, 158.0)], false, 5.0, NAVY);
    b.shape(&rounded(112.0, 144.0, 36.0, 32.0, 6.0), rgb(0xffd98a), NAVY, 5.0);
    let foot: Vec<_> = [(34.0, 200.0), (226.0, 200.0), (226.0, 208.0)]
        .into_iter()
        .chain(arc(212.0, 208.0, 14.0, 0.0, 90.0))
        .chain(arc(48.0, 208.0, 14.0, 90.0, 180.0))
        .collect();
    b.fill(&foot, rgb(0xe06a62));
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{self, pos2};

    #[test]
    fn an_id_keeps_its_colour() {
        assert_eq!(game_color("example-game"), game_color("example-game"));
        assert_eq!(pick(""), 0x811c_9dc5usize % 6);
    }

    #[test]
    fn a_shape_with_a_notch_is_cut_into_triangles() {
        let notched = [(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (2.0, 1.0), (0.0, 4.0)];
        assert_eq!(triangles(&notched).len(), 3);
        let mut back = notched;
        back.reverse();
        assert_eq!(triangles(&back).len(), 3);
    }

    #[test]
    fn everything_draws() {
        let ctx = egui::Context::default();
        crate::setup(&ctx);
        let mut out = ctx.run_ui(Default::default(), |ui| {
            let stand = Stand::in_rect(Rect::from_min_size(pos2(0.0, 0.0), vec2(130.0, 130.0)));
            for what in [Crate::Shut, Crate::In, Crate::Newer] {
                paint_crate(ui.painter(), stand, "a mod", what);
            }
            paint_cartridge(ui.painter(), stand, "a game", 'f', true);
            paint_toolbox(ui.painter(), stand);
        });
        out.textures_delta.clear();
    }
}
