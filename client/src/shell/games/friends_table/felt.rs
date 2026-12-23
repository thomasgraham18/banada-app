//! What both Igloo 21 tables for several (the friends' and the pot's) are
//! drawn with: where everyone sits, their seats, the Walrus with his cards,
//! your own hand, and the row of moves. Places are drawing units on a
//! `Stage`; nothing here knows of shells or the site.

use banada_core::blackjack::Hand;

use super::*;
use crate::shell::games::tabletop::{self as top, Action, Ledge, Shade, Stage, Type};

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

pub(super) fn columns(stage: &Stage, me: Option<usize>, n: usize) -> Vec<Column> {
    let (left, right) = sides(me, n);
    let (x0, span, cx) = (stage.cx() - stage.span() / 2.0, stage.span(), stage.cx());
    // Room for the Walrus and his cards: the seats get all the rest.
    let gap = stage.pick(166.0, if me.is_some() { 72.0 } else { 58.0 });
    let w = (span / 2.0 - gap) / if me.is_some() { 2.0 } else { 3.0 };
    let at = |seats: Vec<usize>, from: f32| seats.into_iter().enumerate().map(move |(i, seat)| Column { seat, x: from + w * i as f32, w });
    // Seated, the few of a small game sit nearest him; looking on, the two
    // groups keep to the ends.
    let left_from = if me.is_some() { cx - gap - w * left.len() as f32 } else { x0 };
    let right_from = if me.is_some() { cx + gap } else { x0 + span - w * right.len() as f32 };
    at(left, left_from).chain(at(right, right_from)).collect()
}

/// Where a seat's cards, totals and stake go, in units.
pub(super) struct SeatPlan {
    /// Each hand's cards, and where its total is written.
    pub hands: Vec<(Vec<Rect>, Pos2)>,
    /// Where the first line under the cards starts.
    pub under: f32,
}

/// The part of a card that must show when the next lies over it, for "10".
const SHOWS: f32 = 0.64;

fn units(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}

/// `counts`: the cards of each hand; `stacked`: nobody sits below, so the
/// column is tall and narrow.
pub(super) fn seat_plan(stage: &Stage, column: Column, stacked: bool, counts: &[usize]) -> SeatPlan {
    let top = if stacked { stage.pick(340.0, 200.0) } else { stage.pick(266.0, 150.0) };
    let tall = top::CARD_TALL;
    let pad = stage.pick(18.0, 4.0);
    if counts.is_empty() {
        return SeatPlan { hands: Vec::new(), under: top };
    }
    let most = counts.iter().copied().max().unwrap_or(0).max(1);
    let fit = |room: f32, largest: f32, step: f32| {
        let cw = largest.min(room / (1.0 + SHOWS * (most - 1) as f32));
        let step = if most > 1 { step.min((room - cw) / (most - 1) as f32) } else { 0.0 };
        (cw, step)
    };
    if counts.len() <= 1 {
        let n = counts[0];
        let total = if stacked { 0.0 } else { stage.pick(64.0, 36.0) };
        let (cw, step) = fit((column.w - pad - total - 6.0).max(10.0), stage.pick(56.0, 34.0), stage.pick(62.0, 37.0));
        let wide = cw + step * n.saturating_sub(1) as f32;
        let x = if stacked { column.x + (column.w - wide) / 2.0 } else { column.x + pad };
        let cards = (0..n).map(|i| units(x + step * i as f32, top, cw, cw * tall)).collect();
        let bottom = top + stage.pick(56.0, 34.0) * tall;
        let (at, under) = if stacked {
            (pos2(column.x + column.w / 2.0, bottom + stage.pick(18.0, 11.0)), bottom + stage.pick(36.0, 22.0))
        } else {
            (pos2(x + wide + stage.pick(8.0, 3.0) + total / 2.0, top), bottom + stage.pick(10.0, 5.0))
        };
        return SeatPlan { hands: vec![(cards, at)], under };
    }
    // Split: a row for each hand, or a grid of three or four where the column
    // is wide.
    let few = counts.len() <= 2;
    let across = if !few && column.w >= stage.pick(220.0, 180.0) { 2 } else { 1 };
    let cell = (column.w - pad) / across as f32;
    let total = stage.pick(40.0, 24.0);
    let (cw, step) = fit((cell - total - 8.0).max(10.0), if few { stage.pick(44.0, 30.0) } else { stage.pick(36.0, 24.0) }, stage.pick(34.0, 21.0));
    let pitch = cw * tall + stage.pick(8.0, 4.0);
    let hands: Vec<(Vec<Rect>, Pos2)> = counts
        .iter()
        .enumerate()
        .map(|(h, &n)| {
            let x = column.x + pad + cell * (h % across) as f32;
            let y = top + pitch * (h / across) as f32;
            let cards: Vec<Rect> = (0..n).map(|i| units(x + step * i as f32, y, cw, cw * tall)).collect();
            let right = x + cw + step * n.saturating_sub(1) as f32;
            (cards, pos2(right + 3.0 + total / 2.0, y + cw * tall / 2.0))
        })
        .collect();
    let rows = counts.len().div_ceil(across);
    SeatPlan { hands, under: top + pitch * rows as f32 + stage.pick(4.0, 1.0) }
}

