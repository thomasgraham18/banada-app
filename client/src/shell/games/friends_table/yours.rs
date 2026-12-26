//! Your part of the friends' table: chips and side bets, the moves, the
//! reactions, and looking on.

use crate::shell::games::cards::solo::show::exact_pile;
use super::*;
use crate::shell::games::full_table::{
    self as ft, pile_at, rack, sign,
    spot::{self, At, PlaceLook, TabLook},
    Draggable, Dropped, Nudge, Pile, Place as Ring, Spot, Width,
};
use bets::{No, Press};
use banada_core::odds::{by_the_book, Move};
use crate::games::by_book;

/// The third side bet of the site's round (an older site has King's Bounty).
fn third_of(answer: &Answer) -> SideKind {
    answer.third.unwrap_or(SideKind::Bounty)
}

/// The side bets on the felt: each and its whole rule.
fn side_tabs(third: SideKind) -> [(SideKind, String); 3] {
    SideKind::slots(third).map(|kind| (kind, format!("{}: {}", kind.name(), cards::side_rule(kind))))
}

/// The press a chip dropped on a spot makes.
fn press_at(at: At) -> Press {
    match at {
        At::Ring => Press::Spot,
        At::Tab(i) => Press::Side(i.into()),
    }
}

impl FriendsTable {
    /// Buddy, cards, chips, and what you can do.
    pub(super) fn mine(&mut self, ui: &mut egui::Ui, felt: &Felt, desk: &mut Desk, answer: &Answer, faces: &[Option<Face>], time: f64) {
        let Some((seat, chair)) = answer.me.zip(answer.mine()) else { return };
        let p = felt.places;
        let cloth = felt.cloth;
        let busy = cloth.busy(answer);
        let dealt = matches!(answer.phase, Phase::Asking | Phase::Picking);
        let ended = !felt.bare && answer.over && !busy;
        let won = ended && chair.way(super::says::round_unit(answer, chair)).is_some_and(|w| w > 0);
        let happy = if won { self.anim.mine_happy(answer.round) } else { None };
        // Its own answer to how the round went, as at solo's table: once the
        // result has landed, and for a win once its chips are counted.
        let own = faces[seat].as_ref().and_then(|f| f.buddy.as_ref()).filter(|_| desk.moves).map(|d| {
            use crate::shell::games::full_table::emotes::{lively, Ended};
            let blackjack = chair.hands.iter().any(|h| matches!(h.outcome, Some(Outcome::Blackjack | Outcome::EvenMoney)));
            let how = match chair.way(super::says::round_unit(answer, chair)).filter(|_| ended) {
                Some(g) if g > 0 && happy.is_some_and(|since| time >= since) => Some(if blackjack || chair.hands.len() > 1 { Ended::Big } else { Ended::Won }),
                Some(g) if g < 0 => Some(Ended::Lost),
                _ => None,
            };
            if let Some(how) = how {
                self.emotes.react(d, how, answer.round, time);
            }
            if dealt && !ended {
                // Cards are coming: it stands for them.
                self.emotes.stop();
            }
            felt::Own { emote: self.emotes.does(ui, d, time), calm: dealt || !lively(d.buddy.temper, time) }
        });
        // Its own move takes the place of the plain happy one.
        let happy = happy.filter(|_| own.is_none_or(|o| o.emote.is_none()) && !self.emotes.moving());
        felt.my_buddy(ui, answer, faces[seat].as_ref(), happy, own, self.anim.scene.hop());
        if felt.bare {
            if chair.bet == 0 {
                self.bets(ui, felt, desk, answer, time);
            } else {
                self.in_for(ui, felt, answer, chair);
            }
            let sides = if chair.bet == 0 { self.bet.sides } else { words::side_chips(&chair.sides) };
            self.burn(ui, felt, answer, chair, false, answer.side_bets.then_some(sides[1] > 0));
            self.reactions(ui, &p, time);
            return;
        }
        // The chips and the fire on them first: no flame covers a card.
        felt.my_rings(ui, answer);
        let named = self.stakes_of_mine(ui, felt, desk, answer, chair, ended);
        self.burn(ui, felt, answer, chair, ended, named.then_some(true));
        felt.my_hands(ui, &mut self.anim, answer);
        self.said_of_mine(ui, felt, answer, chair, ended);
        self.reactions(ui, &p, time);

        if dealt && !answer.over {
            if let Some((said, part, secs)) = self.clock(answer) {
                move_clock(ui, &p, part, &said);
                labels::clock_secs(ui, &p, p.move_clock(), secs);
            }
        }

        let waiting = self.pending.is_some() || self.service.posting();
        let rested = time - cloth.mine_at >= REST;
        if !rested {
            ui.ctx().request_repaint_after(Duration::from_secs_f64((REST - (time - cloth.mine_at)).max(0.0)));
        }
        // What the others are still to do.
        let slow: Vec<String> = answer
            .seats
            .iter()
            .zip(faces)
            .enumerate()
            .filter(|(i, (c, _))| *i != seat && !c.show && !c.away && !c.ready && (c.asks || answer.phase == Phase::Picking && c.active().is_some()))
            .filter_map(|(_, (_, f))| Some(f.as_ref()?.owner.clone()))
            .collect();
        let slow = if slow.is_empty() { String::new() } else { format!(" Waiting for {}.", words::listed(&slow)) };
        // (A side bet's big number stands where these words do.)
        let number = self.anim.scene.number_up();
        let say = |words: &str| {
            if !number {
                felt.waiting(ui, words);
            }
        };
        match answer.phase {
            Phase::Betting => {}
            Phase::Asking | Phase::Picking if chair.hands.is_empty() => say("You sit this one out. Bets open when the round ends."),
            Phase::Asking | Phase::Picking if chair.ready => say(&format!("Ready.{slow}")),
            Phase::Asking if !chair.asks => say(&format!("Waiting for the others.{slow}")),
            Phase::Picking if chair.active().is_none() => say(&format!("Your hand is done.{slow}")),
            Phase::Asking | Phase::Picking if cloth.lies(answer, seat) => self.picks(ui, felt, desk, answer, chair, !waiting && rested),
            _ => {}
        }
    }

