//! The Hold'em table, for both kinds of game: the others stand along a thin
//! line at the top in the order they play, Mr. Walrus deals at the left, the
//! pot and the shared cards lie in the middle and the player has the bottom. At
//! the end of a hand the result stands where the pot was. It draws from
//! a `TableView`, the player's `Mine` and what is known of each seat, nothing
//! else. The moves are `controls`', the sentences `words`'.

use banada_ui::decks::Look;
use crate::services::voices;
use crate::shell::buddy::lineup;
use std::time::Duration;

use banada_core::holdem::{Card, Emote, Gesture, Mine, Street, TableView, SEATS};
use banada_ui::{
    self as kit,
    feel::{Blow, Impact},
    igloo_art::Walrus,
};

use crate::services::card_sounds::{self, Cue};

use super::{
    super::{
        tabletop::{self as tt, Shade, Type},
        *,
    },
    controls::press,
    words::{self, Tone},
};

/// Seconds between two cards of the deal, and between two of the board.
const DEAL_BEAT: f64 = 0.14;
const BOARD_BEAT: f64 = 0.4;
const SLIDE: f32 = 0.2;
/// How long a tell takes, and a bubble stays.
pub const GESTURE: f64 = 1.4;
pub const SAID: f64 = 2.6;

/// What is known of a taken seat beyond the cards.
#[derive(Clone, Default)]
pub struct Seat {
    /// A friend's lineup key, whose card a click opens; empty: nobody's.
    pub key: String,
    pub name: String,
    pub look: Option<Dressed>,
    /// Its tell, and since when.
    pub gesture: Option<(Gesture, f64)>,
    pub reaction: Option<(Emote, f64)>,
    /// A few words, and since when.
    pub said: Option<(String, f64)>,
    /// A small word over the seat: a buddy playing for its owner, or away.
    pub note: Option<&'static str>,
    /// It holds the Lucky Tusk.
    pub tusk: bool,
    /// A friend's level.
    pub standing: Option<banada_core::buddy::Standing>,
    /// How their cards look; `None`: as the player's own.
    pub cards: Option<Look>,
    /// `name` is the buddy's own, so its rank may stand before it.
    pub named: bool,
}

pub struct Scene<'a> {
    pub view: &'a TableView,
    pub mine: Option<&'a Mine>,
    pub seats: &'a [Option<Seat>; SEATS],
    /// What the Walrus says.
    pub walrus: &'a str,
    /// How the player's cards look.
    pub look: Look,
    pub moves: bool,
    pub time: f64,
    /// The turn's clock at the friends' table: how much of it is left (0 to
    /// 1), its seconds, and whether it is the player's own.
    pub clock: Option<(f32, u64, bool)>,
    /// Something wrong with the server: said where the blinds are.
    pub trouble: Option<(&'a str, &'static str)>,
    /// The lesson's hand (`lesson`). `None`: a game, all of it lit.
    pub light: Option<&'a Light>,
}

/// How brightly the lesson draws each part of the table (1 is as in a game).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Light {
    pub seats: [f32; SEATS],
    pub pot: f32,
    pub board: [f32; 5],
    /// The player's two cards, and their chips.
    pub cards: f32,
    pub chips: f32,
    /// "Best hands"; 0: not there. The list it opens is the lesson's own.
    pub best: f32,
    /// Fold, Call and Raise (`controls`).
    pub buttons: [f32; 3],
    /// The cards that count: lit and raised.
    pub count: &'static [Card],
}

/// A game's table.
const ALL_LIT: Light = Light { seats: [1.0; SEATS], pot: 1.0, board: [1.0; 5], cards: 1.0, chips: 1.0, best: 1.0, buttons: [1.0; 3], count: &[] };

fn dimmed(painter: &Painter, light: f32) -> Painter {
    let mut painter = painter.clone();
    painter.multiply_opacity(light);
    painter
}

/// What was pressed on the table itself.
#[derive(Default)]
pub struct Pressed {
    pub trouble: bool,
}

/// What lies on the table so far.
#[derive(Default)]
pub struct Felt {
    hand: u32,
    /// Hole cards dealt, in the order they go around.
    holes: usize,
    board: usize,
    at: f64,
    looked: bool,
    /// The bet that opened a street, as first seen: its hand, street and
    /// amount.
    opened: Option<(u32, Street, u32)>,
    /// The last big thing on this table, the hand and seats already all in,
    /// and the hand whose big win has jolted.
    impact: Impact,
    shoved: (u32, u8),
    jolted: Option<u32>,
    /// For the sounds: the chips put in this hand so far, and whether its end
    /// has been heard.
    staked: u32,
    paid: bool,
    folded: usize,
    all_in: usize,
}

/// The seats in the hand, the order the cards go around in.
fn order(view: &TableView) -> Vec<usize> {
    (1..=SEATS).map(|k| (view.button + k) % SEATS).filter(|&i| view.seats.get(i).is_some_and(|s| !s.out)).collect()
}

impl Felt {
    /// A table nothing lies on yet, so that the first deal is seen too. (The
    /// default shows what is there at once: a game taken up again.)
    pub fn unlaid() -> Felt {
        Felt { looked: true, ..Felt::default() }
    }

    /// The middle is picked up, to be laid again from `time` on.
    pub fn take_up_board(&mut self, time: f64) {
        (self.board, self.at) = (0, time);
    }

