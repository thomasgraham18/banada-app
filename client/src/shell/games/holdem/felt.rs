//! The Hold'em table, for both kinds of game: the others stand along the top
//! ledge in the order they play, Mr. Walrus deals at the left, the pot and the
//! shared cards lie in the middle and the player has the bottom. It draws from
//! a `TableView`, the player's `Mine` and what is known of each seat, nothing
//! else. The moves are `controls`', the sentences `words`'.

use std::time::Duration;

use banada_core::holdem::{Card, Emote, Gesture, Mine, Street, TableView, SEATS};
use banada_ui::igloo_art::Walrus;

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
    /// `name` is the buddy's own, so its rank may stand before it.
    pub named: bool,
}

pub struct Scene<'a> {
    pub view: &'a TableView,
    pub mine: Option<&'a Mine>,
    pub seats: &'a [Option<Seat>; SEATS],
    /// What the Walrus says.
    pub walrus: &'a str,
    /// The aurora card backs.
    pub aurora: bool,
    pub moves: bool,
    pub time: f64,
    /// The line across the table: what it says, how much of it is lit and in
    /// what colour. At the end of a hand the result is said there instead.
    pub bar: (String, f32, Color32),
    /// Something wrong with the server: said where the blinds are.
    pub trouble: Option<(&'a str, &'static str)>,
    /// The player's own bubble goes under the Walrus's line, not over the
    /// buddy (where the reactions don't stand).
    pub aside: bool,
}

/// What was pressed on the table itself.
#[derive(Default)]
pub struct Pressed {
    pub hands: bool,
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

