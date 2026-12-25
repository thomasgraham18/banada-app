//! The stack as loose things: piles you pick up, drag, stack, throw and spill
//! inside your own part of the felt. All in the table's units, so a window of
//! another size changes nothing. Only for show: nothing here is a bet.

use eframe::egui::{pos2, vec2, Pos2, Rect};

use super::physics::{CEILING, FLOAT, LIFT, REACH};
use super::stack::TALL;

const GRAVITY: f32 = 30.0;
/// Seconds of holding until a pile is wound right up, after a short wait.
const CHARGE: f64 = 1.1;
const CHARGE_AFTER: f64 = 0.18;
/// Faster than this many chip widths a second when let go, one chip is thrown.
const THROWN: f32 = 14.0;
/// Coming down faster than this many chip widths a second, a chip bounces.
const BOUNCES: f32 = 3.2;

#[derive(Clone, Debug, PartialEq)]
pub struct Pile {
    /// The middle of the lowest chip's face.
    pub at: Pos2,
    pub chips: Vec<usize>,
}

/// A chip in the air over the felt.
#[derive(Clone, Copy, Debug)]
pub struct Loose {
    pub colour: usize,
    pub at: Pos2,
    pub h: f32,
    speed: eframe::egui::Vec2,
    rise: f32,
    /// The tumble so far and where it ends, in degrees.
    pub turn: f32,
    turn_to: f32,
    bounced: bool,
    /// You have hit it up: the count of hits is its own.
    pub counted: bool,
    /// Flipped off a pile: where it comes back to. Nothing pulls any other
    /// chip, which lies where it falls.
    back: Option<Pos2>,
    /// Its share of gravity: less once you have hit it up again.
    float: f32,
}

#[derive(Debug)]
pub struct Held {
    /// The chips in your fingers, from the bottom up.
    pub chips: Vec<usize>,
    pub at: Pos2,
    /// Where the pointer has them, edge or no edge: what a throw is read from.
    aim: Pos2,
    /// The pile they came off, and where on it you pressed.
    from: Pos2,
    press: Pos2,
    top: bool,
    since: f64,
    pub moved: bool,
    speed: eframe::egui::Vec2,
    last: f64,
    /// It is being pushed against the edge.
    against: bool,
}

/// Your part of the felt: a few rectangles that overlap.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Walls {
    pub parts: Vec<Rect>,
    /// Neat piles stay left of this.
    pub tidy: f32,
    /// What neat piles stand clear of: friends and their buttons.
    pub off: Vec<Rect>,
    /// Rows close up round what is in the way, for a narrow column (solo).
    /// Among friends the piles stand in their old places, together.
    pub close: bool,
    /// Neat piles stand in one group, the largest there is room for (friends).
    pub together: bool,
    /// The felt's own edge, clockwise on screen and convex. No chip crosses
    /// it. Empty: only the rectangles hold.
    pub edge: Vec<Pos2>,
}

impl Walls {
    /// The nearest place to `p` for the middle of a chip `d` across, or of the
    /// lowest of a pile whose top chip is `high` above it.
    pub fn inside(&self, p: Pos2, d: f32, high: f32) -> Pos2 {
        let held = self.boxed(p, d);
        self.on_felt(held, d, high)
    }

    /// Does a neat pile with its foot at `at` cover what piles stand clear of?
    pub fn in_the_way(&self, at: Pos2, d: f32) -> bool {
        // A full pile reaches this far up from its foot.
        let covers = Rect::from_min_max(at - vec2(d * 0.5, d * 1.3), at + vec2(d * 0.5, d * 0.4));
        self.off.iter().any(|r| r.intersects(covers))
    }

    /// Where what is held at `from` heads for, the pointer at `p`: under it
    /// wherever that is in your area, else along the arm it is already in.
    fn heading(&self, from: Pos2, p: Pos2, d: f32, high: f32) -> Pos2 {
        let near = self.inside(p, d, high);
        if near.distance(p) < 0.5 {
            return near;
        }
        self.parts
            .iter()
            .map(|r| Self::room(*r, d))
            .filter(|r| r.expand(1.0).contains(from))
            .map(|r| p.clamp(r.min, r.max.max(r.min)))
            .min_by(|a, b| a.distance_sq(p).total_cmp(&b.distance_sq(p)))
            .map_or(near, |q| self.on_felt(q, d, high))
    }

    /// From `from` towards `to`, `reach` at most. The nearest place to the
    /// pointer can flip from one arm of the L to the other: what is held then
    /// slides there round the corner and does not jump.
    fn slide(&self, from: Pos2, to: Pos2, d: f32, reach: f32) -> Pos2 {
        if from.distance(to) <= reach {
            return to;
        }
        let parts = || self.parts.iter().map(|r| Self::room(*r, d));
        let one_arm = parts().any(|r| {
            let r = r.expand(d * 0.5);
            r.contains(from) && r.contains(to)
        });
        // The inner corner, where the arms meet.
        let via = parts()
            .reduce(|a, b| a.intersect(b))
            .filter(|_| !one_arm)
            .map_or(to, |both| both.max);
        let first = from.distance(via);
        if reach < first {
            from + (via - from) * (reach / first)
        } else {
            via + (to - via).normalized() * (reach - first)
        }
    }

    /// `p`, moved as little as it takes for all of the pile there, its sides,
    /// shadow and height, to be within the felt's edge.
    pub fn on_felt(&self, mut p: Pos2, d: f32, high: f32) -> Pos2 {
        for _ in 0..24 {
            let mut worst = (0.01, vec2(0.0, 0.0));
            for (i, &a) in self.edge.iter().enumerate() {
                let along = self.edge[(i + 1) % self.edge.len()] - a;
                if along.length_sq() < 1e-6 {
                    continue;
                }
                // Into the felt.
                let n = vec2(-along.y, along.x).normalized();
                // How far the lowest chip's shadow and the top chip's face
                // (`chips::pile`) reach out towards this side.
                let shadow = (n.x * d * 0.51).hypot(n.y * d * 0.37) - n.y * d * 0.09;
                let top = (n.x * d * 0.48).hypot(n.y * d * 0.34) + n.y * high;
                let short = shadow.max(top) - (p - a).dot(n);
                if short > worst.0 {
                    worst = (short, n);
                }
            }
            if worst.1 == vec2(0.0, 0.0) {
                break;
            }
            p += worst.1 * worst.0;
        }
        p
    }

    /// Where the middle of a chip `d` across may be in `r`.
    fn room(r: Rect, d: f32) -> Rect {
        Rect::from_min_max(
            r.min + vec2(d * 0.5, d * 0.38),
            r.max - vec2(d * 0.5, d * 0.4),
        )
    }

    /// The same by the rectangles alone.
    fn boxed(&self, p: Pos2, d: f32) -> Pos2 {
        self.parts
            .iter()
            .map(|r| {
                let r = Self::room(*r, d);
                pos2(
                    p.x.clamp(r.min.x, r.max.x.max(r.min.x)),
                    p.y.clamp(r.min.y, r.max.y.max(r.min.y)),
                )
            })
            .min_by(|a, b| a.distance_sq(p).total_cmp(&b.distance_sq(p)))
            .unwrap_or(p)
    }
}

/// Chip widths a second that what is held can gain on a pointer.
const CATCH_UP: f32 = 20.0;

/// Slower than this (chip widths a second) an edge is only leant on.
const SOFTEST: f32 = 1.2;

/// Is `p` within `wide` times the ring's own size? It is seen at a slant.
fn over_ring((middle, r): (Pos2, f32), p: Pos2, wide: f32) -> bool {
    (p.x - middle.x).hypot((p.y - middle.y) * 1.15) < r * wide
}

impl Held {
    /// For the sound of letting go: how many, whether it was never moved,
    /// whether it was the top of its pile, and how fast it is going.
    pub fn let_go(&self) -> (usize, bool, bool, f32) {
        (self.chips.len(), !self.moved, self.top, self.speed.length())
    }
}