/// A thing written under a seat's cards: words, their colour, and whether a
/// shell stands before them.
pub(super) type Part = (String, Color32, bool);
/// What stands under a seat's cards, told what the round brought it once
/// its cards lie there.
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
}

pub(super) fn gain_color(gain: i64) -> Color32 {
    if gain > 0 { kit::pal::mint() } else if gain < 0 { kit::pal::coral() } else { kit::pal::text_body() }
}

impl Felt<'_> {
    /// Words centred at `x` units, their top at `y`.
    #[allow(clippy::too_many_arguments)]
    pub fn write(&self, ui: &egui::Ui, x: f32, y: f32, room: f32, words: &str, style: &Type, color: Color32) -> Rect {
        top::words(ui.painter(), self.stage.at(x, y), Align2::CENTER_TOP, self.stage.len(room), words, style, color)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn label(&self, ui: &egui::Ui, x: f32, y: f32, room: f32, words: &str, units: f32, color: Color32) -> Rect {
        self.write(ui, x, y, room, words, &Type::label(&self.stage, units), color)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn number(&self, ui: &egui::Ui, x: f32, y: f32, room: f32, words: &str, units: f32, color: Color32) -> Rect {
        self.write(ui, x, y, room, words, &Type::number(&self.stage, units).glowing(), color)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn line(&self, ui: &egui::Ui, x: f32, y: f32, room: f32, rows: usize, words: &str, units: f32, color: Color32) -> Rect {
        let s = &self.stage;
        let rect = top::paragraph(ui.painter(), s.at(x, y), Align2::CENTER_TOP, s.len(room), rows, words, &Type::body(s, units), color);
        top::named(ui, rect, words);
        rect
    }

    /// The Walrus on his line. What he says goes where there is room for it.
    pub fn walrus(&self, ui: &egui::Ui, face: Walrus, says: &str, answer: &Answer) {
        let me = answer.me;
        let split_left = sides(me, answer.seats.len()).0.iter().any(|&i| self.cloth.hands[i].len() > 1);
        let s = &self.stage;
        let mut ledge = Ledge::across(s);
        ledge.foot.x = s.cx();
        top::ledge(ui, s, &ledge, face, None, self.moves);
        if says.is_empty() {
            return;
        }
        let cards = self.cloth.walrus > 0;
        // In a small table with cards on it there is only the one place, under
        // your left neighbours, and none once the round is over.
        if s.small && cards && (me.is_none() || answer.over || split_left) {
            return;
        }
        let (at, align, room, rows) = match (s.small, me) {
            // Over the seats' names, and short of the purse at the right.
            (false, _) => (s.mid(105.0, 72.0), Align2::LEFT_TOP, s.len(235.0), 2),
            (true, None) => (s.mid(0.0, 292.0), Align2::CENTER_TOP, s.len(440.0), 2),
            // Left of the ring, over what you have left.
            (true, Some(_)) if !cards => (s.at(16.0, 166.0), Align2::LEFT_TOP, s.len(214.0), 4),
            (true, Some(_)) => (s.at(16.0, 221.0), Align2::LEFT_TOP, s.len(264.0), 2),
        };
        let style = Type::body(s, s.pick(17.0, 12.5));
        let pad = vec2(0.6, 0.35) * style.font.size;
        let painter = ui.painter();
        // Laid out once unseen, to know the box.
        let hidden = painter.with_clip_rect(Rect::NOTHING);
        let size = top::paragraph(&hidden, at, align, room - 2.0 * pad.x, rows, says, &style, kit::pal::text()).size();
        let mut bubble = align.anchor_size(at, size + 2.0 * pad);
        // Beside the purse, even when that has a line about tonight.
        if let Some(purse) = top::purse_place(ui).filter(|p| !s.small && p.intersects(bubble)) {
            let left = (purse.left() - s.len(10.0) - bubble.width()).max(s.mid(56.0, 0.0).x);
            bubble = bubble.translate(vec2(left.min(bubble.left()) - bubble.left(), 0.0));
        }
        painter.rect_filled(bubble, kit::radius::BUTTON, kit::look().ground);
        painter.rect_stroke(bubble, kit::radius::BUTTON, Stroke::new(1.2, kit::pal::violet()), egui::StrokeKind::Inside);
        top::paragraph(painter, bubble.min + pad, Align2::LEFT_TOP, size.x + 1.0, rows, says, &style, kit::pal::text());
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
        let shoe = self.stage.at(self.stage.cx() + self.stage.span() / 2.0 - 60.0, self.stage.pick(258.0, 148.0));
        Rect::from_min_size(shoe.lerp(to.min, self.slid()), to.size())
    }

    /// His cards under the line, and what they come to. A back stands for the
    /// card the site hasn't shown.
    pub fn walrus_cards(&self, ui: &egui::Ui, answer: &Answer) {
        let s = &self.stage;
        let n = self.cloth.walrus;
        if n == 0 {
            return;
        }
        let (largest, top_y, widest): (f32, f32, f32) = s.pick((72.0, 266.0, 150.0), (48.0, 150.0, 130.0));
        // With more cards they shrink, so that each still shows its rank and
        // the total stays clear of the seats.
        let cw = largest.min(widest / (1.0 + SHOWS * (n - 1) as f32));
        let step = if n > 1 { (cw + 6.0).min((widest - cw) / (n - 1) as f32) } else { 0.0 };
        let wide = cw + step * (n - 1) as f32;
        let from = s.cx() - wide / 2.0;
        for i in 0..n {
            let to = s.area(from + step * i as f32, top_y, cw, cw * top::CARD_TALL);
            let known = answer.walrus.get(i).filter(|_| i != 1 || self.cloth.open);
            self.card_at(ui.painter(), self.arriving(to, (None, i)), known.copied(), Shade::Plain);
        }
        let seen: Vec<Card> = answer.walrus.iter().copied().take(if self.cloth.open { n } else { n.min(1) }).collect();
        if seen.is_empty() {
            return;
        }
        let total = cards::total_words(&seen);
        let violet = kit::pal::violet();
        let says = if answer.over && self.cloth.open { "Walrus has" } else { "Walrus shows" };
        let painter = ui.painter();
        if s.small {
            let all = format!("{says} {total}");
            let r = self.write(ui, s.cx(), 221.0, 200.0, &all, &Type::strong(s, 14.0), violet);
            top::named(ui, r, &all);
        } else {
            let right = s.at(from - 16.0, 292.0);
            // Narrow: the seat's total is close by.
            let room = s.len(76.0);
            top::words(painter, right, Align2::RIGHT_TOP, room, "Walrus", &Type::label(s, 15.0), violet);
            let r = top::words(painter, right + vec2(0.0, s.len(24.0)), Align2::RIGHT_TOP, room, &total, &Type::number(s, 54.0).glowing(), kit::pal::warm_white());
            top::named(ui, r, &format!("{says} {total}"));
        }
    }

    /// A buddy standing at `(x, y)` units, `high` units, doing what it does.
    #[allow(clippy::too_many_arguments)]
    pub fn buddy(&self, ui: &egui::Ui, d: &Dressed, seat: usize, chair: &Chair, x: f32, y: f32, high: f32, won: bool, edge: f32) {
        let s = &self.stage;
        let foot = s.at(x, y);
        let size = s.len(high) * (0.6 + 0.4 * d.relative_size().min(1.0));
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
        painter.rect_stroke(bubble, kit::radius::BUTTON, Stroke::new(1.2, kit::accent()), egui::StrokeKind::Inside);
        painter.galley(bubble.min + pad, galley, kit::pal::warm_white());
    }

    /// One of the others: buddy, name, whose, ready or not, cards, stake.
    #[allow(clippy::too_many_arguments)]
    pub fn seat(&self, ui: &egui::Ui, column: Column, stacked: bool, chair: &Chair, face: Option<&Face>, answer: &Answer, on_it: &OnIt) {
        let s = &self.stage;
        let Column { seat: i, x, w } = column;
        let middle = x + w / 2.0;
        let line_y = s.pick(250.0, 142.0);
        let painter = ui.painter();
        let Some(face) = face else {
            let top_y = if stacked { s.pick(262.0, 150.0) } else { s.pick(266.0, 150.0) };
            let place = s.area(x + s.pick(12.0, 4.0), top_y, w - s.pick(24.0, 8.0), s.pick(110.0, 66.0));
            let points = [place.left_top(), place.right_top(), place.right_bottom(), place.left_bottom(), place.left_top()];
            painter.extend(egui::Shape::dashed_line(&points, Stroke::new(1.2, kit::look().line), 8.0, 6.0));
            let r = top::words(painter, place.center(), Align2::CENTER_CENTER, place.width() - 6.0, "Free seat", &Type::label(s, 14.0), kit::pal::muted());
            top::named(ui, r, "Free seat");
            return;
        };
        let dim = chair.show || chair.gone;
        let fade = |c: Color32| if dim { c.gamma_multiply(0.55) } else { c };
        let lies = self.cloth.lies(answer, i);
        let dealt = matches!(answer.phase, Phase::Asking | Phase::Picking);
        let gain = chair.gain.filter(|_| answer.over && lies && !self.cloth.busy(answer));

        // Ready or still picking: never what was picked.
        let tag = match () {
            _ if chair.gone => None,
            _ if chair.away => Some(("Away", kit::pal::muted())),
            _ if dealt && chair.ready => Some(("Ready", kit::pal::mint())),
            _ if dealt && lies && (chair.asks || answer.phase == Phase::Picking && chair.active().is_some()) => Some((s.pick("Picking...", "Picking"), kit::accent())),
            _ => None,
        };
        // Seated on a big table the name and whose go over the whole column,
        // with the buddy under them; "ready" stands beside the buddy.
        let (tx, room, name_y, owner_y, tag_at, tag_room) = match (stacked, s.small) {
            (true, _) => (middle, w - 8.0, s.pick(262.0, 150.0), s.pick(288.0, 166.0), (middle, s.pick(312.0, 182.0)), w - 8.0),
            (false, false) => (x + 18.0, w - 22.0, 136.0, 162.0, (x + 96.0, 212.0), w - 98.0),
            (false, true) => (x + 55.0, w - 57.0, 62.0, 80.0, (x + 55.0, 102.0), w - 57.0),
        };
        // Shorter where the column is narrow.
        let show = "plays for show";
        let fits = painter.layout_no_wrap(show.to_owned(), Type::body(s, s.pick(15.0, 12.0)).font, kit::pal::muted()).size().x <= s.len(room);
        let owner = if chair.show { if fits { show } else { "for show" }.to_owned() } else { face.owner.clone() };
        let align = if stacked { Align2::CENTER_TOP } else { Align2::LEFT_TOP };

        // The name, with today's rank before it where all of it still fits.
        let font = text_strong(s.font(s.pick(21.0, 14.5)));
        let white = fade(kit::pal::warm_white());
        let room_at = s.len(room);
        let name = painter.layout_no_wrap(face.pal.clone(), font.clone(), white);
        let tag_high = s.len(s.pick(20.0, 14.0)).max(11.0);
        let rank = face.standing.as_ref().map_or(0.0, |st| levels::rank_tag_width(painter, tag_high, st) + 3.0);
        // A long rank tag gives way to the name.
        let rank = if rank + name.size().x > room_at { 0.0 } else { rank };
        let mark = face.standing.as_ref().zip(face.buddy.as_ref().filter(|_| face.named)).map(|(st, d)| levels::rank_mark(painter, d.buddy.species, st, font.clone(), white));
        let mark = mark.filter(|m| rank + m.width() + name.size().x <= room_at);
        let before = mark.as_ref().map_or(0.0, levels::RankMark::width);
        let left_of = room_at - rank - before;
        let wide = rank + before + left_of.min(name.size().x);
        let start = s.at(tx, name_y) + vec2(if stacked { -wide / 2.0 } else { 0.0 }, name.size().y / 2.0);
        if let Some(standing) = face.standing.as_ref().filter(|_| rank > 0.0) {
            levels::rank_tag(painter, start, tag_high, standing);
        }
        let bar = mark.and_then(|m| m.paint(painter, start + vec2(rank, 0.0)));
        levels::classified_hover(ui, bar);
        kit::paint::text_elided(painter, start + vec2(rank + before, 0.0), &face.pal, font, white, left_of);
        let small = Type::body(s, s.pick(15.0, 12.0));
        top::words(painter, s.at(tx, owner_y), align, room_at, &owner, &small, fade(kit::pal::muted()));
        if let Some((words, color)) = tag {
            let style = Type::label(s, 15.0);
            let wide = painter.layout_job(kit::spaced_job(&words.to_uppercase(), style.font.clone(), color, style.spacing)).size().x;
            let words = if wide > s.len(tag_room) { words.trim_end_matches('.') } else { words };
            let r = top::words(painter, s.at(tag_at.0, tag_at.1), align, s.len(tag_room), words, &style, fade(color));
            top::named(ui, r, &format!("{}: {words}", face.pal));
        }

        if let Some(d) = &face.buddy {
            let (bx, high): (f32, f32) = if stacked { (middle, s.pick(92.0f32, 56.0).min(w * 0.8)) } else { (x + s.pick(52.0, 27.0), s.pick(68.0, 54.0)) };
            self.buddy(ui, d, i, chair, bx, line_y, high, gain.is_some_and(|g| g > 0), x + w);
        }

        // The cards, each hand with its own total.
        let counts: Vec<usize> = self.cloth.hands[i].iter().map(Vec::len).collect();
        let plan = seat_plan(s, column, stacked, &counts);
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
            let color = if over { fade(kit::pal::coral()) } else if split && active { kit::accent() } else { fade(kit::pal::warm_white()) };
            let said = format!("has {total}");
            let r = if split {
                top::words(painter, s.at(at.x, at.y), Align2::CENTER_CENTER, s.len(s.pick(40.0, 24.0)), &total, &Type::number(s, s.pick(24.0, 16.0)), color)
            } else if stacked {
                top::words(painter, s.at(at.x, at.y), Align2::CENTER_CENTER, s.len(w - 4.0), &said, &Type::strong(s, s.pick(20.0, 14.0)), color)
            } else {
                let room = s.len(s.pick(64.0, 36.0));
                let label = top::words(painter, s.at(at.x, at.y), Align2::CENTER_TOP, room, "has", &Type::label(s, 14.0), fade(kit::pal::muted()));
                top::words(painter, pos2(label.center().x, label.bottom() + s.len(2.0)), Align2::CENTER_TOP, room, &total, &Type::number(s, s.pick(42.0, 28.0)), color).union(label)
            };
            top::named(ui, r, &format!("{} {said}", face.pal));
        }

        // What is on it, under the cards.
        let mut y = plan.under;
        for (words, color, shell) in on_it(chair, gain) {
            let style = Type::body(s, s.pick(17.0, 12.5));
            let at = if stacked { s.at(middle, y) } else { s.at(x + s.pick(18.0, 4.0), y) };
            let room = s.len(w - s.pick(20.0, 6.0));
            let r = if shell {
                top::marked(painter, at, align, room, top::Mark::Shell, &words, &style, fade(color))
            } else {
                top::words(painter, at, align, room, &words, &style, fade(color))
            };
            top::named(ui, r, &format!("{}: {words}", face.pal));
            y += s.pick(24.0, 15.0);
        }
    }

    /// Everyone but you, along the top.
    pub fn seats(&self, ui: &egui::Ui, answer: &Answer, faces: &[Option<Face>], on_it: &OnIt) {
        let watching = answer.me.is_none();
        for column in columns(&self.stage, answer.me, answer.seats.len()) {
            let i = column.seat;
            self.seat(ui, column, watching, &answer.seats[i], faces[i].as_ref(), answer, on_it);
        }
    }

    /// Your buddy at the left, big, doing what it does.
    pub fn my_buddy(&self, ui: &egui::Ui, answer: &Answer, face: Option<&Face>, won: bool) {
        let s = &self.stage;
        let Some((seat, chair)) = answer.me.zip(answer.mine()) else { return };
        let Some(d) = face.and_then(|f| f.buddy.as_ref()) else { return };
        let (x, y, high) = if s.small { (s.cx() - 266.0, 386.0, 96.0) } else { (s.cx() - s.side(), 652.0, 180.0) };
        self.buddy(ui, d, seat, chair, x, y, high, won, s.cx() - s.pick(180.0, 80.0));
    }

    /// Your hand, or your hands, big in the middle. `bets`: what is on each
    /// hand, written under it after a split.
    pub fn my_hands(&self, ui: &egui::Ui, answer: &Answer, bets: &dyn Fn(&Hand) -> Option<String>) {
        let s = &self.stage;
        let Some((seat, chair)) = answer.me.zip(answer.mine()) else { return };
        let laid = &self.cloth.hands[seat];
        if laid.iter().all(Vec::is_empty) {
            return;
        }
        let painter = ui.painter();
        let lies = self.cloth.lies(answer, seat);
        let ended = answer.over && !self.cloth.busy(answer);
        let gain = chair.gain.filter(|_| ended);
        if laid.len() == 1 {
            let cards = &laid[0];
            let n = cards.len();
            let cx = s.cx();
            let (cw, top_y, step, left, right): (f32, f32, f32, f32, f32) = s.pick((138.0, 500.0, 150.0, cx - 144.0, cx + 310.0), (80.0, 302.0, 86.0, cx - 58.0, cx + 148.0));
            let step = if n > 1 { step.min((right - left - cw) / (n - 1) as f32) } else { 0.0 };
            for (i, card) in cards.iter().enumerate() {
                let to = s.area(left + step * i as f32, top_y, cw, cw * top::CARD_TALL);
                let shade = if gain.is_some_and(|g| g > 0) { Shade::Lit } else { Shade::Plain };
                self.card_at(painter, self.arriving(to, (Some((seat, 0)), i)), Some(*card), shade);
            }
            let total = cards::total_words(cards);
            let value = rules::total(cards).0;
            let color = if value > 21 { kit::pal::coral() } else if gain.is_some_and(|g| g > 0) { kit::pal::mint() } else { kit::pal::warm_white() };
            let label = if value > 21 { kit::pal::coral() } else if gain.is_some_and(|g| g > 0) { kit::pal::mint() } else { kit::accent() };
            let at = s.at(left - s.pick(28.0, 12.0), s.pick(514.0, 310.0));
            let room = s.len(s.pick(230.0, 100.0));
            let have = top::words(painter, at, Align2::RIGHT_TOP, room, "You have", &Type::label(s, s.pick(16.0, 12.0)), label);
            // In a small table the reactions reach to under here.
            let room = s.len(s.pick(230.0, 68.0));
            let number = top::words(painter, pos2(at.x, have.bottom() + s.len(6.0)), Align2::RIGHT_TOP, room, &total, &Type::number(s, s.pick(120.0, 66.0)).glowing(), color);
            top::named(ui, have.union(number), &format!("You have {total}"));
            return;
        }
        // Split: each hand in its own box.
        let n = laid.len();
        let (from, to, y, h) = if s.small { (140.0, 500.0, 288.0, 98.0) } else { (s.cx() - s.side() + 150.0, s.cx() + s.side() - 140.0, 488.0, 210.0) };
        let gap = s.pick(16.0, 6.0);
        let widest: f32 = s.pick(380.0, 176.0);
        let bw = widest.min((to - from - gap * (n - 1) as f32) / n as f32);
        let start = (from + to - (bw * n as f32 + gap * (n - 1) as f32)) / 2.0;
        for (k, (cards, hand)) in laid.iter().zip(&chair.hands).enumerate() {
            let x = start + (bw + gap) * k as f32;
            let dealt = matches!(answer.phase, Phase::Asking | Phase::Picking);
            let active = dealt && lies && chair.active() == Some(k);
            let frame = s.area(x, y, bw, h);
            let cyan = kit::accent();
            if active {
                kit::paint::neon_rect(painter, frame, 2.5, cyan, 0.8);
            } else {
                painter.rect_stroke(frame, kit::radius::CARD, Stroke::new(1.2, kit::look().line), egui::StrokeKind::Inside);
            }
            // Cards over the total, which has its word beside it.
            let cw = s.pick(76.0, 36.0f32).min((bw - 16.0) / (1.0 + SHOWS * (cards.len().max(1) - 1) as f32));
            let step = if cards.len() > 1 { (cw * 1.08).min((bw - 16.0 - cw) / (cards.len() - 1) as f32) } else { 0.0 };
            let wide = cw + step * cards.len().saturating_sub(1) as f32;
            for (i, card) in cards.iter().enumerate() {
                let to = s.area(x + (bw - wide) / 2.0 + step * i as f32, y + s.pick(12.0, 6.0), cw, cw * top::CARD_TALL);
                let shade = if !active && !ended { Shade::Dim } else { Shade::Plain };
                self.card_at(painter, self.arriving(to, (Some((seat, k)), i)), Some(*card), shade);
            }
            if cards.is_empty() {
                continue;
            }
            let total = cards::total_words(cards);
            let over = rules::total(cards).0 > 21;
            let what = match () {
                _ if active => "This hand",
                _ if over => "Over",
                _ if hand.done => "Done",
                _ => "Next",
            };
            let middle = x + bw / 2.0;
            let color = if over { kit::pal::coral() } else if active { kit::pal::warm_white() } else { kit::pal::text_body() };
            let said = format!("{what}: {total}");
            let r = if s.small {
                // One line: the buddy's reactions are under these.
                self.write(ui, middle, y + h - 35.0, bw - 4.0, &format!("{what} {total}"), &Type::strong(s, 15.0), color)
            } else {
                let low = y + h - 84.0;
                self.label(ui, middle, low, bw - 6.0, what, 13.0, if active { cyan } else { kit::pal::muted() });
                self.number(ui, middle, low + 18.0, bw - 6.0, &total, 38.0, color)
            };
            top::named(ui, r, &said);
            if let Some(bet) = bets(hand) {
                self.line(ui, middle, y + h - s.pick(24.0, 17.0), bw - 6.0, 1, &bet, s.pick(16.0, 12.0), kit::pal::amber());
            }
        }
    }

    /// Where the line that is also the clock runs.
    pub fn bar_y(&self) -> f32 {
        self.stage.pick(716.0, 428.0)
    }

    /// Words where the buttons are.
    pub fn waiting(&self, ui: &egui::Ui, words: &str) {
        let s = &self.stage;
        self.line(ui, s.cx(), s.pick(790.0, 510.0), s.span() - 40.0, 2, words, s.pick(24.0, 16.0), kit::pal::text());
    }

    /// The moves (insurance or even money first), the same at both tables.
    /// `open`: they can be pressed now. `can`: the rules would take this.
    pub fn move_row(&self, ui: &mut egui::Ui, round: &Round, asking: bool, words: &MoveWords, open: bool, can: impl Fn(Play) -> bool) -> Option<Play> {
        let s = self.stage;
        let (x0, span) = (s.cx() - s.span() / 2.0, s.span());
        let mut play = None;
        let mut press = |ui: &mut egui::Ui, rect: Rect, action: Action, what: Play| {
            let pressed = ui.add_enabled_ui(open, |ui| top::action_button(ui, &s, rect, &action, self.moves)).inner;
            if pressed {
                play = Some(what);
            }
        };
        if asking {
            let (w, h, y, g) = s.pick((420.0, 120.0, 748.0, 24.0), (300.0, 100.0, 462.0, 12.0));
            let left = s.area(s.cx() - w - g / 2.0, y, w, h);
            let right = s.area(s.cx() + g / 2.0, y, w, h);
            press(ui, left, Action::new("No thanks", "play on without it", kit::pal::cyan()).main(), Play::Decline);
            if round.even_money() {
                let a = Action::new("Even money", &words.even, kit::pal::amber()).main();
                press(ui, right, if can(Play::EvenMoney) { a } else { a.cant("not now") }, Play::EvenMoney);
            } else {
                let a = Action::new(&words.insure_name, &words.insure, kit::pal::amber()).main();
                press(ui, right, if can(Play::Insure) { a } else { a.cant("not enough shells") }, Play::Insure);
            }
            return play;
        }
        let hand = &round.hands[round.active().unwrap_or(0)];
        let first = round.hands.len() == 1 && hand.cards.len() == 2;
        let pair = hand.cards.len() == 2 && hand.cards[0].value() == hand.cards[1].value();
        let double = Action::new("Double", &words.double, kit::pal::amber());
        let double = match () {
            _ if can(Play::Double) => double,
            _ if hand.cards.len() != 2 => double.cant("only on two cards"),
            _ => double.cant("not enough shells"),
        };
        let split = Action::new("Split", &words.split, kit::pal::violet());
        let split = match () {
            _ if can(Play::Split) => split,
            _ if !pair => split.cant("needs two equal cards"),
            _ if round.hands.len() >= MAX_HANDS => split.cant("four hands is the most"),
            _ => split.cant("not enough shells"),
        };
        let surrender = Action::new("Surrender", &words.surrender, kit::pal::muted());
        let surrender = match () {
            _ if can(Play::Surrender) => surrender,
            _ if !first => surrender.cant("only on a first move"),
            _ => surrender.cant("not on this bet"),
        };
        let hit = Action::new("Hit", "take a card", kit::pal::mint()).main();
        let stand = Action::new("Stand", &words.stand, kit::pal::coral()).main();
        let [d, h, st, sp, su] = if s.small {
            let (g, b, t) = (10.0, (span - 10.0) / 2.0, (span - 20.0) / 3.0);
            [s.area(x0, 546.0, t, 60.0), s.area(x0, 452.0, b, 86.0), s.area(x0 + b + g, 452.0, b, 86.0), s.area(x0 + t + g, 546.0, t, 60.0), s.area(x0 + 2.0 * (t + g), 546.0, t, 60.0)]
        } else {
            let g = 16.0;
            let b = ((span - 4.0 * g) * 0.235).min(330.0);
            let t = (span - 2.0 * b - 4.0 * g) / 3.0;
            [s.area(x0, 756.0, t, 104.0), s.area(x0 + t + g, 748.0, b, 120.0), s.area(x0 + t + b + 2.0 * g, 748.0, b, 120.0), s.area(x0 + t + 2.0 * b + 3.0 * g, 756.0, t, 104.0), s.area(x0 + 2.0 * t + 2.0 * b + 4.0 * g, 756.0, t, 104.0)]
        };
        press(ui, d, double.sizes(s.pick(24.0, 18.0), s.pick(17.0, 13.0)), Play::Double);
        press(ui, h, if can(Play::Hit) { hit } else { hit.cant("not now") }, Play::Hit);
        press(ui, st, if can(Play::Stand) { stand } else { stand.cant("not now") }, Play::Stand);
        press(ui, sp, split.sizes(s.pick(24.0, 18.0), s.pick(17.0, 13.0)), Play::Split);
        press(ui, su, surrender.sizes(s.pick(24.0, 18.0), s.pick(17.0, 13.0)), Play::Surrender);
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
    pub insure: String,
    pub even: String,
}