    /// Lay the next card when its time has come. True while some are still to
    /// come. `view` must be one that is saved.
    pub fn lay(&mut self, ui: &egui::Ui, view: &TableView, moves: bool, time: f64) -> bool {
        if self.opened.is_none_or(|o| (o.0, o.1) != (view.hand, view.street)) {
            self.opened = words::lowest_raise(view).map(|to| (view.hand, view.street, to));
        }
        let holes = 2 * order(view).len();
        let first = !std::mem::replace(&mut self.looked, true);
        // Chips are what is in the pots and what lies before the seats.
        let staked = view.pots.iter().chain(view.seats.iter().map(|s| &s.bet)).fold(0u32, |a, &n| a.saturating_add(n));
        if first || !moves {
            (self.hand, self.holes, self.board) = (view.hand, holes, view.board.len());
            (self.staked, self.paid) = (staked, view.end.is_some());
            return false;
        }
        if self.hand != view.hand {
            (self.hand, self.holes, self.board, self.at) = (view.hand, 0, 0, time - DEAL_BEAT);
            (self.staked, self.paid) = (0, false);
            (self.folded, self.all_in) = (0, 0);
            card_sounds::play(Cue::Shuffle, time);
        }
        (self.holes, self.board) = (self.holes.min(holes), self.board.min(view.board.len()));
        let beat = if self.holes < holes { DEAL_BEAT } else { BOARD_BEAT };
        if (self.holes < holes || self.board < view.board.len()) && time - self.at >= beat && !self.impact.frozen(time) {
            if self.holes < holes {
                self.holes += 1;
                card_sounds::play(Cue::Deal, time);
            } else {
                self.board += 1;
                card_sounds::play(Cue::Turn, time);
            }
            self.at = time;
        }
        let busy = self.holes < holes || self.board < view.board.len();
        let (folded, all_in) = (view.seats.iter().filter(|s| s.folded).count(), view.seats.iter().filter(|s| s.all_in).count());
        if view.end.is_none() && all_in > self.all_in {
            voices::walrus(voices::Line::AllIn, 2, time);
        } else if view.end.is_none() && folded > self.folded {
            voices::walrus(voices::Line::Folded, 8, time);
        }
        (self.folded, self.all_in) = (folded, all_in);
        if view.end.is_none() && staked > self.staked {
            card_sounds::play(Cue::Bet, time);
        }
        self.staked = staked;
        if view.end.is_some() && !busy && !self.paid {
            self.paid = true;
            // Much of the table's chips in one hand.
            let chips: u32 = view.seats.iter().map(|s| s.stack).sum();
            if u64::from(staked) * 2 >= u64::from(chips) && chips > 0 {
                voices::walrus(voices::Line::BigPot, 2, time);
            }
            card_sounds::play(Cue::Win, time);
        }
        if busy || time - self.at < f64::from(SLIDE) {
            ui.ctx().request_repaint();
        }
        busy
    }

    /// Someone pushing everything in jolts the table, and so does winning a
    /// big pot (thirty big blinds or more). `me`: the player's seat.
    pub fn blows(&mut self, view: &TableView, me: Option<usize>, moves: bool, time: f64) {
        let now_in = view.seats.iter().take(8).enumerate().filter(|(_, s)| s.all_in && !s.folded).fold(0_u8, |a, (i, _)| a | 1 << i);
        // What lies there when the table is first seen is not news.
        let first = self.shoved.0 == 0;
        let seen = if self.shoved.0 == view.hand { self.shoved.1 } else { 0 };
        let live = moves && !first;
        if live && now_in & !seen != 0 {
            self.impact.land(time, Blow::Heavy);
        }
        self.shoved = (view.hand, seen | now_in);
        let big = 30 * view.blinds.1;
        let mine = me.and_then(|i| view.end.as_ref()?.won.get(i).copied());
        let dealt = self.holes >= 2 * order(view).len() && self.board >= view.board.len();
        if dealt && self.jolted != Some(view.hand) && view.end.is_some() {
            self.jolted = Some(view.hand);
            if live && mine.is_some_and(|n| n >= big) {
                self.impact.land(time, Blow::BigWin);
            }
        }
    }

    /// How many of its two cards `seat` has so far.
    fn has(&self, view: &TableView, seat: usize) -> usize {
        let order = order(view);
        let Some(at) = order.iter().position(|&i| i == seat) else { return 0 };
        usize::from(self.holes > at) + usize::from(self.holes > order.len() + at)
    }