    /// The fire on your chips, by what the table shows. A friend, their name,
    /// their time, their cards and their bet stay clear of it. `middle`: the middle side
    /// bet's name stands there, and whether chips do.
    fn burn(&mut self, ui: &egui::Ui, felt: &Felt, answer: &Answer, chair: &Chair, ended: bool, middle: Option<bool>) {
        let (p, cloth) = (&felt.places, felt.cloth);
        let sides: u32 = words::side_chips(&chair.sides).iter().sum();
        let (phase, riding) = if felt.bare {
            let down = if chair.bet > 0 { chair.bet + sides } else { self.bet.main + self.bet.sides.iter().sum::<u32>() };
            (ft::Phase::Bet, down)
        } else {
            let bet = if chair.bet > 0 { chair.bet } else { chair.past_bet };
            let hands: u32 = chair.hands.iter().map(|h| 1 + u32::from(h.doubled)).sum();
            // While a win is counted the round is not over for the fire.
            let phase = match () {
                () if ended && !self.anim.scene.counting() => ft::Phase::Result,
                () if ended => ft::Phase::Play,
                () if answer.over && (cloth.open || cloth.hushed()) => ft::Phase::Walrus,
                () => ft::Phase::Play,
            };
            (phase, bet * hands + sides + chair.insured)
        };
        for i in 0..4 {
            let (seat, k) = (p.seat(i), p.pick(1.0, 0.66));
            let cards = seat.cards + vec2(0.0, p.pick(31.0, 21.0));
            self.anim.scene.auras.keep_clear(p.at(cards), vec2(p.pick(76.0, 52.0), p.pick(46.0, 32.0)) * p.s);
            for (y, half) in [(-22.0, vec2(52.0, 58.0)), (30.0, vec2(72.0, 34.0))] {
                self.anim.scene.auras.keep_clear(p.at(seat.buddy + vec2(0.0, y * k)), half * p.len(k));
            }
        }
        let read = ft::Read {
            phase,
            round: answer.round,
            riding: if chair.fun { 0 } else { riding.into() },
            top: MAX_BET,
            drawn: cloth.walrus + usize::from(cloth.down),
            net: chair.way(super::says::round_unit(answer, chair)).filter(|_| phase == ft::Phase::Result).unwrap_or(0),
            wins: None,
        };
        self.anim.scene.burn(ui, p, &read);
        let c = if felt.bare { p.ring(Ring::Middle) } else { p.hand_ring(show::my_hand(0, chair.hands.len())) };
        if let Some(full) = middle {
            spot::name_over(ui.painter(), p, &self.anim.scene, c, 1, SideKind::slots(third_of(answer))[1].name(), full);
        }
    }

    /// Your chips under your hands, and a side bet that came in. True: the
    /// middle side bet lies there under its name.
    fn stakes_of_mine(&mut self, ui: &egui::Ui, felt: &Felt, desk: &Desk, answer: &Answer, chair: &Chair, ended: bool) -> bool {
        let p = &felt.places;
        let amount = felt::amounts_of(chair);
        let chips = |n: u32| amount(n.into());
        // The rare hand is called out over the count of this very round.
        let call = rare::called(desk.igloo.get(), &self.big.unsaid).map(|c| (c.name, c.under));
        let lying = self.anim.yours(answer, chair, felt.cloth, ended, call, &chips);
        if let Some(wait) = lying.wake {
            ui.ctx().request_repaint_after(Duration::from_secs_f64(wait.max(0.0)));
        }
        // What was won or lost is told once, as it begins to move.
        // (A counted win is told on its last hit, by `Show`.)
        if ended && self.anim.counted(answer.round).is_none() && self.cheered != answer.round {
            self.cheered = answer.round;
            if self.anim.watched() {
                self.anim.scene.play(match chair.way(super::says::round_unit(answer, chair)) {
                    Some(1..) => Clip::Groan,
                    _ => Clip::Nod,
                });
            }
        }
        let of = lying.hands.len();
        let (round, unit) = (words::round_of(chair, answer), super::says::round_unit(answer, chair));
        for (h, &n) in lying.hands.iter().enumerate() {
            let spot = Spot::Hand(show::my_hand(h, of));
            // A paid pile says the half chip that is in it.
            let exact = if chair.fun { None } else { exact_pile(&round, h, n, unit) };
            let say = |c: u64| exact.filter(|_| c == u64::from(n)).map_or_else(|| amount(c), |e| e.short());
            self.anim.scene.pile(ui.painter(), p, Pile::Hand(h as u8), n.into(), spot, Width::BET, &say, false);
            if n > 0 {
                let at = p.at(p.spot_at(spot));
                top::named(ui, Rect::from_center_size(at, vec2(1.0, 1.0) * p.len(30.0)), &format!("Your bet {}", say(n.into())));
            }
        }
        // The arcs with side bets, and their chips in them.
        if of > 0 && lying.sides.iter().any(|&n| n > 0) {
            let slots = SideKind::slots(third_of(answer));
            let kinds: [SideKind; 3] = std::array::from_fn(|i| chair.sides.iter().find(|s| s.kind.slot() == i).map_or(slots[i], |s| s.kind));
            let shown: [(Option<String>, String); 3] = std::array::from_fn(|i| {
                let won = lying.won[i].map(|won| format!("+{}", chips(won)));
                let says = match &won {
                    Some(won) => format!("{} side bet, {won}", kinds[i].name()),
                    None => format!("{} side bet, {}", kinds[i].name(), chips(lying.sides[i])),
                };
                (won, says)
            });
            let tabs: [TabLook; 3] = std::array::from_fn(|i| TabLook { kind: kinds[i], name: kinds[i].name(), says: &shown[i].1, chips: lying.sides[i], won: shown[i].0.as_deref() });
            spot::still_tabs(ui, p, show::my_hand(0, of), &tabs);
            spot::keep_won(&mut self.anim.scene, p, show::my_hand(0, of), &tabs);
        }
        for (i, &n) in lying.sides.iter().enumerate() {
            if n == 0 {
                continue;
            }
            let (spot, width) = show::Show::side_spot(i, of);
            self.anim.scene.pile(ui.painter(), p, Pile::Side(Ring::Middle, i as u8), n.into(), spot, width, &amount, false);
        }
        of > 0 && lying.sides[1] > 0 && lying.won[1].is_none()
    }