    /// Lay the next card when its time has come. True while some are still to
    /// come. `view` must be one that is saved.
    pub fn lay(&mut self, ui: &egui::Ui, view: &TableView, moves: bool, time: f64) -> bool {
        if self.opened.is_none_or(|o| (o.0, o.1) != (view.hand, view.street)) {
            self.opened = words::lowest_raise(view).map(|to| (view.hand, view.street, to));
        }
        let holes = 2 * order(view).len();
        let first = !std::mem::replace(&mut self.looked, true);
        if first || !moves {
            (self.hand, self.holes, self.board) = (view.hand, holes, view.board.len());
            return false;
        }
        if self.hand != view.hand {
            (self.hand, self.holes, self.board, self.at) = (view.hand, 0, 0, time - DEAL_BEAT);
        }
        (self.holes, self.board) = (self.holes.min(holes), self.board.min(view.board.len()));
        let beat = if self.holes < holes { DEAL_BEAT } else { BOARD_BEAT };
        if (self.holes < holes || self.board < view.board.len()) && time - self.at >= beat {
            if self.holes < holes {
                self.holes += 1;
            } else {
                self.board += 1;
            }
            self.at = time;
        }
        let busy = self.holes < holes || self.board < view.board.len();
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

    pub fn draw(&self, ui: &mut egui::Ui, stage: &tt::Stage, scene: &Scene) -> Pressed {
        let view = scene.view;
        let busy = self.holes < 2 * order(view).len() || self.board < view.board.len();
        let me = scene.mine.map(|m| m.seat);
        let name = |i: usize| scene.seats.get(i).and_then(Option::as_ref).map_or_else(|| "A buddy".to_owned(), |s| s.name.clone());
        let end = if busy { None } else { words::ending(view, me, &name) };
        let mut pressed = Pressed::default();

        self.ledge(ui, stage, scene, busy, end.is_some());
        self.middle(ui, stage, scene, end.as_ref());
        let others = words::seat_order(me, std::array::from_fn(|i| scene.seats[i].is_some()));
        let left = stage.cx() - stage.span() / 2.0;
        let each = stage.span() / others.len().max(1) as f32;
        for (i, &seat) in others.iter().enumerate() {
            let Some(info) = scene.seats[seat].as_ref() else { continue };
            let wide = each.min(stage.pick(360.0, 150.0));
            let x = left + each * i as f32 + (each - wide) / 2.0;
            self.seat(ui, stage, scene, seat, info, (x, wide), end.as_ref());
        }
        let violet = kit::pal::violet();
        let line = stage.pick(240.0, 140.0);
        kit::paint::neon_line(ui.painter(), vec![stage.at(left, line), stage.at(left + stage.span(), line)], stage.len(3.0).max(2.0), violet);
        if let Some(mine) = scene.mine {
            self.own(ui, stage, scene, mine, end.as_ref());
        }
        self.beside(ui, stage, scene, &mut pressed);
        let (label, part, color) = match &end {
            Some(e) => (e.plate.clone(), 1.0, if e.mine { kit::pal::mint() } else { kit::pal::warm_white() }),
            None => scene.bar.clone(),
        };
        tt::turn_bar(ui, stage, stage.pick(716.0, 402.0), &label, part, color);
        self.bubbles(ui, stage, scene, &others, each);
        pressed
    }

    /// The Walrus at the left, on his own line, with what he says.
    fn ledge(&self, ui: &egui::Ui, stage: &tt::Stage, scene: &Scene, busy: bool, ended: bool) {
        let won = scene.mine.is_some_and(|m| !busy && scene.view.end.as_ref().is_some_and(|e| e.won.get(m.seat).is_some_and(|&n| n > 0)));
        let face = match () {
            _ if won => Walrus::Pleased,
            _ if busy => Walrus::Dealing,
            _ if ended => Walrus::Winking,
            _ => Walrus::Calm,
        };
        let ledge = if stage.small {
            tt::Ledge { height: 88.0, ..tt::Ledge::beside(stage) }
        } else {
            // Clear of the shared cards, with the reactions under him.
            let x0 = stage.cx() - stage.span() / 2.0;
            tt::Ledge { foot: pos2(x0 + 132.0, 592.0), height: 176.0, line: (x0, x0 + 264.0), bubble: (pos2(x0, 308.0), 264.0) }
        };
        tt::ledge(ui, stage, &ledge, face, Some(scene.walrus), scene.moves);
    }

    /// The pot, the five shared cards and what they are.
    fn middle(&self, ui: &egui::Ui, stage: &tt::Stage, scene: &Scene, end: Option<&words::Ending>) {
        let view = scene.view;
        let painter = ui.painter();
        let (label, amount) = end.map_or_else(|| words::pot(view), |e| (e.label.clone(), e.amount));
        let won = end.is_some_and(|e| e.mine);
        let top = Type::label(stage, stage.pick(15.0, 12.0));
        let tint = if won { kit::pal::mint() } else { kit::pal::amber() };
        let room = stage.len(stage.pick(640.0, 330.0));
        let at = stage.mid(0.0, stage.pick(300.0, 173.0));
        let rect = tt::words(painter, at, Align2::CENTER_CENTER, room, &label, &top, tint);
        tt::named(ui, rect, &label);
        let mut big = Type::number(stage, stage.pick(68.0, 42.0)).glowing();
        big.spacing = 0.0;
        let at = stage.mid(0.0, stage.pick(358.0, 210.0));
        let color = if won { kit::pal::mint() } else { kit::pal::warm_white() };
        let rect = tt::marked(painter, at, Align2::CENTER_CENTER, room, tt::Mark::Token, &thousands(amount), &big, color);
        tt::named(ui, rect, &format!("{} chips in the pot", thousands(amount)));

        let (w, step, y, x0) = stage.pick((104.0, 114.0, 402.0, -280.0), (62.0, 66.0, 240.0, -163.0));
        let slid = self.slid(scene);
        let shoe = stage.mid(-w / 2.0, y - 40.0);
        for i in 0..5 {
            let place = stage.mid_area(x0 + i as f32 * step, y, w, w * tt::CARD_TALL);
            let card = view.board.get(i).filter(|_| i < self.board);
            let Some(&card) = card else {
                let coming = match i {
                    4 => "last card",
                    _ if i == self.board => "next card",
                    _ => "",
                };
                tt::card_place(painter, stage, place, coming);
                continue;
            };
            let from = if i + 1 == self.board && self.holes >= 2 * order(view).len() { Rect::from_min_size(shoe.lerp(place.min, slid), place.size()) } else { place };
            let shade = match end {
                Some(e) if !e.five.is_empty() => if e.five.contains(&card) { Shade::Lit } else { Shade::Dim },
                _ => Shade::Plain,
            };
            face_up(painter, from, Some(card), shade, scene.aurora);
        }
        let under = end.map_or("Everyone shares these five cards.", |e| e.under.as_str());
        let style = Type::body(stage, stage.pick(18.0, 13.0));
        let at = stage.mid(0.0, stage.pick(568.0, 344.0) + 10.0);
        let rect = tt::words(painter, at, Align2::CENTER_CENTER, stage.len(stage.pick(700.0, 420.0)), under, &style, kit::pal::muted());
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
            let shoe = stage.mid(0.0, stage.pick(402.0, 240.0));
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
        let mut faded = ui.painter().clone();
        if dim {
            faded.multiply_opacity(0.45);
        }
        let painter = ui.painter();
        // Four or five along the table: the cards go under the chips, so that
        // nothing reaches into a neighbour's place.
        let tight = !stage.small && wide < 320.0;
        let text_x = x + if stage.small { 64.0 } else if tight { 82.0 } else { 136.0 };
        let six = tight && wide < 210.0;
        let open: Vec<Card> = if end.is_some() || view.end.is_none() { spot.cards.clone() } else { Vec::new() };

        // The buddy, and its tell.
        if let Some(d) = &info.look {
            let (cx, foot, tall) = if stage.small { (30.0, 140.0, 58.0) } else if tight { (40.0, 236.0, 76.0) } else { (66.0, 236.0, 116.0) };
            self.buddy(&faded, ui, stage, scene, info, d, stage.at(x + cx, foot), tall);
        }

        // The cards: open ones, or two backs while it is in the hand.
        let has = if spot.out || spot.folded && open.is_empty() { 0 } else { self.has(view, seat) };
        let mut cards_left = x + wide;
        for i in 0..has {
            let face = open.get(i).copied();
            let [cx, cy, w] = match (stage.small, face.is_some()) {
                (true, true) => [6.0 + i as f32 * 24.0, 108.0, 22.0],
                (true, false) => [38.0 + i as f32 * 8.0, 108.0 + i as f32 * 3.0, 15.0],
                (false, true) if tight => [82.0 + i as f32 * 34.0, 194.0, 30.0],
                (false, true) => [wide - 108.0 + i as f32 * 52.0, 140.0, 48.0],
                (false, false) if tight => [82.0 + i as f32 * 17.0, 195.0 + i as f32 * 3.0, 26.0],
                (false, false) => [wide - 76.0 + i as f32 * 18.0, 136.0 + i as f32 * 8.0, 42.0],
            };
            if !stage.small && !tight {
                cards_left = cards_left.min(x + cx);
            }
            let place = self.dealt(stage, scene, seat, i, stage.area(x + cx, cy, w, w * tt::CARD_TALL));
            let shade = match end {
                Some(e) if face.is_some_and(|c| e.five.contains(&c)) && end_won(view, seat) => Shade::Lit,
                _ => Shade::Plain,
            };
            face_up(if dim { &faded } else { painter }, place, face, shade, scene.aurora);
        }

        // Its name, with the level, the rank and the tusk.
        let font = text_strong(stage.font(stage.pick(20.0, 14.5)));
        let name_y = stage.at(0.0, stage.pick(if tight { 117.0 } else { 136.0 }, 76.0)).y;
        let mut at = stage.at(text_x, 0.0).x;
        let right = stage.at((cards_left - 6.0).min(x + wide - 4.0), 0.0).x;
        let emblem = font.size * 1.25;
        // On a small table the level goes before the name is cut off.
        let tag_fits = |tag: f32| !stage.small || tag + painter.layout_no_wrap(info.name.clone(), font.clone(), kit::pal::warm_white()).size().x <= right - at;
        if let Some(standing) = info.standing.as_ref().filter(|s| tag_fits(levels::rank_tag_width(painter, emblem, s) + 3.0)) {
            let tag = levels::rank_tag_width(painter, emblem, standing) + 3.0;
            levels::rank_tag(painter, pos2(at, name_y), emblem, standing);
            at += tag;
        }
        let color = fade(kit::pal::warm_white());
        let tusk = if info.tusk { font.size } else { 0.0 };
        // The rank only where the whole name still fits after it.
        let mark = info.standing.as_ref().zip(info.look.as_ref().filter(|_| info.named)).map(|(s, d)| levels::rank_mark(painter, d.buddy.species, s, font.clone(), color));
        let mark = mark.filter(|m| at + m.width() + painter.layout_no_wrap(info.name.clone(), font.clone(), color).size().x + tusk <= right);
        if let Some(mark) = mark {
            let width = mark.width();
            levels::classified_hover(ui, mark.paint(painter, pos2(at, name_y)));
            at += width;
        }
        let style = Type::strong(stage, stage.pick(20.0, 14.5));
        let name = tt::words(painter, pos2(at, name_y), Align2::LEFT_CENTER, (right - at - tusk).max(10.0), &info.name, &style, color);
        tt::named(ui, name, &info.name);
        if info.tusk {
            igloo_art::paint_tusk(painter, pos2(name.right() + font.size * 0.5, name_y + font.size * 0.5), font.size);
        }

        // Its chips, with their noun.
        let room = stage.len((cards_left.min(x + wide) - text_x - stage.pick(12.0, 4.0)).max(20.0));
        let chips = if gone { "0".to_owned() } else { thousands(spot.stack) };
        let big = Type::number(stage, if stage.small { 23.0 } else if tight { 34.0 } else { 40.0 });
        tt::words(painter, stage.at(text_x, stage.pick(if tight { 127.0 } else { 148.0 }, 86.0)), Align2::LEFT_TOP, room, &chips, &big, fade(kit::pal::warm_white()));
        let small = Type::body(stage, stage.pick(16.0, 12.0));
        let noun = stage.at(text_x, stage.pick(if tight { 164.0 } else { 190.0 }, 110.0));
        let noun = tt::words(painter, noun, Align2::LEFT_TOP, stage.len(x + wide - text_x), "chips left", &small, fade(kit::pal::muted()));

        // The dealer's disc, and whether somebody else is at the seat.
        let row = (noun.bottom() + stage.len(stage.pick(4.0, 0.0))).max(stage.at(0.0, stage.pick(212.0, 123.0)).y);
        let row_tall = stage.len(stage.pick(if tight { 18.0 } else { 26.0 }, 14.0)).max(14.0);
        let mut at = pos2(stage.at(text_x, 0.0).x, row + row_tall / 2.0);
        if tight {
            // Beside the two cards, the word for who plays under the disc.
            at = stage.at(x + 154.0, 205.0);
        }
        if view.button == seat {
            at.x = dealer(painter, stage, at, row_tall, !six) + stage.len(6.0);
        }
        if let Some(note) = info.note.filter(|_| stage.small) {
            // No room in the row: a word for it, over the buddy.
            let said = if note == "Away" { "away" } else { "stand-in" };
            let style = Type::body(stage, 11.0);
            let drawn = tt::words(painter, stage.at(x + 2.0, 68.0), Align2::LEFT_TOP, stage.len(58.0), said, &style, kit::pal::cyan());
            tt::named(ui, drawn, note);
        }
        if let Some(note) = info.note.filter(|_| tight) {
            let said = if note == "Away" { "away" } else { "stand-in" };
            let style = Type::body(stage, 14.0);
            let (at, room) = if six { (stage.at(x + 4.0, 140.0), 72.0) } else { (stage.at(x + 154.0, 229.0), wide - 156.0) };
            let drawn = tt::words(painter, at, Align2::LEFT_CENTER, stage.len(room), said, &style, kit::pal::cyan());
            tt::named(ui, drawn, note);
        }
        if let Some(note) = info.note.filter(|_| !stage.small && !tight) {
            let style = Type::label(stage, stage.pick(13.0, 10.0));
            let room = (stage.at(x + wide - 2.0, 0.0).x - at.x).max(0.0);
            // Beside the dealer's disc there is only room for a word.
            let fits = painter.layout_no_wrap(note.to_uppercase(), style.font.clone(), kit::pal::cyan()).size().x * 1.15 <= room;
            let said = if fits || note == "Away" { note } else { "stand-in" };
            let drawn = tt::words(painter, at, Align2::LEFT_CENTER, room, said, &style, kit::pal::cyan());
            tt::named(ui, drawn, note);
        }

        // What it did, under the ledge.
        let opened = self.opened.filter(|o| (o.0, o.1) == (view.hand, view.street)).map(|o| o.2);
        let (mut doing, tone) = words::doing(view, seat, scene.mine.map(|m| m.seat), opened);
        // Nothing of the end, and nobody thinking, while cards are on their way.
        let busy = self.holes < 2 * order(view).len() || self.board < view.board.len();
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
            Tone::Plain => kit::pal::warm_white(),
            Tone::Won => kit::pal::mint(),
        };
        let style = Type::strong(stage, stage.pick(20.0, 13.5));
        let at = stage.at(x + wide / 2.0, stage.pick(254.0, 145.0));
        let room = stage.len(wide - 4.0);
        let rect = if tone == Tone::Chips {
            tt::marked(painter, at, Align2::CENTER_TOP, room, tt::Mark::Token, &doing, &style, color)
        } else {
            tt::paragraph(painter, at, Align2::CENTER_TOP, room, 2, &doing, &style, color)
        };
        tt::named(ui, rect, &format!("{}: {doing}", info.name));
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
        let x0 = stage.cx() - stage.span() / 2.0;
        if let Some(info) = scene.seats[mine.seat].as_ref() {
            if let Some(d) = &info.look {
                let (x, foot, tall) = stage.pick((50.0, 872.0, 120.0), (48.0, 612.0, 118.0));
                self.buddy(painter, ui, stage, scene, info, d, stage.at(x0 + x, foot), tall);
            }
            if info.tusk {
                igloo_art::paint_tusk(painter, stage.at(x0 + stage.pick(92.0, 104.0), stage.pick(868.0, 606.0)), stage.len(stage.pick(30.0, 24.0)));
            }
        }
        let left = x0 + 108.0;
        let label = Type::label(stage, stage.pick(16.0, 12.0));
        let y = stage.pick(744.0, 424.0);
        let title = tt::words(painter, stage.at(left, y), Align2::LEFT_TOP, stage.len(120.0), "You have", &label, kit::accent());
        if view.button == mine.seat {
            let tall = stage.len(stage.pick(20.0, 14.0)).max(14.0);
            let at = if stage.small { pos2(title.right() + stage.len(10.0), title.center().y) } else { stage.at(left, 878.0) };
            dealer(painter, stage, at, tall, true);
        }
        let big = Type::number(stage, stage.pick(56.0, 46.0)).glowing();
        let room = stage.len(stage.pick(132.0, 150.0));
        let number = tt::words(painter, stage.at(left, stage.pick(768.0, 442.0)), Align2::LEFT_TOP, room, &thousands(spot.stack), &big, kit::pal::warm_white());
        let noun = Type::body(stage, stage.pick(18.0, 14.0));
        let at = pos2(number.left(), stage.at(0.0, stage.pick(834.0, 492.0)).y.max(number.bottom()));
        let noun = tt::marked(painter, at, Align2::LEFT_TOP, room, tt::Mark::Token, "chips left", &noun, kit::pal::text());
        tt::named(ui, number.union(noun), &format!("You have {} chips left", thousands(spot.stack)));

        // The two cards.
        let (x, y, w, gap) = stage.pick((260.0, 744.0, 72.0, 8.0), (108.0, 518.0, 62.0, 6.0));
        let has = if spot.out { 0 } else { self.has(view, mine.seat) };
        for (i, &card) in mine.cards.iter().enumerate().take(has) {
            let place = stage.area(x0 + x + i as f32 * (w + gap), y, w, w * tt::CARD_TALL);
            let shade = match end {
                _ if spot.folded => Shade::Dim,
                Some(e) if e.five.contains(&card) && end_won(view, mine.seat) => Shade::Lit,
                Some(e) if !e.five.is_empty() => Shade::Dim,
                _ => Shade::Plain,
            };
            face_up(painter, self.dealt(stage, scene, mine.seat, i, place), Some(card), shade, scene.aurora);
        }

        // What they make, or what became of them.
        let busy = self.holes < 2 * order(view).len() || self.board < view.board.len();
        if busy || mine.words.is_empty() || spot.out {
            return;
        }
        let mut hand = words::phrase(&mine.words);
        hand = hand.strip_prefix("a ").map(str::to_owned).unwrap_or(hand);
        let shared = words::on_the_table(&mine.words, &mine.cards, &view.board);
        let folded = spot.folded;
        if end.is_some_and(|e| e.mine) && !stage.small {
            // The line across the table says it.
            return;
        }
        let color = if folded { kit::pal::muted() } else { kit::pal::mint() };
        if stage.small {
            let said = match () {
                _ if end.is_some_and(|e| e.mine) => return,
                _ if folded => "You folded".to_owned(),
                _ if shared => format!("{hand}, on the table, everyone has it"),
                _ => format!("You have {}", words::phrase(&mine.words)),
            };
            let style = Type::strong(stage, 15.0);
            let rect = tt::words(painter, stage.mid(0.0, 374.0), Align2::CENTER_CENTER, stage.len(if scene.aside { 420.0 } else { 260.0 }), &said, &style, color);
            tt::named(ui, rect, &said);
        } else {
            // The hand's name under the two cards, and that it is everyone's.
            let name = if folded { "folded".to_owned() } else { hand };
            let style = Type::strong(stage, 20.0);
            let room = stage.len(196.0);
            let rect = tt::words(painter, stage.at(x0 + 336.0, 860.0), Align2::CENTER_CENTER, room, &name, &style, color);
            tt::named(ui, rect, &name);
            if shared && !folded {
                let small = Type::body(stage, 14.0);
                let under = tt::words(painter, stage.at(x0 + 336.0, 881.0), Align2::CENTER_CENTER, room, "everyone has it", &small, kit::pal::muted());
                tt::named(ui, under, "everyone has it");
            }
        }
    }

