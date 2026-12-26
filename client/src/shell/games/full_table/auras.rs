//! Your chips answer what anyone can see on the table: how much is riding, and
//! how many hands you have won in a row. Never the Walrus's hidden card.
//!
//! What is riding, against ONE top bet: from one, the stacks are outlined in
//! neon; from two, violet licks and lightning; from three, black fire with red
//! edges. Wins in a row: three, gold embers; five, gold fire; eight, northern
//! lights. Both at once: the run gives the fire, the money the lightning. On a
//! round of three top bets the table beats like a heart while he draws.
//!
//! The fire is `kit::fire`'s; sparks, lightning, rings and smoke are lines and
//! rounds here. A screen tells `Scene::burn` what stands on the table once its
//! chips are painted and before its cards are.
//!
//! OFF: `kit::fire::set(false)` (Settings > Fire on your chips). Only outlines:
//! with Windows' animations off, on Potato, or on a PC the fire slows down.

use std::{f32::consts::TAU, sync::Arc};

use banada_ui::{self as kit, fire};
use eframe::egui::{self, epaint::PathStroke, pos2, vec2, Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, Vec2};

use super::{draw, Places, Scene};
use crate::services::igloo_sound::{self, Hit};

/// How a level looks: how high it burns (chips across), the bands from the
/// outside in, the outline, the light round it, and its sparks.
struct Look {
    tall: f32,
    rim: u32,
    body: u32,
    heart: u32,
    line: u32,
    glow: f32,
    sparks: &'static [u32],
}

const NONE: Look = Look { tall: 0.0, rim: 0x7ff0ff, body: 0x7ff0ff, heart: 0xffffff, line: 0x7ff0ff, glow: 0.0, sparks: &[0x7ff0ff, 0xffffff] };
/// By what is riding: 0 to 3 top bets.
static MONEY: [Look; 4] = [
    NONE,
    NONE,
    Look { tall: 1.15, rim: 0x7a4dff, body: 0xb49cff, heart: 0xfff3ff, line: 0xb49cff, glow: 0.55, sparks: &[0xb49cff, 0xffffff] },
    Look { tall: 2.35, rim: 0xff2338, body: 0x0b0208, heart: 0xff3b2e, line: 0xff3448, glow: 0.75, sparks: &[0xff4a3d, 0xffb36b] },
];
/// By wins in a row: none, embers, gold, northern lights.
static RUN: [Look; 4] = [
    NONE,
    Look { tall: 0.85, rim: 0xff7a2a, body: 0xffb84d, heart: 0xfff3d0, line: 0xffb36b, glow: 0.45, sparks: &[0xffb36b, 0xffe2a0] },
    Look { tall: 2.05, rim: 0xff5a1f, body: 0xffb02e, heart: 0xfff6d8, line: 0xffb36b, glow: 0.7, sparks: &[0xffb36b, 0xfff3d0] },
    Look { tall: 2.9, rim: 0x5ef2c2, body: 0x7ff0ff, heart: 0xffffff, line: 0x7ff0ff, glow: 0.8, sparks: &[0x5ef2c2, 0x7ff0ff, 0xd9c8ff] },
];
/// Lightning, violet and red.
const BOLT: u32 = 0x9d7bff;
const RED: u32 = 0xff3448;

/// Longer than this a frame, for as long as `PATIENCE`: the PC can't keep up,
/// and keeps only the outlines until the table is opened again.
const SLOW: f32 = 0.034;
const PATIENCE: f32 = 3.0;

/// Where a round is.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(in crate::shell::games) enum Phase {
    /// Between rounds: what is put down counts.
    #[default]
    Bet,
    Play,
    /// Mr. Walrus turns his card over and draws.
    Walrus,
    Result,
}

/// What a screen shows just now: nothing that isn't on the table.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(in crate::shell::games) struct Read {
    pub phase: Phase,
    pub round: u64,
    /// Everything of yours that is down, in chips: every hand, doubles,
    /// splits, insurance and side bets. And the most one bet can be.
    pub riding: u64,
    pub top: u32,
    /// His cards that lie open or not.
    pub drawn: usize,
    /// How the round went, once that is said.
    pub net: i64,
    /// Wins in a row, this round's too once it is said. `None`: counted here.
    pub wins: Option<u32>,
}

/// What is going on: 0 to 3 each.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
struct Level {
    money: usize,
    run: usize,
    beat: bool,
}

pub(super) fn money(riding: u64, top: u32) -> usize {
    (riding / u64::from(top.max(1))).min(3) as usize
}

pub(super) fn run(wins: u32) -> usize {
    match wins {
        0..3 => 0,
        3..5 => 1,
        5..8 => 2,
        _ => 3,
    }
}

/// Chips lying somewhere, in units: the middle of the top face, how far across
/// and how high the pile's side is.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Body {
    at: Pos2,
    d: f32,
    thick: f32,
}

/// How near a thing the flames start to shrink from it, in chips across.
const SHY: f32 = 1.6;

/// What a pile is to the fire.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Kind {
    Main,
    Side,
    /// A friend's: never burns, and is kept clear.
    Theirs,
}

struct Spark {
    at: Pos2,
    go: Vec2,
    life: f32,
    ends: f32,
    size: f32,
    color: Color32,
    star: bool,
    sway: f32,
}

struct Bolt {
    main: Vec<Pos2>,
    forks: [Vec<Pos2>; 2],
    color: Color32,
    big: f32,
    life: f32,
    ends: f32,
}

struct Ring {
    at: Pos2,
    r: f32,
    color: Color32,
    wide: f32,
    life: f32,
    ends: f32,
}

