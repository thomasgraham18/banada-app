//! What both Igloo 21 tables for several (the friends' and the pot's) draw on
//! the full table: the friends outside the rim with their cards and chips
//! inside it, Mr. Walrus and his cards, your own hand, and the moves.
//! Nothing here knows of the site.

use banada_ui::{self as kit, sprite::Play as Move_};

use super::*;
use crate::shell::buddy::lineup;
use crate::shell::games::{
    full_table::{ice, insure as ft_insure, labels, rack, spot, Cover, Move, Pile, Places, Spot, Width},
    tabletop::{self as top, Type, LEAST_LABEL, LEAST_WORDS},
};

/// How high a small card of a friend stands for its width.
const TALL: f32 = 1.4;

/// The name of his card `i` of `round`, as it lies on the table.
pub(super) fn his(round: u64, i: usize) -> (u64, usize, usize, usize) {
    (round, SEATS, 0, i)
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
    /// How much of the clock is left, while one runs.
    pub clock: Option<f32>,
}

pub(super) fn gain_color(gain: i64) -> Color32 {
    if gain > 0 { kit::pal::mint() } else if gain < 0 { kit::pal::amber() } else { kit::pal::text_body() }
}

/// A sentence or a mono label `units` high.
pub(super) fn sans(places: &Places, units: f32) -> Type {
    Type { font: kit::text_medium(places.font(units)), spacing: 0.0, floor: LEAST_WORDS, glow: false, caps: false }
}

pub(super) fn mono(places: &Places, units: f32) -> Type {
    Type { font: kit::mono_bold(places.label(units)), spacing: 0.08, floor: LEAST_LABEL, glow: false, caps: true }
}

/// Words centred on (`x`, `y`) units, `room` units wide.
#[allow(clippy::too_many_arguments)]
pub(super) fn write(ui: &egui::Ui, places: &Places, x: f32, y: f32, room: f32, words: &str, style: &Type, color: Color32) -> Rect {
    top::words(ui.painter(), places.at(pos2(x, y)), Align2::CENTER_CENTER, places.len(room), words, style, color)
}

/// The same on up to two lines.
pub(super) fn paragraph(ui: &egui::Ui, places: &Places, x: f32, y: f32, room: f32, words: &str, color: Color32) -> Rect {
    let style = sans(places, places.pick(16.0, 13.0));
    let r = top::paragraph(ui.painter(), places.at(pos2(x, y)), Align2::CENTER_TOP, places.len(room), 2, words, &style, color);
    top::named(ui, r, words);
    r
}

/// The room, Mr. Walrus and the table, with the words printed on it or not.
pub(super) fn room(ui: &egui::Ui, places: &Places, show: &mut show::Show, print: bool) {
    ice::wall(ui.painter(), places);
    show.scene.walrus(ui.painter(), places);
    ice::table(ui.painter(), places);
    show.scene.shoe(ui.painter(), places);
    show.scene.dusk(ui.painter(), places);
    if print {
        ice::board(ui, places, true, 1.0);
    }
}

/// The top middle of a friend's cards: the seat's own place, or yours.
fn anchor(places: &Places, slot: Option<usize>) -> Pos2 {
    slot.map_or_else(|| pos2(places.cx, places.mine_y + places.pick(16.0, 11.0)), |i| places.seat(i).cards)
}

/// Where a friend's buddy has its feet.
fn feet(places: &Places, slot: Option<usize>, full: bool) -> Pos2 {
    // Looking on at a full table, the fifth stands where you would.
    // There it has a name and a clock under it: high enough for those.
    let low = places.cy + places.ry - places.rim - places.pick(62.0, 46.0);
    slot.map_or_else(|| { let me = places.me(true).0; pos2(me.x, if full { me.y.min(low) } else { me.y }) }, |i| places.seat(i).buddy)
}