    /// What is said over your cards: insurance, and a side bet that came in.
    fn said_of_mine(&mut self, ui: &egui::Ui, felt: &Felt, answer: &Answer, chair: &Chair, ended: bool) {
        let p = &felt.places;
        let of = chair.hands.len();
        if chair.insured > 0 && !answer.over && of > 0 {
            let at = show::my_hand(0, of);
            let low = p.mine_y + p.mine_w * 1.4 - p.pick(13.0, 10.0);
            labels::tag(ui, p, pos2(p.hand_x(at), low), &format!("insured {}", insured_words(chair, answer)), labels::Tone::Even);
        }
        let now = self.anim.now();
        let numbered = self.anim.scene.number_up();
        if let Some((until, title, line)) = self.anim.called.clone().filter(|c| !ended && !numbered && now < c.0) {
            let head = labels::Head { shell: !chair.fun, ..labels::Head::new(title, line, labels::Tone::Win) };
            labels::headline(ui, p, &mut self.anim.scene, u64::MAX - answer.round, p.headline(), &head, false);
            if until.is_finite() {
                ui.ctx().request_repaint_after(Duration::from_secs_f64(until - now));
            }
        }
    }

    /// The bet is in: the chips on the table, and when the cards come.
    fn in_for(&mut self, ui: &mut egui::Ui, felt: &Felt, answer: &Answer, chair: &Chair) {
        let p = felt.places;
        let amount = felt::amounts(chair, true);
        let sides = words::side_chips(&chair.sides);
        let others = others_to_bet(answer);
        labels::title(ui, &p, if others { "Waiting for the others" } else { "The cards are on their way" });
        self.betting_clock(ui, &p, answer);
        self.ring(ui, &p, answer.side_bets.then(|| third_of(answer)), (chair.bet, sides), false);
        self.ring_chips(ui, &p, (chair.bet, sides), &amount);
        let beside: u32 = sides.iter().sum();
        // A bet for fun is no shells: no sign.
        if !chair.fun {
            let all = chair.bet + beside;
            sign::total(ui, &p, self.anim.scene.moves(), &amount(all.into()), all as f32 / CHIPS[0] as f32);
        }
        rack::coral(ui, &p, "Bet", if chair.fun { "you're in for fun, no shells move" } else { "you're in" }, false);
    }

    fn betting_clock(&self, ui: &egui::Ui, p: &Places, answer: &Answer) {
        if let Some((said, part, secs)) = self.clock(answer) {
            labels::clock(ui, p, p.bet_clock(), part, &said);
            // (Watching, the words about the seats stand there.)
            if answer.me.is_some() {
                labels::clock_secs(ui, p, p.bet_clock(), secs);
            }
        }
    }

    /// The clock's words and how much of it is left.
    pub(super) fn clock(&self, answer: &Answer) -> Option<(String, f32, u64)> {
        let left = self.service.left_ms();
        if left == 0 {
            return None;
        }
        let (title, all) = match answer.phase {
            Phase::Betting => ("Bets are open", BET_SECS),
            Phase::Asking => ("Insurance", ASK_SECS),
            _ => ("Everyone picks now", PICK_SECS),
        };
        // Cards still being laid have their own time, on top of the clock's.
        let part = (left as f32 / (all * 1000) as f32).min(1.0);
        let secs = left.div_ceil(1000).min(all);
        Some((format!("{title} · {secs} {}", if secs == 1 { "second" } else { "seconds" }), part, secs))
    }