struct Puff {
    at: Pos2,
    size: f32,
    go: Vec2,
    life: f32,
    ends: f32,
}

/// Something that comes a moment later.
#[derive(Clone, Copy)]
enum Soon {
    Ring,
    Jump(u32),
}

/// Debug builds: these levels of money and run whatever the table says, and
/// whether he draws (`do "aura 3 2 beat"`).
#[cfg(debug_assertions)]
pub(crate) static PREVIEW: std::sync::Mutex<Option<(usize, usize, bool)>> = std::sync::Mutex::new(None);

fn preview() -> Option<(usize, usize, bool)> {
    #[cfg(debug_assertions)]
    return PREVIEW.lock().ok().and_then(|p| *p);
    #[cfg(not(debug_assertions))]
    None
}

#[derive(Default)]
pub(in crate::shell::games) struct Auras {
    // What the screen painted this frame, in points.
    /// The burning number's digits.
    number: Arc<[Rect]>,
    /// Since when it burns.
    number_lit: Option<f64>,
    /// The money level the song was last told.
    staked: usize,
    /// Where your bet lay a frame ago, and where one has just left, for how
    /// long yet.
    lay: Option<Body>,
    left: Option<(Body, f32)>,
    calm: bool,
    own: Vec<Body>,
    bets: Vec<(Kind, Body)>,
    clear: Vec<(Pos2, Vec2)>,
    shy: Vec<Rect>,
    /// The tops of the piles, and the middle of your own chips.
    tops: Vec<Body>,
    middle: Pos2,

    mask: Arc<fire::Mask>,
    painted: u64,
    /// The eased look, and how high it burns.
    look: fire::Look,
    tall: f32,
    dark: f32,
    surge: f32,
    flash: f32,
    /// Seconds since it was last hot; the fire's own time and what is owed it.
    quiet: f32,
    live: bool,
    lap: f32,
    clock: f32,
    owed: f32,
    late: f32,
    spare: bool,

    was: Level,
    held: usize,
    wins: u32,
    round: Option<u64>,
    /// Lost: the fire is out until the next bets.
    snuffed: bool,
    beat_in: f32,
    second: bool,
    bolt_in: f32,
    hop: Option<(f64, f32, Pos2)>,
    soon: Vec<(f64, Soon)>,

    sparks: Vec<Spark>,
    bolts: Vec<Bolt>,
    rings: Vec<Ring>,
    /// No ring goes out now: a win has its own light (`neon`).
    no_rings: bool,
    /// Where the rings are painted, for a table that wants them on its felt
    /// and under all that lies on it.
    under: Option<egui::layers::ShapeIdx>,
    puffs: Vec<Puff>,
    dice: u32,
    now: f64,
}

fn part(color: u32) -> [f32; 3] {
    [16, 8, 0].map(|s| (color >> s & 0xff) as f32 / 255.0)
}

fn toward(v: &mut f32, to: f32, k: f32) {
    *v += (to - *v) * k;
}

fn toward3(v: &mut [f32; 3], to: [f32; 3], k: f32) {
    for (v, to) in v.iter_mut().zip(to) {
        toward(v, to, k);
    }
}

/// Light of this colour, `a` strong, added to what is there (as `screen` does,
/// so it never goes to plain white).
fn light(c: Color32, a: f32) -> Color32 {
    let a = a.clamp(0.0, 1.0);
    let [r, g, b, _] = c.to_array().map(|v| v as f32 * a);
    Color32::from_rgba_premultiplied(r as u8, g as u8, b as u8, ((r + g + b) / 3.0 * 0.6) as u8)
}

/// How strongly light shows at `at`: it goes out softly before the felt's
/// edge, so nothing runs onto the rim and nothing is cut off.
pub(super) fn on_felt(places: &Places, at: Pos2) -> f32 {
    let deep = (places.on_felt(places.unit(at)) / places.pick(44.0, 30.0)).clamp(0.0, 1.0);
    deep * deep * (3.0 - 2.0 * deep)
}

impl Auras {
    pub(super) fn begin(&mut self, now: f64) {
        self.now = now;
        self.own.clear();
        self.bets.clear();
        self.clear.clear();
        self.shy.clear();
        self.number = Arc::from([]);
    }

    /// A chip of yours that is no bet was painted: the middle of its face, how
    /// far across it is and how high its side, in points.
    pub fn chip(&mut self, at: Pos2, d: f32, thick: f32) {
        self.own.push(Body { at, d, thick });
    }

    /// How far up a chip lying at `at` just hops, in points.
    pub fn hop(&self, at: Pos2, d: f32) -> f32 {
        let Some((since, k, from)) = self.hop else { return 0.0 };
        // Nearest the middle first.
        let far = at.distance(from) / d.max(1.0) * 66.0 * 0.00022;
        let t = (self.now - since) as f32 - far;
        let long = 0.19 + k * 0.26;
        if !(0.0..long).contains(&t) {
            return 0.0;
        }
        let odd = 0.9 + 0.2 * ((at.x * 12.9 + at.y * 4.1).sin() * 43.7).fract().abs();
        let u = t / long * 2.0;
        let up = if u < 1.0 { 1.0 - (1.0 - u).powi(2) } else { 1.0 - (u - 1.0).powi(2) };
        d * k * odd * up
    }

    /// The number on fire feeds the flames with its own shape this frame, and
    /// lights the chips as a run would.
    pub(super) fn number(&mut self, cells: Arc<[Rect]>) {
        self.number_lit = if cells.is_empty() { None } else { self.number_lit.or(Some(self.now)) };
        self.number = cells;
    }

    /// How far the number has caught fire.
    fn catching(&self) -> f32 {
        self.number_lit.map_or(1.0, |since| ((self.now - since) / 0.5).clamp(0.0, 1.0) as f32)
    }

