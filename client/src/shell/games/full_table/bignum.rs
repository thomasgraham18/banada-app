//! A big win as the table shows it: the count's chips and sounds, the big
//! number where the keys are (`.bignum` on the approved page), its tremble and
//! its hit, the way home with the chips, and a rare hand called out over it.

use std::sync::Arc;

use banada_ui as kit;
use eframe::egui::{self, pos2, vec2, Color32, Mesh, Painter, Pos2, Rect, Shape, Vec2};

use super::{
    count::{Count, FLIGHT, SMALL_FLIGHT},
    draw::{self, bezier, ink, rgb, Xf, EASE_OUT},
    Flight, Knock, Pile, Places, Scene, Spot, Width,
};
use crate::services::igloo_sound::{self, Hit};
use crate::shell::games::tabletop as top;

/// The number shrinks this long on its way to where the chips go.
const HOME: f64 = 0.48;
/// The fire round it burns on this much longer.
const COOLS: f64 = 0.25;
/// A called hand comes this long after the hit (a small win's: sooner), and
/// stamps in this long.
const CALLED: f64 = 0.42;
const CALLED_SMALL: f64 = 0.12;
const STAMP: f64 = 0.34;
/// The tremble has a new place this often.
const TREMBLE: f64 = 0.033;

/// A pile a count pays: where it lies, and the chips it gets.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::shell::games) struct Paid {
    pub pile: Pile,
    pub at: Spot,
    pub width: Width,
    pub chips: u64,
}

/// What a count is to do.
#[derive(Clone, PartialEq, Debug)]
pub(in crate::shell::games) struct Tally {
    /// What was counted already, and the whole win.
    pub from: u64,
    pub to: u64,
    pub top: u32,
    /// Over the number: "You win", "Pairs wins · Mixed pair". Empty where the
    /// table says it elsewhere.
    pub name: String,
    pub piles: Vec<Paid>,
}

/// A count going on, or its number still standing.
pub(super) struct Counting {
    count: Count,
    name: String,
    /// In the table's purple: a win whose cards light up too.
    neon: bool,
    piles: Vec<Paid>,
    /// The last hit has been shown.
    struck: bool,
    burning: bool,
    /// Where the number is going, and since when.
    home: Option<(Spot, f64)>,
    /// The number as last painted, what it read before, when it changed and how
    /// long until it changes again.
    text: String,
    was: String,
    changed: f64,
    gap: f64,
    /// The digits' shapes for the fire, in points, and what they were made for.
    cells: Arc<[Rect]>,
    cells_of: (String, u32, [i32; 2]),
}

/// A table that goes away under a count takes the count's sound with it.
impl Drop for Counting {
    fn drop(&mut self) {
        if self.burning {
            igloo_sound::burn(false);
            if !self.struck {
                igloo_sound::bed(1.0, 1.6);
            }
        }
    }
}

/// A rare hand called out.
pub(super) struct Call {
    name: &'static str,
    under: String,
    at: f64,
}

/// The shake of the hit: since when, how long and how far (points).
#[derive(Clone, Copy)]
pub(super) struct Quake {
    since: f64,
    long: f64,
    far: f32,
}

/// A number from -0.5 to 0.5 that looks random and is the same every frame.
fn roll(seed: u64) -> f32 {
    let mut x = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x1234_5678_9abc_def1;
    x ^= x >> 29;
    x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    ((x >> 40) as f32 / (1u32 << 24) as f32) - 0.5
}

/// How far above its place a new digit drops in from, in digit sizes.
const DROP: f32 = 0.13;

/// Where the number's middle stands, in units.
fn stands(places: &Places) -> Pos2 {
    // At poker the rack makes way for it: your cards and their name are over it.
    // In a tall window your buddy's words are over it too, so it hits lower.
    let y = if let Some(poker) = places.poker { places.rack + if poker.tall { 46.0 } else { places.pick(10.0, 7.0) } } else { places.yb + places.pick(768.0 - 228.0, 520.0 - 146.0) };
    pos2(places.cx, y)
}

impl Quake {
    fn offset(&self, now: f64) -> Vec2 {
        let t = ((now - self.since) / self.long) as f32;
        if !(0.0..1.0).contains(&t) {
            return Vec2::ZERO;
        }
        // Nine places, dying off, and still at the end.
        let place = |i: u64| {
            let far = self.far * (1.0 - i as f32 / 8.0);
            vec2(roll(i * 2 + 1), roll(i * 2 + 2)) * 2.0 * far
        };
        let at = t * 8.0;
        let i = at as u64;
        place(i) + (place(i + 1) - place(i)) * (at - i as f32)
    }
}