/// A friend's small cards, in units: a row for one hand, two across after a
/// split, two rows for three or four. `counts`: the cards of each hand.
pub(super) fn friend_cards(places: &Places, slot: Option<usize>, counts: &[usize]) -> Vec<Vec<Rect>> {
    let top = anchor(places, slot);
    if counts.len() <= 1 {
        let n = counts.first().copied().unwrap_or(0);
        let fan = friend_fan(places, slot, n);
        return vec![(0..n).map(|i| fan.rect(i)).collect()];
    }
    let at = top + vec2(0.0, places.pick(31.0, 21.0));
    let cw = places.pick(27.0_f32, 18.0);
    let (ch, gap) = (cw * TALL, places.pick(4.0, 3.0));
    let (mut cell, pad) = (places.pick(60.0_f32, 40.0), places.pick(32.0, 26.0));
    // Beside you, out from the middle: clear of your own cards after a split
    // of four.
    let mut out = places.pick(30.0, 24.0) * match slot { Some(1) => -1.0, Some(2) => 1.0, _ => 0.0 };
    // A near seat's place can lie under the end of your own split. Its hands
    // then close up between your cards and the next ring, and move out.
    if let Some(seat @ (0 | 3)) = slot {
        let mine = (2..=4).flat_map(|of| (0..of).map(move |h| places.card(super::show::my_hand(h, of), 5, 0).union(places.card(super::show::my_hand(h, of), 5, 4)))).reduce(Rect::union).unwrap_or(Rect::NOTHING);
        // How far a total reaches past its cards.
        let past = places.pick(36.0, 30.0);
        let (near, side) = if seat == 0 { (mine.left(), 1) } else { (mine.right(), 2) };
        let ring = places.spot_at(crate::shell::games::full_table::Spot::Seat(side)).x + if seat == 0 { 1.0 } else { -1.0 } * places.pick(30.4, 26.5);
        let meets = top.y - places.pick(12.0, 10.0) < mine.bottom() && if seat == 0 { top.x + cell + pad / 2.0 + past > near } else { top.x - cell - pad / 2.0 < near };
        if meets {
            let span = (near - ring).abs() - 2.0;
            cell = cell.min((span - pad + gap - past) / 2.0).max(cw + gap);
            let half = (cell + pad) / 2.0 + (cell - gap) / 2.0;
            out = if seat == 0 { (near - 2.0 - (top.x + half + past)).min(0.0) } else { (near + 2.0 - (top.x - half)).max(0.0) };
        }
    }
    // Two hands stand a total apart: the first one's lies between them.
    let apart = cell + pad;
    let rows = counts.len().div_ceil(2);
    // The lowest row ends over the pile. A near seat's rows go down instead,
    // out of the way of the far seat above it.
    let near = matches!(slot, Some(0 | 3));
    let top_y = if near { top.y } else { at.y + places.pick(14.0, 9.0) - rows as f32 * (ch + gap) };
    counts
        .iter()
        .enumerate()
        .map(|(h, &n)| {
            let step = (cw * 0.45).min((cell - gap - cw) / n.saturating_sub(1).max(1) as f32);
            let wide = cw + step * n.saturating_sub(1) as f32;
            let across = if h + 1 == counts.len() && h % 2 == 0 { 0.0 } else { (h % 2) as f32 - 0.5 };
            let x = at.x + out + across * apart - wide / 2.0;
            let y = top_y + (h / 2) as f32 * (ch + gap);
            (0..n).map(|i| Rect::from_min_size(pos2(x + step * i as f32, y), vec2(cw, ch))).collect()
        })
        .collect()
}

/// The fan of a friend's one hand of `n` cards.
fn friend_fan(places: &Places, slot: Option<usize>, n: usize) -> crate::shell::games::full_table::Fan {
    let top = anchor(places, slot);
    places.fan(n, top.x, top.y, places.pick(44.0, 30.0), places.pick(124.0, 86.0), false)
}

/// What your own buddy does by itself at the table.
#[derive(Clone, Copy)]
pub struct Own {
    /// Its answer to how the round went, and how many seconds into it.
    pub emote: Option<(kit::emote::Emote, f64)>,
    /// It only breathes and blinks: you are deciding, or it has a quiet spell.
    pub calm: bool,
}