    /// Your place: the ring with its tabs, and what lies on them. Returns what
    /// was clicked.
    fn ring(&mut self, ui: &mut egui::Ui, p: &Places, takes: Option<SideKind>, bet: (u32, [u32; 3]), enabled: bool) -> Option<At> {
        let (main, sides) = bet;
        let side = takes.map(side_tabs);
        let tabs = side.as_ref().map(|side| std::array::from_fn(|i| TabLook { kind: side[i].0, name: side[i].0.name(), says: &side[i].1, chips: sides[i], won: None }));
        let look = PlaceLook { name: "Your bet", empty: main == 0, tabs, enabled };
        spot::place(ui, p, &mut self.anim.scene, Ring::Middle, &look)
    }

    /// What lies in the ring and on the tabs.
    fn ring_chips(&mut self, ui: &egui::Ui, p: &Places, bet: (u32, [u32; 3]), amount: &dyn Fn(u64) -> String) {
        let scene = &mut self.anim.scene;
        scene.pile(ui.painter(), p, Pile::Bet(Ring::Middle), bet.0.into(), Spot::Bet(Ring::Middle), Width::BET, amount, false);
        for (i, &n) in bet.1.iter().enumerate() {
            let spot = Spot::Tab(Ring::Middle, i as u8);
            scene.pile(ui.painter(), p, Pile::Side(Ring::Middle, i as u8), n.into(), spot, Width::SIDE, amount, false);
        }
        if bet.0 > 0 {
            let beside: u32 = bet.1.iter().sum();
            let words = if beside == 0 { format!("In the ring {}", amount(bet.0.into())) } else { format!("In the ring {}, beside it {}", amount(bet.0.into()), amount(beside.into())) };
            top::named(ui, Rect::from_center_size(p.at(p.ring(Ring::Middle)), vec2(1.0, 1.0) * p.len(20.0)), &words);
        }
    }