    /// `list`: the list of hands is open. It stays as it is left.
    pub fn draw(&self, ui: &mut egui::Ui, stage: &tt::Stage, scene: &Scene, list: &mut bool) -> Pressed {
        let view = scene.view;
        let shaken = kit::feel::mark(ui.painter());
        let busy = self.holes < 2 * order(view).len() || self.board < view.board.len();
        let me = scene.mine.map(|m| m.seat);
        let name = |i: usize| scene.seats.get(i).and_then(Option::as_ref).map_or_else(|| "A buddy".to_owned(), |s| s.name.clone());
        let end = if busy { None } else { words::ending(view, me, &name) };
        let mut pressed = Pressed::default();

        // He sits the lesson out.
        if scene.light.is_none() {
            self.walrus(ui, stage, scene, busy, end.is_some(), &mut pressed);
        }
        self.middle(ui, stage, scene, end.as_ref());

        // The others, on a thin line.
        let others = words::seat_order(me, std::array::from_fn(|i| scene.seats[i].is_some()));
        let left = stage.cx() - stage.span() / 2.0;
        let each = stage.span() / 5.0;
        let from = stage.cx() - each * others.len().min(5) as f32 / 2.0;
        // Watching, six sit along the top.
        let (from, each) = if others.len() > 5 { (left, stage.span() / 6.0) } else { (from, each) };
        let mut open = [false; SEATS];
        for (i, &seat) in others.iter().enumerate() {
            let Some(info) = scene.seats[seat].as_ref() else { continue };
            open[seat] = self.seat(ui, stage, scene, seat, info, (from + each * i as f32, each), end.as_ref());
        }
        let line = stage.pick(212.0, 136.0);
        tt::hairline(ui, stage, (left, left + stage.span()), line, kit::pal::violet().gamma_multiply(0.45));
        if let Some(mine) = scene.mine {
            self.own(ui, stage, scene, mine, end.as_ref());
            match scene.light {
                None => self.best_hands(ui, stage, mine, list),
                // The lesson opens its own list.
                Some(light) if light.best > 0.0 => {
                    let was = ui.opacity();
                    ui.multiply_opacity(light.best);
                    if best_button(ui, stage, false) {
                        *list = true;
                        ui.ctx().request_repaint();
                    }
                    ui.set_opacity(was);
                }
                Some(_) => {}
            }
        }
        if let Some((part, secs, own)) = scene.clock {
            clock(ui, stage, part, secs, own);
        }
        self.bubbles(ui, stage, scene, &others, (from, each), &open);
        kit::feel::jolt(ui, shaken, self.impact.offset(scene.time));
        kit::feel::keep_up(ui.ctx(), &self.impact, scene.time);
        pressed
    }

    /// The Walrus at the left, on his own line, with what he says; under him
    /// the hand's number and the blinds.
    fn walrus(&self, ui: &mut egui::Ui, stage: &tt::Stage, scene: &Scene, busy: bool, ended: bool, pressed: &mut Pressed) {
        let view = scene.view;
        let won = scene.mine.is_some_and(|m| !busy && view.end.as_ref().is_some_and(|e| e.won.get(m.seat).is_some_and(|&n| n > 0)));
        let face = match () {
            _ if won => Walrus::Pleased,
            _ if busy => Walrus::Dealing,
            _ if ended => Walrus::Winking,
            _ => Walrus::Calm,
        };
        let x0 = stage.cx() - stage.span() / 2.0;
        let ledge = tt::Ledge::beside(stage);
        tt::ledge(ui, stage, &ledge, face, None, scene.moves);
        // His bubble grows upwards, so that a long line never covers him.
        let foot = stage.at(x0, stage.pick(342.0, 218.0));
        // Never up over what the seats did: a very long one hangs lower.
        let top = stage.at(x0, stage.pick(244.0, 160.0)).y;
        bubble(ui, stage, foot, Align2::LEFT_BOTTOM, top, stage.pick(200.0, 170.0), scene.walrus, stage.pick(16.0, 14.0), kit::look().line, true);

        let at = stage.at(x0, stage.pick(484.0, 332.0));
        let small = Type::body(stage, stage.pick(15.0, 12.0));
        let room = stage.len(stage.pick(264.0, 168.0));
        let painter = ui.painter();
        if let Some((trouble, button)) = scene.trouble {
            let rect = tt::paragraph(painter, at, Align2::LEFT_TOP, room, 3, trouble, &small, kit::pal::coral());
            tt::named(ui, rect, trouble);
            let place = Rect::from_min_size(pos2(at.x, rect.bottom() + 4.0), vec2(stage.len(150.0).max(100.0), stage.len(30.0).max(22.0)));
            let action = tt::Action::new(button, "", kit::pal::cyan()).quiet();
            pressed.trouble = tt::action_button(ui, stage, place, &action, scene.moves);
            return;
        }
        let (blinds, what) = words::blinds(view);
        let said = format!("Hand {} · {}", view.hand, blinds.to_lowercase());
        let rect = tt::words(painter, at, Align2::LEFT_TOP, room, &said, &small, kit::pal::muted());
        tt::named(ui, rect, &format!("Hand {} · {blinds}, {what}", view.hand));
    }