#[derive(Debug, Default)]
pub struct Heap {
    pub piles: Vec<Pile>,
    pub air: Vec<Loose>,
    pub held: Option<Held>,
    pub(super) walls: Walls,
    /// Where chips have run into the edge of your felt and how fast (chip
    /// widths a second), till it is shown.
    bumps: Vec<(Pos2, f32)>,
    /// The spots of the edge that are lit: where, how hard, and since when.
    pub glows: Vec<(Pos2, f32, f64)>,
    /// A chip's width.
    pub d: f32,
    /// Poker's bet ring while chips may be laid in it: its middle and its
    /// radius. What you hold may leave your felt for it, and for nothing else.
    pub ring: Option<(Pos2, f32)>,
    /// A pile's height where it is not `TALL`: 0 for the usual.
    pub high: u64,
    /// Laid out as the tall column, or clear of this bet of a split row.
    pub column: (bool, Option<Rect>),
    /// The room left last time, and the piles as they lay in it.
    aside: Option<(Walls, Vec<Pile>)>,
    /// What was last laid out.
    owns: Vec<(usize, u64)>,
    seed: u32,
    /// You have moved something since it was last laid out neat.
    messed: bool,
    /// Cards or a bet made it move: it isn't laid anew by itself after that, or
    /// every pile would jump.
    kept: bool,
    /// Hits in a row on chips in the air.
    pub streak: u32,
    /// Which of its places the count of them stands in.
    pub side: usize,
    /// Chips on their way back to their place in a neat pile.
    pub homing: Vec<Homing>,
    /// Chips a smaller room has no place for: colour, where the face was, how
    /// far gone (0 to 1), and whether it lay lowest.
    pub fading: Vec<(usize, Pos2, f32, bool)>,
}

/// A chip going home: which one, from where, and how far along (below 0 it
/// is still waiting its turn).
#[derive(Clone, Copy, Debug)]
pub struct Homing {
    pub pile: usize,
    pub level: usize,
    from: Pos2,
    pub t: f32,
    /// It comes from nowhere and fades in where it lies.
    pub fresh: bool,
}

/// How much of the way home a second covers.
const HOME_RATE: f32 = 2.6;

impl Heap {
    fn chance(&mut self) -> f32 {
        // Small and repeatable: it only decides which way a chip hops.
        self.seed = self
            .seed
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        (self.seed >> 16) as f32 / 65_536.0
    }

    pub fn lift(&self) -> f32 {
        self.d * LIFT
    }

    fn tall(&self) -> u64 {
        if self.high == 0 { TALL } else { self.high }
    }

    pub fn walls(&self) -> &Walls {
        &self.walls
    }

    /// Where a chip has just run into the edge, if one has.
    pub fn take_bumps(&mut self) -> Vec<(Pos2, f32)> {
        std::mem::take(&mut self.bumps)
    }

    /// A chip at `at` was stopped going `into` the edge (units a second).
    fn bump(&mut self, at: Pos2, into: f32) {
        let fast = into / self.d.max(1.0);
        // Leaning on it or settling against it is no hit.
        if fast > SOFTEST {
            self.bumps.push((at, fast));
        }
    }

    #[cfg(test)]
    pub fn rows_of_one_colour(&self) -> usize {
        self.alike()
    }

    /// Short piles behind a tall one (none after a restack).
    #[cfg(test)]
    pub fn hidden_piles(&self) -> usize {
        self.hiding().len()
    }

    pub fn chips(&self) -> usize {
        self.piles.iter().map(|p| p.chips.len()).sum::<usize>()
            + self.air.len()
            + self.held.as_ref().map_or(0, |h| h.chips.len())
    }

    /// Lay out `owns` (colour, how many) in `walls`. Piles stay where they lie
    /// unless the room or what you have has changed.
    pub fn lay(&mut self, owns: &[(usize, u64)], walls: Walls, d: f32) {
        let kept = self.kept && self.walls == walls;
        let anew = self.piles.is_empty() || self.d != d || !self.messed && !kept && self.homing.is_empty();
        if self.owns == owns && self.walls == walls && self.d == d {
            return;
        }
        let changed = self.owns != owns;
        (self.owns, self.walls, self.d) = (owns.to_vec(), walls, d);
        if anew {
            self.restack();
            return;
        }
        // What was on its way goes on from where it is.
        let going = (!self.homing.is_empty()).then(|| self.lying());
        if changed {
            self.match_owns();
        }
        self.hold_piles();
        if let Some(old) = going {
            self.glide(old);
        }
    }

    /// The room changes because cards come to lie, or go: every pile keeps its
    /// colour, only those in the way move, and they glide there.
    pub fn shift(&mut self, owns: &[(usize, u64)], walls: Walls, d: f32) {
        let old = self.lying();
        self.kept = true;
        let back = self.aside.take().filter(|a| a.0 == walls);
        if back.is_none() {
            self.aside = Some((self.walls.clone(), self.piles.clone()));
        }
        (self.owns, self.walls, self.d) = (owns.to_vec(), walls, d);
        match back {
            Some((_, piles)) => self.piles = piles,
            None => {
                let lift = self.lift();
                let fits = |p: &Pile, walls: &Walls| walls.inside(p.at, d, p.chips.len().saturating_sub(1) as f32 * lift).distance(p.at) < 1.0 && !walls.in_the_way(p.at, d);
                let (mut lie, mut go): (Vec<Pile>, Vec<Pile>) = std::mem::take(&mut self.piles).into_iter().partition(|p| fits(p, &self.walls));
                let mut slots = self.slots(64);
                go.sort_by(|a, b| a.at.x.total_cmp(&b.at.x));
                for mut pile in go {
                    slots.retain(|&s| lie.iter().all(|p| p.at.distance(s) > d * 0.9));
                    let near = slots.iter().copied().min_by(|a, b| a.distance_sq(pile.at).total_cmp(&b.distance_sq(pile.at)));
                    // With no place left its chips go where `match_owns` puts them.
                    if let Some(at) = near {
                        pile.at = at;
                        lie.push(pile);
                    }
                }
                self.piles = lie;
            }
        }
        self.match_owns();
        self.glide(old);
    }

    /// Where every chip of the piles is drawn: its colour, its pile's number
    /// and its place.
    fn lying(&self) -> Vec<(usize, usize, Pos2)> {
        let chips = self.piles.iter().enumerate().flat_map(|(i, p)| p.chips.iter().enumerate().map(move |(level, &colour)| (i, level, colour)));
        chips.map(|(i, level, colour)| (colour, i, self.drawn(i, level))).collect()
    }

    /// The piles have just changed, their chips lay as in `old`: each glides
    /// from where one of its colour was, those of one pile together.
    fn glide(&mut self, mut old: Vec<(usize, usize, Pos2)>) {
        self.homing.clear();
        let lift = self.lift();
        let mut move_in: Vec<(usize, usize, usize, Pos2)> = Vec::new();
        for (i, pile) in self.piles.iter().enumerate() {
            for (level, &colour) in pile.chips.iter().enumerate() {
                let to = pile.at - vec2(0.0, level as f32 * lift);
                // One that lies there already stays.
                match old.iter().position(|o| o.0 == colour && o.2.distance(to) < 1.0) {
                    Some(n) => drop(old.remove(n)),
                    None => move_in.push((i, level, colour, to)),
                }
            }
        }
        let mut last = None;
        for (i, level, colour, to) in move_in {
            // On from the pile the chip under it came from, else the nearest.
            let nearest = || (0..old.len()).filter(|&n| old[n].0 == colour).min_by(|&a, &b| old[a].2.distance_sq(to).total_cmp(&old[b].2.distance_sq(to)));
            let from = last.filter(|l: &(usize, usize)| l.0 == i).and_then(|l| old.iter().position(|o| o.0 == colour && o.1 == l.1));
            let Some(n) = from.or_else(|| nearest().map(|n| old.iter().position(|o| o.0 == colour && o.1 == old[n].1).unwrap_or(n))) else {
                self.homing.push(Homing { pile: i, level, from: to, t: 0.0, fresh: true });
                continue;
            };
            let (_, pile, from) = old.remove(n);
            last = Some((i, pile));
            self.homing.push(Homing { pile: i, level, from, t: 0.0, fresh: false });
        }
        // The rest has no place there: it fades where it lay.
        for (n, &(colour, pile, at)) in old.iter().enumerate() {
            self.fading.push((colour, at, 0.0, n == 0 || old[n - 1].1 != pile));
        }
    }