    /// A hit from outside, `k` strong: a big win's landing.
    pub(super) fn hit(&mut self, k: f32, places: &Places) {
        if self.calm || !self.live {
            return;
        }
        self.flash = self.flash.max(k);
        self.surge = self.surge.max(1.2 * k);
        self.hops(0.35 * k);
        self.ring(self.middle, places.rect.height() * 0.5 * k, 0xffb36b, 0.7, 5.0 * places.s);
    }

    /// The gold roar, for the biggest.
    pub(super) fn roar_gold(&mut self, places: &Places) {
        if !self.calm && self.live {
            self.roar(&RUN[2], places.rect.height(), places.s);
        }
    }

    #[cfg(test)]
    pub(super) fn newest_ring(&self) -> Option<f32> {
        self.rings.iter().map(|r| r.life).reduce(f32::min)
    }

    /// The rings run over the felt here, under what is painted after it.
    pub fn rings_under(&mut self, at: egui::layers::ShapeIdx) {
        self.under = Some(at);
    }

    /// Do the bets burn?
    pub fn hot(&self) -> bool {
        self.live && self.tall > 0.1 && (self.was.money >= 2 || self.was.run >= 2)
    }

    pub(super) fn bet(&mut self, kind: Kind, at: Pos2, d: f32, thick: f32) {
        self.bets.push((kind, Body { at, d, thick }));
    }

    /// Words no flame may cover: their middle and half their size, in points.
    pub fn keep_clear(&mut self, at: Pos2, half: Vec2) {
        self.clear.push((at, half));
    }

    /// Something no flame may reach, in points: they burn shorter under it and
    /// beside it, and still end in points.
    pub fn shy_of(&mut self, area: Rect) {
        self.shy.push(area);
    }

    fn roll(&mut self) -> f32 {
        // xorshift: it only has to look random.
        let mut x = self.dice.max(1);
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.dice = x;
        (x >> 8) as f32 / (1u32 << 24) as f32
    }

    fn rnd(&mut self, from: f32, to: f32) -> f32 {
        from + self.roll() * (to - from)
    }

    fn any<T: Copy>(&mut self, of: &[T]) -> Option<T> {
        let i = (self.roll() * of.len() as f32) as usize;
        of.get(i.min(of.len().saturating_sub(1))).copied()
    }

    // ------------------------------------------------------ The table read ---

    /// What the table says. Once a round is settled what lies there changes
    /// with what is paid: the level stays.
    fn level(&mut self, read: &Read) -> Level {
        if read.phase != Phase::Result {
            self.held = money(read.riding, read.top);
        }
        let run = run(read.wins.unwrap_or(self.wins)).max(if self.number.is_empty() { 0 } else { 2 });
        if let Some((money, run, beat)) = preview() {
            return Level { money, run, beat };
        }
        Level { money: if self.snuffed { 0 } else { self.held }, run, beat: self.held == 3 && read.phase == Phase::Walrus }
    }

    // --------------------------------------------------------- The moments ---

    fn spark(&mut self, look: &Look, n: usize, wild: f32) {
        let from: Vec<Body> = if self.own.is_empty() { self.bets.iter().filter(|b| b.0 == Kind::Main).map(|b| b.1).collect() } else { self.own.clone() };
        for _ in 0..n {
            let Some(b) = self.any(&from).filter(|_| self.sparks.len() < 160) else { return };
            let color = self.any(look.sparks).unwrap_or(0xffffff);
            let spark = Spark {
                at: b.at + vec2(self.rnd(-0.45, 0.45) * b.d, -0.2 * b.d),
                go: vec2(self.rnd(-0.5, 0.5) * (0.4 + wild * 2.2), -self.rnd(1.1, 2.6) * (1.0 + wild * 0.9)) * b.d,
                life: 0.0,
                ends: self.rnd(0.7, 1.5),
                size: b.d * self.rnd(0.022, 0.05) * (1.0 + wild * 0.3),
                color: draw::rgb(color),
                star: look.sparks.len() > 2 && self.roll() < 0.5,
                sway: self.rnd(2.0, 6.0),
            };
            self.sparks.push(spark);
        }
    }

    /// A jagged line from one place to another, halved until it is fine.
    fn path(&mut self, a: Pos2, b: Pos2, rough: f32) -> Vec<Pos2> {
        let mut points = vec![a, b];
        let mut off = a.distance(b) * rough;
        while points.len() < 26 {
            let mut finer = vec![points[0]];
            for pair in points.windows(2) {
                let across = (pair[1] - pair[0]).normalized().rot90();
                finer.push(pair[0].lerp(pair[1], 0.5) + across * self.rnd(-off, off));
                finer.push(pair[1]);
            }
            points = finer;
            off *= 0.55;
        }
        points
    }

    /// Is something there that has to stay clear?
    fn kept(&self, p: Pos2) -> bool {
        self.clear.iter().any(|(at, half)| ((p - *at) / *half).length() < 1.1)
    }

    fn bolt(&mut self, a: Pos2, b: Pos2, color: u32, big: f32) {
        if (0..=12).any(|i| self.kept(a.lerp(b, i as f32 / 12.0))) {
            return;
        }
        let main = self.path(a, b, 0.2);
        let n = self.tops.first().map_or(40.0, |t| t.d);
        let forks = std::array::from_fn(|_| {
            let i = self.rnd(5.0, main.len() as f32 - 5.0) as usize;
            let to = main[i] + vec2(self.rnd(-1.0, 1.0), self.rnd(-0.9, 0.5)) * n;
            self.path(main[i], to, 0.25)
        });
        let ends = self.rnd(0.16, 0.26);
        self.bolts.push(Bolt { main, forks, color: draw::rgb(color), big, life: 0.0, ends });
    }