impl Scene {
    /// Count a win up, from now. Its chips and its sounds are sent ahead, each
    /// to arrive on its note. Returns when the last hit comes.
    pub fn start_count(&mut self, tally: Tally) -> f64 {
        self.count_from(tally, Spot::Pay, 0.5, f64::INFINITY)
    }

    /// The same with the chips coming from `out`, where they are `small` of
    /// their width, and in at most `secs`.
    pub fn count_from(&mut self, tally: Tally, out: Spot, small: f32, secs: f64) -> f64 {
        let chips: Vec<u64> = tally.piles.iter().map(|p| p.chips).collect();
        let now = self.real;
        let count = Count::new(tally.from, tally.to, &chips, tally.top, now, self.moves).within(secs);
        let lands = count.lands;
        let fly = |scene: &mut Scene, paid: &Paid, chips: u64, start: f64, secs: f64, knock: Knock| {
            if chips > 0 {
                let flight = Flight::new(chips, out, paid.at, start).widths(paid.width.times(small), paid.width.times(0.9));
                scene.flights.fly(flight.onto(paid.pile).knock(knock).quiet().ms(secs as f32 * 1000.0));
            }
        };
        if count.tier == 0 {
            for (k, paid) in tally.piles.iter().enumerate() {
                fly(self, paid, paid.chips, now + count.leaves(k), SMALL_FLIGHT, Knock::Soft);
            }
        }
        if self.moves {
            let of = count.steps.len().min(255) as u8;
            for (i, step) in count.steps.iter().enumerate() {
                igloo_sound::hit(Hit::Tick { step: (i + 1).min(20) as u8, of }, step.at);
                if let Some((k, chips)) = step.pile.filter(|_| count.tier > 0) {
                    fly(self, &tally.piles[k], chips, step.at - FLIGHT, FLIGHT, Knock::Soft);
                }
            }
        } else if count.tier == 0 {
            igloo_sound::hit(Hit::Tick { step: 1, of: 1 }, now);
        }
        if count.tier > 0 {
            igloo_sound::hit(Hit::Land(count.tier), lands);
        }
        if count.tier > 1 {
            igloo_sound::bed(0.45, 0.5);
        }
        self.drop_count();
        self.count = Some(Box::new(Counting {
            count,
            neon: tally.name == "Blackjack",
            name: tally.name,
            piles: tally.piles,
            struck: false,
            burning: false,
            home: None,
            text: String::new(),
            was: String::new(),
            changed: now,
            gap: 0.2,
            cells: Arc::from([]),
            cells_of: Default::default(),
        }));
        lands
    }

    /// The number that is counting stands in the table's purple.
    pub fn neon_count(&mut self) {
        if let Some(c) = &mut self.count {
            c.neon = true;
        }
    }

    /// Call out a rare hand, a moment after the count's last hit.
    pub fn call(&mut self, name: &'static str, under: String) {
        let (lands, tier) = self.count.as_ref().map_or((self.real, 0), |c| (c.count.lands, c.count.tier));
        let at = lands + if tier > 0 { CALLED } else { CALLED_SMALL };
        igloo_sound::hit(Hit::Rare, at);
        self.call = Some(Call { name, under, at });
    }

    /// Is a count still on its way to its last hit?
    pub fn counting(&self) -> bool {
        self.count.as_ref().is_some_and(|c| !c.count.landed(self.real))
    }

    /// Is a rare hand's name up, or on its way there?
    pub fn calling(&self) -> bool {
        self.call.is_some()
    }

    /// How far down a rare hand's words reach, in points, from the moment it is
    /// known: what stands under them leaves them that room.
    pub(super) fn called_down_to(&self, painter: &Painter, places: &Places) -> Option<f32> {
        let big = self.count.as_ref().is_some_and(|c| c.count.tier > 0);
        self.call.as_ref().map(|c| {
            let laid = c.laid(painter, places, big);
            laid.under_at.y + laid.under.size().y
        })
    }

    /// Does the big number stand where the keys are?
    pub fn number_up(&self) -> bool {
        self.count.as_ref().is_some_and(|c| c.count.tier > 0 && c.home.is_none())
    }