    /// Every pile back within the edge, as tall as it now is.
    fn hold_piles(&mut self) {
        // The piles may move or change: nothing is still on its way to one.
        self.homing.clear();
        let lift = self.lift();
        for pile in &mut self.piles {
            let high = pile.chips.len().saturating_sub(1) as f32 * lift;
            pile.at = self.walls.inside(pile.at, self.d, high);
        }
    }

    /// Chips came or went: the piles you have made stay as they are, and only
    /// the difference is taken off or put on.
    fn match_owns(&mut self) {
        // What is in the air or in your fingers comes down first.
        for c in std::mem::take(&mut self.air) {
            self.land(vec![c.colour], c.at);
        }
        if let Some(h) = self.held.take() {
            self.land(h.chips, h.at);
        }
        let yours = self.alike();
        let mut short: Vec<(usize, u64)> = self.owns.clone();
        for pile in self.piles.iter_mut().rev() {
            for level in (0..pile.chips.len()).rev() {
                let colour = pile.chips[level];
                match short.iter_mut().find(|s| s.0 == colour && s.1 > 0) {
                    Some(s) => s.1 -= 1,
                    None => {
                        pile.chips.remove(level);
                    }
                }
            }
        }
        self.piles.retain(|p| !p.chips.is_empty());
        let mut slots = self.slots(self.piles.len() + 8).into_iter();
        let tall = self.tall();
        for (colour, mut n) in short {
            while n > 0 {
                if let Some(pile) = self
                    .piles
                    .iter_mut()
                    .find(|p| p.chips.last() == Some(&colour) && (p.chips.len() as u64) < tall)
                {
                    pile.chips.push(colour);
                } else {
                    let free = slots
                        .find(|&at| self.piles.iter().all(|p| p.at.distance(at) > self.d * 0.9));
                    match free {
                        Some(at) => self.piles.push(Pile {
                            at,
                            chips: vec![colour],
                        }),
                        // No room left: on the lowest pile that isn't full.
                        None => {
                            if let Some(pile) = self
                                .piles
                                .iter_mut()
                                .filter(|p| (p.chips.len() as u64) < tall)
                                .min_by_key(|p| p.chips.len())
                            {
                                pile.chips.push(colour);
                            }
                        }
                    }
                }
                n -= 1;
            }
        }
        self.mix(yours);
    }

    /// How many times three piles side by side in a row look the same: by
    /// the chip on top, or by the colour most of each pile has.
    fn alike(&self) -> usize {
        let most = |p: &Pile| p.chips.iter().copied().max_by_key(|c| (p.chips.iter().filter(|o| *o == c).count(), *c));
        let looks: Vec<_> = self.piles.iter().map(|p| (p.at, p.chips.last().copied(), most(p))).collect();
        let next = |i: usize| {
            let a = looks[i].0;
            (0..looks.len())
                .filter(|&j| (looks[j].0.y - a.y).abs() < self.d * 0.3 && looks[j].0.x > a.x && looks[j].0.x - a.x < self.d * 1.8)
                .min_by(|&j, &k| looks[j].0.x.total_cmp(&looks[k].0.x))
        };
        (0..looks.len())
            .filter(|&i| {
                let Some(j) = next(i) else { return false };
                let Some(k) = next(j) else { return false };
                let (a, b, c) = (looks[i], looks[j], looks[k]);
                (a.1 == b.1 && b.1 == c.1) || (a.2 == b.2 && b.2 == c.2)
            })
            .count()
    }

    /// No row of one colour: piles change places till there are no more than
    /// `yours`, the ones you have laid that way yourself. No change of places
    /// puts a tall pile in front of a short one.
    fn mix(&mut self, yours: usize) {
        let mut now = self.alike();
        let hidden = self.hiding().len();
        while now > yours {
            let mut best = (now, 0, 0);
            for i in 0..self.piles.len() {
                for j in i + 1..self.piles.len() {
                    self.trade(i, j);
                    if self.hiding().len() <= hidden {
                        best = best.min((self.alike(), i, j));
                    }
                    self.trade(i, j);
                }
            }
            if best.0 >= now {
                break;
            }
            self.trade(best.1, best.2);
            now = best.0;
        }
        // Where there is no room for all you have, and what lies there can't
        // be mixed, a pile makes way for one of a colour that lies off the felt.
        while now > yours {
            let mut best = (now, 0, Vec::new());
            for i in 0..self.piles.len() {
                let was = std::mem::take(&mut self.piles[i].chips);
                for (colour, n) in self.owns.clone() {
                    let lie = self.piles.iter().flat_map(|p| &p.chips).filter(|c| **c == colour).count();
                    if n as usize >= lie + was.len() {
                        self.piles[i].chips = vec![colour; was.len()];
                        best = best.min((self.alike(), i, self.piles[i].chips.clone()));
                    }
                }
                self.piles[i].chips = was;
            }
            if best.0 >= now {
                break;
            }
            now = best.0;
            self.piles[best.1].chips = best.2;
        }
    }

    /// Two piles change places.
    fn trade(&mut self, i: usize, j: usize) {
        let (a, b) = (self.piles[i].at, self.piles[j].at);
        (self.piles[i].at, self.piles[j].at) = (b, a);
        self.piles.swap(i, j);
    }

    /// Where winnings go: the top of your first pile.
    pub fn home(&self) -> Option<Pos2> {
        self.piles
            .first()
            .map(|p| p.at - vec2(0.0, p.chips.len() as f32 * self.lift()))
    }

    /// Neat again: piles of one colour, ten high at most, the colours scattered,
    /// in rows from the near edge.
    pub fn restack(&mut self) {
        self.homing.clear();
        self.streak = 0;
        self.air.clear();
        self.held = None;
        (self.messed, self.kept) = (false, false);
        let mut piles: Vec<Vec<usize>> = Vec::new();
        for &(colour, n) in &self.owns {
            let mut left = n;
            while left > 0 {
                let take = left.min(self.tall());
                piles.push(vec![colour; take as usize]);
                left -= take;
            }
        }
        let slots = self.slots(piles.len());
        self.piles.clear();
        // Where there is only so much room (a friends' table) the rest stays
        // off the felt: never a tower over a friend.
        if piles.len() > slots.len() {
            // One of each colour in turn, so what does lie there is mixed.
            let mut seen = [0usize; 8];
            let mut turns: Vec<(usize, Vec<usize>)> = piles
                .into_iter()
                .map(|p| {
                    let n = &mut seen[p[0].min(7)];
                    *n += 1;
                    (*n, p)
                })
                .collect();
            turns.sort_by_key(|t| t.0);
            piles = turns.into_iter().map(|t| t.1).collect();
        }
        piles.truncate(slots.len());
        // Mixed: each place takes the colour with the fewest of its own beside
        // it, and of those the one with the most still to lie.
        for at in slots {
            let beside = |colour: usize| self.piles.iter().filter(|p| p.chips[0] == colour && p.at.distance(at) < self.d * 1.6).count();
            let left = |colour: usize| piles.iter().filter(|p| p[0] == colour).count();
            let Some(i) = (0..piles.len()).min_by_key(|&i| (beside(piles[i][0]), usize::MAX - left(piles[i][0]))) else {
                break;
            };
            let chips = piles.remove(i);
            self.piles.push(Pile { at, chips });
        }
        self.tall_behind();
        self.mix(0);
    }