    /// The pot, or how the hand ended; the five shared cards and what they are.
    fn middle(&self, ui: &egui::Ui, stage: &tt::Stage, scene: &Scene, end: Option<&words::Ending>) {
        let view = scene.view;
        let light = scene.light.unwrap_or(&ALL_LIT);
        let painter = &dimmed(ui.painter(), light.pot);
        let room = stage.len(stage.pick(640.0, 330.0));
        if let Some(e) = end {
            let color = if e.mine { kit::pal::mint() } else { kit::pal::amber() };
            tt::headline(ui, stage, 0.0, stage.pick(278.0, 168.0), stage.pick(640.0, 660.0), &e.title, &e.sentence, color, 1.0);
        } else {
            let (label, amount) = words::pot(view);
            let top = Type::label(stage, stage.pick(13.0, 11.0));
            let rect = tt::words(painter, stage.mid(0.0, stage.pick(284.0, 174.0)), Align2::CENTER_TOP, room, &label, &top, kit::pal::muted());
            tt::named(ui, rect, &label);
            let big = Type::number(stage, stage.pick(46.0, 32.0));
            let amount = thousands(amount);
            let token = stage.len(stage.pick(32.0, 22.0));
            let gap = stage.len(stage.pick(12.0, 8.0));
            let wide = painter.layout_no_wrap(amount.clone(), big.font.clone(), kit::pal::warm_white()).size().x;
            let at = stage.mid(0.0, stage.pick(304.0, 188.0));
            let at = pos2(at.x + (token + gap) / 2.0, at.y);
            let number = tt::words(painter, at, Align2::CENTER_TOP, wide.max(room / 2.0), &amount, &big, kit::pal::warm_white());
            tt::chip_token(painter, pos2(number.left() - gap - token / 2.0, number.center().y), token, kit::pal::amber());
            tt::named(ui, number, &format!("{amount} chips in the pot"));
        }

        let (w, step, y, x0) = stage.pick((82.0, 90.0, 368.0, -224.0), (58.0, 64.0, 236.0, -157.0));
        let slid = self.slid(scene);
        let shoe = stage.mid(-w / 2.0, y - 40.0);
        for i in 0..5 {
            let painter = &dimmed(ui.painter(), light.board[i]);
            let place = stage.mid_area(x0 + i as f32 * step, y, w, w * tt::CARD_TALL);
            let card = view.board.get(i).filter(|_| i < self.board);
            let Some(&card) = card else {
                let coming = match i {
                    4 => "last",
                    _ if i == self.board => "next",
                    _ => "",
                };
                tt::card_place(painter, stage, place, coming);
                continue;
            };
            let from = if i + 1 == self.board && self.holes >= 2 * order(view).len() { Rect::from_min_size(shoe.lerp(place.min, slid), place.size()) } else { place };
            let shade = match end {
                Some(e) if !e.five.is_empty() => if e.five.contains(&card) { Shade::Lit } else { Shade::Dim },
                _ if light.count.contains(&card) => Shade::Lit,
                _ => Shade::Plain,
            };
            let raised = if light.count.contains(&card) { stage.len(stage.pick(5.0, 3.0)) } else { 0.0 };
            face_up(painter, from.translate(vec2(0.0, -raised)), Some(card), shade, &scene.look);
        }
        let under = end.map_or("Everyone shares these cards", |e| e.under.as_str());
        let style = Type::body(stage, stage.pick(15.0, 12.0));
        let at = stage.mid(0.0, stage.pick(494.0, 322.0));
        let painter = &dimmed(ui.painter(), light.board.into_iter().fold(0.0, f32::max));
        let rect = tt::words(painter, at, Align2::CENTER_TOP, stage.len(stage.pick(600.0, 330.0)), under, &style, kit::pal::muted());
        tt::named(ui, rect, under);
    }

    fn slid(&self, scene: &Scene) -> f32 {
        if !scene.moves {
            return 1.0;
        }
        1.0 - (1.0 - (((self.impact.time(scene.time) - self.at) as f32) / SLIDE).clamp(0.0, 1.0)).powi(3)
    }

    /// Whether `seat`'s card `i` is the one still on its way, and where it is.
    fn dealt(&self, stage: &tt::Stage, scene: &Scene, seat: usize, i: usize, to: Rect) -> Rect {
        let order = order(scene.view);
        let newest = self.holes < 2 * order.len() && self.holes > 0 && i + 1 == self.has(scene.view, seat) && order.iter().position(|&s| s == seat) == Some((self.holes - 1) % order.len());
        if newest {
            let shoe = stage.mid(0.0, stage.pick(425.0, 268.0));
            Rect::from_min_size(shoe.lerp(to.min, self.slid(scene)), to.size())
        } else {
            to
        }
    }

