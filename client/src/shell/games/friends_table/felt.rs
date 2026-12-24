//! What both Igloo 21 tables for several (the friends' and the pot's) draw on
//! the full table: the friends outside the rim with their cards and chips
//! inside it, Mr. Walrus and his cards, your own hand, and the moves.
//! Nothing here knows of the site.

use banada_ui::{self as kit, sprite::Play as Move_};

use super::*;
use crate::shell::games::{
    full_table::{book_words, ice, labels, rack, Move, Pile, Places, Width},
    tabletop::{self as top, Type, LEAST_LABEL, LEAST_WORDS},
};
use banada_core::odds::by_the_book;

/// How high a small card of a friend stands for its width.
const TALL: f32 = 1.4;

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

/// Where each of `n` seats stands: one of the four places round the table
/// (0 to 3, left to right in the drawing's order), or `None`: the middle,
/// where you sit. Looking on at a full table, the fifth takes your place.
pub(super) fn slots(me: Option<usize>, n: usize) -> Vec<Option<usize>> {
    let mut slots = vec![None; n];
    if n == 0 || me.is_none() && n < SEATS {
        // Looking on with room to spare: the four places are enough.
        for (seat, slot) in slots.iter_mut().enumerate() {
            *slot = Some([1, 0, 3, 2][seat.min(3)]);
        }
        return slots;
    }
    let (left, right) = sides(Some(me.unwrap_or(n / 2).min(n - 1)), n);
    // Nearest to you first on both sides.
    for (seat, slot) in left.into_iter().rev().zip([0, 1]) {
        slots[seat] = Some(slot);
    }
    for (seat, slot) in right.into_iter().zip([3, 2]) {
        slots[seat] = Some(slot);
    }
    slots
}

/// A thing written at a seat: words and their colour.
pub(super) type Part = (String, Color32);
/// What stands under a friend's name, told what the round brought them once
/// their cards lie there, and what those come to.
pub(super) type OnIt<'a> = dyn Fn(&Chair, Option<i64>, Option<String>) -> Vec<Part> + 'a;

/// What the table is drawn with.
pub(super) struct Felt<'a> {
    pub places: Places,
    pub cloth: &'a Cloth,
    pub reactions: &'a [(u32, f64); SEATS],
    pub moves: bool,
    /// The friends' chips lie on the table (the pot has none).
    pub chips: bool,
    pub time: f64,
    /// Between rounds: the cards are off the table.
    pub bare: bool,
}

pub(super) fn gain_color(gain: i64) -> Color32 {
    if gain > 0 {
        kit::pal::mint()
    } else if gain < 0 {
        kit::pal::amber()
    } else {
        kit::pal::text_body()
    }
}

/// A sentence or a mono label `units` high.
pub(super) fn sans(places: &Places, units: f32) -> Type {
    Type {
        font: kit::text_medium(places.font(units)),
        spacing: 0.0,
        floor: LEAST_WORDS,
        glow: false,
        caps: false,
    }
}

pub(super) fn mono(places: &Places, units: f32) -> Type {
    Type {
        font: kit::mono_bold(places.label(units)),
        spacing: 0.08,
        floor: LEAST_LABEL,
        glow: false,
        caps: true,
    }
}

/// Words centred on (`x`, `y`) units, `room` units wide.
#[allow(clippy::too_many_arguments)]
pub(super) fn write(
    ui: &egui::Ui,
    places: &Places,
    x: f32,
    y: f32,
    room: f32,
    words: &str,
    style: &Type,
    color: Color32,
) -> Rect {
    top::words(
        ui.painter(),
        places.at(pos2(x, y)),
        Align2::CENTER_CENTER,
        places.len(room),
        words,
        style,
        color,
    )
}

/// The same on up to two lines.
pub(super) fn paragraph(
    ui: &egui::Ui,
    places: &Places,
    x: f32,
    y: f32,
    room: f32,
    words: &str,
    color: Color32,
) -> Rect {
    let style = sans(places, places.pick(16.0, 13.0));
    let r = top::paragraph(
        ui.painter(),
        places.at(pos2(x, y)),
        Align2::CENTER_TOP,
        places.len(room),
        2,
        words,
        &style,
        color,
    );
    top::named(ui, r, words);
    r
}

/// The room, Mr. Walrus and the table, with the words printed on it or not.
pub(super) fn room(ui: &egui::Ui, places: &Places, show: &mut show::Show, print: bool) {
    ice::wall(ui.painter(), places);
    show.scene.walrus(ui.painter(), places);
    ice::table(ui.painter(), places, print);
}