    /// Lightning from one pile to one near it.
    fn jump(&mut self, color: u32, big: f32) {
        let tops = self.tops.clone();
        let Some(a) = self.any(&tops) else { return };
        let mut near: Vec<Body> = tops.into_iter().filter(|t| *t != a).collect();
        near.sort_by(|p, q| p.at.distance(a.at).total_cmp(&q.at.distance(a.at)));
        near.truncate(5);
        match self.any(&near) {
            Some(b) => self.bolt(a.at, b.at, color, big),
            None => self.bolt(a.at - vec2(a.d * 0.4, 0.0), a.at + vec2(a.d * 0.5, -a.d * 0.9), color, big),
        }
    }

    fn ring(&mut self, at: Pos2, r: f32, color: u32, ends: f32, wide: f32) {
        if self.no_rings {
            return;
        }
        self.rings.push(Ring { at, r, color: draw::rgb(color), wide, life: 0.0, ends });
    }

    fn hops(&mut self, k: f32) {
        self.hop = Some((self.now, k, self.middle));
    }

    fn mains(&self) -> Vec<Body> {
        self.bets.iter().filter(|b| b.0 == Kind::Main).map(|b| b.1).collect()
    }

    /// A step up: a flash, a ring, and the chips hop.
    fn ignite(&mut self, look: &Look, k: f32, high: f32, s: f32) {
        self.flash = self.flash.max(0.5 + k * 0.5);
        self.surge = self.surge.max(0.35 + k * 0.75);
        self.ring(self.middle, high * (0.32 + k * 0.28), look.line, 0.55 + k * 0.25, (3.0 + k * 4.0) * s);
        self.hops(0.12 + k * 0.3);
        self.spark(look, 8 + (k * 26.0) as usize, k * 0.8);
    }

    /// Lightning from your stack to every bet.
    fn lightning_to_bets(&mut self, color: u32, s: f32) {
        let from = self.own.iter().copied().reduce(|a, b| if b.at.x > a.at.x { b } else { a });
        for b in self.mains() {
            if let Some(from) = from {
                self.bolt(from.at, b.at - vec2(b.d * 0.4, 0.0), color, 1.1);
            }
            self.ring(b.at, b.d * 1.9, color, 0.5, 4.0 * s);
        }
    }

    fn thump(&mut self, look: &Look, k: f32, high: f32, s: f32) {
        igloo_sound::hit(Hit::Thump(k), self.now);
        self.surge = self.surge.max(0.5 * k);
        self.flash = self.flash.max(0.32 * k);
        self.hops(0.13 * k);
        self.ring(self.middle, high * 0.36 * k, look.line, 0.5, 3.5 * s);
        for b in self.mains() {
            self.ring(b.at, b.d * 1.5 * k, look.line, 0.45, 3.0 * s);
        }
        self.spark(look, 5, 0.2);
    }

    fn roar(&mut self, look: &Look, high: f32, s: f32) {
        (self.flash, self.surge) = (1.0, 1.7);
        self.hops(0.55);
        self.ring(self.middle, high * 0.85, look.line, 0.9, 8.0 * s);
        self.soon.push((self.now + 0.11, Soon::Ring));
        self.spark(look, 90, 1.3);
        self.soon.extend((0..4).map(|i| (self.now + 0.07 * f64::from(i), Soon::Jump(look.line))));
    }

    /// The fire goes out in smoke.
    fn smoke(&mut self) {
        for t in self.tops.clone() {
            for i in 0..4 {
                let size = t.d * self.rnd(0.5, 0.9);
                let puff = Puff {
                    at: t.at + vec2(self.rnd(-0.25, 0.25) * t.d, 0.0),
                    size,
                    go: vec2(self.rnd(-0.5, 0.5), -self.rnd(1.0, 2.0)) * t.d,
                    life: -0.07 * i as f32,
                    ends: self.rnd(0.9, 1.4),
                };
                self.puffs.push(puff);
            }
        }
    }

    // -------------------------------------------------------- Where it burns ---

    /// The tops of the piles, and the middle of your chips.
    fn survey(&mut self) {
        self.tops.clear();
        let bets: Vec<Body> = self.bets.iter().filter(|b| b.0 != Kind::Theirs).map(|b| b.1).collect();
        let lying = if self.own.is_empty() { &bets } else { &self.own };
        for c in lying {
            match self.tops.iter_mut().find(|t| (t.at.x - c.at.x).abs() < c.d * 0.12 && (t.at.y - c.at.y).abs() < c.d * 0.25) {
                Some(t) if c.at.y < t.at.y => *t = *c,
                Some(_) => {}
                None => self.tops.push(*c),
            }
        }
        if !lying.is_empty() {
            self.middle = (lying.iter().fold(Vec2::ZERO, |a, c| a + c.at.to_vec2()) / lying.len() as f32).to_pos2();
        }
    }

    /// Your bet has left its ring: black fire would stand there without it, a
    /// dark lump, so for a moment nothing burns there.
    fn leave(&mut self, black: bool, dt: f32) {
        let bet = self.bets.iter().find(|b| b.0 == Kind::Main).map(|b| b.1);
        match (self.lay, bet) {
            (Some(lay), None) if black => self.left = Some((lay, 0.6)),
            (_, Some(_)) => self.left = None,
            _ => {}
        }
        self.lay = bet;
        self.left = self.left.map(|(b, t)| (b, t - dt)).filter(|l| l.1 > 0.0);
    }