    /// The betting screen: chips, Undo, Clear, ×2, Max, your ring, the coral
    /// Bet and "Play for fun".
    fn bets(&mut self, ui: &mut egui::Ui, felt: &Felt, desk: &mut Desk, answer: &Answer, time: f64) {
        let p = felt.places;
        let shells = desk.igloo.get().shells;
        let unit = economy::bet_unit(desk.igloo.get());
        let affords = rules::chips_in(shells, unit);
        // Something still held is about to be settled or given back. No bet on
        // a table that stopped answering: it may hold an earlier one.
        let free = desk.igloo.get().held.is_none() && self.pending.is_none() && !self.service.posting() && self.service.problem().is_none() && time - felt.cloth.at >= REST;
        if !free {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        if let Some(chair) = answer.mine().filter(|c| c.past_bet > 0 && !c.fun) {
            self.bet.remember(chair.past_bet, chair.past_unit);
        }
        self.bet.open(answer.round, unit, affords);
        let takes = answer.side_bets;
        if !takes {
            self.bet.sides = [0; 3];
        }
        self.anim.put_back(self.bet.main);
        let worth = |chips: u64| rules::in_shells(chips, unit).short();
        // The words wait for the old cards: they would be swept over them.
        if self.anim.scene.sweeping() {
            ui.ctx().request_repaint();
        } else {
            labels::title(ui, &p, "Place your bet");
            sign::total(ui, &p, self.anim.scene.moves(), &worth(self.bet.total().into()), self.bet.total() as f32 / CHIPS[0] as f32);
            self.betting_clock(ui, &p, answer);
            self.review.button(ui, &p);
        }

        let before = (self.bet.main, self.bet.sides);
        let mut press = None;
        let chips: [(String, String); CHIPS.len()] = std::array::from_fn(|i| {
            let face = worth(CHIPS[i].into());
            (format!("Add {face} shells to the bet"), face)
        });
        let chips: [rack::RackChip; CHIPS.len()] = std::array::from_fn(|i| rack::RackChip { label: &chips[i].1, name: &chips[i].0, near: rack::near(affords.saturating_sub(self.bet.total()).into(), CHIPS[i]) });
        match rack::rack(ui, &p, &mut self.anim.scene, &chips, self.bet.lit(), free) {
            Some(rack::Racked::Pick(i)) => press = Some((Press::Chip(i), Spot::Rack(i as u8))),
            Some(rack::Racked::Again(i)) => press = Some((Press::Spot, Spot::Rack(i as u8))),
            Some(rack::Racked::Side(chip, side)) if takes => press = Some((Press::Quick(side, chip), Spot::Rack(chip as u8))),
            _ => {}
        }
        let most = self.bet.most(affords);
        let room = most.saturating_sub(self.bet.main);
        let spare = affords.saturating_sub(self.bet.total());
        let doubles = self.bet.main > 0 && self.bet.main <= room.min(spare);
        let can_max = self.bet.can_max(affords, takes);
        let enabled = [self.bet.can_undo(), self.bet.total() > 0, doubles, can_max].map(|e| e && free);
        let why_double = match () {
            _ if self.bet.main == 0 => "",
            _ if self.bet.main * 2 > MAX_BET => "at the top",
            _ if self.bet.main > spare => "too few",
            _ => "",
        };
        let why_max = match () {
            _ if spare < MIN_BET => "too few",
            _ if can_max => "",
            _ => "at the top",
        };
        let max_name = format!("The most: {}", worth(most.into()));
        match rack::rack_buttons(ui, &p, &rack::RackButtons { enabled, double_name: "Double your bet", max_name: &max_name, whys: [why_double, why_max] }) {
            Some(0) => press = Some((Press::Undo, Spot::RackMiddle)),
            Some(1) => press = Some((Press::Clear, Spot::RackMiddle)),
            Some(2) => press = Some((Press::Double, Spot::Double)),
            Some(_) => press = Some((Press::Max(takes), Spot::Max)),
            None => {}
        }
        match self.ring(ui, &p, takes.then(|| third_of(answer)), before, free) {
            Some(At::Ring) => press = Some((Press::Spot, Spot::Rack(self.bet.picked as u8))),
            Some(At::Tab(i)) => press = Some((Press::Side(i.into()), Spot::Rack(self.bet.picked as u8))),
            None => {}
        }
        // Dragging: a chip from the rack to a spot, or a bet off the table.
        let mut spots = vec![(Ring::Middle, At::Ring)];
        let mut lies = vec![(Ring::Middle, At::Ring, u64::from(before.0))];
        if takes {
            spots.extend((0..3u8).map(|i| (Ring::Middle, At::Tab(i))));
            lies.extend((0..3u8).map(|i| (Ring::Middle, At::Tab(i), u64::from(before.1[usize::from(i)]))));
        }
        let taking = |chip: usize| {
            let takes = |&(_, at): &(Ring, At)| {
                let mut tried = self.bet.clone();
                (tried.picked, tried.up) = (chip, true);
                tried.press(press_at(at), affords).is_ok()
            };
            spots.iter().copied().filter(takes).collect()
        };
        let labels: Vec<&str> = chips.iter().map(|c| c.label).collect();
        let look = Draggable { open: free, labels: &labels, bets: &lies, takes: &taking, spots: &spots, tips: true };
        let away = self.anim.scene.clicked_away(ui, &p, CHIPS.len(), &spots);
        // What lay there before what is dragged off.
        let mut was = before;
        match self.anim.scene.drag(ui, &p, &look) {
            Some(Dropped::Refused { chip, at, .. }) => {
                (self.bet.picked, self.bet.up) = (chip, true);
                self.refuse(press_at(at), &worth);
            }
            Some(Dropped::Put { chip, at, from, .. }) => {
                (self.bet.picked, self.bet.up) = (chip, true);
                press = Some((press_at(at), from));
            }
            Some(Dropped::Tip { chip, from }) => self.tip(ui, &p, desk, CHIPS[chip.min(CHIPS.len() - 1)], Some(from), time),
            Some(Dropped::Off { place, at, from }) => {
                let side = match at {
                    At::Ring => None,
                    At::Tab(i) => Some(usize::from(i)),
                };
                let (pile, _, width) = pile_at(place, at);
                let held = side.map_or(was.0, |i| was.1[i]);
                self.anim.scene.taken_from(pile, from, width, held.into());
                // (Its own chips are on their way already.)
                match side {
                    None => was.0 = 0,
                    Some(i) => was.1[i] = 0,
                }
                self.bet.take_off(side);
                self.anim.pressed(was, (self.bet.main, self.bet.sides), from);
                ui.ctx().request_repaint();
            }
            Some(Dropped::Peel { at, chip, .. }) => {
                let side = match at {
                    At::Ring => None,
                    At::Tab(i) => Some(usize::from(i)),
                };
                self.bet.peel(side, chip);
                self.anim.pressed(before, (self.bet.main, self.bet.sides), Spot::RackMiddle);
                ui.ctx().request_repaint();
            }
            None => {}
        }
        if away {
            self.bet.up = false;
        }
        if let Some((what, from)) = press {
            let done = self.bet.press(what, affords);
            if done.is_err() {
                self.refuse(what, &worth);
            }
            match done {
                Ok(()) => self.anim.pressed(before, (self.bet.main, self.bet.sides), from),
                Err(No::Bet) => self.anim.scene.nudge(Nudge::Pile(Pile::Bet(Ring::Middle))),
                Err(No::Side(i)) => {
                    self.anim.scene.nudge(Nudge::Label(i as u8));
                    self.anim.scene.nudge(Nudge::Pile(Pile::Side(Ring::Middle, i as u8)));
                }
            }
            ui.ctx().request_repaint();
        }
        let now = (self.bet.main, self.bet.sides);
        self.ring_chips(ui, &p, now, &worth);
        self.on_ring = self.bet.total();

        let (n, beside) = (self.bet.main, self.bet.sides.iter().sum::<u32>());
        let fun = if n < MIN_BET { FUN_BET } else { n };
        let coral = p.coral();
        let rect = Rect::from_min_size(pos2(coral.right() + p.pick(14.0, 10.0), coral.top() + p.pick(6.0, 3.0)), vec2(p.pick(150.0, 120.0), coral.height() - p.pick(12.0, 6.0)));
        if rack::door_button(ui, &p, rect, "Play for fun", "no shells", free) {
            self.on_ring = 0;
            self.place(ui, desk, answer, fun, [0; 3], true);
            return;
        }
        let limits = format!("bet {} to {}", worth(MIN_BET.into()), worth(MAX_BET.into()));
        let under = match () {
            _ if n == 0 => "",
            _ if affords < MIN_BET || affords < n + beside => "not enough shells",
            _ if n < MIN_BET => limits.as_str(),
            _ => "",
        };
        let can = free && n >= MIN_BET && n + beside <= affords;
        // Nothing down: Repeat stands where Bet goes.
        if let Some((main, sides)) = self.bet.again().filter(|_| self.bet.total() == 0) {
            let sides = if takes { sides } else { [0; 3] };
            let need = main + sides.iter().sum::<u32>();
            let enough = need <= affords;
            let under = if enough { "" } else { "not enough shells" };
            if !free && rack::repeat_typed(ui) {
                self.bet.again = true;
            }
            let queued = free && std::mem::take(&mut self.bet.again) && enough;
            if (rack::go(ui, &p, "Repeat", under, self.bet.up, free && enough) || queued) && self.bet.press(Press::Repeat(main, sides), affords).is_ok() {
                self.anim.pressed((0, [0; 3]), (main, sides), Spot::Purse);
                ui.ctx().request_repaint();
            }
        } else {
            self.bet.again = false;
            if rack::go(ui, &p, "Bet", under, self.bet.up, can) {
                let sides = self.bet.sides;
                self.bet.placed(n);
                self.on_ring = 0;
                self.place(ui, desk, answer, n, sides, false);
            }
        }
    }

    /// Say on the spot why `what` put nothing there.
    fn refuse(&mut self, what: Press, worth: &dyn Fn(u64) -> String) {
        let at = match what {
            Press::Side(i) | Press::Quick(i, _) => Spot::Tab(Ring::Middle, i as u8),
            _ => Spot::Bet(Ring::Middle),
        };
        let words = self.bet.why(what).words(&worth(MAX_BET.into()), &worth(rules::SIDE_MAX.into()));
        self.anim.scene.refuse(at, words);
    }

    /// Put a bet down: held and saved first, sent by `poll`.
    pub(super) fn place(&mut self, ui: &egui::Ui, desk: &mut Desk, answer: &Answer, amount: u32, sides: [u32; 3], fun: bool) {
        let round = answer.round;
        let all = amount + sides.iter().sum::<u32>();
        if desk.igloo.update(|i| economy::table_bet(i, round, all, fun)) {
            // This PC's share of the shuffle, picked after seeing the seal.
            let mut bytes = [0; 8];
            let salt = getrandom::fill(&mut bytes).map_or(0, |()| u64::from_le_bytes(bytes));
            // Without a seal or a salt of our own, nothing is claimed.
            self.promise = answer.seal.zip(answer.me).filter(|_| salt != 0).map(|(seal, seat)| Promise { round, seal, seat: seat as u8, bet: amount, salt });
            let unit = desk.igloo.get().held.map_or(Shells::ZERO, |h| h.unit);
            let third = (sides[2] > 0).then(|| third_of(answer));
            let ask = Ask::Bet { round, amount, fun, salt, unit, sides, third, halves: !fun };
            self.review.clear();
            self.pending = Some(Pending { ask, more: if fun { 0 } else { all }, halves: 0 });
            ui.ctx().request_repaint();
        }
    }

    fn picks(&mut self, ui: &mut egui::Ui, felt: &Felt, desk: &mut Desk, answer: &Answer, chair: &Chair, ready: bool) {
        // Only the PC that holds the bet puts more on it.
        let save = desk.igloo.get();
        let mine = save.held.filter(|h| h.round == answer.round && h.shells > 0);
        let shells = mine.map_or(0, |h| rules::chips_in(save.shells, h.unit));
        let unit = mine.map_or(chair.unit, |h| h.unit);
        let round = words::round_of(chair, answer);
        // Insurance on an odd bet takes half a chip besides its whole ones.
        let halves = if round.insurance().is_some() { round.insurance_halves() } else { 0 };
        let insuring = mine.map_or(shells, |h| rules::chips_in(save.shells.saturating_sub(rules::half_chip(h.unit).times(halves.into())), h.unit));
        let can = |play| answer.can(play, if play == Play::Insure { insuring } else { shells });
        let said = move_words(chair, &round, unit);
        if ready && rack::ask_button(ui, &felt.places, answer.phase != Phase::Asking) {
            self.ask(desk, answer, &round, can(Play::Double), can(Play::Split), can(Play::Surrender));
        }
        let play = felt.move_row(ui, &round, answer.phase == Phase::Asking, &said, ready, can);
        let Some(play) = play else { return };
        if answer.phase == Phase::Asking && ft::insure::get(ui.ctx()).skip {
            // Once; again only if the site still asks a while later.
            let (now, key) = (ui.input(|i| i.time), (answer.round, answer.beat));
            if self.unasked.is_some_and(|(k, at)| k == key && now - at < 3.0) {
                ui.ctx().request_repaint_after(Duration::from_secs(1));
                return;
            }
            self.unasked = Some((key, now));
        }
        let judged = match play {
            Play::Decline => Some(Judged::ace(Did::Refused)),
            Play::Insure => Some(Judged::ace(Did::Insurance)),
            Play::EvenMoney => Some(Judged::ace(Did::EvenMoney)),
            _ => round.active().and_then(|h| {
                let did = match play {
                    Play::Double => Move::Double,
                    Play::Hit => Move::Hit,
                    Play::Stand => Move::Stand,
                    Play::Split => Move::Split,
                    _ => Move::Surrender,
                };
                Some(Judged::turn(&round.hands[h].cards, *round.dealer.first()?, can(Play::Double), can(Play::Split), can(Play::Surrender), did))
            }),
        };
        if let Some(judged) = judged {
            self.seen.push(Seen::Pick((answer.round, answer.beat), judged));
            self.review.note(Some(answer.beat.into()), judged);
            desk.igloo.update(|i| by_book::picked(i, answer.round, answer.beat, judged.right(), judged.moved()));
        }
        let ask = Ask::Pick { round: answer.round, beat: answer.beat, play };
        let more = match play {
            Play::Double | Play::Split => chair.bet,
            Play::Insure => round.insurance().unwrap_or(0),
            _ => 0,
        };
        if more == 0 || chair.fun {
            self.service.send(ask);
        } else {
            let halves = if play == Play::Insure { halves } else { 0 };
            if desk.igloo.update(|i| economy::table_more(i, answer.round, more, halves)) {
                self.pending = Some(Pending { ask, more, halves });
            }
        }
        ui.ctx().request_repaint();
    }

    /// Mr. Walrus answers by the book. The hand counts as before, but the
    /// little pay for playing by the book isn't for one he was asked about.
    fn ask(&mut self, desk: &mut Desk, answer: &Answer, round: &Round, double: bool, split: bool, surrender: bool) {
        let words = if answer.phase == Phase::Asking {
            "No thanks, if it were me."
        } else {
            let (Some(hand), Some(&up)) = (round.active().and_then(|h| round.hands.get(h)), round.dealer.first()) else { return };
            match by_the_book(&hand.cards, up, double, split, surrender) {
                Move::Hit => "I’d take a card.",
                Move::Stand => "I’d stand.",
                Move::Double => "I’d double.",
                Move::Split => "Split those.",
                Move::Surrender => "I’d surrender.",
            }
        };
        self.asked = Some((answer.round, answer.beat.into(), words));
        self.anim.scene.play(Clip::Nod);
        desk.igloo.update(|i| by_book::asked_at_table(i, answer.round));
    }

    /// The tip button: between rounds and while the others play.
    pub(super) fn tips(&mut self, ui: &mut egui::Ui, felt: &Felt, desk: &mut Desk, answer: &Answer, time: f64) {
        let mine_to_pick = answer.mine().is_some_and(|c| show::to_pick(answer, c));
        if answer.me.is_none() || mine_to_pick && !answer.over && !felt.bare {
            return;
        }
        let p = felt.places;
        let unit = economy::bet_unit(desk.igloo.get());
        let chips = CHIPS[if self.bet.up { self.bet.picked.min(CHIPS.len() - 1) } else { 0 }];
        if rack::tip_button(ui, &p, &rules::in_shells(chips.into(), unit).short()).clicked() {
            self.tip(ui, &p, desk, chips, None, time);
        }
    }

    /// Tip Mr. Walrus `chips`: shells spent, never more than are to be seen.
    /// No card, bet or odds is touched.
    fn tip(&mut self, ui: &egui::Ui, p: &Places, desk: &mut Desk, chips: u32, from: Option<Spot>, time: f64) {
        let save = desk.igloo.get();
        let unit = economy::bet_unit(save);
        let shells = rules::in_shells(chips.into(), unit);
        // What lies in your ring is spoken for.
        let ring = rules::in_shells(self.on_ring.into(), unit);
        let seen = save.shells.saturating_sub(ring);
        if shells > seen || !desk.igloo.update(|s| economy::tip(s, shells)) {
            self.anim.scene.refuse(Spot::Walrus, "Not enough shells for that tip".to_owned());
            return;
        }
        if let Some(purse) = &mut self.purse {
            *purse = purse.saturating_sub(shells);
        }
        let at = from.unwrap_or_else(|| {
            let c = p.tip().center();
            Spot::Held(c.x.round() as i32, c.y.round() as i32)
        });
        let to = Spot::Held(p.cx.round() as i32, (p.yb - p.pick(40.0, 26.0)).round() as i32);
        let now = self.anim.now();
        let d = p.rack_d;
        self.anim.scene.flights.fly(crate::shell::games::full_table::Flight::new(chips.into(), at, to, now).widths(Width::both(d * 0.7), Width::both(d * 0.55)).ms(520.0));
        self.anim.scene.play(Clip::Pleased);
        // A chuckle, a bigger one for a big tip.
        self.thanks = Some(if let Some(words) = voices::tipped(time) {
            (words, time + 2.7)
        } else if chips >= 50 {
            ("Ho ho ho! Too kind.", time + 2.7)
        } else {
            ("Heh heh.", time + 1.9)
        });
        ui.ctx().request_repaint();
    }

    /// "React", and the four it opens.
    fn reactions(&mut self, ui: &mut egui::Ui, p: &Places, time: f64) {
        let wait = self.reacted + REACT_EVERY_MS as f64 / 1000.0 - time;
        if wait > 0.0 {
            ui.ctx().request_repaint_after(Duration::from_secs_f64(wait));
        }
        // Left of the small keys, clear of the rack, the moves and the near
        // friend.
        let rect = p.react();
        let (w, h) = (rect.width(), rect.height());
        // One column straight up from the button: beside it lie Undo and Clear.
        // A narrow, tall table has a friend up there, and room at its right.
        let (gap, across) = (p.pick(4.0, 3.0), p.narrow() && p.tall());
        let choice = |i: usize| {
            let by = if across { vec2((w + gap) * (i % 2) as f32 + w + gap * 5.0, (h + gap) * ((i / 2) as f32 - 1.0)) } else { vec2(0.0, (i as f32 - 4.0) * (h + gap)) };
            rect.translate(by)
        };
        if self.reacting {
            // They stand over what lies there, on a panel of their own.
            let all = choice(0).union(choice(3));
            let mut around = if across { all } else { all.union(rect) }.expand(p.pick(9.0, 7.0));
            // A key's edge hangs under its place.
            around.max.y += rack::KEY_EDGE;
            let panel = p.area(around);
            ui.interact(panel, ui.scope_id().with("reactions"), Sense::click());
            ui.painter().rect(panel, p.len(12.0), egui::Color32::from_rgb(0x07, 0x0b, 0x1f), egui::Stroke::new(p.len(1.5), kit::pal::muted()), egui::StrokeKind::Inside);
            let ours = panel.union(p.area(rect));
            let beside = ui.input(|i| i.pointer.primary_pressed() && i.pointer.interact_pos().is_some_and(|at| !ours.contains(at)));
            if beside || rack::typed(ui, egui::Key::Escape) {
                self.reacting = false;
                ui.ctx().request_repaint();
            }
        }
        if rack::out_button(ui, p, rect, "React", "React", wait <= 0.0) {
            self.reacting = !self.reacting;
            ui.ctx().request_repaint();
        }
        if !self.reacting {
            return;
        }
        let whats = [("Cheer", "Cheer", Emote::Cheer), ("Gasp", "Gasp", Emote::Gasp), ("Laugh", "Laugh", Emote::Laugh), ("Facepalm", "Oh no", Emote::Facepalm)];
        for (i, (name, face, what)) in whats.into_iter().enumerate() {
            if rack::out_button(ui, p, choice(i), face, name, wait <= 0.0) {
                self.service.send(Ask::React { what });
                (self.reacted, self.reacting) = (time, false);
                ui.ctx().request_repaint();
            }
        }
    }

    pub(super) fn watching(&mut self, ui: &mut egui::Ui, felt: &Felt, answer: &Answer, faces: &[Option<Face>]) -> Option<Nav> {
        let p = felt.places;
        let there: Vec<String> = answer.seats.iter().zip(faces).filter(|(c, _)| !c.show && !c.gone).filter_map(|(_, f)| Some(f.as_ref()?.owner.clone())).collect();
        let who = match there.len() {
            0 => "Nobody is at the table yet.".to_owned(),
            1 => format!("{} is at the table.", there[0]),
            _ => format!("{} are at the table.", words::listed(&there)),
        };
        if felt.bare {
            labels::title(ui, &p, "Bets are open");
            self.betting_clock(ui, &p, answer);
        } else if !answer.over {
            if let Some((said, part, secs)) = self.clock(answer) {
                move_clock(ui, &p, part, &said);
                labels::clock_secs(ui, &p, p.move_clock(), secs);
            }
        }
        let free = answer.seats.iter().any(|c| c.key.is_empty() || c.show || c.gone);
        let line = if free { who } else { format!("All five seats are taken. You can watch. {who}") };
        if felt.bare || !free {
            // Under the clock, where one runs.
            let under = if felt.bare || answer.over { 0.0 } else { p.move_clock().bottom() + p.pick(10.0, 8.0) };
            felt::paragraph(ui, &p, p.cx, (p.rack - p.pick(16.0, 14.0)).max(under), if felt.bare { p.pick(640.0, 520.0) } else { p.pick(600.0, 370.0) }, &line, kit::pal::text());
        }
        let coral = p.coral();
        let mut pot = Rect::from_min_size(pos2(coral.right() + p.pick(14.0, 10.0), coral.top()), vec2(p.pick(240.0, 170.0), coral.height()));
        if free {
            if rack::coral(ui, &p, "Take a seat", "and bet on the next round", !self.service.posting()) {
                self.service.send(Ask::Sit { seat: None });
                ui.ctx().request_repaint();
            }
        } else {
            pot = coral;
        }
        rack::door_button(ui, &p, pot, "Play for the pot", "ten rounds, for shells", true).then_some(Nav::Go(Page::GameNight))
    }
}

/// The thin clock over the moves.
pub(super) fn move_clock(ui: &egui::Ui, p: &Places, part: f32, said: &str) {
    let bar = p.move_clock();
    labels::clock(ui, p, bar, part, said);
}

fn move_words(chair: &Chair, round: &Round, unit: Shells) -> MoveWords {
    let show = |chips: u32| if chair.fun { chips.to_string() } else { rules::in_shells(chips.into(), unit).short() };
    MoveWords { cost: format!("{} more", halved(chair, round, unit, round.insurance().unwrap_or(0)).unwrap_or_else(|| show(round.insurance().unwrap_or(0)))), even: format!("take {} now", show(chair.bet)) }
}

/// Insurance's `chips` written with the half chip an odd bet adds; none where
/// there is none.
fn halved(chair: &Chair, round: &Round, unit: Shells, chips: u32) -> Option<String> {
    let halves = round.insurance_halves();
    (halves > 0 && !chair.fun).then(|| (rules::in_shells(chips.into(), unit) + rules::half_chip(unit).times(halves.into())).short())
}

/// What you have down on insurance.
fn insured_words(chair: &Chair, answer: &Answer) -> String {
    let unit = super::says::round_unit(answer, chair);
    halved(chair, &words::round_of(chair, answer), unit, chair.insured).unwrap_or_else(|| felt::amounts_of(chair)(chair.insured.into()))
}