    /// One of the others: the buddy, its name and chips, its cards and what it
    /// did. `column`: its left edge and width, in units. True: its cards lie
    /// open.
    #[allow(clippy::too_many_arguments)]
    fn seat(&self, ui: &egui::Ui, stage: &tt::Stage, scene: &Scene, seat: usize, info: &Seat, (x, wide): (f32, f32), end: Option<&words::Ending>) -> bool {
        let view = scene.view;
        let Some(spot) = view.seats.get(seat) else { return false };
        let gone = spot.out && spot.stack == 0;
        let dim = gone || spot.folded;
        let fade = |c: Color32| if dim { c.gamma_multiply(0.45) } else { c };
        let painter = &dimmed(ui.painter(), scene.light.map_or(1.0, |l| l.seats[seat]));
        let faded = dimmed(painter, if dim { 0.45 } else { 1.0 });
        let busy = self.holes < 2 * order(view).len() || self.board < view.board.len();
        let turn = !busy && view.end.is_none() && view.turn == Some(seat);
        let cards: Vec<Card> = if end.is_some() || view.end.is_none() { spot.cards.clone() } else { Vec::new() };
        let open = !cards.is_empty();
        // Six along the top, watching: everything stands closer.
        let tight = wide < stage.pick(200.0, 120.0);
        let text_dx = if tight { stage.pick(68.0, 40.0) } else { stage.pick(92.0, 50.0) };

        // The buddy, and its tell.
        if let Some(d) = &info.look {
            let (cx, foot, tall) = if tight { stage.pick((32.0, 212.0, 56.0), (18.0, 132.0, 32.0)) } else { stage.pick((46.0, 212.0, 72.0), (24.0, 132.0, 46.0)) };
            self.buddy(&faded, ui, stage, scene, info, d, stage.at(x + cx, foot), tall);
            if !info.key.is_empty() {
                let ground = stage.at(x + cx, foot);
                let high = stage.at(x + cx, foot - tall).y;
                let half = (ground.y - high).abs() * 0.5;
                lineup::opens_card(ui, Rect::from_min_max(pos2(ground.x - half, high), pos2(ground.x + half, ground.y)), &info.key, &info.name);
            }
        }

        // Two small backs while it is in the hand; open cards over the buddy,
        // clear of it.
        let has = if spot.out || spot.folded && !open { 0 } else { self.has(view, seat) };
        let theirs = info.cards.unwrap_or(scene.look);
        for i in 0..has {
            let face = cards.get(i).copied();
            let k = i as f32;
            let [cx, cy, w] = match (stage.small, face.is_some()) {
                (false, true) if tight => [3.0 + k * 34.0, 96.0, 32.0],
                (false, true) => [11.0 + k * 39.0, 86.0, 36.0],
                (false, false) => [wide.min(208.0) - if tight { 32.0 } else { 38.0 } + k * 8.0, 136.0 + k * 4.0, if tight { 18.0 } else { 20.0 }],
                (true, true) => [1.0 + k * 26.0, 50.0, 24.0],
                (true, false) => [12.0 + k * 8.0, 58.0 + k * 3.0, 14.0],
            };
            let place = self.dealt(stage, scene, seat, i, stage.area(x + cx, cy, w, w * tt::CARD_TALL));
            let painter = if dim { &faded } else { painter };
            let shade = match end {
                Some(e) if face.is_some_and(|c| e.five.contains(&c)) && end_won(view, seat) => Shade::Lit,
                _ => Shade::Plain,
            };
            if face.is_some() || theirs.aurora || theirs.deck.is_some() {
                face_up(painter, place, face, shade, &theirs);
            } else {
                let round = place.width() * 0.13;
                painter.rect_filled(place, round, kit::look().ground);
                painter.rect_stroke(place, round, Stroke::new(stage.len(1.7).max(1.0), kit::pal::violet().gamma_multiply(0.8)), egui::StrokeKind::Inside);
            }
        }

        // Its name, with the level, the rank and the tusk. Whose turn it is:
        // the name in cyan.
        let text_x = x + text_dx;
        let right = stage.at(x + wide - stage.pick(4.0, 2.0), 0.0).x;
        let size = stage.pick(16.0, 13.0);
        let font = text_strong(stage.font(size));
        let name_y = stage.at(0.0, stage.pick(132.0, 88.0)).y;
        let mut at = stage.at(text_x, 0.0).x;
        let emblem = font.size * 1.25;
        // The level goes before the name is cut off.
        let tag_fits = |tag: f32| tag + painter.layout_no_wrap(info.name.clone(), font.clone(), kit::pal::warm_white()).size().x <= right - at;
        if let Some(standing) = info.standing.as_ref().filter(|s| tag_fits(levels::rank_tag_width(painter, emblem, s) + 3.0)) {
            let tag = levels::rank_tag_width(painter, emblem, standing) + 3.0;
            levels::rank_tag(painter, pos2(at, name_y), emblem, standing, info.look.as_ref().map(Dressed::branch));
            at += tag;
        }
        let color = fade(if turn { kit::pal::cyan() } else { kit::pal::text() });
        // The rank only where the whole name still fits after it.
        let mark = info.standing.as_ref().zip(info.look.as_ref().filter(|_| info.named)).map(|(s, d)| levels::rank_mark(painter, d.branch(), s, font.clone(), color));
        let mark = mark.filter(|m| at + m.width() + painter.layout_no_wrap(info.name.clone(), font.clone(), color).size().x <= right);
        if let Some(mark) = mark {
            let width = mark.width();
            levels::classified_hover(ui, mark.paint(painter, pos2(at, name_y)));
            at += width;
        }
        let style = Type::strong(stage, size);
        let name = tt::words(painter, pos2(at, name_y), Align2::LEFT_CENTER, (right - at).max(10.0), &info.name, &style, color);
        tt::named(ui, name, &info.name);
        // The Lucky Tusk lies at the buddy's feet, as the player's does.
        if info.tusk {
            let at = stage.at(x + text_dx - 14.0, stage.pick(210.0, 132.0));
            igloo_art::paint_tusk(painter, at, stage.len(stage.pick(22.0, 16.0)));
        }

        // Its chips, with their noun: the dealer and who plays the seat.
        let room = stage.len(wide - text_dx - 2.0);
        let chips = if gone { "0".to_owned() } else { thousands(spot.stack) };
        let big = Type::number(stage, stage.pick(25.0, 19.0));
        let backs = stage.len(match () {
            _ if stage.small => wide - text_dx - 2.0,
            // Clear of the two small backs.
            _ if tight => wide - text_dx - 40.0,
            _ => 68.0,
        });
        let number = tt::words(painter, stage.at(text_x, stage.pick(143.0, 97.0)), Align2::LEFT_TOP, backs, &chips, &big, fade(kit::pal::warm_white()));
        let note = info.note.map(|note| (note, if note == "Away" { "away" } else { "stand-in" }));
        let dealer = view.button == seat;
        let noun = match (note, dealer) {
            (Some((_, said)), true) if stage.small => format!("D · {said}"),
            (Some((_, said)), true) => format!("{said} · dealer"),
            (Some((_, said)), false) => said.to_owned(),
            (None, true) if stage.small => "chips · dealer".to_owned(),
            (None, true) => "chips left · dealer".to_owned(),
            (None, false) => "chips left".to_owned(),
        };
        let small = Type::body(stage, stage.pick(14.0, 11.0));
        let below = stage.at(text_x, stage.pick(170.0, 120.0)).y.max(number.bottom());
        let drawn = tt::words(painter, pos2(number.left(), below), Align2::LEFT_TOP, room, &noun, &small, fade(kit::pal::muted()));
        if let Some((note, _)) = note {
            tt::named(ui, drawn, note);
        }

        // What it did, under the line.
        let opened = self.opened.filter(|o| (o.0, o.1) == (view.hand, view.street)).map(|o| o.2);
        let (mut doing, tone) = words::doing(view, seat, scene.mine.map(|m| m.seat), opened);
        // Nothing of the end, and nobody thinking, while cards are on their way.
        if busy && (tone == Tone::Turn || view.end.is_some()) {
            doing = String::new();
        }
        if doing.is_empty() {
            return open;
        }
        let color = match tone {
            Tone::Chips => kit::pal::amber(),
            Tone::Quiet => kit::pal::muted().gamma_multiply(if dim { 0.7 } else { 1.0 }),
            Tone::Turn => kit::pal::cyan(),
            Tone::Plain => kit::pal::text(),
            Tone::Won => kit::pal::mint(),
        };
        let style = Type::body(stage, stage.pick(15.0, 12.0));
        let at = stage.at(text_x, stage.pick(222.0, 141.0));
        let rect = tt::paragraph(painter, at, Align2::LEFT_TOP, room, 2, &doing, &style, color);
        tt::named(ui, rect, &format!("{}: {doing}", info.name));
        open
    }