    /// The mask, painted anew when anything on it moved.
    fn mask(&mut self, places: &Places, hot: bool, air: &[Body], black: bool) {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let cell = places.pick(2.4_f32, 1.7);
        let size = [places.vw, places.vh].map(|v| (v / cell).round().max(1.0) as usize);
        let mut hash = DefaultHasher::new();
        (size, hot, black, self.left.is_some(), self.number.len(), (self.catching() * 16.0) as u8).hash(&mut hash);
        let whole = |v: f32| (v * 2.0) as i32;
        for b in self.own.iter().chain(air).chain(self.bets.iter().map(|b| &b.1)) {
            [b.at.x, b.at.y, b.d, b.thick].map(whole).hash(&mut hash);
        }
        for (at, half) in &self.clear {
            [at.x, at.y, half.x, half.y].map(whole).hash(&mut hash);
        }
        for r in &self.shy {
            [r.min.x, r.min.y, r.max.x, r.max.y].map(whole).hash(&mut hash);
        }
        if let Some(first) = self.number.first() {
            [first.min.x, first.min.y, first.width()].map(whole).hash(&mut hash);
        }
        let hash = hash.finish();
        if self.painted == hash && self.mask.size == size {
            return;
        }
        self.painted = hash;
        let number = self.mask.number + 1;
        let caught = self.catching();
        let mask = Arc::make_mut(&mut self.mask);
        mask.cells.clear();
        mask.cells.resize(size[0] * size[1], [0; 4]);
        (mask.size, mask.number) = (size, number);
        let k = vec2(size[0] as f32 / places.rect.width(), size[1] as f32 / places.rect.height());
        let mut oval = |at: Pos2, half: Vec2, down: f32, paint: [u8; 4]| {
            let (c, r) = ((at - places.rect.min) * k, vec2((half.x * k.x).max(0.5), (half.y * k.y).max(0.5)));
            let down = down * k.y;
            let across = |v: f32, most: usize| (v.max(0.0) as usize).min(most);
            for y in across(c.y - r.y - 1.0, size[1])..across(c.y + down + r.y + 2.0, size[1]) {
                for x in across(c.x - r.x - 1.0, size[0])..across(c.x + r.x + 2.0, size[0]) {
                    let p = pos2(x as f32 + 0.5, y as f32 + 0.5);
                    let off = vec2((p.x - c.x) / r.x, (p.y - p.y.clamp(c.y, c.y + down)) / r.y);
                    let much = (0.5 - (off.length() - 1.0) * r.min_elem()).clamp(0.0, 1.0);
                    if much > 0.0 {
                        for (v, to) in mask.cells[y * size[0] + x].iter_mut().zip(paint) {
                            *v = (*v).max((f32::from(to) * much) as u8);
                        }
                    }
                }
            }
        };
        // With friends beside it your stack burns lower.
        let burns = if places.crowd { 120 } else { 255 };
        for b in &self.own {
            oval(b.at, vec2(0.49, 0.35) * b.d, b.thick, [255, burns, 0, 0]);
        }
        // Black fire has a dark body: the heat a chip on its way left behind
        // stood there as a black lump. It keeps its outline and its light.
        let trail = if black { 0 } else { 176 };
        for b in air {
            oval(b.at, vec2(0.49, 0.35) * b.d, b.thick, [255, trail, 0, 0]);
        }
        for (kind, b) in &self.bets {
            // Yours keep their amounts clear. Fire rolls over the side bets,
            // thinner on their chips, so the numbers read through it.
            let (burns, keeps) = match kind {
                Kind::Main => (235, 255),
                Kind::Side => (130, 160),
                Kind::Theirs => (0, 255),
            };
            if *kind == Kind::Theirs {
                oval(b.at, vec2(0.6, 0.5) * b.d, b.thick, [0, 0, keeps, 0]);
                continue;
            }
            if hot {
                oval(b.at, vec2(0.49, 0.35) * b.d, b.thick, [255, burns, 0, 0]);
            }
            oval(b.at, vec2(0.47, 0.33) * b.d, 0.0, [0, 0, keeps, 0]);
        }
        // Flames thin out toward what is kept clear: no hard edge.
        for (at, half) in &self.clear {
            for (wide, keeps) in [(1.4, 60), (1.3, 120), (1.2, 185), (1.1, 235), (1.0, 255)] {
                oval(*at, *half * wide, 0.0, [0, 0, keeps, 0]);
            }
        }
        // Where your bet lay the fire goes with it.
        if let Some((b, _)) = self.left {
            oval(b.at - vec2(0.0, b.d * 1.6), vec2(1.1, 0.7) * b.d, b.d * 1.8, [0, 0, 0, 255]);
        }
        // How much quicker the heat cools here, by how near the thing is:
        // so quick close by that nothing gets there, however hot it was.
        for area in &self.shy {
            // Your stack and your bet both burn.
            let mut fires = self.own.iter().chain(self.bets.iter().filter(|b| b.0 != Kind::Theirs).map(|b| &b.1));
            let Some(d) = fires.find(|b| area.distance_to_pos(b.at) < b.d * 5.0).map(|b| b.d) else { continue };
            let (a, b) = ((area.min - places.rect.min) * k, (area.max - places.rect.min) * k);
            let far = d * k.y * SHY;
            let across = |v: f32, most: usize| (v.max(0.0) as usize).min(most);
            for y in across(a.y - far, size[1])..across(b.y + far + 1.0, size[1]) {
                for x in across(a.x - far, size[0])..across(b.x + far + 1.0, size[0]) {
                    let p = pos2(x as f32 + 0.5, y as f32 + 0.5);
                    let near = vec2(p.x - p.x.clamp(a.x, b.x), p.y - p.y.clamp(a.y, b.y)).length().max(1.0);
                    let much = (1.0 / near - 1.0 / far).max(0.0);
                    let cell = &mut mask.cells[y * size[0] + x][3];
                    *cell = (*cell).max((much * 255.0) as u8);
                }
            }
        }
        // The burning number's own shape. At poker your cards and keys stand close
        // over it: it burns lower.
        // It catches in tongues, some of them first: all at once it was a block.
        let burns = if places.poker.is_some() { 150.0 } else { 255.0 };
        let wide = self.number.iter().map(|c| c.height()).fold(1.0, f32::max) * 4.0;
        for cell in self.number.iter() {
            let first = 0.5 + 0.5 * (cell.min.x / wide).sin();
            let burns = (burns * (caught * 2.0 - 1.0 + first).clamp(0.0, 1.0)) as u8;
            let (a, b) = ((cell.min - places.rect.min) * k, (cell.max - places.rect.min) * k);
            for y in (a.y.max(0.0) as usize)..(b.y.ceil().max(0.0) as usize).min(size[1]) {
                for x in (a.x.max(0.0) as usize)..(b.x.ceil().max(0.0) as usize).min(size[0]) {
                    mask.cells[y * size[0] + x][1] = burns;
                }
            }
        }
    }