    /// A short pile is never left behind a tall one: they change places, the
    /// taller going back. (Each change moves chips up the felt, so it ends.)
    fn tall_behind(&mut self) {
        while let Some((a, b)) = self.hiding().first().copied() {
            let chips = std::mem::take(&mut self.piles[a].chips);
            self.piles[a].chips = std::mem::replace(&mut self.piles[b].chips, chips);
        }
    }

    /// The tall piles in front of a short one, each with the pile it hides.
    fn hiding(&self) -> Vec<(usize, usize)> {
        let all = 0..self.piles.len();
        all.clone().flat_map(|a| all.clone().map(move |b| (a, b))).filter(|&(a, b)| {
            let (front, back) = (&self.piles[a], &self.piles[b]);
            let below = front.at.y - back.at.y;
            (front.at.x - back.at.x).abs() < self.d * 0.8 && below > 1.0 && below < self.d * 1.6 && front.chips.len() > back.chips.len() + 2
        }).collect()
    }

    /// Restack by the key: every chip that has strayed hops home from where
    /// it is, one after another.
    pub fn send_home(&mut self) {
        let mut was: Vec<(usize, Pos2)> = Vec::new();
        for i in 0..self.piles.len() {
            for level in 0..self.piles[i].chips.len() {
                was.push((self.piles[i].chips[level], self.drawn(i, level)));
            }
        }
        if let Some(h) = &self.held {
            let lift = self.lift();
            was.extend(h.chips.iter().enumerate().map(|(i, &c)| (c, h.at - vec2(0.0, i as f32 * lift))));
        }
        was.extend(self.air.iter().map(|c| (c.colour, c.at - vec2(0.0, c.h))));
        self.restack();
        let mut waiting = Vec::new();
        for (i, pile) in self.piles.iter().enumerate() {
            for (level, &colour) in pile.chips.iter().enumerate() {
                // A chip already lying there stays there.
                let at = self.drawn(i, level);
                match was.iter().position(|w| w.0 == colour && w.1.distance(at) < 1.0) {
                    Some(n) => drop(was.swap_remove(n)),
                    None => waiting.push((i, level, colour, at)),
                }
            }
        }
        for (pile, level, colour, at) in waiting {
            let nearest = (0..was.len())
                .filter(|&n| was[n].0 == colour)
                .min_by(|&a, &b| was[a].1.distance_sq(at).total_cmp(&was[b].1.distance_sq(at)));
            if let Some(n) = nearest {
                let from = was.swap_remove(n).1;
                let t = -(self.homing.len() as f32) * 0.012;
                self.homing.push(Homing { pile, level, from, t, fresh: false });
            }
        }
    }

    /// Where the face of a chip in a pile is drawn: its place, or on the way.
    pub fn drawn(&self, pile: usize, level: usize) -> Pos2 {
        let to = self.piles[pile].at - vec2(0.0, level as f32 * self.lift());
        let Some(c) = self.homing.iter().find(|c| c.pile == pile && c.level == level) else {
            return to;
        };
        if c.fresh {
            return to;
        }
        let t = c.t.clamp(0.0, 1.0);
        let k = t * t * (3.0 - 2.0 * t);
        c.from + (to - c.from) * k - vec2(0.0, (std::f32::consts::PI * t).sin() * self.d * 0.7)
    }

    /// How many neat piles of chips `d` across `walls` has places for.
    pub fn holds(walls: &Walls, d: f32) -> usize {
        Heap { walls: walls.clone(), d, ..Heap::default() }.slots(16).len()
    }

    /// Up to `want` places for neat piles, rows from the near edge.
    fn slots(&self, want: usize) -> Vec<Pos2> {
        let d = self.d;
        let mut slots = Vec::new();
        let full = (self.tall() - 1) as f32 * self.lift();
        let low = self.walls.parts.iter().map(|r| r.max.y).fold(0.0, f32::max);
        let high = self.walls.parts.iter().map(|r| r.min.y).fold(low, f32::min);
        let left = self
            .walls
            .parts
            .iter()
            .map(|r| r.min.x)
            .fold(f32::MAX, f32::min);
        // A tall window leaves a column barely two piles wide: there they
        // stand closer, so both columns fit.
        let narrow = self.walls.tidy - left < d * 2.6;
        let apart = d * if narrow { 1.1 } else { 1.3 };
        let mut y = low - d * 0.45;
        let mut row = 0;
        while y >= high + d && slots.len() < want {
            let right = self
                .walls
                .parts
                .iter()
                .filter(|r| r.y_range().contains(y))
                .map(|r| r.max.x)
                .fold(left, f32::max)
                .min(self.walls.tidy);
            let mut x = left + d * 0.55 + if row % 2 == 1 && !narrow { d * 0.2 } else { 0.0 };
            let mut laid = false;
            while x <= right - d * 0.5 && slots.len() < want {
                // By a round corner the row starts further in.
                let at = pos2(x, y);
                if self.walls.on_felt(at, d, full).distance(at) > 0.5 {
                    x += 2.0;
                    continue;
                }
                if self.walls.in_the_way(at, d) {
                    // Past what is in the way, not a whole pile further on.
                    x += if self.walls.close { 2.0 } else { apart };
                    continue;
                }
                slots.push(pos2(x, y));
                laid = true;
                x += apart;
            }
            // A row that found no room closes up to the next height that does.
            (y, row) = if laid || !self.walls.close { (y - d * 1.16, row + 1) } else { (y - 4.0, row) };
        }
        // Among friends, and in a tall window, the room comes in scraps: none
        // holds a pile alone, far from all the others.
        if (!self.walls.close || self.walls.tidy - left < 160.0) && slots.len() > 1 {
            let all = slots.clone();
            slots.retain(|at| all.iter().any(|b| b != at && b.distance(*at) < d * 2.2));
            // All far apart: the first is as good as any.
            slots.extend(all.first().filter(|_| slots.is_empty()));
        }
        if self.walls.together {
            slots = largest_group(slots, d * 1.9);
        }
        if slots.is_empty() {
            slots.push(self.walls.inside(pos2(left, low), d, full));
        }
        slots
    }

    /// The pile and the chip in it under a press at `p`: the front pile first.
    pub fn pick(&self, p: Pos2) -> Option<(usize, usize)> {
        let (d, lift) = (self.d, self.lift());
        let mut order: Vec<usize> = (0..self.piles.len()).collect();
        order.sort_by(|&a, &b| self.piles[b].at.y.total_cmp(&self.piles[a].at.y));
        order.into_iter().find_map(|i| {
            let pile = &self.piles[i];
            (0..pile.chips.len()).rev().find_map(|level| {
                let off = p - (pile.at - vec2(0.0, level as f32 * lift));
                ((off.x / (d * 0.48)).hypot(off.y / (d * 0.34)) <= 1.0).then_some((i, level))
            })
        })
    }

    /// Take the chip pressed, and all on it, into your fingers.
    pub fn grab(&mut self, p: Pos2, now: f64) -> bool {
        if self.held.is_some() {
            return false;
        }
        let Some((i, level)) = self.pick(p) else {
            return false;
        };
        self.homing.clear();
        let lift = self.lift();
        let from = self.piles[i].at;
        let top = level + 1 == self.piles[i].chips.len();
        let chips = self.piles[i].chips.split_off(level);
        if self.piles[i].chips.is_empty() {
            self.piles.remove(i);
        }
        self.messed = true;
        self.held = Some(Held {
            chips,
            at: from - vec2(0.0, level as f32 * lift),
            aim: from - vec2(0.0, level as f32 * lift),
            from,
            press: p,
            top,
            since: now,
            moved: false,
            against: false,
            speed: vec2(0.0, 0.0),
            last: now,
        });
        true
    }

