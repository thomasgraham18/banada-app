//! What both Igloo 21 tables for several (the friends' and the pot's) are
//! drawn with: where everyone sits, their seats, the Walrus with his cards,
//! your own hand, and the row of moves. Places are drawing units on a
//! `Stage`; nothing here knows of shells or the site.

use banada_core::blackjack::Hand;

use super::*;
use crate::shell::games::{
    cards::board,
    tabletop::{self as top, Action, Ledge, Shade, Stage, Type},
};

/// The top of the stage that is not the table's: the page's top row is over
/// it, or nothing is. Big and small stage.
const HEAD: (f32, f32) = (80.0, 48.0);

/// The table's stage in `rect`, which starts where the drawing's `HEAD` ends.
pub(super) fn stage_in(ctx: &egui::Context, rect: Rect) -> Stage {
    Stage::without(ctx, rect, HEAD)
}

/// Who sits left and right of the Walrus, of `n` seats: the others in seat
/// order around you (the two after you at his right, the two before you at
/// his left), or everyone when you only look on.
pub(super) fn sides(me: Option<usize>, n: usize) -> (Vec<usize>, Vec<usize>) {
    match me {
        Some(me) => {
            let others: Vec<usize> = (1..n).map(|d| (me + d) % n).collect();
            let right = others.len().div_ceil(2);
            (others[right..].to_vec(), others[..right].to_vec())
        }
        None => {
            let left = n.div_ceil(2);
            ((0..left).collect(), (left..n).collect())
        }
    }
}

/// A seat's place along the top, in units.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Column {
    pub seat: usize,
    pub x: f32,
    pub w: f32,
}

/// The friends stand on the walrus's line, the nearest in turn closest to him.
pub(super) fn columns(stage: &Stage, me: Option<usize>, n: usize) -> Vec<Column> {
    let (left, right) = sides(me, n);
    // How far from the middle each place is, from the walrus outwards.
    let (inner, w): (&[f32], f32) = match (stage.small, me.is_some()) {
        (false, true) => (&[320.0, 480.0], 156.0),
        (false, false) => (&[262.0, 372.0, 482.0], 104.0),
        (true, true) => (&[138.0, 262.0], 116.0),
        (true, false) => (&[110.0, 195.0, 280.0], 82.0),
    };
    let cx = stage.cx();
    let at = |seat: usize, dx: f32| Column { seat, x: cx + dx - w / 2.0, w };
    let left = left.into_iter().rev().zip(inner).map(|(seat, d)| at(seat, -d));
    let mut all: Vec<Column> = left.collect();
    all.reverse();
    // Looking on there are two at the right, and they keep to the outside.
    let skip = if me.is_none() { 1 } else { 0 };
    all.extend(right.into_iter().zip(&inner[skip..]).map(|(seat, d)| at(seat, *d)));
    all
}

/// Where a seat's cards, totals and words go, in units.
pub(super) struct SeatPlan {
    /// Each hand's cards, and where its total is written (its middle).
    pub hands: Vec<(Vec<Rect>, Pos2)>,
    /// Where the first line under the cards starts.
    pub under: f32,
}

/// The part of a card that must show when the next lies over it, for "10".
const SHOWS: f32 = 0.64;

fn units(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}