    // --------------------------------------------------------- Every frame ---

    fn step(&mut self, read: &Read, places: &Places, dt: f32, calm: bool) -> bool {
        let (high, s) = (places.rect.height(), places.s);
        // How the round went: a run that dies, or a huge round lost, goes out
        // in smoke.
        if read.phase == Phase::Result && self.round != Some(read.round) {
            // Found lying there when the page was opened: it has had its moment.
            let seen = self.round.replace(read.round).is_some() || self.was != Level::default();
            match read.net {
                _ if !seen => {}
                1.. => self.wins += 1,
                _ => self.wins = 0,
            }
            if seen && read.net < 0 && (self.was.run > 0 || self.was.money >= 2) {
                if !calm {
                    self.smoke();
                }
                (self.snuffed, self.surge) = (true, 0.0);
            } else if seen && read.net > 0 && self.was.money == 3 && !calm {
                let look = if self.was.run > 1 { &RUN[self.was.run] } else { &MONEY[3] };
                self.roar(look, high, s);
            }
        }
        if read.phase != Phase::Result {
            self.snuffed = false;
            self.round.get_or_insert(u64::MAX);
        }
        let now = self.level(read);
        // The run gives the fire once it burns; before that the money does.
        let look = match () {
            () if now.run >= 2 => &RUN[now.run],
            () if now.money >= 2 => &MONEY[now.money],
            () if now.run > 0 => &RUN[1],
            () => &MONEY[now.money],
        };
        let any = now.money > 0 || now.run > 0;
        if any { self.quiet = 0.0 } else { self.quiet += dt }
        self.live = any || self.quiet < 3.0 && self.live || !self.sparks.is_empty() || !self.puffs.is_empty();
        if !self.live {
            (self.was, self.look.fade, self.tall) = (now, 0.0, 0.0);
            return false;
        }

        if !calm {
            // A step up ignites.
            if now.money > self.was.money {
                self.ignite(&MONEY[now.money], now.money as f32 / 3.0, high, s);
                if now.money == 3 {
                    self.lightning_to_bets(RED, s);
                }
            }
            if now.run > self.was.run {
                self.ignite(&RUN[now.run], now.run as f32 / 3.0, high, s);
            }
            // The heartbeat: two thumps, faster with every card he draws.
            if now.beat {
                let gap = (1.0 - 0.15 * read.drawn.saturating_sub(2) as f32).max(0.46);
                if !self.was.beat {
                    (self.beat_in, self.second) = (0.0, true);
                }
                self.beat_in -= dt;
                if self.beat_in <= 0.0 {
                    self.thump(look, 1.0, high, s);
                    (self.beat_in, self.second) = (gap, false);
                } else if !self.second && self.beat_in < gap * 0.7 {
                    self.second = true;
                    self.thump(look, 0.6, high, s);
                }
            }
            self.bolt_in -= dt;
            if now.money >= 2 && self.bolt_in <= 0.0 {
                let red = now.money == 3;
                let color = if red { RED } else { BOLT };
                self.jump(color, 1.0);
                if red && self.roll() < 0.5 {
                    self.jump(color, 1.0);
                }
                self.bolt_in = if red { self.rnd(0.18, 0.8) } else { self.rnd(0.5, 1.6) };
            }
            let rate = match look.tall {
                0.0 if any => 1.2,
                t if t < 1.0 => 11.0 * t / 0.85,
                t => t * 11.0,
            };
            if self.roll() < rate * dt * if now.beat { 0.5 } else { 1.0 } {
                self.spark(look, 1, 0.0);
            }
            let (due, later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.soon).into_iter().partition(|s| s.0 <= self.now);
            self.soon = later;
            for (_, soon) in due {
                match soon {
                    Soon::Ring => self.ring(self.middle, high * 0.6, 0xfff3e0, 0.8, 4.0 * s),
                    Soon::Jump(color) => self.jump(color, 1.3),
                }
            }
        }
        self.was = now;

        // Ease every number toward the look.
        let k = 1.0 - (-dt * 7.0).exp();
        let burns = |yes: bool| f32::from(u8::from(yes));
        let black = now.run < 2 && now.money == 3;
        let tall = if calm || self.snuffed && preview().is_none() { 0.0 } else { look.tall * if now.run > 0 && now.money == 3 && !black { 1.15 } else { 1.0 } * if now.beat { 0.5 } else { 1.0 } };
        toward(&mut self.tall, tall, k);
        let edge = match now.money {
            0 if !any => 0.0,
            0 if calm => 0.85,
            0 => 0.35,
            1 => 0.85,
            _ if calm => 0.85,
            _ => 0.5,
        };
        let l = &mut self.look;
        for (v, to) in [(&mut l.shine, if calm { 0.0 } else { look.glow }), (&mut l.edge, edge), (&mut l.lights, burns(now.run == 3)), (&mut l.black, burns(black)), (&mut l.fade, burns(any || self.tall > 0.05))] {
            toward(v, to, k);
        }
        if any {
            for (v, to) in [(&mut l.rim, look.rim), (&mut l.body, look.body), (&mut l.heart, look.heart), (&mut l.line, if now.money > 0 { MONEY[now.money].line } else { look.line })] {
                toward3(v, part(to), k);
            }
        }
        toward(&mut self.dark, burns(now.beat && !calm), 1.0 - (-dt * 3.0).exp());
        self.surge *= (-dt * 3.2).exp();
        self.flash *= (-dt * 7.0).exp();
        self.lap = if calm { 0.0 } else { (self.lap + dt * 2.1) % TAU };
        true
    }

