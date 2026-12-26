//! Igloo 21's full table, the pieces the solo, friends' and daily screens are
//! built from. It draws and hears presses, and knows no save, no site and no
//! rule beyond `Card`: amounts are numbers of chips, and the screen says them
//! in words.
//!
//! The drawing the owner approved is followed number for number
//! (`places`, `ice`, `chips`, `cards`, `flights`).
//!
//! A screen keeps one `Scene`, makes `Places` for its room every frame, and
//! paints in this order: `scene.begin`, `ice::wall`, `scene.walrus`,
//! `ice::table`, `scene.shoe`, everything on the table, `scene.finish`.

mod auras;
mod bignum;
pub(super) mod cards;
pub(super) mod chips;
pub(super) mod cleaned;
pub(super) mod count;
mod draw;
pub(super) mod endcard;
pub(super) mod emotes;
pub(super) mod drag;
pub(super) mod flights;
pub(super) mod ice;
pub(super) mod insure;
pub(in crate::shell) mod keys;
pub(super) mod labels;
mod lock;
mod motion;
pub(in crate::shell::games) mod neon;
pub(super) mod poker;
pub(super) mod sign;
mod toys;
pub(super) mod places;
pub(super) mod rack;
pub(super) mod shoe;
pub(super) mod spot;
pub(super) mod sweep;
mod why;

/// How long a refusal is said, in seconds.
const SAID: f64 = 2.4;

use banada_ui::decks::Look;
use crate::services::voices;
use banada_ui::{
    self as kit,
    feel::{Blow, Impact},
    igloo_art,
};
use banada_core::blackjack::Card;
use crate::services::card_sounds::{self, Cue};
use eframe::egui::{self, layers::ShapeIdx, pos2, vec2, Painter, Rect, Vec2};

pub(super) use auras::{Phase, Read};
#[cfg(all(debug_assertions, feature = "ui-testing"))]
pub(crate) use auras::PREVIEW as AURA;
pub(super) use drag::{pile_at, Draggable, Dropped};
pub(super) use draw::{ink, Xf};
pub(super) use bignum::{Paid, Tally};
pub(super) use count::Count;
#[cfg(test)]
pub(super) use count::tier;
pub(super) use flights::{Flight, Flights, Knock, Pile};
pub(super) use why::Why;
pub(super) use places::{Fan, HandAt, Move, Place, Places, Spot, Width};
pub(super) use cards::Cover;
pub(super) use toys::stack as play_stack;
pub(super) use toys::felt as felt_toys;
pub(super) use toys::poker_stack;

/// What the rack's five chips are worth, in chips: the same at every table.
pub(in crate::shell::games) const CHIPS: [u32; 5] = [5, 10, 25, 50, 100];

/// The chips of a full rack. A screen with fewer says so in `Places::chips`.
pub(super) const RACK: usize = 5;

/// What Mr. Walrus does.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) enum Clip {
    #[default]
    Idle,
    Deal,
    /// A push.
    Nod,
    /// He pays.
    Groan,
    /// He takes.
    Pleased,
    /// He looks at the corner of his hidden card.
    Peek,
    /// His dealing move backwards: the cards come in.
    Gather,
    /// The rare long look before a deal, which ends in a nod.
    Look,
}

/// How long he takes to bring the cards in, and the part of his dealing move
/// (seconds of its own) that plays backwards meanwhile: his arm out to his
/// discard pile and home again.
const GATHER: f64 = 0.55;
const GATHERS: (f64, f64) = (0.86, 0.2);

/// Showing an ace or a ten, Mr. Walrus sometimes looks under his hidden
/// card: a habit of his, about every other such time, at random, so never on a
/// count and never telling what is there. `roll` is any random number. When he
/// does: how long he waits first, and how long the corner stays up (seconds).
pub(in crate::shell::games) fn habit(roll: u64) -> Option<(f64, f64)> {
    let wait = ((roll >> 8) % 70) as f64 / 100.0;
    let long = 0.95 + ((roll >> 24) % 45) as f64 / 100.0;
    roll.is_multiple_of(2).then_some((wait, long))
}