    /// A buddy standing on `foot`, `tall` units when grown, with its tells and
    /// what it makes of things.
    #[allow(clippy::too_many_arguments)]
    fn buddy(&self, painter: &Painter, ui: &egui::Ui, stage: &tt::Stage, scene: &Scene, info: &Seat, d: &Dressed, foot: Pos2, tall: f32) {
        let grown = stage.len(tall) * (0.65 + 0.35 * d.relative_size().min(1.0));
        let u = stage.u;
        let mut stands = crate::shell::buddy::standing(d, foot, grown);
        let mut pose = kit::sprite::Pose::default();
        if scene.moves {
            if let Some((gesture, since)) = info.gesture {
                let t = (scene.time - since) as f32;
                if (0.0..GESTURE as f32).contains(&t) {
                    let wave = (t * 14.0).sin() * (1.0 - t / GESTURE as f32);
                    match gesture {
                        Gesture::Tap => stands.y -= (wave * 6.0 * u).abs(),
                        Gesture::Scratch => stands.x += wave * 5.0 * u,
                        Gesture::Yawn => pose.scale = vec2(1.0 - 0.06 * (t * 2.2).sin(), 1.0 + 0.16 * (t * 2.2).sin()),
                        Gesture::Wiggle => pose.scale = vec2(1.0 + 0.1 * wave, 1.0 - 0.1 * wave),
                        Gesture::Peek => stands += vec2(9.0, -5.0) * u * (t * 2.2).sin().max(0.0),
                        Gesture::Sigh => pose.scale = vec2(1.0 + 0.08 * (t * 2.2).sin(), 1.0 - 0.14 * (t * 2.2).sin()),
                    }
                    ui.ctx().request_repaint_after(Duration::from_millis(33));
                }
            }
            if let Some((what, since)) = info.reaction {
                let t = (scene.time - since) as f32;
                if (0.0..SAID as f32).contains(&t) {
                    match what {
                        Emote::Cheer | Emote::SlowClap => stands.y -= grown * 0.14 * (t * 7.0).sin().abs(),
                        Emote::Gasp => pose.scale = vec2(0.94, 1.1),
                        Emote::Facepalm => pose.scale = vec2(1.05, 0.9),
                        Emote::Laugh | Emote::Sweat => stands.x += (t * 30.0).sin() * 3.0 * u,
                    }
                    ui.ctx().request_repaint_after(Duration::from_millis(33));
                }
            }
        }
        art::paint_buddy(painter, d, stands, grown, pose);
    }