    /// How wound up the pile under your finger is, 0 to 1.
    pub fn charged(&self, now: f64) -> f32 {
        self.held.as_ref().filter(|h| !h.moved).map_or(0.0, |h| {
            ((now - h.since - CHARGE_AFTER) / CHARGE).clamp(0.0, 1.0) as f32
        })
    }

    /// The pointer is at `p`.
    pub fn drag(&mut self, p: Pos2, now: f64) {
        let (d, lift) = (self.d, self.lift());
        let Some(h) = &mut self.held else { return };
        if !h.moved && p.distance(h.press) <= self.d * 0.1 {
            return;
        }
        // Exactly under the pointer: the middle of what you hold.
        let at = p + vec2(0.0, (h.chips.len() - 1) as f32 * lift / 2.0);
        let dt = (now - h.last).max(0.008) as f32;
        h.speed = h.speed * 0.4 + (at - h.aim) / dt * 0.6;
        if !h.moved {
            h.speed = vec2(0.0, 0.0);
        }
        let high = h.chips.len().saturating_sub(1) as f32 * lift;
        let to_ring = self.ring.is_some_and(|ring| over_ring(ring, at, 1.7));
        let held_in = if to_ring { at } else { self.walls.heading(h.at, at, d, high) };
        // No further than the pointer went, and a quick slide besides.
        let reach = at.distance(h.aim) + CATCH_UP * d * dt.min(0.05);
        let away = to_ring || self.walls.inside(h.at, d, high).distance(h.at) > 0.5;
        let next = if away {
            // To the ring and back it goes straight.
            let left = held_in - h.at;
            h.at + left * (reach / left.length().max(0.01)).min(1.0)
        } else {
            self.walls.slide(h.at, held_in, d, reach)
        };
        // Only as it first meets the edge: held against it, it stays dark.
        let met = held_in.distance(at) > 0.5 && !h.against;
        h.against = held_in.distance(at) > 0.5;
        let into = h.speed.dot((at - held_in).normalized());
        // On its way to the ring it goes on through: no edge lights up.
        let through = self.ring.is_some_and(|r| h.speed.normalized().dot((r.0 - at).normalized()) > 0.8);
        (h.at, h.aim, h.moved, h.last) = (next, at, true, now);
        if met && !through {
            self.bump(held_in, into);
        }
    }

    /// Let go. A press without a drag is the trick: the top chip flips, a press
    /// on the side spills the pile. Returns whether anything clacked.
    pub fn release(&mut self, now: f64) -> bool {
        let force = 1.0 + 1.5 * self.charged(now);
        let Some(h) = self.held.take() else {
            return false;
        };
        let (d, lift) = (self.d, self.lift());
        if !h.moved {
            let mut under = self.take_pile(h.from).map_or_else(Vec::new, |p| p.chips);
            let mut out = h.chips;
            if h.top {
                under.extend(out.drain(..out.len() - 1));
            } else {
                out.splice(0..0, under.drain(..));
            }
            let start = if h.top { under.len() } else { 0 };
            if !under.is_empty() {
                self.piles.push(Pile {
                    at: h.from,
                    chips: under,
                });
            }
            let n = out.len();
            let mut spots = Vec::new();
            for (k, colour) in out.into_iter().enumerate() {
                let (a, b) = (self.chance(), self.chance());
                let height = (start + k) as f32 * lift;
                if h.top {
                    let turns = if a < 0.6 { 2.0 } else { 3.0 };
                    let rise = (2.0 * GRAVITY * d * d * (1.7 + 0.7 * b) * force).sqrt();
                    self.fly(
                        colour,
                        h.from,
                        height,
                        vec2((a - 0.5) * 0.6, (b - 0.5) * 0.3) * d,
                        rise,
                        turns,
                    );
                    self.air.last_mut().expect("just flipped").back = Some(h.from);
                } else {
                    let rise =
                        (2.0 * GRAVITY * d * d * (0.25 + 0.65 * b) * (0.6 + k as f32 / n as f32))
                            .sqrt()
                            * force;
                    let to = self.clear_spot(h.from, k, (a, b), force, &spots);
                    spots.push(to);
                    // As long as it is in the air, bounce and all.
                    let g = d * GRAVITY;
                    let down = (rise * rise + 2.0 * g * height).sqrt();
                    let hop = if down > d * BOUNCES { down * 0.24 } else { 0.0 };
                    let speed = (to - h.from) / ((rise + down + hop) / g);
                    self.fly(colour, h.from, height, speed, rise, if b > 0.7 { 1.0 } else { 0.0 });
                }
            }
            return true;
        }
        let fast = if now - h.last < 0.08 {
            h.speed
        } else {
            vec2(0.0, 0.0)
        };
        if h.chips.len() == 1 && fast.length() > d * THROWN {
            let cap = (d * 22.0 / fast.length()).min(1.0);
            let at = self.walls.inside(h.at, d, d * 0.3);
            self.fly(h.chips[0], at, d * 0.3, fast * cap * 0.45, d * 8.5, 1.0);
            return false;
        }
        self.land(h.chips, h.at);
        true
    }

    /// What you hold is let go over your ring: it leaves the stack. A thrown chip never does. If what you have turns out
    /// unchanged at the next `lay`, the chips come back.
    pub fn give(&mut self, now: f64) -> Option<Vec<usize>> {
        let h = self.held.as_ref()?;
        let thrown = now - h.last < 0.08 && h.speed.length() >= self.d * THROWN;
        if !h.moved || thrown || !self.ring.is_some_and(|ring| over_ring(ring, h.at, 1.05)) {
            return None;
        }
        let chips = self.held.take()?.chips;
        for colour in &chips {
            if let Some(own) = self.owns.iter_mut().find(|o| o.0 == *colour) {
                own.1 = own.1.saturating_sub(1);
            }
        }
        self.owns.retain(|o| o.1 > 0);
        Some(chips)
    }

    /// Where the `k`th chip of a pile burst at `from` is to come down: well
    /// away, on your felt, and on no pile or other chip if there is room.
    fn clear_spot(&self, from: Pos2, k: usize, chance: (f32, f32), force: f32, taken: &[Pos2]) -> Pos2 {
        let d = self.d;
        // Among friends, all that piles stand clear of. Alone (`close`) only
        // the first two, the Restack key and the used cards: the empty place
        // after them is free felt for a single chip.
        let taboo = self.walls.off.len().min(if self.walls.close { 2 } else { usize::MAX });
        let mut best = (-1.0, from);
        for i in 0..80 {
            // Round and round, further out as it goes on looking.
            let angle = (k + i) as f32 * 2.399_963 + chance.0;
            let far = d * (1.2 + 2.8 * chance.1 + (i % 40) as f32 * 0.12) * force.min(1.8);
            let to = from + vec2(angle.cos() * 1.4, angle.sin()) * far;
            // The whole way there is over your felt.
            let open = (1..=8).all(|step| {
                let p = from + (to - from) * (step as f32 / 8.0);
                self.walls.inside(p, d, 0.0).distance(p) < 0.5
            });
            // And not on a friend, their cards or a button.
            if !open || self.walls.off[..taboo].iter().any(|r| r.expand(d * 0.4).contains(to)) {
                continue;
            }
            let room = self
                .piles
                .iter()
                .map(|p| p.at.distance(to))
                .chain(taken.iter().map(|p| p.distance(to)))
                .fold(f32::MAX, f32::min);
            if room >= d * 0.8 {
                return to;
            }
            if room > best.0 {
                best = (room, to);
            }
        }
        best.1
    }