impl Felt<'_> {
    /// His cards, and what they come to. A back stands for the card the site
    /// hasn't shown.
    pub fn walrus_cards(&self, ui: &egui::Ui, show: &mut show::Show, answer: &Answer) {
        let p = &self.places;
        // With one he drew in the hush, still face down.
        let n = self.cloth.walrus + usize::from(self.cloth.down);
        if n == 0 || self.bare {
            return;
        }
        let fan = p.dealer_fan(n);
        let mut here = Vec::new();
        let lift = if self.cloth.open || !self.moves { 0.0 } else { show.peek_lift(self.cloth.round, show.now()) };
        for i in 0..n {
            let known = answer.walrus.get(i).filter(|_| i < self.cloth.walrus && (i != 1 || self.cloth.open)).copied();
            if i == 1 && lift > 0.0 {
                show.scene.peeked(ui.painter(), p, his(self.cloth.round, i), p.dealer_card(n, i), lift);
                ui.ctx().request_repaint();
            } else if show.scene.card_covered(ui.painter(), p, his(self.cloth.round, i), p.dealer_card(n, i), known, false, Cover::of(&fan, i)) {
                here.extend(known);
            }
        }
        if !here.is_empty() {
            let says = if answer.over && self.cloth.open { "Walrus has" } else { "Walrus shows" };
            let live = !answer.over && (!self.cloth.open || rules::total(&here).0 < 17);
            labels::total_badge(ui, p, &fan, &here, live, false, says);
        }
    }

    /// A buddy on its feet at `foot` (units), `size` units large, doing what
    /// it does. `flip`: facing the other way. `edge`: its words keep within
    /// this.
    #[allow(clippy::too_many_arguments)]
    pub fn buddy(&self, ui: &egui::Ui, d: &Dressed, seat: usize, chair: &Chair, foot: Pos2, size: f32, flip: bool, won: Option<f64>, own: Option<Own>, hop: Option<(f32, f64)>) {
        self.buddy_at(ui, d, seat, chair, foot, size, flip, won, own, hop, (Vec2::ZERO, false));
    }

    /// `held`: how far the mouse has taken it, and whether it still has it.
    #[allow(clippy::too_many_arguments)]
    fn buddy_at(&self, ui: &egui::Ui, d: &Dressed, seat: usize, chair: &Chair, foot: Pos2, size: f32, flip: bool, won: Option<f64>, own: Option<Own>, hop: Option<(f32, f64)>, held: (Vec2, bool)) {
        let p = &self.places;
        let foot = p.at(foot);
        let size = p.len(size) * (0.5 + 0.5 * d.relative_size().min(1.0));
        let time = self.time;
        let reaction = chair.reaction.filter(|_| time - self.reactions[seat].1 < REACT_SHOW_MS as f64 / 1000.0);
        let since = (time - self.reactions[seat].1) as f32;
        let mut stands = buddy::standing(d, foot, size);
        let dim = chair.show || chair.gone;
        let mut pose = kit::sprite::Pose { flip, alpha: if dim { 0.45 } else { 1.0 }, ..Default::default() };
        if self.moves {
            match reaction.map(|r| r.what) {
                Some(Emote::Gasp) => pose.scale = vec2(0.94, 1.1),
                Some(Emote::Facepalm) => pose.scale = vec2(1.05, 0.9),
                Some(Emote::Laugh) => stands.x += (since * 30.0).sin() * 2.0,
                Some(Emote::Cheer) => stands.y -= size * 0.2 * (time as f32 * 7.0).sin().abs(),
                // Its happy move, once.
                // What your own does by itself, as at solo's table.
                None if own.is_some_and(|o| o.emote.is_some()) => pose.emote = own.and_then(|o| o.emote),
                // Its happy move, once.
                None => pose.play = won.filter(|w| time - w < 2.4).map(|w| (Move_::Happy, time - w)),
            }
            if let Some(own) = own.filter(|_| pose.play.is_none() && pose.emote.is_none() && kit::smooth::watched(ui.ctx())) {
                // It breathes, blinks and looks about; while you decide, that is all.
                (pose.play, pose.calm) = (Some((Move_::Idle, time)), own.calm);
                kit::smooth::next(ui.ctx());
            }
            if reaction.is_some() || pose.play.is_some() {
                ui.ctx().request_repaint_after(Duration::from_millis(33));
            }
        }
        if let Some((up, since)) = hop {
            stands.y -= p.len(up);
            if since > 0.0 || pose.play.is_none() {
                pose.play = Some((Move_::Happy, since));
            }
        }
        let painter = ui.painter();
        banada_ui::buddy3d::paint_contact(painter, pos2(foot.x + held.0.x, foot.y), size, -held.0.y);
        stands += held.0;
        (pose.lifted, pose.up) = (held.1, (-held.0.y).max(0.0));
        art::paint_buddy(&lineup::carried_over(ui, held), d, stands, size, pose);
        let Some(what) = reaction.map(|r| r.what) else { return };
        if what == Emote::Facepalm {
            let (eyes, reach) = art::eyes(d);
            let across = if flip { 0.5 - eyes.x } else { eyes.x - 0.5 };
            let at = pos2(stands.x + across * size, stands.y - (1.0 - eyes.y) * size);
            igloo_art::paint_paws(painter, at, reach * size * 1.15, art::glow_color(d.buddy.glow));
        }
        let words = match what {
            Emote::Cheer => "Hooray!",
            Emote::Gasp => "Oh!",
            Emote::Laugh => "Ha ha",
            Emote::Facepalm => "Oh no",
        };
        let galley = painter.layout_no_wrap(words.to_owned(), text(p.font(15.0)), kit::pal::warm_white());
        let pad = vec2(5.0, 2.0);
        let size_of = galley.size() + 2.0 * pad;
        // Kept on the felt, clear of the rim.
        let edge = p.at(pos2(p.cx + p.rx - 8.0, 0.0)).x;
        let beside = pos2(foot.x + size * 0.3, foot.y - size * 0.98);
        // No room beside the face: over the head, not across it.
        let at = if beside.x + size_of.x <= edge {
            beside
        } else {
            pos2(edge - size_of.x, foot.y - size - size_of.y - 2.0)
        };
        let bubble = Rect::from_min_size(at, size_of);
        painter.rect_filled(bubble, kit::radius::BUTTON, kit::look().ground);
        painter.rect_stroke(bubble, kit::radius::BUTTON, Stroke::new(1.0, kit::look().line), egui::StrokeKind::Inside);
        painter.galley(bubble.min + pad, galley, kit::pal::warm_white());
    }

    /// Everyone but you: chips and cards inside the rim, buddy, name and
    /// words outside it. An empty seat is left empty.
    /// The buddies round the table turn to whoever just won, as long as that
    /// one's happy move lasts.
    pub fn look_at_the_winner(&self, ui: &egui::Ui, won: Option<f64>, at: Pos2) {
        if self.moves && won.is_some_and(|w| self.time - w < 2.4) {
            banada_ui::living::watch(ui.ctx(), self.places.at(at));
        }
    }

    pub fn seats(&self, ui: &egui::Ui, show: &mut show::Show, answer: &Answer, faces: &[Option<Face>], on_it: &OnIt) {
        let slots = slots(answer.me, answer.seats.len());
        for (i, chair) in answer.seats.iter().enumerate() {
            if answer.me != Some(i) {
                self.seat(ui, show, answer, i, slots[i], chair, faces[i].as_ref(), on_it);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn seat(&self, ui: &egui::Ui, show: &mut show::Show, answer: &Answer, i: usize, slot: Option<usize>, chair: &Chair, face: Option<&Face>, on_it: &OnIt) {
        let p = &self.places;
        let Some(face) = face else {
            show.friend(i, slot, 0, false, false);
            return;
        };
        let dim = chair.show || chair.gone;
        let lies = !self.bare && self.cloth.lies(answer, i);
        let dealt = matches!(answer.phase, Phase::Asking | Phase::Picking);
        let gain = chair.gain.filter(|_| !self.bare && answer.over && lies && !self.cloth.busy(answer));

        // Their chips: the bet, or with a hand on, all that is down on it.
        if self.chips {
            let bet = if self.bare || chair.bet > 0 { chair.bet } else { chair.past_bet };
            let doubles = if self.bare { 1 } else { chair.hands.iter().map(|h| 1 + u32::from(h.doubled)).sum::<u32>().max(1) };
            let staked = bet * doubles + if self.bare { 0 } else { chair.insured };
            let way = gain.and_then(|_| chair.way(super::says::round_unit(answer, chair)));
            let lost = way.is_some_and(|w| w < 0);
            if lost && show.watched() && show.lost_once(i, answer.round) {
                show.friend_lost(i, slot, staked);
            }
            let lying = show.friend(i, slot, if chair.show { 0 } else { staked }, self.bare, lost);
            let say = amounts(chair, self.bare);
            let spot = show::chip_spot(slot);
            if slot.is_some() {
                spot::friend_ring(ui.painter(), p, p.spot_at(spot));
            }
            show.scene.pile(ui.painter(), p, Pile::Seat(i as u8), lying.into(), spot, Width::SEAT, &|n| say(n), p.small);
            if lying > 0 {
                let at = p.at(p.spot_at(spot));
                let r = Rect::from_center_size(at, vec2(1.0, 1.0) * p.len(p.width(Width::SEAT)));
                top::named(ui, r, &format!("{}'s chips: {}", face.pal, say(lying.into())));
            }
        }

        // Their cards.
        let counts: Vec<usize> = if self.bare { Vec::new() } else { self.cloth.hands[i].iter().map(Vec::len).collect() };
        let playing = dealt && !answer.over && lies && !chair.ready && (chair.asks || answer.phase == Phase::Picking && chair.active().is_some());
        if !counts.is_empty() {
            let split = counts.len() > 1;
            let mine = show.scene.look;
            show.scene.look = face.cards.unwrap_or(mine);
            for (h, (cards, rects)) in self.cloth.hands[i].iter().zip(friend_cards(p, slot, &counts)).enumerate() {
                let turn = !answer.over && dealt && lies && chair.active() == Some(h);
                let faded = dim || split && !answer.over && !turn;
                let fan = friend_fan(p, slot, cards.len());
                let mut here = Vec::new();
                for (c, ((card, id), rest)) in cards.iter().zip(&self.cloth.ids[i][h]).zip(&rects).enumerate() {
                    let cover = if split { Cover::No } else { Cover::of(&fan, c) };
                    if show.scene.card_covered(ui.painter(), p, (self.cloth.round, i, 1, *id as usize), *rest, Some(*card), faded, cover) {
                        here.push(*card);
                    }
                }
                let Some(last) = rects.last() else { continue };
                // Its total on the last card's corner.
                let of_these = crate::shell::games::full_table::Fan { x0: last.left(), top: last.top(), w: last.width(), step: 0.0, n: 1 };
                let live = dealt && !answer.over && chair.hands.get(h).is_some_and(|h| !h.done);
                let name = if split { format!("{}'s hand {}", face.pal, h + 1) } else { format!("{} has", face.pal) };
                labels::total_badge(ui, p, &of_these, &here, live, faded, &name);
            }
            show.scene.look = mine;
        }

        // The buddy, the name, and what goes on.
        let full = answer.seats.iter().all(|c| !c.key.is_empty() && !c.show && !c.gone);
        let foot = feet(p, slot, full);
        if let Some(d) = &face.buddy {
            let size = p.pick(96.0, 62.0);
            let came = gain.and_then(|_| chair.way(super::says::round_unit(answer, chair)));
            let won = came.filter(|w| *w > 0).map(|_| show.won_since(answer.round));
            self.buddy(ui, d, i, chair, foot + vec2(0.0, 0.05 * size), 0.76 * size, matches!(slot, Some(0 | 1)), won.flatten(), None, None);
            self.look_at_the_winner(ui, won.flatten(), foot - vec2(0.0, 0.4 * size));
        }
        let fade = |c: Color32| if dim { c.gamma_multiply(0.55) } else { c };
        let room = self.label_room(foot.x);
        // Under the paws, which reach a little past the feet.
        let y = foot.y + p.pick(8.0, 4.0);
        let (big, little) = (p.pick(14.0, 12.0), p.pick(13.0, 11.0));
        let reach = p.name_reach(slot, y + big * 0.65, big * 1.3);
        self.name(ui, face, pos2(foot.x, y + big * 0.65), reach, fade(if playing { kit::pal::mint() } else { kit::pal::warm_white() }), i);
        // Buddy and name open the friend's card.
        if face.named && answer.me != Some(i) {
            let size = p.len(p.pick(96.0, 62.0));
            let under = p.at(pos2(foot.x, y + big * 1.3));
            let whole = Rect::from_min_max(p.at(foot) - vec2(size * 0.4, size * 0.8), pos2(p.at(foot).x + size * 0.4, under.y));
            lineup::opens_card(ui, whole, &chair.key, &face.owner);
        }

        let mut lines = on_it(chair, gain, None);
        // With cards out: ready or still picking, never what was picked.
        if !self.bare && gain.is_none() && !counts.is_empty() {
            let bet = if p.small && chair.bet > 0 { format!(", {}", amounts(chair, self.bare)(chair.bet.into())) } else { String::new() };
            lines = vec![match () {
                _ if chair.away => ("Away".to_owned(), kit::pal::muted()),
                _ if playing => ("playing".to_owned(), kit::pal::mint()),
                _ if dealt && chair.ready => (format!("ready{bet}"), kit::pal::mint()),
                _ => (format!("in{bet}"), kit::pal::muted()),
            }];
        }
        let mut y = y + big * 1.3 + little * 0.65;
        for (words, color) in lines.iter().filter(|l| !l.0.is_empty()) {
            let r = write(ui, p, foot.x, y, room, words, &sans(p, little), fade(*color));
            top::named(ui, r, &format!("{}: {words}", face.pal));
            y += little * 1.3;
        }
        // Their turn's clock under them.
        if let Some(part) = self.clock.filter(|_| playing) {
            let size = p.pick(vec2(72.0, 5.0), vec2(52.0, 4.0));
            let bar = Rect::from_min_size(pos2(foot.x - size.x / 2.0, foot.y + p.pick(45.0, 35.5)), size);
            labels::clock(ui, p, bar, part, &format!("{}'s clock", face.pal));
        }
    }

    /// The words under a friend: as wide as drawn, or what the page's edge
    /// leaves.
    fn label_room(&self, x: f32) -> f32 {
        (2.0 * x.min(self.places.vw - x) - 8.0).min(110.0)
    }

    /// A friend's name between `reach`, with today's rank before it where all
    /// of it fits.
    fn name(&self, ui: &egui::Ui, face: &Face, middle: Pos2, reach: (f32, f32), color: Color32, seat: usize) {
        let p = &self.places;
        let painter = ui.painter();
        let font = text_strong(p.font(p.pick(15.0, 12.5)));
        let room_at = p.len(self.label_room(middle.x).min(reach.1 - reach.0));
        let name = painter.layout_no_wrap(face.pal.clone(), font.clone(), color);
        let tag_high = p.len(p.pick(16.0, 13.0)).max(11.0);
        let rank = face.standing.as_ref().map_or(0.0, |st| levels::rank_tag_width(painter, tag_high, st) + 3.0);
        // A long rank tag gives way to the name.
        let rank = if rank + name.size().x > room_at { 0.0 } else { rank };
        let mark = face.standing.as_ref().zip(face.buddy.as_ref().filter(|_| face.named)).map(|(st, d)| levels::rank_mark(painter, d.branch(), st, font.clone(), color));
        let mark = mark.filter(|m| rank + m.width() + name.size().x <= room_at);
        let before = mark.as_ref().map_or(0.0, levels::RankMark::width);
        let left_of = room_at - rank - before;
        let wide = rank + before + left_of.min(name.size().x);
        // Never onto the rim or a ring: a long name moves in from it.
        let (left, right) = (p.at(pos2(reach.0, middle.y)).x, p.at(pos2(reach.1, middle.y)).x);
        let mut start = p.at(middle) - vec2(wide / 2.0, 0.0);
        start.x = start.x.min(right - wide).max(left);
        if let Some(standing) = face.standing.as_ref().filter(|_| rank > 0.0) {
            levels::rank_tag(painter, start, tag_high, standing, face.buddy.as_ref().map(Dressed::branch));
        }
        let bar = mark.and_then(|m| m.paint(painter, start + vec2(rank, 0.0)));
        levels::classified_hover(ui, bar);
        kit::paint::text_elided(painter, start + vec2(rank + before, 0.0), &face.pal, font, color, left_of);
        // Whose it is: told to who asks. A friend's is in `opens_card`.
        if !face.named {
            let whole = Rect::from_center_size(p.at(middle), vec2(room_at, name.size().y));
            ui.interact(whole, ui.scope_id().with(("whose", seat)), Sense::hover()).tip(&face.owner);
        }
    }

    /// Your buddy at the left, where it stands while there is room for it.
    /// `own`: what it does by itself (`full_table::emotes`).
    pub fn my_buddy(&self, ui: &egui::Ui, answer: &Answer, face: Option<&Face>, won: Option<f64>, own: Option<Own>, hop: Option<(f32, f64)>) {
        let p = &self.places;
        let Some((seat, chair)) = answer.me.zip(answer.mine()) else { return };
        let Some(d) = face.and_then(|f| f.buddy.as_ref()) else { return };
        let (foot, size) = p.me(true);
        let (at, long) = (p.at(foot), p.len(size));
        let held = lineup::your_buddy(ui, Rect::from_min_max(at - vec2(long * 0.4, long * 0.8), pos2(at.x + long * 0.4, at.y)), self.moves);
        self.buddy_at(ui, d, seat, chair, foot, size, true, won, own, hop, held);
        self.look_at_the_winner(ui, won, foot - vec2(0.0, 0.4 * size));
    }

    /// Your hand, or your hands, the largest thing on the table.
    pub fn my_hands(&self, ui: &egui::Ui, show: &mut show::Show, answer: &Answer) {
        let p = &self.places;
        let Some((seat, chair)) = answer.me.zip(answer.mine()) else { return };
        let laid = &self.cloth.hands[seat];
        if self.bare || laid.iter().all(Vec::is_empty) {
            return;
        }
        let of = laid.len();
        let lies = self.cloth.lies(answer, seat);
        let dealt = matches!(answer.phase, Phase::Asking | Phase::Picking);
        for (h, cards) in laid.iter().enumerate() {
            let at = show::my_hand(h, of);
            let turn = dealt && !answer.over && lies && chair.active() == Some(h);
            let dim = of > 1 && dealt && !turn;
            let fan = p.hand_fan(at, cards.len());
            let mut here = Vec::new();
            for (i, (card, id)) in cards.iter().zip(&self.cloth.ids[seat][h]).enumerate() {
                if show.scene.hand_card(ui.painter(), p, Spot::Hand(at), i, (self.cloth.round, seat, 1, *id as usize), p.card(at, cards.len(), i), Some(*card), dim, Cover::of(&fan, i)) {
                    here.push(*card);
                }
            }
            if cards.is_empty() {
                continue;
            }
            let live = dealt && !answer.over && chair.hands.get(h).is_some_and(|h| !h.done);
            let name = if of == 1 { "You have".to_owned() } else { format!("Hand {}", h + 1) };
            labels::total_badge(ui, p, &show.scene.leaning(Spot::Hand(at), &fan), &here, live, dim, &name);
        }
    }

    /// The rings your chips lie in, under them.
    pub fn my_rings(&self, ui: &egui::Ui, answer: &Answer) {
        let Some((seat, chair)) = answer.me.zip(answer.mine()) else { return };
        let laid = &self.cloth.hands[seat];
        if self.bare || !self.chips || laid.iter().all(Vec::is_empty) {
            return;
        }
        let dealt = matches!(answer.phase, Phase::Asking | Phase::Picking) && !answer.over && self.cloth.lies(answer, seat);
        for h in 0..laid.len() {
            let turn = dealt && chair.active() == Some(h) && !chair.ready && !chair.asks;
            let name = format!("Middle bet circle {}", amounts_of(chair)(chair.bet.into()));
            spot::hand_ring(ui, &self.places, show::my_hand(h, laid.len()), turn, &name);
        }
    }

    /// The moves (insurance or even money first), the same at both tables.
    /// `open`: they can be pressed now. `can`: the rules would take this; a
    /// move they wouldn't isn't drawn.
    pub fn move_row(&self, ui: &mut egui::Ui, round: &Round, asking: bool, words: &MoveWords, open: bool, can: impl Fn(Play) -> bool) -> Option<Play> {
        let p = &self.places;
        let mut play = None;
        if asking {
            let even = round.even_money();
            let (name, under, what) = if even { ("Even money", &words.even, Play::EvenMoney) } else { ("Insurance", &words.cost, Play::Insure) };
            // Over Hit and Stand, which stay where they are.
            rack::resting_keys(ui, p);
            // Turned off: "No thanks" answers itself, once the cards are down.
            // The caller sends it only once.
            if ft_insure::get(ui.ctx()).skip && can(Play::Decline) {
                return open.then_some(Play::Decline);
            }
            let [no, offer] = p.answers();
            if can(Play::Decline) && rack::answer_button(ui, p, no, "No thanks", "", open, false) {
                play = Some(Play::Decline);
            }
            if rack::answer_button(ui, p, offer, name, under, open && can(what), true) {
                play = Some(what);
            }
            if let Some(play) = play {
                ft_insure::answered(ui.ctx(), play != Play::Decline);
            }
            if ft_insure::offers(ui.ctx()) && can(Play::Decline) && rack::stop_button(ui, p, open) {
                ft_insure::switch(ui.ctx(), true);
                play = Some(Play::Decline);
            }
        } else {
            let offered = [(Move::Double, "Double", Play::Double), (Move::Hit, "Hit", Play::Hit), (Move::Stand, "Stand", Play::Stand), (Move::Split, "Split", Play::Split), (Move::Surrender, "Surrender", Play::Surrender)];
            let offered: Vec<_> = offered.into_iter().filter(|o| can(o.2)).collect();
            let kinds: Vec<Move> = offered.iter().map(|o| o.0).collect();
            let slid = rack::slid_moves(ui, p, &kinds, self.moves);
            for ((which, name, what), rect) in offered.iter().zip(slid) {
                if rack::move_button(ui, p, rect, *which, name, kinds.contains(&Move::Split), open) && !rack::slid_under(ui, p, *which) {
                    play = Some(*what);
                }
            }
        }
        play
    }

    /// What is being waited for, where the moves would be.
    pub fn waiting(&self, ui: &egui::Ui, words: &str) {
        let p = &self.places;
        paragraph(ui, p, p.cx, p.act + p.pick(20.0, 10.0), p.pick(640.0, 540.0), words, kit::pal::text());
    }
}

/// An amount of this chair's chips as it is written: in its village's shells,
/// or the chips themselves when it plays for fun.
pub(super) fn amounts(chair: &Chair, bare: bool) -> impl Fn(u64) -> String {
    let unit = if bare || chair.bet > 0 { chair.unit } else { chair.past_unit };
    let fun = chair.fun;
    move |chips: u64| if fun { chips.to_string() } else { rules::in_shells(chips, unit).short() }
}

/// The same for your own chips, in a hand or waiting for one.
pub(super) fn amounts_of(chair: &Chair) -> impl Fn(u64) -> String {
    amounts(chair, false)
}

/// What the two answers to his ace say they cost or give.
pub(super) struct MoveWords {
    /// Under "Insurance".
    pub cost: String,
    /// Under "Even money".
    pub even: String,
}