/// Where a friend's cards lie round: the seat's own place, or the middle.
fn anchor(places: &Places, slot: Option<usize>) -> Pos2 {
    slot.map_or_else(
        || pos2(places.cx, places.spot - places.pick(70.0, 46.0)),
        |i| places.seat(i).1,
    )
}

/// Where a friend's buddy has its feet.
fn feet(places: &Places, slot: Option<usize>) -> Pos2 {
    // On the small table your own corner has no room under it for a name.
    let own = || {
        if places.small {
            pos2(places.cx - 80.0, places.spot + 18.0)
        } else {
            places.spot_at(crate::shell::games::full_table::Spot::Me)
        }
    };
    slot.map_or_else(own, |i| places.seat(i).0)
}

/// A friend's small cards, in units: a row for one hand, two across after a
/// split, two rows for three or four. `counts`: the cards of each hand.
pub(super) fn friend_cards(
    places: &Places,
    slot: Option<usize>,
    counts: &[usize],
) -> Vec<Vec<Rect>> {
    let at = anchor(places, slot);
    if counts.len() <= 1 {
        let n = counts.first().copied().unwrap_or(0);
        let cw = places.pick(40.0_f32, 27.0);
        let step = (cw * 0.62).min(cw * 1.9 / n.saturating_sub(1).max(1) as f32);
        let x = at.x - (cw + step * n.saturating_sub(1) as f32) / 2.0;
        let y = at.y - places.pick(42.0, 28.0);
        return vec![(0..n)
            .map(|i| Rect::from_min_size(pos2(x + step * i as f32, y), vec2(cw, cw * TALL)))
            .collect()];
    }
    let cw = places.pick(27.0_f32, 18.0);
    let (ch, cell, gap) = (
        cw * TALL,
        places.pick(60.0_f32, 40.0),
        places.pick(4.0, 3.0),
    );
    let rows = counts.len().div_ceil(2);
    // The lowest row ends over the pile.
    let top_y = at.y + places.pick(14.0, 9.0) - rows as f32 * (ch + gap);
    counts
        .iter()
        .enumerate()
        .map(|(h, &n)| {
            let step = (cw * 0.45).min((cell - gap - cw) / n.saturating_sub(1).max(1) as f32);
            let wide = cw + step * n.saturating_sub(1) as f32;
            let across = if h + 1 == counts.len() && h % 2 == 0 {
                0.0
            } else {
                (h % 2) as f32 - 0.5
            };
            let x = at.x + across * cell - wide / 2.0;
            let y = top_y + (h / 2) as f32 * (ch + gap);
            (0..n)
                .map(|i| Rect::from_min_size(pos2(x + step * i as f32, y), vec2(cw, ch)))
                .collect()
        })
        .collect()
}

