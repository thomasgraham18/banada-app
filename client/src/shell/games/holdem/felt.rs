//! The first-time lesson's table (the games are drawn on `table`): the others stand along a thin
//! line at the top in the order they play, Mr. Walrus deals at the left, the
//! pot and the shared cards lie in the middle and the player has the bottom. At
//! the end of a hand the result stands where the pot was. It draws from
//! a `TableView`, the player's `Mine` and what is known of each seat, nothing
//! else. The moves are `controls`', the sentences `words`'. `acting` is shared with
//! the drawn table.

use banada_ui::decks::Look;
use crate::services::voices;
use std::time::Duration;

use banada_core::holdem::{Card, Emote, Gesture, Mine, Street, TableView, SEATS};
use banada_ui::{
    self as kit,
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
    pub name: String,
    pub look: Option<Dressed>,
}

/// How a buddy at a Hold'em table stands while it shows its tell or emotes:
/// its feet and its pose. `grown`: its size in points, `u` a unit.
#[allow(clippy::too_many_arguments)]
pub(super) fn acting(ctx: &egui::Context, moves: bool, time: f64, gesture: Option<(Gesture, f64)>, reaction: Option<(Emote, f64)>, mut stands: Pos2, grown: f32, u: f32) -> (Pos2, kit::sprite::Pose) {
    let mut pose = kit::sprite::Pose::default();
    if !moves {
        return (stands, pose);
    }
    if let Some((gesture, since)) = gesture {
        let t = (time - since) as f32;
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
            ctx.request_repaint_after(Duration::from_millis(33));
        }
    }
    if let Some((what, since)) = reaction {
        let t = (time - since) as f32;
        if (0.0..SAID as f32).contains(&t) {
            match what {
                Emote::Cheer | Emote::SlowClap => stands.y -= grown * 0.14 * (t * 7.0).sin().abs(),
                Emote::Gasp => pose.scale = vec2(0.94, 1.1),
                Emote::Facepalm => pose.scale = vec2(1.05, 0.9),
                Emote::Laugh | Emote::Sweat => stands.x += (t * 30.0).sin() * 3.0 * u,
            }
            ctx.request_repaint_after(Duration::from_millis(33));
        }
    }
    (stands, pose)
}