    /// The heat for this frame.
    fn frame(&mut self, places: &Places, dt: f32) -> fire::Frame {
        let cell = places.pick(2.4_f32, 1.7);
        let d = self.tops.first().map_or(40.0, |t| t.d / places.s);
        let rise = d / cell / 11.0;
        let reach = self.tall * (1.0 + self.surge * 0.7) * d / cell;
        let mut steps = Vec::new();
        self.owed = (self.owed + dt * 60.0).min(3.0);
        while self.owed >= 1.0 {
            self.owed -= 1.0;
            self.clock = (self.clock + 1.0 / 60.0) % 200.0;
            steps.push(self.clock);
        }
        let k = vec2(self.mask.size[0] as f32 / places.rect.width(), self.mask.size[1] as f32 / places.rect.height());
        let middle = (self.middle - places.rect.min) * k;
        let l = &self.look;
        fire::Frame {
            mask: self.mask.clone(),
            steps,
            time: self.clock,
            rise,
            cool: if reach > 0.5 { rise * 0.92 / reach } else { 1.0 },
            feed: self.tall > 0.04,
            look: fire::Look {
                lick: (self.tall / 1.6).min(1.0),
                shine: l.shine * (1.0 + self.surge * 0.5),
                edge: l.edge * if self.was.beat { 0.5 + self.surge } else { 1.0 },
                lap: self.lap,
                flash: self.flash,
                // Chips he pays with burn on the table, not before his face.
                top: places.yb / cell,
                middle: [middle.x, middle.y],
                ..*l
            },
        }
    }

    /// Sparks, lightning, rings and smoke, a moment older.
    fn paint_lines(&mut self, painter: &Painter, places: &Places, dt: f32) {
        self.rings.retain_mut(|r| {
            r.life += dt;
            r.life < r.ends
        });
        let mut rings = Vec::new();
        for r in &self.rings {
            let u = r.life / r.ends;
            let wide = r.r * (0.25 + 0.75 * (1.0 - (1.0 - u).powi(3)));
            let points = draw::ellipse(r.at, wide, wide * 0.72);
            for (w, a) in [(3.2, 0.16), (1.0, 0.8)] {
                let (color, strong, table) = (r.color, a * (1.0 - u).powf(1.5), *places);
                let stroke = PathStroke::new_uv(r.wide * w * (1.0 - u * 0.7), move |_, at| light(color, strong * on_felt(&table, at)));
                rings.push(Shape::closed_line(points.clone(), stroke));
            }
        }
        match self.under.take() {
            Some(under) => painter.set(under, Shape::Vec(rings)),
            None => painter.extend(rings),
        }
        self.sparks.retain_mut(|s| {
            s.life += dt;
            s.life < s.ends
        });
        let clear = std::mem::take(&mut self.clear);
        for s in &mut self.sparks {
            let u = s.life / s.ends;
            s.go = vec2(s.go.x * (1.0 - dt * 1.2), s.go.y * (1.0 - dt * 0.5));
            s.at += vec2(s.go.x + (s.life * s.sway + s.sway * 9.0).sin() * s.size * 9.0, s.go.y) * dt;
            if clear.iter().any(|(at, half)| ((s.at - *at) / *half).length() < 1.1) || self.shy.iter().any(|r| r.expand(places.len(places.pick(9.0, 6.0))).contains(s.at)) {
                continue;
            }
            let color = light(s.color, on_felt(places, s.at) * if u < 0.7 { 1.0 } else { (1.0 - u) / 0.3 });
            if s.star {
                let r = s.size * 2.6 * (1.0 - u * 0.5);
                for i in 0..3 {
                    let to = Vec2::angled(s.life * 2.0 + i as f32 * TAU / 6.0) * r;
                    painter.line_segment([s.at - to, s.at + to], Stroke::new(s.size * 0.7, color));
                }
            } else {
                painter.line_segment([s.at, s.at - vec2(s.go.x * 0.035, s.go.y * 0.045)], Stroke::new(s.size * 1.7 * (1.0 - u * 0.6), color));
            }
        }
        self.bolts.retain_mut(|b| {
            b.life += dt;
            b.life < b.ends
        });
        let across = self.tops.first().map_or(40.0, |t| t.d);
        for b in &self.bolts {
            let a = match b.life {
                l if l < 0.05 => 1.0,
                l if l < 0.085 => 0.35,
                l => 1.0 - (l - 0.085) / b.ends,
            };
            let d = across * b.big;
            let line = |points: &Vec<Pos2>, w: f32, c: Color32, strong: f32| {
                painter.add(Shape::line(points.clone(), Stroke::new(d * w, light(c, strong * a))));
            };
            line(&b.main, 0.3, b.color, 0.16);
            line(&b.main, 0.12, b.color, 0.75);
            b.forks.iter().for_each(|f| line(f, 0.05, b.color, 0.8));
            line(&b.main, 0.045, Color32::WHITE, 1.0);
        }
        self.puffs.retain_mut(|p| {
            p.life += dt;
            p.life < p.ends
        });
        for p in self.puffs.iter().filter(|p| p.life >= 0.0) {
            let u = p.life / p.ends;
            let u = 1.0 - (1.0 - u).powi(2);
            let r = p.size / 2.0 * (0.6 + 1.1 * u);
            let at = p.at + p.go * u;
            let mut mesh = Mesh::default();
            mesh.colored_vertex(at, Color32::from_rgb(0xc9, 0xd2, 0xf0).gamma_multiply(0.667 * 0.55 * (1.0 - u)));
            for i in 0..=24u32 {
                mesh.colored_vertex(at + Vec2::angled(i as f32 / 24.0 * TAU) * r, Color32::TRANSPARENT);
                if i > 0 {
                    mesh.add_triangle(0, i, i + 1);
                }
            }
            painter.add(mesh);
        }
    }