impl Felt<'_> {
    /// His cards, and what they come to. A back stands for the card the site
    /// hasn't shown.
    pub fn walrus_cards(&self, ui: &egui::Ui, show: &mut show::Show, answer: &Answer) {
        let p = &self.places;
        let n = self.cloth.walrus;
        if n == 0 || self.bare {
            return;
        }
        for i in 0..n {
            let known = answer.walrus.get(i).filter(|_| i != 1 || self.cloth.open);
            show.scene.card(
                ui.painter(),
                p,
                (self.cloth.round, SEATS, 0, i),
                p.dealer_card(n, i),
                known.copied(),
                false,
            );
        }
        let seen: Vec<Card> = answer
            .walrus
            .iter()
            .copied()
            .take(if self.cloth.open { n } else { n.min(1) })
            .collect();
        if !seen.is_empty() {
            let says = if answer.over && self.cloth.open {
                "Walrus has"
            } else {
                "Walrus shows"
            };
            labels::dealer_total(ui, p, n, says, &words::total_words(&seen));
        }
    }

    /// A buddy on its feet at `foot` (units), `size` units large, doing what
    /// it does. `flip`: facing the other way. `edge`: its words keep within
    /// this.
    #[allow(clippy::too_many_arguments)]
    pub fn buddy(
        &self,
        ui: &egui::Ui,
        d: &Dressed,
        seat: usize,
        chair: &Chair,
        foot: Pos2,
        size: f32,
        flip: bool,
        won: Option<f64>,
    ) {
        let p = &self.places;
        let foot = p.at(foot);
        let size = p.len(size) * (0.5 + 0.5 * d.relative_size().min(1.0));
        let time = self.time;
        let reaction = chair
            .reaction
            .filter(|_| time - self.reactions[seat].1 < REACT_SHOW_MS as f64 / 1000.0);
        let since = (time - self.reactions[seat].1) as f32;
        let mut stands = buddy::standing(d, foot, size);
        let dim = chair.show || chair.gone;
        let mut pose = kit::sprite::Pose {
            flip,
            alpha: if dim { 0.45 } else { 1.0 },
            ..Default::default()
        };
        if self.moves {
            match reaction.map(|r| r.what) {
                Some(Emote::Gasp) => pose.scale = vec2(0.94, 1.1),
                Some(Emote::Facepalm) => pose.scale = vec2(1.05, 0.9),
                Some(Emote::Laugh) => stands.x += (since * 30.0).sin() * 2.0,
                Some(Emote::Cheer) => stands.y -= size * 0.2 * (time as f32 * 7.0).sin().abs(),
                // Its happy move, once.
                None => {
                    pose.play = won
                        .filter(|w| time - w < 2.4)
                        .map(|w| (Move_::Happy, time - w))
                }
            }
            if reaction.is_some() || pose.play.is_some() {
                ui.ctx().request_repaint_after(Duration::from_millis(33));
            }
        }
        let painter = ui.painter();
        art::paint_buddy(painter, d, stands, size, pose);
        let Some(what) = reaction.map(|r| r.what) else {
            return;
        };
        if what == Emote::Facepalm {
            let (eyes, reach) = art::eyes(d);
            let across = if flip { 0.5 - eyes.x } else { eyes.x - 0.5 };
            let at = pos2(stands.x + across * size, stands.y - (1.0 - eyes.y) * size);
            igloo_art::paint_paws(
                painter,
                at,
                reach * size * 1.15,
                art::glow_color(d.buddy.glow),
            );
        }
        let words = match what {
            Emote::Cheer => "Hooray!",
            Emote::Gasp => "Oh!",
            Emote::Laugh => "Ha ha",
            Emote::Facepalm => "Oh no",
        };
        let galley =
            painter.layout_no_wrap(words.to_owned(), text(p.font(15.0)), kit::pal::warm_white());
        let pad = vec2(5.0, 2.0);
        let size_of = galley.size() + 2.0 * pad;
        let at = pos2(
            (foot.x + size * 0.3).min(p.rect.right() - size_of.x),
            foot.y - size * 0.98,
        );
        let bubble = Rect::from_min_size(at, size_of);
        painter.rect_filled(bubble, kit::radius::BUTTON, kit::look().ground);
        painter.rect_stroke(
            bubble,
            kit::radius::BUTTON,
            Stroke::new(1.0, kit::look().line),
            egui::StrokeKind::Inside,
        );
        painter.galley(bubble.min + pad, galley, kit::pal::warm_white());
    }

    /// Everyone but you: chips and cards inside the rim, buddy, name and
    /// words outside it. An empty seat is left empty.
    pub fn seats(
        &self,
        ui: &egui::Ui,
        show: &mut show::Show,
        answer: &Answer,
        faces: &[Option<Face>],
        on_it: &OnIt,
    ) {
        let slots = slots(answer.me, answer.seats.len());
        for (i, chair) in answer.seats.iter().enumerate() {
            if answer.me != Some(i) {
                self.seat(
                    ui,
                    show,
                    answer,
                    i,
                    slots[i],
                    chair,
                    faces[i].as_ref(),
                    on_it,
                );
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn seat(
        &self,
        ui: &egui::Ui,
        show: &mut show::Show,
        answer: &Answer,
        i: usize,
        slot: Option<usize>,
        chair: &Chair,
        face: Option<&Face>,
        on_it: &OnIt,
    ) {
        let p = &self.places;
        let Some(face) = face else {
            show.friend(i, slot, 0, false, false);
            return;
        };
        let dim = chair.show || chair.gone;
        let lies = !self.bare && self.cloth.lies(answer, i);
        let dealt = matches!(answer.phase, Phase::Asking | Phase::Picking);
        let gain = chair
            .gain
            .filter(|_| !self.bare && answer.over && lies && !self.cloth.busy(answer));

        // Their chips: the bet, or with a hand on, all that is down on it.
        if self.chips {
            let bet = if self.bare || chair.bet > 0 {
                chair.bet
            } else {
                chair.past_bet
            };
            let doubles = if self.bare {
                1
            } else {
                chair
                    .hands
                    .iter()
                    .map(|h| 1 + u32::from(h.doubled))
                    .sum::<u32>()
                    .max(1)
            };
            let staked = bet * doubles + if self.bare { 0 } else { chair.insured };
            let lost = gain.is_some_and(|g| g < 0);
            if lost && show.watched() && show.lost_once(i, answer.round) {
                show.friend_lost(i, slot, staked);
            }
            let lying = show.friend(
                i,
                slot,
                if chair.show { 0 } else { staked },
                self.bare,
                lost,
            );
            let say = amounts(chair, self.bare);
            let spot = show::chip_spot(slot);
            show.scene.pile(
                ui.painter(),
                p,
                Pile::Seat(i as u8),
                lying.into(),
                spot,
                Width::SEAT,
                &|n| say(n),
                p.small,
            );
            if lying > 0 {
                let at = p.at(p.spot_at(spot));
                let r = Rect::from_center_size(at, vec2(1.0, 1.0) * p.len(p.width(Width::SEAT)));
                top::named(
                    ui,
                    r,
                    &format!("{}'s chips: {}", face.pal, say(lying.into())),
                );
            }
        }

        // Their cards.
        let counts: Vec<usize> = if self.bare {
            Vec::new()
        } else {
            self.cloth.hands[i].iter().map(Vec::len).collect()
        };
        if !counts.is_empty() {
            let split = counts.len() > 1;
            for (h, (cards, places)) in self.cloth.hands[i]
                .iter()
                .zip(friend_cards(p, slot, &counts))
                .enumerate()
            {
                let faded =
                    dim || split && !answer.over && !(dealt && lies && chair.active() == Some(h));
                for ((card, id), rest) in cards.iter().zip(&self.cloth.ids[i][h]).zip(places) {
                    show.scene.card(
                        ui.painter(),
                        p,
                        (self.cloth.round, i, 1, *id as usize),
                        rest,
                        Some(*card),
                        faded,
                    );
                }
            }
        }

        // The buddy, the name, and what goes on.
        let foot = feet(p, slot);
        if let Some(d) = &face.buddy {
            let size = p.pick(112.0, 74.0);
            let won = gain
                .filter(|g| *g > 0)
                .map(|_| show.won_since(answer.round));
            self.buddy(
                ui,
                d,
                i,
                chair,
                foot + vec2(0.0, 0.05 * size),
                0.76 * size,
                matches!(slot, Some(0 | 1)) || slot.is_none(),
                won.flatten(),
            );
        }
        let fade = |c: Color32| if dim { c.gamma_multiply(0.55) } else { c };
        // As wide as drawn, or what the page's edge leaves.
        let room =
            (2.0 * foot.x.min(p.vw - foot.x) - 8.0).min(if slot.is_none() { 160.0 } else { 140.0 });
        let y = foot.y + p.pick(4.0, 2.0);
        let (big, little) = (p.pick(15.0, 12.5), p.pick(14.0, 12.0));
        self.name(
            ui,
            face,
            pos2(foot.x, y + big * 0.65),
            room,
            fade(kit::pal::warm_white()),
            i,
        );

        let totals: Vec<String> = self.cloth.hands[i]
            .iter()
            .filter(|h| !h.is_empty() && !self.bare)
            .map(|h| words::total_words(h))
            .collect();
        let has = (!totals.is_empty()).then(|| format!("has {}", totals.join(" · ")));
        let mut lines = on_it(chair, gain, has);
        // Ready or still picking: never what was picked.
        if !self.bare {
            lines.extend(match () {
                _ if chair.gone => None,
                _ if chair.away => Some(("Away".to_owned(), kit::pal::muted())),
                _ if dealt && chair.ready => Some(("Ready".to_owned(), kit::pal::mint())),
                _ if dealt
                    && lies
                    && (chair.asks
                        || answer.phase == Phase::Picking && chair.active().is_some()) =>
                {
                    Some(("Picking...".to_owned(), kit::accent()))
                }
                _ => None,
            });
        }
        let mut y = y + big * 1.3 + little * 0.65;
        for (words, color) in lines.iter().filter(|l| !l.0.is_empty()) {
            let r = write(
                ui,
                p,
                foot.x,
                y,
                room,
                words,
                &sans(p, little),
                fade(*color),
            );
            top::named(ui, r, &format!("{}: {words}", face.pal));
            y += little * 1.3;
        }
    }

    /// A friend's name, with today's rank before it where all of it fits.
    fn name(
        &self,
        ui: &egui::Ui,
        face: &Face,
        middle: Pos2,
        room: f32,
        color: Color32,
        seat: usize,
    ) {
        let p = &self.places;
        let painter = ui.painter();
        let font = text_strong(p.font(p.pick(15.0, 12.5)));
        let room_at = p.len(room);
        let name = painter.layout_no_wrap(face.pal.clone(), font.clone(), color);
        let tag_high = p.len(p.pick(16.0, 13.0)).max(11.0);
        let rank = face.standing.as_ref().map_or(0.0, |st| {
            levels::rank_tag_width(painter, tag_high, st) + 3.0
        });
        // A long rank tag gives way to the name.
        let rank = if rank + name.size().x > room_at {
            0.0
        } else {
            rank
        };
        let mark = face
            .standing
            .as_ref()
            .zip(face.buddy.as_ref().filter(|_| face.named))
            .map(|(st, d)| levels::rank_mark(painter, d.branch(), st, font.clone(), color));
        let mark = mark.filter(|m| rank + m.width() + name.size().x <= room_at);
        let before = mark.as_ref().map_or(0.0, levels::RankMark::width);
        let left_of = room_at - rank - before;
        let wide = rank + before + left_of.min(name.size().x);
        let start = p.at(middle) - vec2(wide / 2.0, 0.0);
        if let Some(standing) = face.standing.as_ref().filter(|_| rank > 0.0) {
            levels::rank_tag(painter, start, tag_high, standing);
        }
        let bar = mark.and_then(|m| m.paint(painter, start + vec2(rank, 0.0)));
        levels::classified_hover(ui, bar);
        kit::paint::text_elided(
            painter,
            start + vec2(rank + before, 0.0),
            &face.pal,
            font,
            color,
            left_of,
        );
        // Whose it is: told to who asks.
        let whole = Rect::from_center_size(p.at(middle), vec2(room_at, name.size().y));
        ui.interact(whole, ui.scope_id().with(("whose", seat)), Sense::hover())
            .on_hover_text(&face.owner);
    }

    /// Your buddy at the left, where it stands while there is room for it.
    pub fn my_buddy(&self, ui: &egui::Ui, answer: &Answer, face: Option<&Face>, won: Option<f64>) {
        let p = &self.places;
        let Some((seat, chair)) = answer.me.zip(answer.mine()) else {
            return;
        };
        let Some(d) = face.and_then(|f| f.buddy.as_ref()) else {
            return;
        };
        let hands = if self.bare {
            1
        } else {
            self.cloth.hands[seat].len()
        };
        if let Some((foot, size)) = p.me(hands) {
            self.buddy(ui, d, seat, chair, foot, size, true, won);
        }
    }

    /// Your hand, or your hands, the largest thing on the table.
    pub fn my_hands(&self, ui: &egui::Ui, show: &mut show::Show, answer: &Answer) {
        let p = &self.places;
        let Some((seat, chair)) = answer.me.zip(answer.mine()) else {
            return;
        };
        let laid = &self.cloth.hands[seat];
        if self.bare || laid.iter().all(Vec::is_empty) {
            return;
        }
        let of = laid.len();
        let lies = self.cloth.lies(answer, seat);
        let dealt = matches!(answer.phase, Phase::Asking | Phase::Picking);
        for (h, cards) in laid.iter().enumerate() {
            let dim = of > 1 && dealt && !(lies && chair.active() == Some(h));
            for (i, (card, id)) in cards.iter().zip(&self.cloth.ids[seat][h]).enumerate() {
                show.scene.card(
                    ui.painter(),
                    p,
                    (self.cloth.round, seat, 1, *id as usize),
                    p.card(h, of, cards.len(), i),
                    Some(*card),
                    dim,
                );
            }
            if cards.is_empty() {
                continue;
            }
            let total = rules::total(cards).0;
            let color = labels::total_color(total);
            if of == 1 {
                labels::my_total(
                    ui,
                    p,
                    cards.len(),
                    "You have",
                    &words::total_words(cards),
                    color,
                );
            } else {
                labels::hand_total(ui, p, h, of, &words::total_words(cards), color, dim);
            }
        }
    }

    /// The moves (insurance or even money first), the same at both tables.
    /// `open`: they can be pressed now. `can`: the rules would take this; a
    /// move they wouldn't isn't drawn.
    /// `book`: the quiet "By the book" line too.
    #[allow(clippy::too_many_arguments)]
    pub fn move_row(
        &self,
        ui: &mut egui::Ui,
        show: &mut show::Show,
        round: &Round,
        asking: bool,
        words: &MoveWords,
        open: bool,
        book: bool,
        can: impl Fn(Play) -> bool,
    ) -> Option<Play> {
        let p = &self.places;
        let book = book && open;
        let offered: Vec<(Move, String, &str, Play)> = if asking {
            let even = round.even_money();
            let (title, sentence) = if even {
                ("Even money?", &words.even)
            } else {
                ("Insurance?", &words.insure)
            };
            // No thanks to both, in its button's colour.
            let says = (book && can(Play::Decline)).then_some(Move::Hit);
            labels::question(
                ui,
                p,
                &mut show.scene,
                round.dealer.len() as u64,
                title,
                sentence,
                says,
            );
            let other = if even {
                (
                    Move::Stand,
                    "Even money".to_owned(),
                    "take it now",
                    Play::EvenMoney,
                )
            } else {
                (
                    Move::Stand,
                    words.insure_name.clone(),
                    words.cost.as_str(),
                    Play::Insure,
                )
            };
            vec![
                (
                    Move::Hit,
                    "No thanks".to_owned(),
                    "play on without it",
                    Play::Decline,
                ),
                other,
            ]
        } else {
            vec![
                (
                    Move::Double,
                    "Double".to_owned(),
                    words.double.as_str(),
                    Play::Double,
                ),
                (Move::Hit, "Hit".to_owned(), "take a card", Play::Hit),
                (
                    Move::Stand,
                    "Stand".to_owned(),
                    words.stand.as_str(),
                    Play::Stand,
                ),
                (
                    Move::Split,
                    "Split".to_owned(),
                    words.split.as_str(),
                    Play::Split,
                ),
                (
                    Move::Surrender,
                    "Surrender".to_owned(),
                    words.surrender.as_str(),
                    Play::Surrender,
                ),
            ]
        };
        let offered: Vec<_> = offered.into_iter().filter(|o| can(o.3)).collect();
        // Over the hand in play, while it has a move.
        let hand = round.active().and_then(|h| Some((h, round.hands.get(h)?)));
        if let (true, false, Some((h, hand)), Some(&up)) = (
            book && !offered.is_empty(),
            asking,
            hand,
            round.dealer.first(),
        ) {
            let surrender = can(Play::Surrender);
            let best = by_the_book(
                &hand.cards,
                up,
                can(Play::Double),
                can(Play::Split),
                surrender,
            );
            let (like, says) = book_words(best);
            labels::book(
                ui,
                p,
                &mut show.scene,
                h as u64,
                p.hand_x(h, round.hands.len()),
                p.book,
                like,
                says,
            );
        }
        // Hit and Stand keep their places.
        let kinds: Vec<Move> = offered.iter().map(|o| o.0).collect();
        let mut play = None;
        for ((which, name, under, what), rect) in offered.iter().zip(p.moves(&kinds)) {
            if rack::move_button(ui, p, rect, *which, name, under, open) {
                play = Some(*what);
            }
        }
        play
    }

    /// What is being waited for, where the moves would be.
    pub fn waiting(&self, ui: &egui::Ui, words: &str) {
        let p = &self.places;
        paragraph(
            ui,
            p,
            p.cx,
            p.act + p.pick(20.0, 10.0),
            p.pick(640.0, 540.0),
            words,
            kit::pal::text(),
        );
    }
}

/// An amount of this chair's chips as it is written: in its village's shells,
/// or the chips themselves when it plays for fun.
pub(super) fn amounts(chair: &Chair, bare: bool) -> impl Fn(u64) -> String {
    let unit = if bare || chair.bet > 0 {
        chair.unit
    } else {
        chair.past_unit
    };
    let fun = chair.fun;
    move |chips: u64| {
        if fun {
            chips.to_string()
        } else {
            rules::in_shells(chips, unit).short()
        }
    }
}

/// The same for your own chips, in a hand or waiting for one.
pub(super) fn amounts_of(chair: &Chair) -> impl Fn(u64) -> String {
    amounts(chair, false)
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