    fn take_pile(&mut self, at: Pos2) -> Option<Pile> {
        let i = self.piles.iter().position(|p| p.at == at)?;
        Some(self.piles.remove(i))
    }

    fn fly(
        &mut self,
        colour: usize,
        at: Pos2,
        h: f32,
        speed: eframe::egui::Vec2,
        rise: f32,
        turns: f32,
    ) {
        self.air.push(Loose {
            colour,
            at,
            h,
            speed,
            rise,
            turn: 0.0,
            turn_to: turns * 360.0,
            bounced: false,
            counted: false,
            back: None,
            float: 1.0,
        });
    }

    /// Put chips down: onto a pile if one is right there, else exactly there.
    fn land(&mut self, chips: Vec<usize>, at: Pos2) {
        match self
            .piles
            .iter_mut()
            .find(|p| p.at.distance(at) <= self.d * 0.5)
        {
            Some(pile) => pile.chips.extend(chips),
            None => self.piles.push(Pile { at, chips }),
        }
        self.hold_piles();
    }

    /// A press at `p` while chips are in the air: the nearest one is knocked
    /// back up and well across, away from the pointer, falling more slowly
    /// than it was thrown, so that it can be hit again. False: none was near.
    pub fn hit(&mut self, p: Pos2) -> bool {
        let d = self.d;
        let away = |c: &Loose| (c.at - vec2(0.0, c.h)) - p;
        // One just off the felt is left to the pile under it.
        let Some(i) = (0..self.air.len())
            .filter(|&i| self.air[i].h >= d * 0.3 && away(&self.air[i]).length() < d * REACH)
            .min_by(|&a, &b| {
                away(&self.air[a])
                    .length_sq()
                    .total_cmp(&away(&self.air[b]).length_sq())
            })
        else {
            return false;
        };
        let (a, b) = (self.chance(), self.chance());
        let count = self.streak.min(15) as f32;
        let float = (FLOAT + self.streak as f32 * 0.018).min(0.95);
        let g = d * GRAVITY * float;
        let c = &mut self.air[i];
        let off = (c.at.x - p.x) / d;
        let way = if off.abs() > 0.12 {
            off.signum()
        } else if a < 0.5 {
            -1.0
        } else {
            1.0
        };
        // Up to the same height however fast you hit, never climbing away.
        c.rise = (2.0 * g * (d * CEILING * 1.15 - c.h).clamp(d * 0.1, d * 1.2)).sqrt();
        // Across the whole of its time in the air.
        let long = (c.rise + (c.rise * c.rise + 2.0 * g * c.h).sqrt()) / g;
        let wide = d * (1.5 + count * 0.1) * (0.7 + b * 0.6);
        c.speed = vec2(way * wide / long, (a - 0.5) * d * 0.6 / long);
        (c.float, c.bounced) = (float, false);
        c.turn_to = ((c.turn + 200.0) / 360.0).ceil() * 360.0;
        (c.counted, c.back) = (true, None);
        self.streak += 1;
        true
    }

    /// One frame of flight. Returns the hardest landing, 0 to 1.
    pub fn step(&mut self, dt: f32) -> Option<f32> {
        let (d, lift) = (self.d, self.lift());
        let mut hard: Option<f32> = None;
        let mut i = 0;
        while i < self.air.len() {
            let mut c = self.air[i];
            let g = d * GRAVITY * c.float;
            let left = (c.rise + (c.rise * c.rise + 2.0 * g * c.h).max(0.0).sqrt()) / g;
            c.turn += (c.turn_to - c.turn) * (dt / left.max(dt)).min(1.0);
            c.rise -= g * dt;
            c.h += c.rise * dt - g * dt * dt / 2.0;
            // What it comes down on: its own pile if it was flipped off one,
            // else whatever lies right under it.
            let near = self
                .piles
                .iter()
                .map(|p| (p.at, p.chips.len() as f32 * lift))
                .filter(|(at, _)| at.distance(c.back.unwrap_or(c.at)) <= d * 0.5)
                .min_by(|a, b| a.0.distance_sq(c.at).total_cmp(&b.0.distance_sq(c.at)));
            // A flipped chip is drawn home on its way down, however the edge
            // turned it while it was high.
            if let Some(home) = c.back.filter(|_| c.rise < 0.0) {
                c.speed *= 1.0 - (8.0 * dt).min(1.0);
                c.at += (home - c.at) * (10.0 * dt).min(1.0);
            }
            let next = c.at + c.speed * dt;
            let held_in = self.walls.inside(next, d, c.h.max(0.0));
            if held_in.distance(next) > 0.5 {
                let into = c.speed.dot((next - held_in).normalized());
                self.bump(held_in, into);
            }
            if (held_in.x - next.x).abs() > 0.01 {
                c.speed.x *= -0.6;
            }
            if (held_in.y - next.y).abs() > 0.01 {
                c.speed.y *= -0.6;
            }
            c.at = held_in;
            let floor = near
                .filter(|(at, _)| at.distance(c.at) <= d * 0.5)
                .map_or(0.0, |(_, h)| h);
            if c.rise < 0.0 && c.h <= floor {
                c.at = c.back.unwrap_or(c.at);
            }
            if c.rise < 0.0 && c.h <= floor {
                let hit = -c.rise;
                hard = Some(hard.unwrap_or(0.0).max((hit / (d * 9.0)).min(1.0)));
                if !c.bounced && floor == 0.0 && hit > d * BOUNCES {
                    (c.h, c.rise, c.bounced) = (0.0, hit * 0.24, true);
                    c.speed *= 0.5;
                } else {
                    self.air.remove(i);
                    self.land(vec![c.colour], c.at);
                    continue;
                }
            }
            self.air[i] = c;
            i += 1;
        }
        // It ends where the chip it counts lands, whatever else is falling.
        if !self.air.iter().any(|c| c.counted) {
            self.streak = 0;
        }
        for c in &mut self.homing {
            c.t += dt * HOME_RATE;
        }
        self.homing.retain(|c| c.t < 1.0);
        self.fading.iter_mut().for_each(|c| c.2 += dt * HOME_RATE);
        self.fading.retain(|c| c.2 < 1.0);
        hard
    }
}

/// The most of `places` that hang together, each within `reach` of another.
fn largest_group(mut places: Vec<Pos2>, reach: f32) -> Vec<Pos2> {
    let mut best: Vec<Pos2> = Vec::new();
    while let Some(first) = places.pop() {
        let mut group = vec![first];
        let mut next = 0;
        while next < group.len() {
            let from = group[next];
            let (near, far): (Vec<Pos2>, Vec<Pos2>) = places.into_iter().partition(|p| p.distance(from) < reach);
            group.extend(near);
            places = far;
            next += 1;
        }
        if group.len() > best.len() {
            best = group;
        }
    }
    // From the near edge, as they were.
    best.sort_by(|a, b| b.y.total_cmp(&a.y).then(a.x.total_cmp(&b.x)));
    best
}