    /// What the count reads now, and how big it is.
    pub fn count_reads(&self) -> Option<(u64, u8)> {
        self.count.as_ref().map(|c| (c.count.shown(self.real), c.count.tier))
    }

    /// Of the chips a count pays: how many haven't left yet, and how many are
    /// there.
    pub fn count_pays(&self) -> (u64, u64) {
        self.count.as_ref().map_or((0, 0), |c| (c.count.to_leave(self.real), c.count.arrived(self.real)))
    }

    /// End the count: the final number, every chip there, the hit.
    pub fn skip_count(&mut self) {
        let now = self.real;
        let Some(c) = &mut self.count else { return };
        if !c.count.skip(now) {
            return;
        }
        let tier = c.count.tier;
        // What was to sound later is not played; the hit is, now.
        igloo_sound::cancel();
        if tier > 0 {
            igloo_sound::hit(Hit::Land(tier), now);
        }
        self.flights.hurry(now);
        if let Some(call) = self.call.as_ref().map(|c| (c.name, c.under.clone())) {
            self.call(call.0, call.1);
        }
    }

    /// Seconds until nothing of the big number is left, its fire included, once
    /// it is sent home now.
    pub fn number_leaves(&self) -> f64 {
        match &self.count {
            Some(c) if self.moves && self.number_up() => HOME + if c.burning { COOLS } else { 0.0 },
            _ => 0.0,
        }
    }

    /// The number goes home with the chips, to `to`.
    pub fn home_count(&mut self, to: Spot) {
        let (now, moves) = (self.real, self.moves);
        self.call = None;
        self.unburn();
        match &mut self.count {
            Some(c) if moves && c.count.tier > 0 => c.home = Some((to, now)),
            _ => self.count = None,
        }
    }

    /// The number is gone.
    pub fn drop_count(&mut self) {
        self.unburn();
        (self.count, self.call, self.quake) = (None, None, None);
    }

    /// The page turns to another table: what was being counted lies there
    /// finished when this one is opened again, and is heard no more.
    pub fn put_aside(&mut self) {
        if self.counting() {
            igloo_sound::cancel();
            igloo_sound::bed(1.0, 1.6);
        }
        self.drop_count();
    }

    fn unburn(&mut self) {
        if let Some(c) = &mut self.count {
            if std::mem::take(&mut c.burning) {
                igloo_sound::burn(false);
            }
        }
    }

    /// What the count does by itself as its time comes: it catches fire, and
    /// its last hit lands.
    pub fn tick_count(&mut self, places: &Places) {
        let now = self.real;
        let Some(c) = &mut self.count else { return };
        if c.home.is_some_and(|h| now >= h.1 + HOME) {
            self.count = None;
            return;
        }
        if !c.burning && c.home.is_none() && c.count.burns_at().is_some_and(|at| now >= at) {
            c.burning = true;
            igloo_sound::bed(0.3, 0.4);
            igloo_sound::burn(true);
        }
        if c.struck || !c.count.landed(now) {
            return;
        }
        c.struck = true;
        let tier = c.count.tier;
        igloo_sound::bed(1.0, 2.2);
        if !self.moves {
            return;
        }
        for p in &c.piles {
            self.flights.knock(p.pile, p.at, p.width, ink::MINT, now);
        }
        if tier > 0 && kit::smooth::lively() {
            let far = places.len([0.0, 2.0, 6.0, 12.0][usize::from(tier)]);
            self.quake = Some(Quake { since: now, long: 0.16 + 0.11 * f64::from(tier), far });
        }
        match tier {
            3 => self.auras.roar_gold(places),
            2 => self.auras.hit(0.6, places),
            _ => {}
        }
    }

    /// Is a win being counted whose cards light up, or are they lit?
    pub(super) fn lit_up(&self) -> bool {
        !self.naturals.is_empty() || self.count.as_ref().is_some_and(|c| c.neon)
    }

    /// Is the number, its shake or a called hand moving?
    pub(super) fn number_moving(&self) -> bool {
        let now = self.real;
        self.count.as_ref().is_some_and(|c| now < c.count.lands + 0.6 || c.home.is_some())
            || self.quake.is_some_and(|q| now < q.since + q.long)
            || self.call.as_ref().is_some_and(|c| now < c.at + STAMP)
    }