/// How high his hidden card's lifted corner is, `since` seconds into a look
/// `long` seconds long.
pub(in crate::shell::games) fn lifted(since: f64, long: f64) -> f32 {
    let t = (since / long) as f32;
    (4.0 * t.min(1.0 - t)).clamp(0.0, 1.0)
}

impl Clip {
    /// Its model's name for it, how long the drawing takes over it (seconds),
    /// and how much faster than the model's own that is.
    fn plays(self) -> (&'static str, f64, f64) {
        match self {
            Clip::Idle => ("idle", f64::INFINITY, 1.0),
            Clip::Deal => ("deal", 42.0 / 16.0, 16.0 / 14.0),
            Clip::Nod => ("nod", 32.0 / 14.0, 1.0),
            Clip::Groan => ("groan", 39.0 / 14.0, 1.0),
            Clip::Pleased => ("pleased", 1.5, 1.0),
            Clip::Peek => ("count", 1.1, 1.0),
            Clip::Look => ("nod", 2.2, 1.0),
            Clip::Gather => ("deal", GATHER, 1.0),
        }
    }
}

/// Something that shakes when no more goes on it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Nudge {
    Pile(Pile),
    Ring(Place),
    /// A side bet's name outside its tab, 0 to 2.
    Label(u8),
}

impl Nudge {
    fn key(self) -> egui::Id {
        match self {
            Nudge::Pile(p) => motion::key("shake-pile", p),
            Nudge::Ring(p) => motion::key("shake-ring", p),
            Nudge::Label(i) => motion::key("shake-label", i),
        }
    }
}

/// What a table remembers between frames: the chips in the air, what is sliding
/// or turning, and Mr. Walrus's move. It begins anew with `default`.
#[derive(Default)]
pub(super) struct Scene {
    /// Mr. Walrus says nothing of his own here: the tour is talking.
    pub hushed: bool,
    pub flights: Flights,
    motion: motion::Motion,
    /// The chip or pile in hand, and what the rack's chips say.
    drag: Option<drag::Drag>,
    /// Your own stack, to play with.
    heap: toys::Heap,
    /// Nothing lies on the left place: the stack has the whole column.
    pub roomy: bool,
    /// The outermost bet of a row of split hands, where it comes near the
    /// stack: no pile, lit edge and all, stands against it.
    pub row: Option<Rect>,
    /// Empty chips say how long until they are back, so their inner dashes
    /// make way.
    pub timed: bool,
    /// The chips of poker's piles, as they were laid.
    poker_laid: poker::Laid,
    /// Where your chips that aren't bet yet lie at poker: they are what comes
    /// off your ring.
    pub unbet: Option<(Spot, Width)>,
    /// Your bets in play, tossed.
    juggles: toys::Juggles,
    /// Hands having their moment (`neon`): where, and since when.
    naturals: Vec<(Spot, f64)>,
    /// How the card about to be painted leans.
    lean: Option<neon::Lean>,
    /// Knocks on the felt, pokes, a card's corner held, and when a chip was
    /// last in the air.
    knocks: toys::Knocks,
    pokes: toys::Pokes,
    grip: Option<toys::Grip>,
    aloft: Option<f64>,
    /// Fire on your chips.
    pub auras: auras::Auras,
    faces: Vec<String>,
    /// Which chips of the rack can't be afforded yet.
    locks: lock::Locks,
    /// How the player's cards look.
    pub look: Look,
    /// The cards drawn this frame and in the last one, and that frame's time.
    laid: Vec<sweep::Laid>,
    lay: Vec<sweep::Laid>,
    frame: f64,
    /// The cards on their way off the table, and how many the last sweep took.
    sweep: sweep::Sweep,
    swept: usize,
    clip: Clip,
    since: f64,
    now: f64,
    moves: bool,
    /// The last big thing that landed, and where the shaken picture begins.
    impact: Impact,
    mark: Option<ShapeIdx>,
    /// egui's own time, which `now` holds back during a freeze.
    real: f64,
    /// The card box, as this frame has it.
    pub box_look: shoe::Look,
    /// Something that never stands still was drawn this frame.
    breathes: bool,
    /// A win being counted up, or its number standing; a rare hand called out;
    /// the shake of the count's last hit.
    count: Option<Box<bignum::Counting>>,
    call: Option<bignum::Call>,
    quake: Option<bignum::Quake>,
    /// His card being turned slowly, and the one that turns without its sound.
    slow: Option<(egui::Id, motion::Slow)>,
    quiet: Option<egui::Id>,
    /// Why a chip was just refused: over which spot, and until when.
    note: Option<(Spot, String, f64)>,
}