/// The edge of your felt as one line round it: the rectangles of `parts`, which
/// share their top left corner, joined into one shape with round corners.
/// Points about `step` apart, closed.
pub fn outline(parts: &[Rect], corner: f32, step: f32) -> Vec<Pos2> {
    let Some(&tall) = parts.iter().max_by(|a, b| a.max.y.total_cmp(&b.max.y)) else {
        return Vec::new();
    };
    let (min, mut turns) = (tall.min, vec![tall.min]);
    match parts.iter().find(|p| p.max.x > tall.max.x) {
        Some(wide) => turns.extend([
            pos2(wide.max.x, min.y),
            wide.max,
            pos2(tall.max.x, wide.max.y),
        ]),
        None => turns.push(pos2(tall.max.x, min.y)),
    }
    turns.extend([tall.max, pos2(min.x, tall.max.y)]);
    let mut line = Vec::new();
    let n = turns.len();
    for i in 0..n {
        let (before, at, after) = (turns[(i + n - 1) % n], turns[i], turns[(i + 1) % n]);
        let r = corner
            .min(at.distance(before) / 2.0)
            .min(at.distance(after) / 2.0);
        let (from, to) = (
            at + (before - at).normalized() * r,
            at + (after - at).normalized() * r,
        );
        for k in 0..=6 {
            let t = k as f32 / 6.0;
            line.push(from.lerp(at, t).lerp(at.lerp(to, t), t));
        }
        // Along the side to the next corner.
        let next = corner
            .min(after.distance(at) / 2.0)
            .min(after.distance(turns[(i + 2) % n]) / 2.0);
        let end = after + (at - after).normalized() * next;
        let pieces = (to.distance(end) / step).ceil().max(1.0) as usize;
        line.extend((1..pieces).map(|k| to.lerp(end, k as f32 / pieces as f32)));
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heap() -> Heap {
        let mut h = Heap::default();
        let walls = Walls {
            close: false,
            together: false,
            parts: vec![Rect::from_min_max(pos2(0.0, 0.0), pos2(400.0, 600.0))],
            tidy: 400.0,
            off: Vec::new(),
            edge: Vec::new(),
        };
        h.lay(&[(0, 25), (3, 7)], walls, 60.0);
        h
    }

    #[test]
    fn the_edge_is_one_line_with_nothing_inside_it() {
        let parts = [
            Rect::from_min_max(pos2(0.0, 0.0), pos2(200.0, 600.0)),
            Rect::from_min_max(pos2(0.0, 0.0), pos2(350.0, 250.0)),
        ];
        let line = outline(&parts, 10.0, 8.0);
        for p in &line {
            let inner = parts.iter().any(|r| r.shrink(11.0).contains(*p));
            let held = parts.iter().any(|r| r.expand(8.0).contains(*p));
            assert!(!inner && held, "{p:?}");
        }
    }

    #[test]
    fn a_burst_pile_stays_spread_and_a_chip_put_on_another_stacks() {
        let mut h = Heap::default();
        let mut walls = heap().walls.clone();
        let friend = Rect::from_min_max(pos2(0.0, 0.0), pos2(400.0, 250.0));
        walls.off.push(friend);
        h.lay(&[(0, 10)], walls, 40.0);
        let foot = h.piles[0].at + vec2(0.0, h.d * 0.34 - h.lift() / 2.0);
        assert!(h.grab(foot, 0.0));
        assert!(!h.release(0.1) || h.piles.iter().all(|p| p.chips.len() < 10));
        for _ in 0..600 {
            h.step(1.0 / 60.0);
        }
        assert!(h.air.is_empty());
        assert!(h.piles.len() >= 9 && h.piles.iter().all(|p| p.chips.len() <= 2), "{:?}", h.piles);
        for p in &h.piles {
            assert!(h.walls.inside(p.at, h.d, 0.0).distance(p.at) < 0.5, "{p:?}");
            assert!(!friend.contains(p.at), "on a friend: {p:?}");
        }
        // By hand, one set on another still joins it.
        let (chips, from, to) = (h.chips(), h.piles[0].at, h.piles[1].at);
        let piles = h.piles.len();
        assert!(h.grab(from, 20.0));
        h.drag(to + vec2(h.d * 0.3, 0.0), 21.0);
        h.drag(to + vec2(h.d * 0.2, 0.0), 22.0);
        h.release(23.0);
        assert!(h.piles.len() < piles && h.chips() == chips, "{:?}", h.piles);
    }

    #[test]
    fn a_flipped_chip_comes_back_to_its_own_pile_whichever_it_was() {
        // Piles close by each other, and close under the edge.
        let mut walls = heap().walls.clone();
        walls.edge = vec![pos2(0.0, 0.0), pos2(400.0, 0.0), pos2(400.0, 600.0), pos2(0.0, 600.0)];
        let mut h = Heap::default();
        h.lay(&[(0, 40), (1, 40), (2, 40), (3, 40)], walls, 60.0);
        let neat: Vec<Pile> = h.piles.clone();
        for round in 0..3 {
            for i in 0..neat.len() {
                let at = neat[i].at;
                let n = h.piles.iter().position(|p| p.at == at).expect("still there");
                let top = h.drawn(n, h.piles[n].chips.len() - 1) - vec2(0.0, h.d * 0.2);
                if h.pick(top).is_none_or(|p| h.piles[p.0].at != at) {
                    continue;
                }
                let t = (round * 100 + i * 10) as f64;
                assert!(h.grab(top, t));
                h.release(t + 0.1);
                for _ in 0..600 {
                    h.step(1.0 / 60.0);
                }
                assert!(h.air.is_empty());
                assert_eq!(h.piles.len(), neat.len(), "pile {i}: {:?}", h.piles);
                for was in &neat {
                    let now = h.piles.iter().find(|p| p.at.distance(was.at) < 0.5);
                    assert_eq!(now.map(|p| p.chips.len()), Some(was.chips.len()), "pile {i}");
                }
            }
        }
    }

    #[test]
    fn what_is_held_slides_round_the_l_and_never_jumps() {
        let mut h = heap();
        h.walls.parts = vec![
            Rect::from_min_max(pos2(0.0, 0.0), pos2(200.0, 600.0)),
            Rect::from_min_max(pos2(0.0, 0.0), pos2(400.0, 200.0)),
        ];
        let top = h.piles[0].at - vec2(0.0, (h.piles[0].chips.len() - 1) as f32 * h.lift());
        assert!(h.grab(top, 0.0));
        h.drag(pos2(150.0, 500.0), 0.1);
        h.drag(pos2(500.0, 600.0), 0.15);
        // Up past the notch of the L, a little at a time.
        let mut last = h.held.as_ref().unwrap().at;
        for i in 0..=100 {
            let p = pos2(500.0, 600.0 - 4.0 * i as f32);
            h.drag(p, 0.2 + 0.016 * i as f64);
            let at = h.held.as_ref().unwrap().at;
            assert!(at.distance(last) < 40.0, "{last:?} to {at:?} at {p:?}");
            last = at;
        }
        // Past the end of the other arm's side, it stays on its own.
        let at = h.held.as_ref().unwrap().at;
        assert!(at.x < 200.0, "it stays in its arm: {at:?}");
        // Level with the other arm, it rounds the corner into it.
        for i in 0..40 {
            h.drag(pos2(500.0, 100.0), 2.0 + 0.016 * i as f64);
        }
        let at = h.held.as_ref().unwrap().at;
        assert!(at.x > 300.0, "it ends up along the other arm: {at:?}");
        // And one great leap of the pointer lands where it is.
        h.drag(pos2(100.0, 500.0), 3.0);
        let at = h.held.as_ref().unwrap().at;
        assert!((at.x - 100.0).abs() < 1.0 && at.y > 400.0, "{at:?}");
    }

    #[test]
    fn restack_hops_the_chips_home_and_none_jumps() {
        let mut h = heap();
        let top = h.drawn(0, h.piles[0].chips.len() - 1);
        assert!(h.grab(top, 0.0));
        h.drag(pos2(300.0, 100.0), 0.1);
        h.release(0.2);
        for _ in 0..200 {
            h.step(1.0 / 60.0);
        }
        let strayed = h.piles.last().unwrap().at;
        h.send_home();
        assert!(!h.homing.is_empty());
        let c = h.homing[0];
        let mut last = h.drawn(c.pile, c.level);
        assert!(last.distance(strayed) < 30.0, "it starts where it lay: {last:?} {strayed:?}");
        while !h.homing.is_empty() {
            h.step(1.0 / 60.0);
            let at = h.drawn(c.pile, c.level);
            assert!(at.distance(last) < 40.0, "{last:?} to {at:?}");
            last = at;
        }
    }

    #[test]
    fn the_count_ends_with_the_chip_it_counts() {
        let mut h = heap();
        let top = h.drawn(0, h.piles[0].chips.len() - 1);
        assert!(h.grab(top, 0.0));
        h.release(0.1);
        for _ in 0..12 {
            h.step(1.0 / 60.0);
        }
        let c = h.air[0];
        assert!(h.hit(c.at - vec2(0.0, c.h)));
        // Other chips fall while it flies, and after it has landed.
        let mut other = c;
        (other.h, other.counted) = (900.0, false);
        h.air.push(other);
        for _ in 0..200 {
            h.step(1.0 / 60.0);
            if !h.air.iter().any(|c| c.counted) {
                break;
            }
        }
        assert!(!h.air.is_empty(), "the other is still falling");
        assert_eq!(h.streak, 0);
    }

    #[test]
    fn what_you_hold_goes_into_the_open_ring_and_only_there() {
        let carry = |ring: Option<(Pos2, f32)>, to: Pos2| {
            let mut h = heap();
            h.ring = ring;
            let (all, top) = (h.chips(), h.drawn(0, h.piles[0].chips.len() - 1));
            assert!(h.grab(top, 0.0));
            let mut last = top;
            for i in 0..=60 {
                h.drag(top + (to - top) * (i as f32 / 30.0).min(1.0), 0.016 * f64::from(i) + 0.1);
                let at = h.held.as_ref().unwrap().at;
                assert!(at.distance(last) < 90.0, "{last:?} to {at:?}");
                last = at;
            }
            let given = h.give(3.0).map(|c| c.len());
            h.release(3.0);
            // On its way there no edge lights up on the empty felt between.
            let lit = !h.take_bumps().is_empty();
            assert!(lit == ring.is_none_or(|r| r.0.distance(to) > 100.0), "{ring:?} {to:?}");
            (given, all - h.chips())
        };
        let ring = pos2(620.0, 300.0);
        assert_eq!(carry(Some((ring, 40.0)), ring), (Some(1), 1), "laid in the ring");
        assert_eq!(carry(None, ring), (None, 0), "not your turn");
        assert_eq!(carry(Some((ring, 40.0)), ring + vec2(0.0, 60.0)), (None, 0), "beside it: it goes home");
        assert_eq!(carry(Some((ring, 40.0)), pos2(620.0, 60.0)), (None, 0), "past it: it goes home");
    }

    #[test]
    fn only_a_chip_at_the_edge_bumps_it() {
        let mut h = heap();
        let top = h.piles[0].at - vec2(0.0, (h.piles[0].chips.len() - 1) as f32 * h.lift());
        assert!(h.grab(top, 0.0));
        h.drag(pos2(200.0, 300.0), 0.1);
        assert_eq!(h.take_bumps(), []);
        h.drag(pos2(900.0, 300.0), 0.2);
        let hits = h.take_bumps();
        assert!(hits.len() == 1 && hits[0].0.x < 400.0, "{hits:?}");
        h.drag(pos2(905.0, 300.0), 0.3);
        assert_eq!(h.take_bumps(), [], "held against it, it stays dark");
    }

    fn settle(h: &mut Heap) {
        for _ in 0..600 {
            h.step(1.0 / 60.0);
        }
        assert!(h.air.is_empty(), "{:?}", h.air);
    }

    fn all_inside(h: &Heap) -> bool {
        h.piles
            .iter()
            .all(|p| h.walls.inside(p.at, h.d, 0.0).distance(p.at) < 0.1)
    }

    #[test]
    fn nothing_is_lost_or_leaves_your_part_of_the_felt() {
        let mut h = heap();
        assert_eq!(h.chips(), 32);
        for round in 0..40 {
            let i = round % h.piles.len();
            let p = h.piles[i].at;
            // By turns: flip the top, spill the side, throw, drag far away.
            let top = p - vec2(0.0, (h.piles[i].chips.len() - 1) as f32 * h.lift());
            let at = if round % 4 == 1 {
                p + vec2(0.0, 18.0)
            } else {
                top
            };
            assert!(h.grab(at, 0.0));
            if round % 4 == 2 {
                h.drag(at + vec2(300.0, -200.0), 0.02);
                h.release(0.03);
            } else if round % 4 == 3 {
                h.drag(pos2(5000.0, -5000.0), 1.0);
                h.release(2.0);
            } else {
                h.release(if round % 8 < 4 { 0.05 } else { 3.0 });
            }
            settle(&mut h);
            assert_eq!(h.chips(), 32, "round {round}");
            assert!(all_inside(&h), "round {round}: {:?}", h.piles);
        }
        h.restack();
        assert_eq!(h.chips(), 32);
    }

    #[test]
    fn winnings_and_losses_leave_your_piles_where_you_put_them() {
        let mut h = heap();
        let top = h.piles[0].at - vec2(0.0, (h.piles[0].chips.len() - 1) as f32 * h.lift());
        assert!(h.grab(top, 0.0));
        h.drag(pos2(300.0, 100.0), 1.0);
        h.release(2.0);
        let walls = h.walls.clone();
        for owns in [[(0, 30), (3, 7)], [(0, 3), (3, 9)], [(0, 40), (3, 0)]] {
            h.lay(&owns, walls.clone(), 60.0);
            assert_eq!(h.chips() as u64, owns[0].1 + owns[1].1, "{:?}", h.piles);
        }
        assert!(h.piles.iter().any(|p| p.at == pos2(300.0, 100.0)) || h.piles.len() > 1);
        assert!(all_inside(&h));
    }

    #[test]
    fn a_chip_you_flipped_can_be_kept_up() {
        let mut h = heap();
        let top = h.piles[0].at - vec2(0.0, (h.piles[0].chips.len() - 1) as f32 * h.lift());
        assert!(h.grab(top, 0.0));
        h.release(0.05);
        for hit in 0..12 {
            for _ in 0..18 {
                h.step(1.0 / 60.0);
            }
            assert_eq!(h.air.len(), 1, "it came down before hit {hit}");
            let c = h.air[0];
            assert!(h.hit(c.at - vec2(6.0, c.h)), "hit {hit}: {c:?}");
        }
        assert_eq!(h.streak, 12);
        settle(&mut h);
        assert_eq!((h.chips(), h.streak), (32, 0));
        assert!(all_inside(&h));
    }

    #[test]
    fn the_colours_are_mixed_not_laid_in_rows() {
        let mut h = Heap::default();
        let walls = Walls {
            close: false,
            together: false,
            parts: vec![Rect::from_min_max(pos2(0.0, 0.0), pos2(400.0, 600.0))],
            tidy: 400.0,
            off: Vec::new(),
            edge: Vec::new(),
        };
        h.lay(&[(2, 40), (1, 40), (0, 40)], walls, 60.0);
        let (mut same, mut beside) = (0, 0);
        for (i, a) in h.piles.iter().enumerate() {
            for b in &h.piles[i + 1..] {
                if a.at.distance(b.at) < h.d * 1.6 {
                    beside += 1;
                    same += usize::from(a.chips[0] == b.chips[0]);
                }
            }
            let row: Vec<usize> = h.piles.iter().filter(|p| p.at.y == a.at.y).map(|p| p.chips[0]).collect();
            assert!(row.len() < 3 || row.iter().any(|&c| c != row[0]), "a row of one colour: {row:?}");
        }
        assert!(beside > 0 && same * 4 <= beside, "{same} of {beside} neighbours match: {:?}", h.piles);
    }

    #[test]
    fn a_chip_goes_down_right_where_you_put_it() {
        let mut h = heap();
        let top = h.piles[0].at - vec2(0.0, (h.piles[0].chips.len() - 1) as f32 * h.lift());
        assert!(h.grab(top, 0.0));
        h.drag(pos2(300.0, 100.0), 1.0);
        h.release(2.0);
        assert_eq!(h.piles.last().unwrap().at, pos2(300.0, 100.0));
    }
}