    /// Where the hit has thrown the picture, in points.
    pub(super) fn quaking(&self) -> Vec2 {
        self.quake.map_or(Vec2::ZERO, |q| q.offset(self.real))
    }

    /// The digits' shapes while they burn: what the fire is fed.
    pub(super) fn number_cells(&self) -> Arc<[Rect]> {
        self.count.as_ref().filter(|c| c.burning).map_or_else(|| Arc::from([]), |c| c.cells.clone())
    }

    /// The big number, and over it a called hand.
    pub(super) fn paint_count(&mut self, ui: &egui::Ui, places: &Places, say: &dyn Fn(u64) -> String) {
        let (now, moves) = (self.real, self.moves);
        let called = self.call.as_ref().is_some_and(|c| now >= c.at);
        if let Some(c) = self.count.as_mut().filter(|c| c.count.tier > 0) {
            c.paint(ui, places, say, now, moves, called);
        }
        let big = self.count.as_ref().is_some_and(|c| c.count.tier > 0);
        match &self.call {
            Some(call) if now >= call.at => call.paint(ui, places, now, moves, big),
            Some(call) => ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(call.at - now)),
            None => {}
        }
    }
}

/// Copies of a glyph round its place: an outline, or a soft glow.
fn around(shapes: &mut Vec<Shape>, at: Pos2, galley: &Arc<egui::Galley>, far: f32, turns: u32, color: Color32) {
    for i in 0..turns {
        let off = Vec2::angled(i as f32 / turns as f32 * std::f32::consts::TAU) * far;
        shapes.push(Shape::galley(at + off, galley.clone(), color));
    }
}

/// Paint `shapes` with every point moved by `place` and every colour by `tint`.
fn paint_moved(painter: &Painter, shapes: Vec<Shape>, place: impl Fn(Pos2) -> Pos2, tint: impl Fn(Color32) -> Color32) {
    for mut mesh in draw::tessellate(painter, shapes) {
        for v in &mut mesh.vertices {
            v.pos = place(v.pos);
            v.color = tint(v.color);
        }
        painter.add(Shape::mesh(mesh));
    }
}

impl Counting {
    fn paint(&mut self, ui: &egui::Ui, places: &Places, say: &dyn Fn(u64) -> String, now: f64, moves: bool, called: bool) {
        let painter = ui.painter();
        let count = &self.count;
        let shown = count.shown(now);
        let landed = count.landed(now);
        let top_bet = f64::from(count.top);
        let text = format!("+{}", say(shown));
        if text != self.text {
            self.was = std::mem::replace(&mut self.text, text);
            let done = count.done(now);
            self.gap = count.steps.get(done).map_or(0.2, |s| (s.at - count.steps[done.saturating_sub(1)].at).max(0.03));
            self.changed = if self.was.is_empty() { f64::NEG_INFINITY } else { now };
        }
        let heat = count.heat(now);
        let size = places.len(places.pick(88.0, 58.0) * (0.56 + 0.44 * heat));
        let burns = count.burning(shown);
        let color = match () {
            // One purple at every table, on fire too: no yellow.
            _ if self.neon || burns || shown as f64 >= top_bet => ink::NEON,
            _ => ink::MINT,
        };
        // The name, then the digits: the two together stand in the middle.
        let name_size = places.label(places.pick(17.0, 12.0));
        let named = !self.name.is_empty();
        let under_name = if called || !named { 0.0 } else { name_size + places.len(places.pick(9.0, 6.0)) };
        let home = places.at(stands(places));
        let middle = home + vec2(0.0, under_name / 2.0);

        // Past a top bet it trembles, more and more.
        let (mut shake, mut tilt) = (Vec2::ZERO, 0.0);
        let k = if (shown as f64) < top_bet { 0.0 } else { ((shown as f64 - top_bet) / (top_bet * 1.5)).min(1.0) as f32 * 0.8 + 0.2 };
        if moves && k > 0.0 && self.home.is_none() {
            let a = if landed { 0.22 } else { 1.0 } * k * places.pick(4.0, 2.6);
            let beat = (now / TREMBLE) as u64;
            shake = vec2(roll(beat * 3), roll(beat * 3 + 1)) * 2.0 * places.len(a);
            tilt = (roll(beat * 3 + 2) * a * 0.35).to_radians();
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(TREMBLE));
        }
        // Each step pops it; the last hit pops it much more, and bright.
        let (mut scale, mut bright) = (1.0, 0.0);
        let hit = 0.3 + 0.04 * f64::from(count.tier);
        if moves && landed && now < count.lands + hit {
            let t = bezier(EASE_OUT, ((now - count.lands) / hit) as f32);
            let big = 1.25 + 0.15 * f32::from(count.tier);
            (scale, bright) = if t < 0.45 {
                (big + (0.93 - big) * t / 0.45, 1.0 - 0.85 * t / 0.45)
            } else {
                (0.93 + 0.07 * (t - 0.45) / 0.55, 0.15 * (1.0 - (t - 0.45) / 0.55))
            };
        } else if moves && !landed {
            let long = (self.gap * 0.9).min(0.17);
            if now < self.changed + long {
                let t = bezier(EASE_OUT, ((now - self.changed) / long) as f32);
                scale = 1.0 + (0.10 + 0.08 * heat) * (1.0 - t);
                tilt += (roll((self.changed * 1000.0) as u64) * 5.0 * heat * (1.0 - t)).to_radians();
            }
        }
        // It goes home with the chips.
        let (mut shift, mut alpha) = (shake, 1.0);
        if let Some((to, since)) = self.home {
            let p = bezier([0.5, 0.0, 0.8, 0.6], ((now - since) / HOME) as f32);
            shift = (places.at(places.spot_at(to)) - home) * 0.9 * p;
            scale *= 1.0 - 0.85 * p;
            alpha = 1.0 - 0.8 * p;
        }
        let whole = Xf { scale: Vec2::splat(scale), angle: tilt, shift, alpha, ..Xf::about(middle) };
        let tint = |c: Color32| {
            let lit = draw::mix(c, Color32::from_rgba_premultiplied(c.a(), c.a(), c.a(), c.a()), bright);
            lit.gamma_multiply(alpha)
        };