impl Scene {
    /// Begin a frame at egui's time `now`. `moves`: things may move. `values`:
    /// what the rack's chips are worth.
    pub fn begin(&mut self, now: f64, moves: bool, values: &[u64]) {
        (self.real, self.mark) = (now, None);
        let now = if moves { self.impact.time(now) } else { now };
        (self.now, self.moves, self.breathes) = (now, moves, false);
        (self.flights.moves, self.flights.values) = (moves, values.to_vec());
        self.motion.begin(now, moves);
        self.auras.begin(now);
        // (A second pass at the same time is the same frame.)
        if now != self.frame {
            self.lay = std::mem::take(&mut self.laid);
            self.frame = now;
        }
        self.laid.clear();
    }

    /// Is a chip in the air, off your stack or your bet?
    fn chips_up(&self) -> bool {
        !self.heap.air.is_empty() || self.juggles.up()
    }

    /// Something big lands `after` seconds from now: a tiny freeze and a shake.
    pub fn blow(&mut self, after: f64, blow: Blow) {
        if self.moves {
            self.impact.land(self.real + after, blow);
        }
    }

    /// Is the picture held still this frame?
    pub fn frozen(&self, now: f64) -> bool {
        self.impact.frozen(now)
    }

    /// What is painted from here to `jolt` is what a blow shakes.
    pub fn mark(&mut self, painter: &Painter) {
        self.mark.get_or_insert_with(|| kit::feel::mark(painter));
    }

    /// Shake what was painted since `mark`.
    pub fn jolt(&mut self, ui: &egui::Ui) {
        if let Some(from) = self.mark.take() {
            kit::feel::jolt(ui, from, self.impact.offset(self.real) + self.quaking());
            kit::feel::keep_up(ui.ctx(), &self.impact, self.real);
        }
    }

    /// This frame's time.
    pub fn now(&self) -> f64 {
        self.now
    }

    /// May things move?
    pub fn moves(&self) -> bool {
        self.moves
    }

    /// Things that first appear in the next frame lie there already: the
    /// screen has just been opened on a hand.
    pub fn settle(&mut self) {
        self.motion.settle();
    }

    /// Is anything on its way? (Mr. Walrus's breathing aside.)
    pub fn moving(&self) -> bool {
        self.motion.moving() || self.flights.moving(self.now) || self.sweep.moving(self.now) || !self.naturals.is_empty() || self.knocks.moving() || self.number_moving()
    }

    /// Mr. Walrus begins a move, from its start even if he is in one.
    pub fn play(&mut self, clip: Clip) {
        if self.moves {
            (self.clip, self.since) = (clip, self.now);
        }
    }

    /// Mr. Walrus begins a move `wait` seconds from now.
    pub fn play_in(&mut self, clip: Clip, wait: f64) {
        if self.moves {
            (self.clip, self.since) = (clip, self.now + wait);
        }
    }

    /// The cards of the last frame leave the table for the discard pile. The
    /// screen stops drawing them.
    pub fn sweep(&mut self) {
        let cards = std::mem::take(&mut self.lay);
        self.laid.clear();
        if cards.is_empty() {
            return;
        }
        self.swept = cards.len();
        if self.moves {
            self.sweep = sweep::Sweep::new(cards, self.now);
            self.play(Clip::Gather);
        }
    }

    /// The discard pile, `gone` cards out of the shoe and off the table.
    pub fn discards(&self, painter: &Painter, places: &Places, gone: usize) {
        sweep::pile(painter, places, &self.look, gone.saturating_sub(self.sweep.flying(self.now)));
    }