/// Small cards under the names. `counts`: the cards of each hand.
pub(super) fn seat_plan(stage: &Stage, column: Column, counts: &[usize]) -> SeatPlan {
    let top = stage.pick(266.0, 182.0);
    let tall = top::CARD_TALL;
    let most = counts.iter().copied().max().unwrap_or(0).max(1);
    // A card's width and the step to the next, in `room`.
    let fit = |room: f32, largest: f32| {
        let cw = largest.min(room / (1.0 + SHOWS * (most - 1) as f32));
        let step = if most > 1 { (cw + 4.0).min((room - cw) / (most - 1) as f32) } else { 0.0 };
        (cw, step)
    };
    if counts.len() <= 1 {
        let Some(&n) = counts.first() else { return SeatPlan { hands: Vec::new(), under: top } };
        let (cw, step) = fit(column.w - 4.0, stage.pick(40.0, 24.0));
        let x = column.x + (column.w - cw - step * n.saturating_sub(1) as f32) / 2.0;
        let cards = (0..n).map(|i| units(x + step * i as f32, top, cw, cw * tall)).collect();
        let total = top + cw * tall + stage.pick(14.0, 10.0);
        return SeatPlan { hands: vec![(cards, pos2(column.x + column.w / 2.0, total))], under: total + stage.pick(14.0, 9.0) };
    }
    // Split: a row for each hand, two across for three or four.
    let across = if counts.len() > 2 { 2 } else { 1 };
    let cell = column.w / across as f32;
    let total = stage.pick(30.0, 18.0);
    let (cw, step) = fit((cell - total - 4.0).max(8.0), stage.pick(30.0, 18.0));
    let pitch = cw * tall + stage.pick(8.0, 4.0);
    let hands = counts
        .iter()
        .enumerate()
        .map(|(h, &n)| {
            let y = top + pitch * (h / across) as f32;
            let wide = cw + step * n.saturating_sub(1) as f32;
            let x = column.x + cell * (h % across) as f32 + (cell - wide - total) / 2.0;
            let cards = (0..n).map(|i| units(x + step * i as f32, y, cw, cw * tall)).collect();
            (cards, pos2(x + wide + total / 2.0, y + cw * tall / 2.0))
        })
        .collect();
    let rows = counts.len().div_ceil(across);
    SeatPlan { hands, under: top + pitch * rows as f32 }
}

/// A thing written at a seat: words and their colour.
pub(super) type Part = (String, Color32);
/// What stands at a seat, told what the round brought it once its cards lie
/// there. The first is under the name, the rest under the cards.
pub(super) type OnIt<'a> = dyn Fn(&Chair, Option<i64>) -> Vec<Part> + 'a;

/// What the table is drawn with.
pub(super) struct Felt<'a> {
    pub stage: Stage,
    pub cloth: &'a Cloth,
    pub reactions: &'a [(u32, f64); SEATS],
    pub moves: bool,
    /// The aurora card backs.
    pub aurora: bool,
    pub time: f64,
    /// Between rounds: the cards are off the table.
    pub bare: bool,
}

pub(super) fn gain_color(gain: i64) -> Color32 {
    if gain > 0 { kit::pal::mint() } else if gain < 0 { kit::pal::amber() } else { kit::pal::text_body() }
}