        // The digits that changed drop in with a small overshoot.
        let drop = (self.gap * 0.6).min(0.12);
        let t = if moves && now < self.changed + drop { bezier(EASE_OUT, ((now - self.changed) / drop) as f32) } else { 1.0 };
        let dropped = |i: usize, c: char| {
            if t >= 1.0 || self.was.chars().nth(i) == Some(c) {
                return (0.0, 1.0, 1.0);
            }
            let (from, mid) = ((-DROP, 1.08, 0.75), (0.03, 0.97, 1.0));
            let (a, b, u) = if t < 0.55 { (from, mid, t / 0.55) } else { (mid, (0.0, 1.0, 1.0), (t - 0.55) / 0.45) };
            (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u, a.2 + (b.2 - a.2) * u)
        };
        let font = kit::mono_bold(size);
        let glyphs: Vec<_> = self.text.chars().map(|c| painter.layout_no_wrap(c.to_string(), font.clone(), Color32::PLACEHOLDER)).collect();
        let spacing = -0.02 * size;
        let wide: f32 = glyphs.iter().map(|g| g.size().x + spacing).sum();
        let left = middle.x - wide / 2.0;
        let mut x = left;
        let (mut under, mut over) = (Vec::new(), Vec::new());
        for (i, (c, galley)) in self.text.chars().zip(&glyphs).enumerate() {
            let at = pos2(x, middle.y - galley.size().y / 2.0);
            x += galley.size().x + spacing;
            let (dy, squash, seen) = dropped(i, c);
            let cell = Xf { scale: vec2(1.0, squash), shift: vec2(0.0, dy * size), alpha: seen, ..Xf::about(pos2(at.x, middle.y)) };
            let (mut back, mut front) = (Vec::new(), Vec::new());
            if burns {
                for (far, turns, a) in [(0.30, 14, 0.035), (0.20, 12, 0.05), (0.11, 12, 0.08)] {
                    around(&mut back, at, galley, far * size, turns, rgb(0xff7a2a).gamma_multiply(a));
                }
                around(&mut back, at, galley, 0.055 * size, 16, rgb(0x5a0f06));
            } else {
                for (far, turns, a) in [(0.20, 12, 0.025), (0.11, 12, 0.045), (0.05, 10, 0.07)] {
                    around(&mut back, at, galley, far * size, turns, color.gamma_multiply(a));
                }
                back.push(Shape::galley(at + vec2(0.0, places.len(3.0)), galley.clone(), rgb(0x04071a)));
            }
            front.push(Shape::galley(at, galley.clone(), color));
            under.push((back, cell));
            over.push((front, cell));
        }
        for (shapes, cell) in under.into_iter().chain(over) {
            paint_moved(painter, shapes, |p| whole.point(cell.point(p)), |c| tint(c).gamma_multiply(cell.alpha));
        }