    /// Are cards still on their way to the discard pile?
    pub fn sweeping(&self) -> bool {
        self.sweep.moving(self.now)
    }

    /// How many cards the last sweep took.
    pub fn swept(&self) -> usize {
        self.swept
    }

    /// A press: what is still on its way takes `within` seconds at most.
    pub fn compress(&mut self, within: f64) {
        self.flights.compress(self.now, within);
        self.sweep.compress(self.now, within);
    }

    /// The seconds knocking has the table ahead of the clock since the last
    /// frame (`toys::Knocks`).
    pub fn ahead(&mut self) -> f64 {
        self.knocks.ahead(self.real)
    }

    /// Everything on its way is `by` seconds further on: the chips, the cards
    /// and Mr. Walrus's move. It only brings things sooner.
    pub fn hasten(&mut self, by: f64) {
        self.flights.hasten(by);
        self.sweep.hasten(by);
        self.motion.hasten(by);
        self.since -= by;
        self.naturals.iter_mut().for_each(|n| n.1 -= by);
    }

    #[cfg(test)]
    pub fn knock_at(&mut self, p: eframe::egui::Pos2, now: f64) {
        self.knocks.knock(p, now);
    }

    /// Shake something: no more goes there.
    pub fn nudge(&mut self, what: Nudge) {
        self.motion.nudge(what.key());
    }

    /// Say over `at` why nothing went there.
    pub fn refuse(&mut self, at: Spot, words: String) {
        self.note = Some((at, words, self.real + SAID));
    }