pub struct Scene<'a> {
    pub view: &'a TableView,
    pub mine: Option<&'a Mine>,
    pub seats: &'a [Option<Seat>; SEATS],
    /// How the player's cards look.
    pub look: Look,
    pub moves: bool,
    pub time: f64,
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
        if (self.holes < holes || self.board < view.board.len()) && time - self.at >= beat {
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

    /// How many of its two cards `seat` has so far.
    fn has(&self, view: &TableView, seat: usize) -> usize {
        let order = order(view);
        let Some(at) = order.iter().position(|&i| i == seat) else { return 0 };
        usize::from(self.holes > at) + usize::from(self.holes > order.len() + at)
    }

    /// `list`: the list of hands is open. It stays as it is left.
    pub fn draw(&self, ui: &mut egui::Ui, stage: &tt::Stage, scene: &Scene, list: &mut bool) {
        let view = scene.view;
        let busy = self.holes < 2 * order(view).len() || self.board < view.board.len();
        let me = scene.mine.map(|m| m.seat);
        let name = |i: usize| scene.seats.get(i).and_then(Option::as_ref).map_or_else(|| "A buddy".to_owned(), |s| s.name.clone());
        let end = if busy { None } else { words::ending(view, me, &name) };
        self.middle(ui, stage, scene, end.as_ref());

        // The others, on a thin line.
        let others = words::seat_order(me, std::array::from_fn(|i| scene.seats[i].is_some()));
        let left = stage.cx() - stage.span() / 2.0;
        let each = stage.span() / 5.0;
        let from = stage.cx() - each * others.len().min(5) as f32 / 2.0;
        // Watching, six sit along the top.
        let (from, each) = if others.len() > 5 { (left, stage.span() / 6.0) } else { (from, each) };
        for (i, &seat) in others.iter().enumerate() {
            let Some(info) = scene.seats[seat].as_ref() else { continue };
            self.seat(ui, stage, scene, seat, info, (from + each * i as f32, each), end.as_ref());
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
        1.0 - (1.0 - (((scene.time - self.at) as f32) / SLIDE).clamp(0.0, 1.0)).powi(3)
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
    /// did. `column`: its left edge and width, in units.
    #[allow(clippy::too_many_arguments)]
    fn seat(&self, ui: &egui::Ui, stage: &tt::Stage, scene: &Scene, seat: usize, info: &Seat, (x, wide): (f32, f32), end: Option<&words::Ending>) {
        let view = scene.view;
        let Some(spot) = view.seats.get(seat) else { return };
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
            buddy(&faded, stage, d, stage.at(x + cx, foot), tall);
        }

        // Two small backs while it is in the hand; open cards over the buddy,
        // clear of it.
        let has = if spot.out || spot.folded && !open { 0 } else { self.has(view, seat) };
        let theirs = scene.look;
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

        // Its name. Whose turn it is: in cyan.
        let text_x = x + text_dx;
        let right = stage.at(x + wide - stage.pick(4.0, 2.0), 0.0).x;
        let name_y = stage.at(0.0, stage.pick(132.0, 88.0)).y;
        let at = stage.at(text_x, 0.0).x;
        let color = fade(if turn { kit::pal::cyan() } else { kit::pal::text() });
        let style = Type::strong(stage, stage.pick(16.0, 13.0));
        let name = tt::words(painter, pos2(at, name_y), Align2::LEFT_CENTER, (right - at).max(10.0), &info.name, &style, color);
        tt::named(ui, name, &info.name);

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
        let noun = match view.button == seat {
            true if stage.small => "chips · dealer",
            true => "chips left · dealer",
            false => "chips left",
        };
        let small = Type::body(stage, stage.pick(14.0, 11.0));
        let below = stage.at(text_x, stage.pick(170.0, 120.0)).y.max(number.bottom());
        tt::words(painter, pos2(number.left(), below), Align2::LEFT_TOP, room, noun, &small, fade(kit::pal::muted()));

        // What it did, under the line.
        let opened = self.opened.filter(|o| (o.0, o.1) == (view.hand, view.street)).map(|o| o.2);
        let (mut doing, tone) = words::doing(view, seat, scene.mine.map(|m| m.seat), opened);
        // Nothing of the end, and nobody thinking, while cards are on their way.
        if busy && (tone == Tone::Turn || view.end.is_some()) {
            doing = String::new();
        }
        if doing.is_empty() {
            return;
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
    }

    /// The player's own side: the buddy, the chips, the two cards and the name
    /// of the hand they make.
    fn own(&self, ui: &egui::Ui, stage: &tt::Stage, scene: &Scene, mine: &Mine, end: Option<&words::Ending>) {
        let view = scene.view;
        let Some(spot) = view.seats.get(mine.seat) else { return };
        let painter = ui.painter();
        let light = scene.light.unwrap_or(&ALL_LIT);
        let x0 = stage.cx() - stage.span() / 2.0;
        if let Some(d) = scene.seats[mine.seat].as_ref().and_then(|i| i.look.as_ref()) {
            let (x, foot, tall) = stage.pick((62.0, 706.0, 116.0), (34.0, 470.0, 80.0));
            buddy(painter, stage, d, stage.at(x0 + x, foot), tall);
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

}

/// A buddy standing on `foot`, `tall` units when grown.
fn buddy(painter: &Painter, stage: &tt::Stage, d: &Dressed, foot: Pos2, tall: f32) {
    let grown = stage.len(tall) * (0.65 + 0.35 * d.relative_size().min(1.0));
    let stands = crate::shell::buddy::standing(d, foot, grown);
    art::paint_buddy(painter, d, stands, grown, Default::default());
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

fn end_won(view: &TableView, seat: usize) -> bool {
    view.end.as_ref().is_some_and(|e| e.won.get(seat).is_some_and(|&n| n > 0))
}

/// A card face up, or its back.
fn face_up(painter: &Painter, rect: Rect, card: Option<Card>, shade: Shade, look: &Look) {
    tt::card(painter, rect, card.map(|c| (c.face(), c.suit())), shade, look);
}