    /// The right column: the blinds in words and the hands, best first, or a
    /// button to them where there is no room.
    fn beside(&self, ui: &mut egui::Ui, stage: &tt::Stage, scene: &Scene, pressed: &mut Pressed) {
        let view = scene.view;
        let (blinds, what) = words::blinds(view);
        let blinds = format!("Hand {} · {blinds}", view.hand);
        let label = Type::label(stage, stage.pick(15.0, 12.0));
        let body = Type::body(stage, stage.pick(16.0, 12.5));
        let (at, room) = if stage.small { (stage.at(600.0, 176.0), stage.len(172.0)) } else { (stage.mid(0.0, 640.0), stage.len(520.0)) };
        {
            let painter = ui.painter();
            if let Some((trouble, button)) = scene.trouble {
                let rect = tt::paragraph(painter, at - vec2(0.0, stage.len(8.0)), Align2::CENTER_TOP, room, 3, trouble, &body, kit::pal::coral());
                tt::named(ui, rect, trouble);
                let wide = stage.len(150.0).max(100.0);
                let place = Rect::from_min_size(pos2(at.x - wide / 2.0, rect.bottom() + 4.0), vec2(wide, stage.len(30.0).max(22.0)));
                let action = tt::Action::new(button, "", kit::pal::cyan()).quiet();
                pressed.trouble = tt::action_button(ui, stage, place, &action, scene.moves);
            } else {
                let title = if stage.small {
                    // The hand's number has a line of its own here.
                    let hand = tt::words(painter, at, Align2::CENTER_TOP, room, &format!("Hand {}", view.hand), &label, kit::pal::muted());
                    let (blinds, _) = words::blinds(view);
                    tt::words(painter, pos2(at.x, hand.bottom()), Align2::CENTER_TOP, room, &blinds, &label, kit::pal::amber())
                } else {
                    tt::words(painter, at, Align2::CENTER_TOP, room, &blinds, &label, kit::pal::amber())
                };
                let under = pos2(at.x, title.bottom() + stage.len(stage.pick(6.0, 2.0)));
                let under = tt::paragraph(painter, under, Align2::CENTER_TOP, room, 2, &what, &body, kit::pal::muted());
                tt::named(ui, title.union(under), &format!("{blinds}, {what}"));
            }
        }
        if stage.small {
            let action = tt::Action::new("Hands, best to worst", "best to worst", kit::pal::cyan()).shows("Hands");
            pressed.hands = press(ui, stage, [526.0, 246.0, 148.0, 48.0], action, (14.0, 12.5), (14.0, 12.5), scene.moves);
            return;
        }
        let painter = ui.painter();
        let x = stage.cx() + stage.span() / 2.0 - 120.0;
        tt::words(painter, stage.at(x, 296.0), Align2::CENTER_TOP, stage.len(230.0), "Hands, best first", &label, kit::pal::muted());
        let lit = scene.mine.filter(|m| !m.cards.is_empty()).and_then(|m| words::category(&m.words));
        for (i, hand) in words::HANDS.iter().enumerate() {
            let row = stage.area(x - 110.0, 328.0 + i as f32 * 34.0, 220.0, 30.0);
            let style = Type::body(stage, 18.0);
            let (said, color) = if lit == Some(i) {
                let round = f32::from(kit::radius::BUTTON);
                painter.rect_filled(row, round, kit::look().ground);
                kit::paint::neon_rect(painter, row, 2.0, kit::pal::mint(), 0.6);
                (format!("{hand} · you"), kit::pal::mint())
            } else {
                ((*hand).to_owned(), kit::pal::muted())
            };
            tt::words(painter, row.center(), Align2::CENTER_CENTER, row.width() - 8.0, &said, &style, color);
        }
    }