    fn paint_note(&mut self, ui: &egui::Ui, places: &Places) {
        let Some((at, words, until)) = &self.note else { return };
        if self.real >= *until {
            self.note = None;
            return;
        }
        let painter = ui.painter();
        let size = places.font(places.pick(14.0, 12.0));
        // Poker's ring has cards, a bet and keys close round it: there it says
        // so on two short lines, in a tall window above your cards.
        let short = match words.match_indices(' ').map(|(i, _)| i).min_by_key(|&i| i.abs_diff(words.len() / 2)) {
            Some(i) if places.poker.is_some() => format!("{}\n{}", &words[..i], &words[i + 1..]),
            _ => words.clone(),
        };
        let mut job = egui::text::LayoutJob::simple(short, kit::mono_bold(size), ink::TEXT, f32::INFINITY);
        job.halign = egui::Align::Center;
        let text = painter.layout_job(job);
        let pad = vec2(places.len(12.0), places.len(7.0));
        let half = text.size() / 2.0 + pad;
        let mut over = places.at(places.spot_at(*at)) - vec2(0.0, places.len(places.r * 1.25));
        let mut right = places.rect.right();
        if let Some(poker) = places.poker {
            let (cards, gap) = (places.my_card(0).union(places.my_card(1)), places.len(10.0));
            let top = places.at(cards.center_top());
            if poker.tall {
                over = egui::pos2(top.x, top.y - gap - half.y);
            } else {
                over.y -= text.size().y / 4.0 + places.len(8.0);
                right = places.at(cards.min).x - gap;
            }
        }
        let x = over.x.clamp(places.rect.left() + half.x, (right - half.x).max(places.rect.left() + half.x));
        let area = Rect::from_center_size(egui::pos2(x, over.y), half * 2.0);
        painter.rect(area, places.len(10.0), draw::rgb(0x070b1f), egui::Stroke::new(places.len(1.6), ink::WARM), egui::StrokeKind::Inside);
        painter.galley(egui::pos2(area.center().x, area.top() + pad.y), text, ink::TEXT);
        crate::shell::games::tabletop::named(ui, area, words);
        ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(*until - self.real));
    }

    /// Mr. Walrus behind his table. Paint the table after him.
    pub fn walrus(&mut self, painter: &Painter, places: &Places) {
        self.mark(painter);
        let long = self.clip.plays().1;
        if self.clip != Clip::Idle && self.now - self.since >= long {
            (self.clip, self.since) = (Clip::Idle, self.since + long);
        }
        let (name, _, faster) = self.clip.plays();
        let mut t = if self.moves { (self.now - self.since).max(0.0) * faster } else { 0.0 };
        if self.clip == Clip::Gather {
            t = GATHERS.0 + (GATHERS.1 - GATHERS.0) * (t / GATHER).min(1.0);
        }
        let name = if self.moves { name } else { "idle" };
        let (foot, scale, under) = places.walrus();
        igloo_art::paint_walrus_move(painter, places.at(foot), places.len(scale), under, name, t, self.moves);
        self.breathes = true;
    }

    /// The card box on the table, or the penguin swapping it. Paint it after
    /// the table.
    pub fn shoe(&mut self, painter: &Painter, places: &Places) {
        shoe::paint(painter, places, &self.look, self.box_look, self.moves);
        self.breathes |= self.box_look.swap.is_some();
    }

    /// A card at `rest` (units). `id` names it for as long as it lies there, the
    /// hand's number included: a new name slides out of the shoe, a name that
    /// moves slides over, and a card that was face down (`None`) turns over.
    /// `dim`: its hand is not in play.
    pub fn card(&mut self, painter: &Painter, places: &Places, id: impl std::hash::Hash + std::fmt::Debug + Copy, rest: Rect, face: Option<Card>, dim: bool) {
        self.card_covered(painter, places, id, rest, face, dim, Cover::No);
    }

    /// His hidden card while he lifts its corner: `lift` of the way up (0 to
    /// 1), tilted as his flipper has it.
    pub fn peeked(&mut self, painter: &Painter, places: &Places, id: impl std::hash::Hash + std::fmt::Debug + Copy, rest: Rect, lift: f32) {
        let at = self.motion.slide(motion::key("card-at", id), rest.min, 0.28);
        // What it remembers of having arrived, face down. A thing not asked
        // about for one frame is forgotten, and the card would be dealt again.
        let middle = Rect::from_min_size(at, rest.size()).center();
        let _ = self.motion.deal(motion::key("card-in", id), middle, shoe::mouth(places));
        let _ = self.motion.flip(motion::key("card-turn", id), middle, true);
        let rect = places.area(Rect::from_min_size(at, rest.size()));
        let xf = Xf { about: rect.center(), shift: vec2(0.0, -places.len(7.0) * lift), angle: -5f32.to_radians() * lift, ..Xf::about(rect.center()) };
        self.laid.push(sweep::Laid { rest, face: None, cover: Cover::No });
        let mut shapes = cards::shapes(painter, rect, places.s, None, Cover::No, self.look.camo);
        // The corner he turns up.
        let c = rect.width() * 0.62 * lift;
        if c > 0.5 {
            let (left, low) = (rect.left(), rect.bottom());
            shapes.push(draw::filled(vec![pos2(left, low - c), pos2(left + c, low - c), pos2(left + c, low)], draw::ink::WARM));
        }
        draw::paint(painter, shapes, xf);
    }

    /// Lift his card `id` slowly off the table over `long` seconds, growing
    /// to `big`: it is edge on at the end, and stays so until it is laid.
    pub fn lift_card(&mut self, id: impl std::hash::Hash + std::fmt::Debug + Copy, long: f64, big: f32) {
        self.slow = Some((motion::key("card-at", id), motion::Slow { since: self.now, long, big, down: false }));
    }

    /// Lay the lifted card down again, its face now up.
    pub fn lay_card(&mut self, id: impl std::hash::Hash + std::fmt::Debug + Copy, long: f64, big: f32) {
        self.slow = Some((motion::key("card-at", id), motion::Slow { since: self.now, long, big, down: true }));
    }

    /// Card `id` turns over without the table's own sound, and nothing lifts
    /// it: a screen that sounds the turn itself, or a slow flip cut short.
    pub fn quiet_turn(&mut self, id: impl std::hash::Hash + std::fmt::Debug + Copy) {
        self.slow = None;
        self.quiet = Some(motion::key("card-at", id));
    }

    /// The same, with the next card of its fan lying over it.
    #[allow(clippy::too_many_arguments)]
    pub fn card_covered(&mut self, painter: &Painter, places: &Places, id: impl std::hash::Hash + std::fmt::Debug + Copy, rest: Rect, face: Option<Card>, dim: bool, cover: Cover) -> bool {
        self.laid.push(sweep::Laid { rest, face, cover });
        let at = self.motion.slide(motion::key("card-at", id), rest.min, 0.28);
        let rect = Rect::from_min_size(at, rest.size());
        if self.motion.appears(motion::key("card-in", id)) {
            card_sounds::play(Cue::Deal, self.now);
        }
        let deal = self.motion.deal(motion::key("card-in", id), rect.center(), shoe::mouth(places));
        let key = motion::key("card-at", id);
        // A slow turn is its own: lifted while its back shows, laid once its
        // face does.
        let slow = self.slow.filter(|s| s.0 == key && s.1.down == face.is_some() && self.moves).map(|s| s.1);
        if face.is_some() && self.moves && slow.is_none() && self.quiet != Some(key) && self.motion.hides(motion::key("card-turn", id)) {
            card_sounds::play(Cue::Turn, self.now);
        }
        let mut narrow = self.motion.flip(motion::key("card-turn", id), rect.center(), face.is_none());
        let before = self.grip.as_ref().filter(|g| g.rest == rest).map(|_| painter.ctx().graphics(|g| g.get(painter.layer_id()).map_or(ShapeIdx(0), |list| list.next_idx())));
        let pose = slow.map(|s| {
            narrow = 1.0;
            self.motion.busy_until(s.since + s.long);
            s.pose(self.now)
        });
        if self.moves && (deal.shift.length() > 1.0 || (at - rest.min).length() > 1.0) {
            banada_ui::living::watch(painter.ctx(), places.at(rect.center() + deal.shift));
        }
        let mut xf = Xf { about: places.at(deal.about), shift: deal.shift * places.s, scale: deal.scale * vec2(narrow, 1.0), light: if dim { 0.52 } else { 1.0 }, ..deal };
        if let Some(pose) = pose {
            (xf.about, xf.shift, xf.scale) = (places.area(rect).center(), vec2(0.0, -places.len(pose.up)), Vec2::splat(pose.scale));
            (xf.tilt, xf.depth) = (pose.tilt, places.len(motion::PERSPECTIVE));
        }
        // A leaning card turns about the middle of its foot, once it lies there.
        if let Some(lean) = self.lean.filter(|_| deal.shift.length() < 1.0) {
            xf.about = places.area(rect).center_bottom();
            (xf.angle, xf.shift) = (lean.angle, lean.shift * places.s);
        }
        if !cards::themed(painter, places.area(rect), xf, &self.look, face, cover) {
            draw::paint(painter, cards::shapes(painter, places.area(rect), places.s, face, cover, self.look.camo), xf);
        }
        if let (Some(from), Some(grip)) = (before, &self.grip) {
            grip.fold(painter, places, from);
        }
        // It has arrived, and may be counted.
        deal.shift.length() < 6.0
    }

    /// A card's back lying at `rest` (units), tilted by `tilt` radians. It
    /// comes out of the shoe `after` seconds after it first shows.
    pub fn back(&mut self, painter: &Painter, places: &Places, id: impl std::hash::Hash + std::fmt::Debug + Copy, rest: Rect, tilt: f32, after: f64) {
        if self.motion.appears(motion::key("back-in", id)) {
            card_sounds::play(Cue::Deal, self.now + after);
            voices::dealt();
            if !self.hushed {
                voices::walrus(voices::Line::Deal, 4, self.now);
            }
        }
        let deal = self.motion.deal_after(motion::key("back-in", id), rest.center(), shoe::mouth(places), after);
        let xf = Xf { about: places.at(deal.about), shift: deal.shift * places.s, angle: deal.angle + tilt, ..deal };
        if !cards::themed(painter, places.area(rest), xf, &self.look, None, Cover::No) {
            draw::paint(painter, cards::shapes(painter, places.area(rest), places.s, None, Cover::No, self.look.camo), xf);
        }
    }

    /// The chips on `pile`, which holds `total` and lies at `spot`: what has
    /// landed of it. `plain`: no number on top (nor on the small table's small
    /// row, which has no room for one).
    #[allow(clippy::too_many_arguments)]
    pub fn pile(&mut self, painter: &Painter, places: &Places, pile: Pile, total: u64, spot: Spot, width: Width, say: &dyn Fn(u64) -> String, plain: bool) {
        let shake = self.motion.shake(Nudge::Pile(pile).key());
        let lying = self.flights.lying(pile, total, self.now);
        let poker = places.poker.is_some();
        // At poker your raise comes off what you have bet already.
        let held = self.held(pile);
        if lying == 0 {
            self.poker_laid.forget(pile);
        }
        if lying == 0 || held.is_some_and(|n| !poker || n >= lying) {
            return;
        }
        let rest = places.spot_at(spot);
        // Only sideways does it slide (`transition: left`).
        let slid = self.motion.slide(motion::key("pile", pile), pos2(rest.x, 0.0), 0.25);
        let at = places.at(pos2(slid.x + shake, rest.y));
        let d = places.len(places.width(width));
        let shown = lying - held.unwrap_or(0);
        let words = if plain { String::new() } else { say(shown) };
        let mut stack = if poker { self.poker_laid.of(pile, lying, &self.flights.values) } else { chips::stack(lying, &self.flights.values) };
        let mut off = held.unwrap_or(0);
        while off > 0 {
            let Some(chip) = stack.pop() else { break };
            off = off.saturating_sub(self.flights.values[chip]);
        }
        // Side bets keep low in their arcs, a friend's bet lower than yours.
        let high = match pile {
            Pile::Side(..) => places.pick(3, 2),
            Pile::Seat(_) if poker => 3,
            Pile::Seat(_) => 4,
            _ => stack.len(),
        };
        let cut = stack.len().saturating_sub(high);
        stack.drain(..cut);
        // Your bet in play can be tossed and juggled: its chips are then drawn
        // at the end of the frame.
        if matches!(pile, Pile::Hand(_)) && lying == total && self.juggles.lies(pile, pos2(slid.x + shake, rest.y), places.width(width), &stack, &words) {
            for face in self.juggles.faces(pile, at, d) {
                self.auras.bet(auras::Kind::Main, face, d, chips::lift(1) * d / 100.0);
            }
            return;
        }
        // The aura is told where its top is and how high its side.
        let kind = match pile {
            // No fire on the pot: it is not yours yet.
            Pile::Seat(_) | Pile::Pot => auras::Kind::Theirs,
            Pile::Side(..) => auras::Kind::Side,
            _ => auras::Kind::Main,
        };
        let (n, lift) = (stack.len(), chips::lift(stack.len()) * d / 100.0);
        let at = if kind == auras::Kind::Main { at - vec2(0.0, self.auras.hop(at, d) * 0.6) } else { at };
        self.auras.bet(kind, at + vec2(0.0, chips::sits(n) * d / 100.0 - lift * n.saturating_sub(1) as f32), d, lift * n as f32);
        let shapes = chips::pile(painter, self.look.chips, at, d, places.small, &stack, &words);
        let (w, h, down) = self.flights.squash(pile, self.now);
        let about = at + vec2(0.0, 0.03 * d);
        draw::paint(painter, shapes, Xf { scale: vec2(w, h), shift: vec2(0.0, places.len(down) * h), ..Xf::about(about) });
    }

    /// What you laid in your ring is bet: those very chips lie on your bet.
    pub fn laid_is_bet(&mut self) {
        self.flights.take_back(Pile::Laid, self.now);
        self.poker_laid.join(Pile::Laid, Pile::Bet(Place::Middle));
    }

    /// Where your winnings go: onto your stack, or to the purse if there is
    /// none.
    pub fn home(&self) -> Spot {
        self.heap.home().map_or(Spot::Purse, |p| Spot::Stack(p.x.round() as i32, p.y.round() as i32))
    }

    /// The same at poker, where the purse has no part in it: chips won with
    /// everything in the pot come to where your stack will lie.
    pub fn poker_home(&self, places: &Places) -> Spot {
        let at = self.heap.home().unwrap_or_else(|| places.first_chips());
        Spot::Stack(at.x.round() as i32, at.y.round() as i32)
    }

    /// A blackjack at `at`, or a big win at Hold'em: its two cards fan open and
    /// light up.
    pub fn celebrate(&mut self, at: Spot) {
        self.naturals.push((at, self.now));
        if self.moves {
            card_sounds::play(Cue::Burst, self.real);
        }
    }

    /// `card_covered` for card `i` of the hand over `spot`, which leans and
    /// has a neon edge while it is having its moment.
    #[allow(clippy::too_many_arguments)]
    pub fn hand_card(&mut self, painter: &Painter, places: &Places, spot: Spot, i: usize, id: impl std::hash::Hash + std::fmt::Debug + Copy, rest: Rect, face: Option<Card>, dim: bool, cover: Cover) -> bool {
        self.lean = self.lean_of(spot, i, rest).map(|l| if places.poker.is_some() { l.snug() } else { l });
        if let Some(lean) = &self.lean {
            neon::edge(painter, places, rest, lean);
        }
        let arrived = self.card_covered(painter, places, id, rest, face, dim, cover);
        self.lean = None;
        arrived
    }

    /// How the hand over `spot` stands now, its card 0, and the newest ring's
    /// age (none: no ring).
    #[cfg(test)]
    pub fn moment(&self, spot: Spot, rest: Rect) -> (Option<neon::Lean>, Option<f32>) {
        (self.lean_of(spot, 0, rest), self.auras.newest_ring())
    }

    fn lean_of(&self, spot: Spot, i: usize, rest: Rect) -> Option<neon::Lean> {
        let (_, since) = self.naturals.iter().find(|n| n.0 == spot)?;
        Some(neon::lean(self.now - since, self.moves, i, rest))
    }

    /// `fan` moved as its last card leans, so that the total stays on that
    /// card's corner.
    pub fn leaning(&self, spot: Spot, fan: &places::Fan) -> places::Fan {
        let i = fan.n.saturating_sub(1);
        let rest = fan.rect(i);
        let shift = self.lean_of(spot, i, rest).map_or(egui::Vec2::ZERO, |l| neon::moved(rest.right_top(), rest, &l) - rest.right_top());
        places::Fan { x0: fan.x0 + shift.x, top: fan.top + shift.y, ..*fan }
    }

    /// The dark round a round that is worth a lot, right after the table.
    pub fn dusk(&self, painter: &Painter, places: &Places) {
        self.auras.dusk(painter, places);
    }

    /// The end of a frame: the chips in the air, over everything, and the next
    /// frame asked for while anything moves.
    pub fn finish(&mut self, ui: &egui::Ui, places: &Places, say: &dyn Fn(u64) -> String) {
        self.flights.set = self.look.chips;
        self.sweep.paint(ui.painter(), places, &self.look, self.now);
        self.juggles.finish(ui, places, self.look.chips, self.now, self.moves);
        self.tick_count(places);
        self.flights.paint(ui.painter(), places, self.now, say);
        // At poker what your stack has in the air lies over the cards.
        if places.poker.is_some() {
            toys::loose(ui.painter(), places, self);
        }
        self.naturals.retain(|n| self.now < n.1 + neon::LONG);
        // Without movement nothing else asks for the frames of its fade.
        if !self.moves && !self.naturals.is_empty() {
            ui.ctx().request_repaint();
        }
        self.knocks.paint(ui.painter(), places, self.now);
        self.paint_count(ui, places, say);
        self.jolt(ui);
        self.paint_note(ui, places);
        // Held by the hand, not by the table: a blow does not shake it.
        self.paint_held(ui, places, say, &self.faces);
        if self.moves && (self.moving() || self.breathes) && kit::smooth::watched(ui.ctx()) {
            kit::smooth::next(ui.ctx());
        }
    }
}

#[cfg(test)]
mod tests;