    /// The player's own side: the buddy, the chips, the two cards and the name
    /// of the hand they make.
    fn own(&self, ui: &egui::Ui, stage: &tt::Stage, scene: &Scene, mine: &Mine, end: Option<&words::Ending>) {
        let view = scene.view;
        let Some(spot) = view.seats.get(mine.seat) else { return };
        let painter = ui.painter();
        let light = scene.light.unwrap_or(&ALL_LIT);
        let x0 = stage.cx() - stage.span() / 2.0;
        if let Some(info) = scene.seats[mine.seat].as_ref() {
            if let Some(d) = &info.look {
                let (x, foot, tall) = stage.pick((62.0, 706.0, 116.0), (34.0, 470.0, 80.0));
                self.buddy(painter, ui, stage, scene, info, d, stage.at(x0 + x, foot), tall);
            }
            if info.tusk {
                igloo_art::paint_tusk(painter, stage.at(x0 + stage.pick(108.0, 62.0), stage.pick(702.0, 468.0)), stage.len(stage.pick(28.0, 20.0)));
            }
        }
        let left = stage.at(x0 + stage.pick(136.0, 80.0), 0.0).x;
        let y = |big: f32, small: f32| stage.at(0.0, stage.pick(big, small)).y;
        let room = stage.len(stage.pick(200.0, 150.0));
        let label = Type::label(stage, stage.pick(13.0, 11.0));
        let chips = &dimmed(painter, light.chips);
        let you = if view.button == mine.seat { "You have · dealer" } else { "You have" };
        tt::words(chips, pos2(left, y(602.0, 394.0)), Align2::LEFT_TOP, room, you, &label, kit::pal::cyan());
        let big = Type::number(stage, stage.pick(44.0, 32.0));
        let number = tt::words(chips, pos2(left, y(622.0, 408.0)), Align2::LEFT_TOP, room, &thousands(spot.stack), &big, kit::pal::warm_white());
        let noun = Type::body(stage, stage.pick(15.0, 12.0));
        let at = pos2(number.left(), y(672.0, 448.0).max(number.bottom()));
        let noun = tt::marked(chips, at, Align2::LEFT_TOP, room, tt::Mark::Token, "chips left", &noun, kit::pal::muted());
        tt::named(ui, number.union(noun), &format!("You have {} chips left", thousands(spot.stack)));

        // The two cards.
        let (x, y, w, gap) = stage.pick((-98.0, 574.0, 94.0, 8.0), (-68.0, 384.0, 64.0, 6.0));
        let has = if spot.out { 0 } else { self.has(view, mine.seat) };
        for (i, &card) in mine.cards.iter().enumerate().take(has) {
            let place = stage.mid_area(x + i as f32 * (w + gap), y, w, w * tt::CARD_TALL);
            let shade = match end {
                _ if spot.folded => Shade::Dim,
                Some(e) if e.five.contains(&card) && end_won(view, mine.seat) => Shade::Lit,
                Some(e) if !e.five.is_empty() => Shade::Dim,
                _ if light.count.contains(&card) => Shade::Lit,
                _ => Shade::Plain,
            };
            let raised = if light.count.contains(&card) { stage.len(stage.pick(10.0, 7.0)) } else { 0.0 };
            let place = self.dealt(stage, scene, mine.seat, i, place).translate(vec2(0.0, -raised));
            face_up(&dimmed(painter, light.cards), place, Some(card), shade, &scene.look);
        }

        // What they make, or what became of them, with a short sentence.
        let busy = self.holes < 2 * order(view).len() || self.board < view.board.len();
        if busy || mine.words.is_empty() || spot.out {
            return;
        }
        let name = if spot.folded {
            "You folded".to_owned()
        } else {
            let said = words::phrase(&mine.words);
            let said = said.strip_prefix("a ").unwrap_or(&said);
            let mut all = said.chars();
            all.next().map_or_else(String::new, |c| c.to_uppercase().chain(all).collect())
        };
        let dx = stage.pick(122.0, 80.0);
        let room = stage.len(stage.span() / 2.0 - dx);
        let color = if spot.folded { kit::pal::muted() } else { kit::pal::mint() };
        let style = Type::strong(stage, stage.pick(20.0, 15.0));
        let at = stage.mid(dx, stage.pick(612.0, 390.0));
        let rect = tt::words(painter, at, Align2::LEFT_TOP, room, &name, &style, color);
        tt::named(ui, rect, &name);
        if !spot.folded {
            let shared = words::on_the_table(&mine.words, &mine.cards, &view.board);
            let what = match () {
                _ if shared && mine.words.starts_with("Pair") => "both on the table, so everyone has it",
                _ if shared => "on the table, so everyone has it",
                _ if view.board.is_empty() => "your two cards, so far",
                _ => "your best five cards",
            };
            let small = Type::body(stage, stage.pick(15.0, 12.0));
            let at = pos2(at.x, stage.at(0.0, stage.pick(640.0, 412.0)).y.max(rect.bottom()));
            let under = tt::paragraph(painter, at, Align2::LEFT_TOP, room, 2, what, &small, kit::pal::muted());
            tt::named(ui, under, what);
        }
    }

    /// "Best hands" under the hand's name, and the list it opens at the right.
    fn best_hands(&self, ui: &mut egui::Ui, stage: &tt::Stage, mine: &Mine, list: &mut bool) {
        let [x, y, w, h] = best_place(stage);
        let place = stage.area(x, y, w, h);
        let panel = if stage.small { stage.mid_area(170.0, 158.0, 164.0, 224.0) } else { stage.mid_area(300.0, 262.0, 220.0, 276.0) };
        if *list {
            // A click elsewhere closes it, and still does what it was for.
            let away = ui.input(|i| i.pointer.primary_clicked() && i.pointer.interact_pos().is_some_and(|p| !panel.contains(p) && !place.contains(p)));
            if away || ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
                *list = false;
                ui.ctx().request_repaint();
            }
        }
        if best_button(ui, stage, *list) {
            *list = !*list;
            ui.ctx().request_repaint();
        }
        let painter = ui.painter();
        if !*list {
            return;
        }
        // Ground-coloured, so that nothing shows through.
        let round = f32::from(kit::radius::CARD);
        painter.rect_filled(panel, round, kit::look().ground);
        painter.rect_stroke(panel, round, Stroke::new(1.0, kit::pal::muted().gamma_multiply(0.8)), egui::StrokeKind::Inside);
        ui.interact(panel, ui.scope_id().with("best-hands"), Sense::click());
        let cx = panel.center().x;
        let top = panel.top();
        let room = panel.width() - 16.0;
        let head = Type::label(stage, stage.pick(13.0, 11.0));
        tt::words(painter, pos2(cx, top + stage.len(stage.pick(18.0, 12.0))), Align2::CENTER_CENTER, room, "Best at the top", &head, kit::pal::muted());
        let lit = (!mine.cards.is_empty()).then(|| words::category(&mine.words)).flatten();
        for (i, hand) in words::HANDS.iter().enumerate() {
            let (first, step) = stage.pick((46.0, 24.0), (34.0, 21.0));
            let at = pos2(cx, top + stage.len(first + step * i as f32));
            let (said, style, color) = if lit == Some(i) {
                (format!("{hand} · you"), Type::strong(stage, stage.pick(16.0, 13.0)), kit::pal::mint())
            } else {
                ((*hand).to_owned(), Type::body(stage, stage.pick(16.0, 13.0)), kit::pal::text())
            };
            let rect = tt::words(painter, at, Align2::CENTER_CENTER, room, &said, &style, color);
            tt::named(ui, rect, &said);
        }
    }

    /// Speech bubbles go over everything, but never over open cards.
    fn bubbles(&self, ui: &egui::Ui, stage: &tt::Stage, scene: &Scene, others: &[usize], (from, each): (f32, f32), open: &[bool; SEATS]) {
        let left = stage.cx() - stage.span() / 2.0;
        let me = scene.mine.map(|m| m.seat);
        for (seat, &open) in open.iter().enumerate() {
            let said = scene.seats[seat].as_ref().and_then(|s| s.said.as_ref()).filter(|(_, since)| scene.time - since < SAID);
            let Some((words, since)) = said else { continue };
            ui.ctx().request_repaint_after(Duration::from_secs_f64((SAID - (scene.time - since)).max(0.01)));
            let (corner, most) = if me == Some(seat) {
                stage.pick(((left, 536.0), 264.0), ((left, 356.0), 168.0))
            } else {
                let Some(i) = others.iter().position(|&s| s == seat) else { continue };
                let x = from + each * i as f32;
                let most = stage.pick(300.0, 170.0);
                let y = if open { stage.pick(244.0, 92.0) } else { stage.pick(100.0, 56.0) };
                ((x.min(left + stage.span() - most), y), most)
            };
            bubble(ui, stage, stage.at(corner.0, corner.1), Align2::LEFT_TOP, 0.0, most, words, stage.pick(16.0, 13.0), kit::accent(), false);
        }
    }
}