    /// Speech bubbles go over everything.
    fn bubbles(&self, ui: &egui::Ui, stage: &tt::Stage, scene: &Scene, others: &[usize], each: f32) {
        let left = stage.cx() - stage.span() / 2.0;
        let me = scene.mine.map(|m| m.seat);
        for seat in 0..SEATS {
            let said = scene.seats[seat].as_ref().and_then(|s| s.said.as_ref()).filter(|(_, since)| scene.time - since < SAID);
            let Some((words, since)) = said else { continue };
            ui.ctx().request_repaint_after(Duration::from_secs_f64((SAID - (scene.time - since)).max(0.01)));
            let (corner, most) = if me == Some(seat) {
                match (scene.aside, stage.small) {
                    (true, false) => ((left, 600.0), 264.0),
                    (true, true) => ((left, 334.0), 200.0),
                    (false, false) => ((left, 730.0), 320.0),
                    (false, true) => ((left, 430.0), 200.0),
                }
            } else {
                let Some(i) = others.iter().position(|&s| s == seat) else { continue };
                let x = left + each * i as f32 + (each - each.min(stage.pick(360.0, 150.0))) / 2.0;
                let most = stage.pick(300.0, 170.0);
                ((x.min(left + stage.span() - most), stage.pick(100.0, 62.0)), most)
            };
            let painter = ui.painter();
            let style = Type::body(stage, stage.pick(17.0, 13.0));
            let pad = vec2(0.6, 0.35) * stage.font(17.0);
            let at = stage.at(corner.0, corner.1);
            // Measured first, so that the box fits the words.
            let size = painter.layout(words.clone(), style.font.clone(), kit::pal::warm_white(), stage.len(most) - 2.0 * pad.x).size();
            let bubble = Rect::from_min_size(at, size + 2.0 * pad);
            painter.rect_filled(bubble, kit::radius::BUTTON, kit::look().ground);
            painter.rect_stroke(bubble, kit::radius::BUTTON, Stroke::new(1.5, kit::accent()), egui::StrokeKind::Inside);
            tt::paragraph(painter, bubble.min + pad, Align2::LEFT_TOP, size.x + 1.0, 3, words, &style, kit::pal::warm_white());
            tt::named(ui, bubble, words);
        }
    }
}