        // What it is, over it. Burning, it needs no name.
        if named && !called && !burns && self.home.is_none() {
            let style = top::Type { font: kit::mono_bold(name_size), spacing: 0.08, floor: top::LEAST_LABEL, glow: false, caps: true };
            // It keeps out of the way of the digits' hops.
            let hop = (scale.max(1.0) - 1.0) * size / 2.0 + DROP * size * (1.0 - t);
            let at = pos2(middle.x, middle.y - size / 2.0 - under_name + name_size / 2.0 - hop) + shake;
            for off in [vec2(-1.5, 0.0), vec2(1.5, 0.0), vec2(0.0, -1.5), vec2(0.0, 1.5)] {
                top::words(painter, at + off, egui::Align2::CENTER_CENTER, places.len(560.0), &self.name, &style, ink::GROUND);
            }
            top::words(painter, at, egui::Align2::CENTER_CENTER, places.len(560.0), &self.name, &style, ink::WARM);
        }
        if self.home.is_none() {
            let area = Rect::from_center_size(middle, vec2(wide, size));
            top::named(ui, area, format!("{} {}", self.name, self.text).trim_start());
        }
        if self.burning {
            self.shapes_for_fire(painter, places, size, middle);
        }
    }

    /// The digits as small squares, read off the font's own picture, so that
    /// the flames come off their real shapes.
    fn shapes_for_fire(&mut self, painter: &Painter, places: &Places, size: f32, middle: Pos2) {
        let of = (self.text.clone(), size.round() as u32, [middle.x.round() as i32, middle.y.round() as i32]);
        if self.cells_of == of {
            return;
        }
        let font = kit::mono_bold(size);
        let mut job = kit::spaced_job(&self.text, font, Color32::WHITE, -0.02);
        job.wrap.max_width = f32::INFINITY;
        let galley = painter.layout_job(job);
        let image = painter.ctx().fonts_mut(|f| f.image());
        let corner = middle - galley.size() / 2.0;
        let cell = places.len(2.0).max(1.0);
        let mut cells = Vec::new();
        for row in &galley.rows {
            for glyph in &row.glyphs {
                let uv = glyph.uv_rect;
                let at = corner + row.pos.to_vec2() + glyph.pos.to_vec2() + uv.offset;
                let (across, down) = ((uv.size.x / cell).ceil() as usize, (uv.size.y / cell).ceil() as usize);
                for y in 0..down {
                    for x in 0..across {
                        let u = vec2((x as f32 + 0.5) * cell / uv.size.x, (y as f32 + 0.5) * cell / uv.size.y);
                        if u.x >= 1.0 || u.y >= 1.0 {
                            continue;
                        }
                        let tx = usize::from(uv.min[0]) + (u.x * f32::from(uv.max[0] - uv.min[0])) as usize;
                        let ty = usize::from(uv.min[1]) + (u.y * f32::from(uv.max[1] - uv.min[1])) as usize;
                        if image.pixels.get(ty * image.size[0] + tx).is_some_and(|p| p.a() > 100) {
                            cells.push(Rect::from_min_size(at + vec2(x as f32, y as f32) * cell, Vec2::splat(cell)));
                        }
                    }
                }
            }
        }
        // The fire's foot: low in the middle and up at both ends, in tongues, so
        // that it never ends in a line. The digits stand out under it.
        let wide = galley.size().x;
        let foot = |x: f32| {
            let u = ((x - middle.x) / (wide / 2.0)).clamp(-1.0, 1.0);
            let tongues = (x / size * 9.0).sin() * 0.045 + (x / size * 21.0 + 1.0).sin() * 0.02;
            middle.y + size * (0.3 - 0.34 * u.abs().powi(3) + tongues)
        };
        cells.retain(|c| c.max.y < foot(c.center().x));
        // A bed of flame along it.
        for i in 0..(wide / cell) as usize {
            let x = middle.x - wide / 2.0 + i as f32 * cell;
            let y = foot(x + cell / 2.0);
            cells.push(Rect::from_min_max(pos2(x, y - size * 0.1), pos2(x + cell, y)));
        }
        (self.cells, self.cells_of) = (cells.into(), of);
    }
}