/// Words in a thin box `most` units wide at most; `align` says which corner
/// `at` is. It starts no higher than `top` (points).
#[allow(clippy::too_many_arguments)]
fn bubble(ui: &egui::Ui, stage: &tt::Stage, at: Pos2, align: Align2, top: f32, most: f32, words: &str, units: f32, edge: Color32, walrus: bool) {
    let painter = ui.painter();
    let mut style = Type::body(stage, units);
    let mut ink = kit::pal::text();
    if walrus {
        style.font = kit::walrus::font(stage.font(kit::walrus::units(words, units - 1.5)));
        ink = kit::walrus::ink();
    }
    let pad = vec2(0.8, 0.5) * style.font.size;
    // Measured first, so that the box fits the words.
    let room = stage.len(most) - 2.0 * pad.x;
    let size = painter.layout(words.to_owned(), style.font.clone(), ink, room).size();
    let rect = align.anchor_size(at, size + 2.0 * pad);
    let rect = rect.translate(vec2(0.0, (top - rect.top()).max(0.0)));
    painter.rect_filled(rect, kit::radius::BUTTON, kit::look().ground);
    painter.rect_stroke(rect, kit::radius::BUTTON, Stroke::new(1.0, edge), egui::StrokeKind::Inside);
    tt::paragraph(painter, rect.min + pad, Align2::LEFT_TOP, size.x + 1.0, 8, words, &style, ink);
    tt::named(ui, rect, words);
}

/// "Best hands", with a small triangle: down to open, up while open.
fn best_button(ui: &mut egui::Ui, stage: &tt::Stage, open: bool) -> bool {
    let button = best_place(stage);
    let [x, y, w, h] = button;
    let place = stage.area(x, y, w, h);
    let action = tt::Action::new("Best hands", "", kit::pal::cyan()).shows("Best hands    ");
    let pressed = press(ui, stage, button, action, (13.0, 13.0), (12.0, 12.0), false);
    let c = pos2(place.right() - stage.len(stage.pick(24.0, 18.0)), place.center().y);
    let r = stage.len(5.0).max(3.0);
    let tip = if open { -r * 0.7 } else { r * 0.7 };
    let color = if open { kit::pal::cyan() } else { kit::pal::text() };
    ui.painter().add(egui::Shape::convex_polygon(vec![c + vec2(-r, -tip), c + vec2(r, -tip), c + vec2(0.0, tip)], color, Stroke::NONE));
    pressed
}

fn best_place(stage: &tt::Stage) -> [f32; 4] {
    if stage.small { [stage.cx() + 80.0, 442.0, 130.0, 32.0] } else { [stage.cx() + 122.0, 668.0, 164.0, 36.0] }
}

/// The turn's clock: a thin bar with its seconds, in the gap over your cards.
fn clock(ui: &egui::Ui, stage: &tt::Stage, part: f32, secs: u64, own: bool) {
    let (w, y, h) = stage.pick((380.0, 541.0, 6.0), (260.0, 359.0, 4.0));
    let whole = stage.mid_area(-w / 2.0, y, w, h);
    let painter = ui.painter();
    let color = if own { kit::pal::mint() } else { kit::pal::violet() };
    painter.rect_filled(whole, whole.height() / 2.0, kit::look().line.gamma_multiply(0.5));
    let lit = Rect::from_min_size(whole.min, vec2(whole.width() * part.clamp(0.0, 1.0), whole.height()));
    painter.rect_filled(lit, whole.height() / 2.0, color);
    let style = Type::number(stage, stage.pick(20.0, 13.0));
    let at = pos2(whole.right() + stage.len(14.0), whole.center().y);
    let said = tt::words(painter, at, Align2::LEFT_CENTER, stage.len(90.0).max(40.0), &format!("{secs} s"), &style, color);
    tt::named(ui, said, &format!("{secs} {} left", if secs == 1 { "second" } else { "seconds" }));
}

fn end_won(view: &TableView, seat: usize) -> bool {
    view.end.as_ref().is_some_and(|e| e.won.get(seat).is_some_and(|&n| n > 0))
}

/// A card face up, or its back.
fn face_up(painter: &Painter, rect: Rect, card: Option<Card>, shade: Shade, look: &Look) {
    tt::card(painter, rect, card.map(|c| (c.face(), c.suit())), shade, look);
}