fn end_won(view: &TableView, seat: usize) -> bool {
    view.end.as_ref().is_some_and(|e| e.won.get(seat).is_some_and(|&n| n > 0))
}

/// A card face up, or its back.
fn face_up(painter: &Painter, rect: Rect, card: Option<Card>, shade: Shade, aurora: bool) {
    tt::card(painter, rect, card.map(|c| (c.face(), c.suit())), shade, aurora);
}

/// The dealer's disc and the word, from `left_middle`. Returns where they end.
fn dealer(painter: &Painter, stage: &tt::Stage, left_middle: Pos2, d: f32, word: bool) -> f32 {
    let c = left_middle + vec2(d / 2.0, 0.0);
    painter.circle(c, d / 2.0, kit::look().ground, Stroke::new(1.5, kit::pal::warm_white()));
    painter.text(c, Align2::CENTER_CENTER, "D", mono((d * 0.55).max(9.0)), kit::pal::warm_white());
    if !word {
        return c.x + d / 2.0;
    }
    let style = Type::body(stage, stage.pick(15.0, 11.0));
    let at = pos2(c.x + d / 2.0 + 4.0, c.y);
    tt::words(painter, at, Align2::LEFT_CENTER, stage.len(90.0).max(60.0), "dealer", &style, kit::pal::muted()).right()
}