/// A called hand laid out: its name and the line under it, the middle it turns
/// about, and where the two stand.
struct Laid {
    name: Arc<egui::Galley>,
    under: Arc<egui::Galley>,
    at: Pos2,
    name_at: Pos2,
    under_at: Pos2,
}

impl Call {
    /// How big the name is written: smaller where a card shares its room.
    fn size(places: &Places, big: bool) -> f32 {
        places.len(if big || places.poker.is_some() { places.pick(58.0, 38.0) } else { places.pick(46.0, 34.0) })
    }

    fn laid(&self, painter: &Painter, places: &Places, big: bool) -> Laid {
        let name = painter.layout_no_wrap(self.name.to_owned(), kit::script(Call::size(places, big)), Color32::PLACEHOLDER);
        let under_size = places.font(places.pick(14.0, 12.0));
        let under = painter.layout_no_wrap(self.under.clone(), kit::text_medium(under_size), Color32::PLACEHOLDER);
        let gap = places.len(4.0);
        let middle = places.at(stands(places));
        // Close over the big number, clear of the bet's pile, its line under the
        // number. Without a number the two stand together, under your bet: the
        // card with the total comes below them (`called_down_to`).
        let high = name.size().y + if big { 0.0 } else { gap + under.size().y };
        let at = match () {
            _ if big => middle - vec2(0.0, places.len(places.pick(82.0, 53.0))),
            _ if places.poker.is_some() => middle,
            _ => places.at(places.end_card()) + vec2(0.0, high / 2.0 - places.len(places.pick(14.0, 4.0))),
        };
        let name_at = pos2(at.x - name.size().x / 2.0, at.y - high / 2.0);
        let under_y = if big { middle.y + places.len(places.pick(40.0, 26.0)) } else { name_at.y + name.size().y + gap };
        let under_at = pos2(at.x - under.size().x / 2.0, under_y);
        Laid { name, under, at, name_at, under_at }
    }

    fn paint(&self, ui: &egui::Ui, places: &Places, now: f64, moves: bool, big: bool) {
        let painter = ui.painter();
        let size = Call::size(places, big);
        let Laid { name, under, at, name_at, under_at } = self.laid(painter, places, big);
        let mut shapes = Vec::new();
        let coral = rgb(0xff6a5c);
        for (far, a) in [(0.34, 0.035), (0.2, 0.05), (0.11, 0.09)] {
            around(&mut shapes, name_at, &name, far * size, 14, coral.gamma_multiply(a));
        }
        shapes.push(Shape::galley(name_at + vec2(0.0, places.len(3.0)), name.clone(), rgb(0x04071a)));
        around(&mut shapes, name_at, &name, 0.045 * size, 16, rgb(0x2a0a14));
        shapes.push(Shape::galley(name_at, name.clone(), ink::WARM));
        around(&mut shapes, under_at, &under, places.len(2.0), 12, rgb(0x1a0a18));
        shapes.push(Shape::galley(under_at, under.clone(), ink::TEXT));

        // Stamped in.
        let t = if moves { bezier(EASE_OUT, ((now - self.at) / STAMP) as f32) } else { 1.0 };
        let (scale, turn, alpha) = if t < 0.55 {
            let u = t / 0.55;
            (1.7 - 0.75 * u, -9.0 + 7.0 * u, u)
        } else {
            let u = (t - 0.55) / 0.45;
            (0.95 + 0.05 * u, -2.0 - u, 1.0)
        };
        let xf = Xf { scale: Vec2::splat(scale), angle: f32::to_radians(turn), alpha, ..Xf::about(at) };
        let meshes: Vec<Mesh> = draw::tessellate(painter, shapes);
        for mut mesh in meshes {
            for v in &mut mesh.vertices {
                v.pos = xf.point(v.pos);
                v.color = v.color.gamma_multiply(alpha);
            }
            painter.add(Shape::mesh(mesh));
        }
        if t < 1.0 {
            ui.ctx().request_repaint();
        }
        let mut area = Rect::from_min_size(name_at, name.size());
        if !big {
            area = area.union(Rect::from_min_size(under_at, under.size()));
        }
        top::named(ui, area, &format!("{}. {}", self.name, self.under));
    }
}