    /// While his cards decide a huge round the room goes dark at its edges,
    /// under every word and number.
    pub(super) fn dusk(&self, painter: &Painter, places: &Places) {
        let strong = self.dark * (0.72 + 0.28 * (1.0 - self.surge * 1.6).clamp(0.0, 1.0));
        if strong < 0.01 {
            return;
        }
        let (across, down) = (32u32, 20u32);
        let mut mesh = Mesh::default();
        for y in 0..=down {
            for x in 0..=across {
                let u = vec2(x as f32 / across as f32, y as f32 / down as f32);
                let far = vec2((u.x - 0.5) / 0.62, (u.y - 0.52) / 0.70).length();
                let a = ((far - 0.3) / 0.7).clamp(0.0, 1.0) * 0.88 * strong;
                mesh.colored_vertex(places.rect.min + u * places.rect.size(), Color32::from_rgb(2, 3, 15).gamma_multiply(a));
                if x > 0 && y > 0 {
                    let i = y * (across + 1) + x;
                    mesh.add_triangle(i, i - 1, i - across - 1);
                    mesh.add_triangle(i - 1, i - across - 1, i - across - 2);
                }
            }
        }
        painter.add(mesh);
    }
}

impl Scene {
    /// The aura of what lies on the table. Call it once all your chips are
    /// painted and before the cards are, so that no flame covers one.
    pub fn burn(&mut self, ui: &egui::Ui, places: &Places, read: &Read) {
        self.auras.number(self.number_cells());
        // No circles on a blackjack, nor on a win at Hold'em, the fire's own
        // included: it catches, and rings, well after the number has struck.
        let poker = places.poker.is_some();
        self.auras.no_rings = self.lit_up() || poker && (read.phase == Phase::Result || self.count.is_some());
        if self.auras.no_rings {
            self.auras.rings.clear();
        }
        // The song's layers join with what rides, fire or no fire.
        let staked = self.auras.level(read).money;
        if staked != self.auras.staked {
            self.auras.staked = staked;
            igloo_sound::stakes(staked);
        }
        if !fire::wanted() {
            self.auras = Auras { wins: self.auras.wins, round: self.auras.round, held: self.auras.held, staked, ..Auras::default() };
            return;
        }
        let dt = ui.input(|i| i.unstable_dt).clamp(0.0, 0.05);
        let calm = !self.moves || !kit::smooth::lively() || self.auras.spare;
        // At poker the stack stands right under Restack: it burns low there.
        if let Some(key) = super::toys::restack_area(places, self.heap.walls()).filter(|_| poker) {
            self.auras.shy_of(key);
        }
        self.auras.survey();
        self.auras.calm = calm;
        if !self.auras.step(read, places, dt, calm) {
            return;
        }
        let mut air: Vec<Body> = self.flights.airborne(places, self.now).into_iter().map(|(at, d)| Body { at, d, thick: d * 0.1 }).collect();
        air.extend(self.in_hand(places).map(|(at, d)| Body { at, d, thick: d * 0.1 }));
        let hot = self.auras.was.money >= 2 || self.auras.was.run >= 2;
        // As it looks, not as the round now stands: once a bet is on its way
        // back the fire stays dark for a moment longer.
        let black = self.auras.look.black > 0.04 || self.auras.was.money == 3 && self.auras.was.run < 2;
        self.auras.leave(black, dt);
        self.auras.mask(places, hot, &air, black);
        let frame = self.auras.frame(places, dt);
        if fire::works() {
            ui.painter().add(fire::shape(places.rect, frame));
        }
        self.auras.paint_lines(ui.painter(), places, dt);
        // Without chips the button isn't there either.
        if self.auras.hot() && !self.auras.own.is_empty() {
            super::toys::restack_over(ui.painter(), places, self.heap.walls());
        }
        // A fire that makes the table stutter is worth less than the table.
        // (The screens' own test draws without a graphics card.)
        if !cfg!(feature = "ui-testing") && self.auras.tall > 0.1 && kit::smooth::watched(ui.ctx()) && preview().is_none() {
            self.auras.late = if dt > SLOW { self.auras.late + dt } else { (self.auras.late - dt * 2.0).max(0.0) };
            self.auras.spare |= self.auras.late > PATIENCE;
        }
        self.breathes = true;
    }
}

#[cfg(test)]
#[path = "auras_tests.rs"]
mod tests;