impl Felt<'_> {
    /// The stage for the player's half: a little lower than alone with the
    /// Walrus, clear of what stands under the friends.
    pub fn low(&self) -> Stage {
        self.stage.lowered(self.stage.pick(24.0, 0.0))
    }

    /// Words centred at `x` units, their top at `y`.
    #[allow(clippy::too_many_arguments)]
    pub fn write(&self, ui: &egui::Ui, x: f32, y: f32, room: f32, words: &str, style: &Type, color: Color32) -> Rect {
        top::words(ui.painter(), self.stage.at(x, y), Align2::CENTER_TOP, self.stage.len(room), words, style, color)
    }

    /// The same in the player's half.
    #[allow(clippy::too_many_arguments)]
    pub fn write_low(&self, ui: &egui::Ui, x: f32, y: f32, room: f32, words: &str, style: &Type, color: Color32) -> Rect {
        top::words(ui.painter(), self.low().at(x, y), Align2::CENTER_TOP, self.stage.len(room), words, style, color)
    }

    /// The Walrus on his line, with `says` in a bubble if he has something.
    pub fn walrus(&self, ui: &egui::Ui, face: Walrus, says: &str) {
        let s = &self.stage;
        let ledge = Ledge::across(s);
        top::ledge(ui, s, &ledge, face, None, self.moves);
        if says.is_empty() {
            return;
        }
        // Over the seats' names, and short of the purse at the right.
        let (at, room) = s.pick((s.mid(102.0, 72.0), 176.0), (s.mid(52.0, 54.0), 230.0));
        let style = Type::body(s, s.pick(16.0, 12.0));
        let pad = vec2(0.6, 0.35) * style.font.size;
        let painter = ui.painter();
        // Laid out once unseen, to know the box.
        let hidden = painter.with_clip_rect(Rect::NOTHING);
        let size = top::paragraph(&hidden, at, Align2::LEFT_TOP, s.len(room) - 2.0 * pad.x, s.pick(4, 3), says, &style, kit::pal::text()).size();
        let mut bubble = Align2::LEFT_TOP.anchor_size(at, size + 2.0 * pad);
        if let Some(purse) = top::purse_place(ui).filter(|p| !s.small && p.intersects(bubble)) {
            let left = (purse.left() - s.len(10.0) - bubble.width()).max(s.mid(56.0, 0.0).x);
            bubble = bubble.translate(vec2(left.min(bubble.left()) - bubble.left(), 0.0));
        }
        painter.rect_filled(bubble, kit::radius::BUTTON, kit::look().ground);
        let edge = Stroke::new(1.0, kit::look().line);
        painter.rect_stroke(bubble, kit::radius::BUTTON, edge, egui::StrokeKind::Inside);
        // Its corner points at him: a friend stands close by.
        let (x, y, d) = (bubble.left() + 0.5, bubble.bottom() - s.len(18.0).max(12.0), s.len(6.0).max(4.0));
        painter.line_segment([pos2(x, y - d), pos2(x, y + d)], Stroke::new(2.0, kit::look().ground));
        painter.line(vec![pos2(x, y - d), pos2(x - d * 1.6, y + d), pos2(x, y + d)], edge);
        top::paragraph(painter, bubble.min + pad, Align2::LEFT_TOP, size.x + 1.0, s.pick(4, 3), says, &style, kit::pal::text());
        top::named(ui, bubble, says);
    }

    fn card_at(&self, painter: &Painter, rect: Rect, card: Option<Card>, shade: Shade) {
        top::card(painter, rect, card.map(|c| (c.face(), c.suit())), shade, self.aurora);
    }

    /// How far the newest card has slid in, 0 to 1.
    fn slid(&self) -> f32 {
        if !self.moves {
            return 1.0;
        }
        1.0 - (1.0 - (((self.time - self.cloth.at) as f32) / SLIDE).clamp(0.0, 1.0)).powi(3)
    }

    /// A card on its way from the shoe, if it is the newest.
    fn arriving(&self, to: Rect, place: Place) -> Rect {
        if self.cloth.newest != Some(place) {
            return to;
        }
        let shoe = self.stage.mid(0.0, self.stage.pick(210.0, 118.0));
        Rect::from_min_size(shoe.lerp(to.min, self.slid()), to.size())
    }

    /// His cards under the line, and what they come to. A back stands for the
    /// card the site hasn't shown.
    pub fn walrus_cards(&self, ui: &egui::Ui, answer: &Answer) {
        let s = &self.stage;
        let n = self.cloth.walrus;
        if n == 0 || self.bare {
            return;
        }
        for i in 0..n {
            let to = board::walrus_card(s, n, i, true);
            let known = answer.walrus.get(i).filter(|_| i != 1 || self.cloth.open);
            self.card_at(ui.painter(), self.arriving(to, (None, i)), known.copied(), Shade::Plain);
        }
        let seen: Vec<Card> = answer.walrus.iter().copied().take(if self.cloth.open { n } else { n.min(1) }).collect();
        if !seen.is_empty() {
            let says = if answer.over && self.cloth.open { "Walrus has" } else { "Walrus shows" };
            board::walrus_total(ui, s, says, &cards::total_words(&seen), true);
        }
    }

    /// A buddy standing at `(x, y)` units, `high` units, doing what it does.
    #[allow(clippy::too_many_arguments)]
    pub fn buddy(&self, ui: &egui::Ui, d: &Dressed, seat: usize, chair: &Chair, x: f32, y: f32, high: f32, won: bool, edge: f32) {
        let s = &self.stage;
        let foot = s.at(x, y);
        let size = s.len(high) * (0.5 + 0.5 * d.relative_size().min(1.0));
        let time = self.time;
        let reaction = chair.reaction.filter(|_| time - self.reactions[seat].1 < REACT_SHOW_MS as f64 / 1000.0);
        let since = (time - self.reactions[seat].1) as f32;
        let mut stands = buddy::standing(d, foot, size);
        let dim = chair.show || chair.gone;
        let mut pose = kit::sprite::Pose { alpha: if dim { 0.45 } else { 1.0 }, ..Default::default() };
        if self.moves && (reaction.is_some() || won) {
            match reaction.map(|r| r.what) {
                Some(Emote::Gasp) => pose.scale = vec2(0.94, 1.1),
                Some(Emote::Facepalm) => pose.scale = vec2(1.05, 0.9),
                Some(Emote::Laugh) => stands.x += (since * 30.0).sin() * 2.0,
                _ if time - self.cloth.at < 3.0 || reaction.is_some() => stands.y -= size * 0.2 * (time as f32 * 7.0).sin().abs(),
                _ => {}
            }
            ui.ctx().request_repaint_after(Duration::from_millis(33));
        }
        let painter = ui.painter();
        art::paint_buddy(painter, d, stands, size, pose);
        let Some(what) = reaction.map(|r| r.what) else { return };
        if what == Emote::Facepalm {
            let (eyes, reach) = art::eyes(d);
            let at = pos2(stands.x + (eyes.x - 0.5) * size, stands.y - (1.0 - eyes.y) * size);
            igloo_art::paint_paws(painter, at, reach * size * 1.15, art::glow_color(d.buddy.glow));
        }
        let words = match what {
            Emote::Cheer => "Hooray!",
            Emote::Gasp => "Oh!",
            Emote::Laugh => "Ha ha",
            Emote::Facepalm => "Oh no",
        };
        let galley = painter.layout_no_wrap(words.to_owned(), text(s.font(15.0)), kit::pal::warm_white());
        let pad = vec2(5.0, 2.0);
        let size_of = galley.size() + 2.0 * pad;
        let at = pos2((foot.x + size * 0.3).min(s.at(edge, 0.0).x - size_of.x), foot.y - size * 0.98);
        let bubble = Rect::from_min_size(at, size_of);
        painter.rect_filled(bubble, kit::radius::BUTTON, kit::look().ground);
        painter.rect_stroke(bubble, kit::radius::BUTTON, Stroke::new(1.0, kit::look().line), egui::StrokeKind::Inside);
        painter.galley(bubble.min + pad, galley, kit::pal::warm_white());
    }

    /// One of the others: buddy on the line, name and bet under it, then
    /// cards. An empty seat is left empty.
    pub fn seat(&self, ui: &egui::Ui, column: Column, chair: &Chair, face: Option<&Face>, answer: &Answer, on_it: &OnIt) {
        let s = &self.stage;
        let Column { seat: i, x, w } = column;
        let middle = x + w / 2.0;
        let Some(face) = face else { return };
        let painter = ui.painter();
        let dim = chair.show || chair.gone;
        let fade = |c: Color32| if dim { c.gamma_multiply(0.55) } else { c };
        let lies = !self.bare && self.cloth.lies(answer, i);
        let dealt = matches!(answer.phase, Phase::Asking | Phase::Picking);
        let gain = chair.gain.filter(|_| !self.bare && answer.over && lies && !self.cloth.busy(answer));

        if let Some(d) = &face.buddy {
            self.buddy(ui, d, i, chair, middle, s.pick(208.0, 142.0), s.pick(68.0, 46.0), gain.is_some_and(|g| g > 0), x + w);
        }

        // The name, with today's rank before it where all of it still fits.
        let name_y = s.pick(216.0, 146.0);
        let font = text_strong(s.font(s.pick(17.0, 13.0)));
        let white = fade(kit::pal::warm_white());
        let room_at = s.len(w - 4.0);
        let name = painter.layout_no_wrap(face.pal.clone(), font.clone(), white);
        let tag_high = s.len(s.pick(18.0, 13.0)).max(11.0);
        let rank = face.standing.as_ref().map_or(0.0, |st| levels::rank_tag_width(painter, tag_high, st) + 3.0);
        // A long rank tag gives way to the name.
        let rank = if rank + name.size().x > room_at { 0.0 } else { rank };
        let mark = face.standing.as_ref().zip(face.buddy.as_ref().filter(|_| face.named)).map(|(st, d)| levels::rank_mark(painter, d.buddy.species, st, font.clone(), white));
        let mark = mark.filter(|m| rank + m.width() + name.size().x <= room_at);
        let before = mark.as_ref().map_or(0.0, levels::RankMark::width);
        let left_of = room_at - rank - before;
        let wide = rank + before + left_of.min(name.size().x);
        let start = s.at(middle, name_y) + vec2(-wide / 2.0, name.size().y / 2.0);
        if let Some(standing) = face.standing.as_ref().filter(|_| rank > 0.0) {
            levels::rank_tag(painter, start, tag_high, standing);
        }
        let bar = mark.and_then(|m| m.paint(painter, start + vec2(rank, 0.0)));
        levels::classified_hover(ui, bar);
        kit::paint::text_elided(painter, start + vec2(rank + before, 0.0), &face.pal, font, white, left_of);
        // Whose it is: told to who asks.
        let whole = Rect::from_min_size(s.at(x, name_y), vec2(s.len(w), name.size().y));
        ui.interact(whole, ui.scope_id().with(("whose", i)), Sense::hover()).on_hover_text(&face.owner);

        let small = Type::body(s, s.pick(15.0, 11.5));
        let said = |y: f32, words: &str, color: Color32| {
            let r = self.write(ui, middle, y, w - 4.0, words, &small, fade(color));
            top::named(ui, r, &format!("{}: {words}", face.pal));
        };
        let parts = on_it(chair, gain);
        if let Some((words, color)) = parts.first() {
            said(s.pick(240.0, 163.0), words, *color);
        }
        if self.bare {
            return;
        }

        // The cards, each hand with its own total.
        let counts: Vec<usize> = self.cloth.hands[i].iter().map(Vec::len).collect();
        let plan = seat_plan(s, column, &counts);
        let split = counts.len() > 1;
        for (n, ((laid, (places, at)), hand)) in self.cloth.hands[i].iter().zip(&plan.hands).zip(&chair.hands).enumerate() {
            let active = dealt && lies && chair.active() == Some(n);
            let faded = dim || split && !active && !answer.over;
            for (nth, (card, place)) in laid.iter().zip(places).enumerate() {
                let to = s.area(place.left(), place.top(), place.width(), place.height());
                self.card_at(painter, self.arriving(to, (Some((i, n)), nth)), Some(*card), if faded { Shade::Dim } else { Shade::Plain });
            }
            if laid.is_empty() {
                continue;
            }
            let over = lies && rules::total(laid).0 > 21 && hand.done;
            let total = cards::total_words(laid);
            let color = if over { kit::pal::amber() } else if split && active { kit::accent() } else { kit::pal::text() };
            let room = s.len(if split { s.pick(30.0, 18.0) } else { w - 4.0 });
            let r = top::words(painter, s.at(at.x, at.y), Align2::CENTER_CENTER, room, &total, &Type::number(s, s.pick(20.0, 14.0)), fade(color));
            top::named(ui, r, &format!("{} has {total}", face.pal));
        }

        // Ready or still picking: never what was picked.
        let tag = match () {
            _ if chair.gone => None,
            _ if chair.away => Some(("Away", kit::pal::muted())),
            _ if dealt && chair.ready => Some(("Ready", kit::pal::mint())),
            _ if dealt && lies && (chair.asks || answer.phase == Phase::Picking && chair.active().is_some()) => Some(("Picking...", kit::accent())),
            _ => None,
        };
        let mut y = plan.under;
        for (words, color) in tag.into_iter().chain(parts.iter().skip(1).map(|(w, c)| (w.as_str(), *c))) {
            said(y, words, color);
            y += s.pick(21.0, 14.0);
        }
    }

    /// Everyone but you, along the top.
    pub fn seats(&self, ui: &egui::Ui, answer: &Answer, faces: &[Option<Face>], on_it: &OnIt) {
        for column in columns(&self.stage, answer.me, answer.seats.len()) {
            let i = column.seat;
            self.seat(ui, column, &answer.seats[i], faces[i].as_ref(), answer, on_it);
        }
    }

    /// Your buddy at the left, where it always stands.
    pub fn my_buddy(&self, ui: &egui::Ui, answer: &Answer, face: Option<&Face>, won: bool) {
        let s = &self.stage;
        let Some((seat, chair)) = answer.me.zip(answer.mine()) else { return };
        let Some(d) = face.and_then(|f| f.buddy.as_ref()) else { return };
        // Three or four hands on a small table take its place.
        if s.small && !self.bare && self.cloth.hands[seat].len() > 2 {
            return;
        }
        let (dx, y, high) = if self.bare { board::buddy_bet_place(s, true) } else { board::buddy_place(s) };
        let y = y + s.pick(24.0, 0.0);
        self.buddy(ui, d, seat, chair, s.cx() + dx, y, high, won, s.cx() - s.pick(180.0, 80.0));
    }

    /// Your hand, or your hands, big in the middle. `bets`: what is on each
    /// hand, written under it after a split.
    pub fn my_hands(&self, ui: &egui::Ui, answer: &Answer, bets: &dyn Fn(&Hand) -> Option<String>) {
        let s = &self.low();
        let Some((seat, chair)) = answer.me.zip(answer.mine()) else { return };
        let laid = &self.cloth.hands[seat];
        if self.bare || laid.iter().all(Vec::is_empty) {
            return;
        }
        let painter = ui.painter();
        let lies = self.cloth.lies(answer, seat);
        let ended = answer.over && !self.cloth.busy(answer);
        // By the hand: what a side bet won says nothing of these cards.
        let gain = chair.gain.filter(|_| ended).map(|g| g - chair.sides.iter().map(|s| s.gain()).sum::<i64>());
        if laid.len() == 1 {
            let cards = &laid[0];
            let (won, lost) = (gain.is_some_and(|g| g > 0), gain.is_some_and(|g| g < 0));
            for (i, card) in cards.iter().enumerate() {
                let to = board::my_card(s, cards.len(), i);
                let shade = if won { Shade::Lit } else if lost { Shade::Dim } else { Shade::Plain };
                self.card_at(painter, self.arriving(to, (Some((seat, 0)), i)), Some(*card), shade);
            }
            let color = if won { kit::pal::mint() } else if lost { kit::pal::muted() } else if rules::total(cards).0 > 21 { kit::pal::amber() } else { kit::pal::warm_white() };
            board::my_total(ui, s, &cards::total_words(cards), kit::pal::cyan(), color);
            return;
        }
        // Split: each hand in its own column.
        let board::Split { left, wide, gap, card_w, label_y, cards_y, total_y } = board::split_places(s, laid.len());
        for (k, (cards, hand)) in laid.iter().zip(&chair.hands).enumerate() {
            let middle = s.cx() + left + (wide + gap) * k as f32 + wide / 2.0;
            let dealt = matches!(answer.phase, Phase::Asking | Phase::Picking);
            let active = dealt && lies && chair.active() == Some(k);
            if cards.is_empty() {
                continue;
            }
            let step = if cards.len() > 1 { (card_w + 4.0).min((wide - card_w) / (cards.len() - 1) as f32) } else { 0.0 };
            let start = middle - (card_w + step * (cards.len() - 1) as f32) / 2.0;
            for (i, card) in cards.iter().enumerate() {
                let to = s.area(start + step * i as f32, cards_y, card_w, card_w * top::CARD_TALL);
                let shade = if !active && !ended { Shade::Dim } else { Shade::Plain };
                self.card_at(painter, self.arriving(to, (Some((seat, k)), i)), Some(*card), shade);
            }
            let total = cards::total_words(cards);
            let what = match () {
                _ if active => "This hand",
                _ if rules::total(cards).0 > 21 => "Over 21",
                _ if hand.done => "Played",
                _ => "Next",
            };
            self.write_low(ui, middle, label_y, wide, what, &Type::label(s, s.pick(14.0, 11.0)), if active { kit::pal::cyan() } else { kit::pal::muted() });
            let color = if active { kit::pal::warm_white() } else { kit::pal::text() };
            let number = self.write_low(ui, middle, total_y, wide, &total, &Type::number(s, s.pick(34.0, 22.0)), color);
            if active {
                painter.hline(number.x_range().expand(s.len(14.0)), number.bottom(), Stroke::new(2.0, kit::pal::cyan()));
            }
            top::named(ui, number, &format!("{what}: {total}"));
            if let Some(bet) = bets(hand) {
                let r = self.write_low(ui, middle, total_y + s.pick(48.0, 32.0), wide, &bet, &Type::body(s, s.pick(15.0, 12.0)), kit::pal::muted());
                top::named(ui, r, &bet);
            }
        }
    }

    /// The moves (insurance or even money first), the same at both tables.
    /// `open`: they can be pressed now. `can`: the rules would take this; a
    /// move they wouldn't isn't drawn.
    pub fn move_row(&self, ui: &mut egui::Ui, round: &Round, asking: bool, words: &MoveWords, open: bool, can: impl Fn(Play) -> bool) -> Option<Play> {
        let s = self.low();
        let mut play = None;
        let mut press = |ui: &mut egui::Ui, rect: Rect, action: Action, what: Play| {
            if !can(what) {
                return;
            }
            let pressed = ui.add_enabled_ui(open, |ui| top::action_button(ui, &s, rect, &action, self.moves)).inner;
            if pressed {
                play = Some(what);
            }
        };
        let [d, h, st, sp, su] = board::move_places(&s);
        if asking {
            let even = round.even_money();
            board::question(ui, &s, if even { "Even money?" } else { "Insurance?" }, if even { &words.even } else { &words.insure });
            press(ui, h, Action::new("No thanks", "play on without it", kit::pal::cyan()).main(), Play::Decline);
            if even {
                press(ui, st, Action::new("Even money", "take it now", kit::pal::amber()).main(), Play::EvenMoney);
            } else {
                press(ui, st, Action::new(&words.insure_name, &words.cost, kit::pal::amber()).main().shows("Insurance"), Play::Insure);
            }
            return play;
        }
        press(ui, d, Action::new("Double", &words.double, kit::pal::amber()).colored(), Play::Double);
        press(ui, h, Action::new("Hit", "take a card", kit::pal::mint()).main(), Play::Hit);
        press(ui, st, Action::new("Stand", &words.stand, kit::pal::coral()).main(), Play::Stand);
        press(ui, sp, Action::new("Split", &words.split, kit::pal::violet()).loud(), Play::Split);
        press(ui, su, Action::new("Surrender", &words.surrender, kit::pal::cyan()).colored(), Play::Surrender);
        play
    }
}

/// What the move buttons say they do or cost.
pub(super) struct MoveWords {
    pub stand: String,
    pub double: String,
    pub split: String,
    pub surrender: String,
    pub insure_name: String,
    /// Under the insurance button.
    pub cost: String,
    /// The sentence under each question.
    pub insure: String,
    pub even: String,
}
