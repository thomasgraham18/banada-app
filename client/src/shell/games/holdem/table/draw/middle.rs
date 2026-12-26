//! The middle of the table and your side of it: the printed blinds, the shared
//! cards, the pot, your ring and chips and cards, what Mr. Walrus says and the
//! headline.

use banada_core::holdem::{words_so_far, Legal, BLINDS, HANDS_A_LEVEL, SEATS, START};
use banada_ui::{self as kit, tip::Tip};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Id, Key, Pos2, Rect, Sense, Shape, Stroke, StrokeKind};

use super::{
    super::{raise::Comes, says, show::Stage, Raise},
    flow::MINE,
    seats::card_name,
    your_turn, Chair, Input, Lobby, Phase, Table,
};
use crate::shell::games::{
    full_table::{self as ft, ink, labels, places::Places, rack, spot, spot::At, Draggable, Dropped, Pile, Place, Spot, Width},
    tabletop as tt,
    thousands,
};

/// Poker's ring is the middle one, and takes chips.
const RING: [(Place, At); 1] = [(Place::Middle, At::Ring)];

fn number(n: u64) -> String {
    thousands(u32::try_from(n).unwrap_or(u32::MAX))
}

/// "Pair of kings", "Ace high".
fn made(words: &str) -> String {
    match words.strip_prefix("High card, ") {
        Some(rank) => {
            let mut all = rank.chars();
            all.next().map_or_else(String::new, |c| c.to_uppercase().chain(all).chain(" high".chars()).collect())
        }
        None => words.to_owned(),
    }
}

impl Table {
    /// Where the pot's chips lie beside its number (`total` chips), and the
    /// words' left edge.
    pub(super) fn pot_spot(&self, places: &Places, total: u32) -> (Spot, f32) {
        let (_, words) = says::pot(total, self.show.side());
        let size = places.pick(30.0, 20.0);
        let (at, left) = places.pot_row((words.chars().count() as f32 * size * 0.6).min(pot_room(places)), total > 0);
        (Spot::Held(at.x.round() as i32, at.y.round() as i32), left)
    }

    /// The blinds, when they rise and what is played for.
    pub(super) fn print(&mut self, ui: &mut egui::Ui, places: &Places, input: &Input) {
        if matches!(input.phase, Phase::Over { .. }) {
            return;
        }
        let (blinds, up) = match input.view.filter(|_| matches!(input.phase, Phase::Hand)) {
            Some(view) => says::blinds(view),
            None => (format!("Blinds {} / {}", BLINDS[0].0, BLINDS[0].1), format!("Up in {HANDS_A_LEVEL} hands")),
        };
        let rect = places.print_box();
        let area = places.area(rect);
        let round = places.len(12.0);
        ui.painter().rect(area, round, Color32::from_rgba_unmultiplied(0x0b, 0x17, 0x38, 0x99), Stroke::new(places.len(1.0).max(1.0), Color32::from_rgb(0x4b, 0x56, 0x7f)), StrokeKind::Inside);
        let mut lines = vec![(blinds, true)];
        match input.trouble {
            Some((short, _)) => lines.push((short.to_owned(), false)),
            None => {
                lines.push((up, false));
                lines.extend(input.prizes.map(|p| (p.to_owned(), false)));
            }
        }
        let step = places.pick(22.0, 19.0);
        let top = rect.center().y - step * lines.len() as f32 / 2.0;
        for (i, (words, head)) in lines.iter().enumerate() {
            let style = if *head {
                labels::mono(places, places.pick(15.5, 14.0), 0.04, true)
            } else {
                labels::sans(places, places.pick(13.0, 12.5))
            };
            let color = match () {
                _ if *head => Color32::from_rgb(0xb6, 0xc0, 0xea),
                _ if input.trouble.is_some() => ink::AMBER,
                _ => Color32::from_rgb(0xa3, 0xb0, 0xdd),
            };
            let at = places.at(pos2(rect.center().x, top + step * (i as f32 + 0.5)));
            let r = tt::words(ui.painter(), at, Align2::CENTER_CENTER, area.width() - places.len(8.0), words, &style, color);
            tt::named(ui, r, input.trouble.filter(|t| words == t.0).map_or(words.as_str(), |t| t.1));
        }
        ui.interact(area, Id::unique("poker-print"), Sense::hover()).tip(input.trouble.map_or(says::TIP_BLINDS, |t| t.1));
    }

    /// The shared cards, and where the next ones go.
    pub(super) fn board(&mut self, ui: &egui::Ui, places: &Places, input: &Input) {
        let playing = matches!(input.phase, Phase::Hand);
        let lit = self.show.lit().to_vec();
        let there = if playing { self.show.board().to_vec() } else { Vec::new() };
        // The empty places first: a card on its way passes over them.
        for k in there.len()..5 {
            slot(ui, places, places.board_card(k));
        }
        for (k, card) in there.into_iter().enumerate().take(5) {
            let rest = places.board_card(k);
            let best = lit.contains(&card);
            let up = if best { places.board_rise() } else { 0.0 };
            let id = (self.game, self.show.hand(), "board", k);
            self.deal(ui.painter(), places, id, rest.translate(vec2(0.0, -up)), card, !lit.is_empty() && !best);
            tt::named(ui, places.area(rest), &card_name(card));
        }
    }

    /// The pot's chips and its number.
    pub(super) fn pot(&mut self, ui: &egui::Ui, places: &Places, input: &Input) {
        // While a win is counted its words stand where the pot does.
        if matches!(input.phase, Phase::Lobby(_)) || self.show.winning() {
            return;
        }
        let unpaid = self.unpaid();
        let number_now = self.show.number() + unpaid;
        if number_now == 0 || self.show.stage() == Stage::Said || matches!(input.phase, Phase::Over { .. }) {
            return;
        }
        let air = self.scene.flights.in_air(Pile::Pot, self.scene.now());
        let total = u64::from(self.show.pot() + unpaid) + air;
        let (at, left) = self.pot_spot(places, number_now);
        self.scene.pile(ui.painter(), places, Pile::Pot, total, at, Width::POT, &self::number, true);
        let (label, words) = says::pot(number_now, self.show.side());
        let size = places.pick(30.0, 20.0);
        let top = places.spot_at(at).y - places.pick(31.0, 21.0);
        let left = if self.show.pot() + unpaid > 0 { left } else { places.cx - words.chars().count() as f32 * size * 0.3 };
        let small = labels::mono(places, places.pick(12.0, 11.5), 0.12, true);
        let big = labels::mono(places, size, 0.0, false);
        let room = places.len((places.vw - left - 8.0).min(pot_room(places)));
        let a = tt::words(ui.painter(), places.at(pos2(left, top + places.pick(10.0, 7.0))), Align2::LEFT_CENTER, room, label, &small, ink::MUTED);
        let b = tt::words(ui.painter(), places.at(pos2(left, top + places.pick(36.0, 25.0))), Align2::LEFT_CENTER, room, &words, &big, ink::WARM);
        tt::named(ui, a.union(b), &format!("{label}: {words}"));
    }

    /// Your bet ring: what you have in on this street, and beside it what you
    /// are laying down now.
    pub(super) fn ring(&mut self, ui: &mut egui::Ui, places: &Places, input: &Input, legal: Option<Legal>) {
        let Some(me) = self.seat_of_mine(input).filter(|_| !input.bare()) else { return };
        let lobby = matches!(input.phase, Phase::Lobby(_));
        if legal.is_some() && self.raise.held().is_some() && rack::typed(ui, Key::Escape) {
            self.raise.put_down();
        }
        let laid = if self.show.sent() > 0 { self.show.sent() } else { self.laid(legal) };
        let bet = if lobby { 0 } else { self.show.bet(me) };
        // What was laid is bet: the very chips.
        if self.had.1 > 0 && laid == 0 && bet == self.had.0 + self.had.1 {
            self.scene.laid_is_bet();
        }
        self.had = (bet, laid);
        let total = u64::from(bet) + self.scene.flights.in_air(MINE.0, self.scene.now());
        let playing = !lobby && self.show.stage() == Stage::Play && !self.show.folded(me);
        let gone = playing && self.show.put_in(me) > 0;
        let sum = u64::from(bet) + u64::from(laid);
        let name = format!("Your bet: {}", if sum > 0 { number(sum) } else { "nothing yet".to_owned() });
        let clock = input.clock.filter(|c| c.chair == me).map(|c| spot::Clock { left: c.left, low: c.secs <= 5 });
        let makes = match legal.map(|l| self.raise.comes(&l)) {
            Some(Comes::Call) => Some(ink::MINT),
            Some(Comes::Raise) => Some(ink::AMBER),
            _ => None,
        };
        let empty = !lobby && !matches!(input.phase, Phase::Over { .. }) && total == 0 && laid == 0 && !gone;
        let look = spot::YourRing { name: &name, empty, turn: legal.is_some(), makes, enabled: legal.is_some(), clock };
        let pressed = spot::your_ring(ui, places, &mut self.scene, &look);
        let (_, lies) = self.piles(places, me, laid);
        self.scene.unbet = Some(lies);
        if let Some(legal) = legal {
            if pressed {
                let from = self.raise.held().map(|i| Spot::Rack(i as u8));
                self.size(places, input, &legal, from, |r, l| r.ring(l));
            }
            self.drag(ui, places, input, &legal);
        }
        let laid = if self.show.sent() > 0 { laid } else { self.laid(legal) };
        let (own, lies) = self.piles(places, me, laid);
        // Beside what you lay down only that has its number.
        self.scene.pile(ui.painter(), places, MINE.0, total, own.0, own.1, &self::number, laid > 0);
        self.scene.pile(ui.painter(), places, Pile::Laid, laid.into(), lies.0, lies.1, &self::number, false);
        if let Some(c) = input.clock.filter(|c| c.chair == me && c.secs <= 10) {
            let area = places.area(places.my_seconds());
            let color = if c.secs <= 5 { ink::CORAL } else { ink::WARM };
            let style = labels::mono(places, places.pick(22.0, 16.0), 0.0, false);
            let r = tt::words(ui.painter(), area.center(), Align2::CENTER_CENTER, area.width(), &c.secs.to_string(), &style, color);
            tt::named(ui, r, &format!("{} seconds left", c.secs));
        }
    }

    /// The chips you lay on top of your bet, or just sent.
    fn adding(&self, input: &Input) -> u32 {
        match self.show.sent() {
            0 => self.laid(your_turn(input, &self.show)),
            sent => sent,
        }
    }

    /// A chip of the rack dragged into the ring, and your raise dragged off it.
    fn drag(&mut self, ui: &egui::Ui, places: &Places, input: &Input, legal: &Legal) {
        let worth = self.raise.worth();
        let labels: Vec<String> = worth.iter().map(|&v| thousands(v)).collect();
        let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
        let bets = [(Place::Middle, At::Ring, u64::from(self.raise.laid()))];
        let look = Draggable { open: legal.raise.is_some(), labels: &labels, bets: &bets, takes: &|_| RING.to_vec(), spots: &RING, tips: false };
        match self.scene.drag(ui, places, &look) {
            Some(Dropped::Put { chip, from, .. }) => self.size(places, input, legal, Some(from), |r, l| r.add(l, worth[chip.min(4)])),
            Some(Dropped::Off { .. }) => self.size(places, input, legal, None, |r, _| {
                r.take_back(true);
                None
            }),
            Some(Dropped::Peel { .. }) => self.size(places, input, legal, None, |r, _| {
                r.take_back(false);
                None
            }),
            _ => {}
        }
    }

    /// Your stack of chips beside you, to play with; a chip of it dropped into
    /// your ring is laid there.
    pub(super) fn stack(&mut self, ui: &mut egui::Ui, places: &Places, input: &Input, legal: Option<Legal>) {
        // A chair kept for you before a game has no chips until you sit.
        let sits = |me: &usize| !input.bare() || input.chairs[*me].who().is_some();
        let Some(me) = self.seat_of_mine(input).filter(sits) else { return };
        let chips = match input.phase {
            Phase::Lobby(Lobby { stacks, .. }) => stacks,
            _ => self.owns(me).saturating_sub(self.adding(input)),
        };
        let open = legal.is_some_and(|l| l.raise.is_some());
        if let Some((worth, from)) = ft::poker_stack(ui, places, &mut self.scene, chips.into(), open) {
            if let Some(legal) = legal {
                self.size(places, input, &legal, Some(from), |r: &mut Raise, l| r.add(l, u32::try_from(worth).unwrap_or(u32::MAX)));
            }
        }
    }

    /// Under your ring: what you are in for this hand, and what the chips you
    /// lay down come to. The fire over your stack can rise over it: it is
    /// written on top of it.
    pub(super) fn in_for(&mut self, ui: &mut egui::Ui, places: &Places, input: &Input, legal: Option<Legal>) {
        let Some(me) = self.seat_of_mine(input).filter(|_| !input.bare() && matches!(input.phase, Phase::Hand)) else { return };
        let there = !self.show.folded(me) && self.show.stage() < Stage::Pay && !self.show.winning();
        // Seen from halfway through a hand, what went in before isn't known.
        let into = if there && self.show.start(me).is_some() { self.show.put_in(me) } else { 0 };
        let comes = legal.map_or(Comes::Nothing, |l| self.raise.comes(&l));
        let hot = self.scene.auras.hot();
        // On the small table the cards stand close by: it ends with the ring.
        let ring = places.your_ring_box();
        let (x, align) = if places.small { (ring.right() + 5.0, Align2::RIGHT_CENTER) } else { (ring.center().x, Align2::CENTER_CENTER) };
        let mut at = places.at(pos2(x, places.my_chips().y + places.pick(11.0, 8.0)));
        let write = |painter: &egui::Painter, at: Pos2, align: Align2, words: &str, style: &tt::Type, color: Color32| {
            if hot {
                for k in 0..8 {
                    let off = egui::Vec2::angled(k as f32 * std::f32::consts::TAU / 8.0) * 1.6;
                    tt::words(painter, at + off, align, f32::INFINITY, words, style, ink::GROUND);
                }
            }
            tt::words(painter, at, align, f32::INFINITY, words, style, color)
        };
        if into > 0 {
            let (words, amount) = (if places.small { "In for" } else { "You\u{2019}re in for" }, thousands(into));
            let big = labels::mono(places, places.pick(21.0, 16.0), 0.0, false);
            let small = labels::mono(places, places.pick(13.0, 12.0), 0.02, false);
            let gap = places.len(places.pick(7.0, 5.0));
            let w = |words: &str, style: &tt::Type| ui.painter().layout_no_wrap(words.to_owned(), style.font.clone(), ink::WARM).size().x;
            let wide = w(words, &small) + gap + w(&amount, &big);
            let right = if places.small { at.x } else { at.x + wide / 2.0 };
            let one = write(ui.painter(), pos2(right, at.y), Align2::RIGHT_CENTER, &amount, &big, ink::WARM);
            let quiet = if hot { ink::WARM } else { ink::MUTED };
            let two = write(ui.painter(), pos2(one.left() - gap, at.y + places.len(1.5)), Align2::RIGHT_CENTER, words, &small, quiet);
            let all = one.union(two);
            tt::named(ui, all, &format!("You\u{2019}re in for {amount}"));
            ui.interact(all, Id::unique("poker-in-for"), Sense::hover()).tip(says::TIP_IN);
            at.y += places.len(places.pick(21.0, 16.0));
        }
        if let Some(words) = says::comes(comes, input.view.map_or(0, |v| v.bet)) {
            let color = if comes == Comes::Call { ink::MINT } else { ink::AMBER };
            let r = write(ui.painter(), at, align, &words, &labels::mono(places, places.pick(13.0, 11.5), 0.02, false), color);
            tt::named(ui, r, &words);
        }
    }

    /// All the chips you have left, under your shells.
    pub(super) fn my_chips(&mut self, ui: &mut egui::Ui, places: &Places, input: &Input) {
        let Some(me) = self.seat_of_mine(input).filter(|_| !input.bare()) else { return };
        let Some(purse) = tt::purse_place(ui) else { return };
        let chips = match input.phase {
            Phase::Lobby(Lobby { stacks, .. }) => stacks,
            _ => self.owns(me).saturating_sub(self.adding(input)),
        };
        let words = thousands(chips);
        // The purse is written smaller in a tall window.
        let tall = places.poker.is_some_and(|p| p.tall);
        let big = labels::mono(places, if tall { 12.0 } else { places.pick(21.0, 16.0) }, 0.0, false);
        let small = labels::mono(places, if tall { 9.0 } else { places.pick(13.0, 11.5) }, 0.04, false);
        let y = purse.bottom() + places.len(if tall { 8.0 } else { places.pick(16.0, 11.0) });
        let two = tt::words(ui.painter(), pos2(purse.right(), y + places.len(1.5)), Align2::RIGHT_CENTER, f32::INFINITY, "chips", &small, ink::MUTED);
        let one = tt::words(ui.painter(), pos2(two.left() - places.len(places.pick(7.0, 5.0)), y), Align2::RIGHT_CENTER, f32::INFINITY, &words, &big, ink::WARM);
        let all = one.union(two);
        tt::named(ui, all, &format!("Your chips: {words}"));
        ui.interact(all, Id::unique("poker-my-chips"), Sense::hover()).tip(says::TIP_CHIPS);
    }

    /// Your two cards.
    pub(super) fn cards(&mut self, ui: &egui::Ui, places: &Places, input: &Input) {
        if matches!(input.phase, Phase::Lobby(_)) {
            return;
        }
        let Some(me) = self.seat_of_mine(input) else { return };
        self.burn(ui, places, input, me);
        if matches!(input.phase, Phase::Over { .. }) {
            return;
        }
        let folded = self.show.folded(me);
        let lit = self.show.lit().to_vec();
        for (k, card) in self.show.mine().to_vec().into_iter().enumerate() {
            let rest = places.my_card(k);
            let best = lit.contains(&card);
            let down = if folded { places.pick(18.0, 12.0) } else if best { -places.pick(8.0, 5.0) } else { 0.0 };
            let id = (self.game, self.show.hand(), "mine", k);
            let rest = rest.translate(vec2(0.0, down));
            self.deal_mine(ui.painter(), places, k, id, rest, card, folded || !lit.is_empty() && !best);
            tt::named(ui, places.area(rest), &format!("Your card: {}", card_name(card)));
            #[cfg(test)]
            self.faces.push((me, card));
        }
    }

    /// What the fire over your stack may not reach: your ring while nothing
    /// lies in it, the cards, the table's own too, the seats and the printed box. In a tall window
    /// they stand right over your stack.
    pub(super) fn over_the_fire(&self, places: &Places, laid: u32, me: usize) -> Vec<Rect> {
        let mut all = vec![places.my_card(0).union(places.my_card(1)), places.hands_key(), places.print_box(), places.board_card(0).union(places.board_card(4))];
        // A tip still flickers a little way in; and all of your ring's fire
        // stays low, so none of it shows above the note over the ring.
        all[3].max.y += places.pick(40.0, 26.0);
        all[3].min.x = all[3].min.x.min(places.your_ring_box().min.x);
        all[0].max.y = places.makes().y + places.pick(15.0, 11.0);
        if self.show.bet(me) + self.show.sent() + laid == 0 {
            all.push(places.your_ring_box());
        }
        if laid > 0 {
            // What they come to, under what you are in for.
            let (top, half) = (places.my_chips(), places.pick(60.0, 42.0));
            all.push(Rect::from_min_max(top + vec2(-half, places.pick(20.0, 14.0)), top + vec2(half, places.pick(44.0, 31.0))));
        }
        for at in 0..SEATS - 1 {
            let [a, b] = places.seat_cards(at, false);
            all.extend([places.seat_name(at), places.seat_ring_box(at), a.union(b)]);
        }
        all
    }

    /// Fire on your chips: by how much of the hand's start is in this pot.
    fn burn(&mut self, ui: &egui::Ui, places: &Places, input: &Input, me: usize) {
        let (put, start) = (u64::from(self.show.put_in(me)), u64::from(self.show.start(me).unwrap_or(START)));
        let riding = match () {
            _ if self.show.folded(me) || self.show.stage() == Stage::Said || !matches!(input.phase, Phase::Hand) => 0,
            _ if put >= start && put > 0 => 3,
            _ if put * 2 >= start => 2,
            _ if put * 4 >= start => 1,
            _ => 0,
        };
        let phase = match () {
            _ if self.show.runout() => ft::Phase::Walrus,
            _ if self.show.stage() == Stage::Said => ft::Phase::Result,
            _ => ft::Phase::Play,
        };
        let net = self.show.net().filter(|_| self.show.stage() == Stage::Said).unwrap_or(0);
        let round = self.game * 1000 + u64::from(input.view.map_or(0, |v| v.hand));
        let laid = self.adding(input);
        for area in self.over_the_fire(places, laid, me) {
            self.scene.auras.shy_of(places.area(area));
        }
        let read = ft::Read { phase, round, riding, top: 1, drawn: self.show.board().len(), net, wins: Some(0) };
        self.scene.burn(ui, places, &read);
    }

    /// What your cards make, under them.
    pub(super) fn holding(&mut self, ui: &egui::Ui, places: &Places, input: &Input) {
        let Some(me) = self.seat_of_mine(input) else { return };
        if !matches!(input.phase, Phase::Hand) || self.show.folded(me) || self.show.mine().len() != 2 {
            return;
        }
        let words = made(&words_so_far(&[self.show.mine(), self.show.board()].concat()));
        let lit = self.show.lit();
        let best = !lit.is_empty() && self.show.mine().iter().any(|c| lit.contains(c));
        let size = places.pick(15.0, 12.0);
        let font = kit::text_strong(places.font(size));
        let galley = ui.painter().layout_no_wrap(words.clone(), font, ink::GROUND);
        let area = Rect::from_center_size(places.at(places.makes()), vec2(galley.size().x + places.len(places.pick(26.0, 18.0)), places.len(places.pick(28.0, 22.0))));
        ui.painter().rect(area, area.height() / 2.0, if best { ink::MINT } else { ink::WARM }, Stroke::new(places.len(2.0), ink::GROUND), StrokeKind::Outside);
        ui.painter().galley(area.center() - galley.size() / 2.0, galley, ink::GROUND);
        tt::named(ui, area, &format!("You have: {words}"));
    }

    /// Mr. Walrus's words.
    pub(super) fn words(&mut self, ui: &egui::Ui, places: &Places, input: &Input) {
        let names = |chair: usize| input.chairs.get(chair % SEATS).and_then(Chair::who).map_or_else(String::new, |w| says::clip(&w.name));
        let said = match (input.walrus, &input.phase) {
            (Some(words), _) => words.to_owned(),
            (None, Phase::Hand) => says::line(self.show.line(), &names),
            (None, _) => String::new(),
        };
        if !said.is_empty() {
            labels::bubble(ui, places, &mut self.scene, &said);
        }
    }

    /// How the hand, or the game, came out.
    pub(super) fn headline(&mut self, ui: &egui::Ui, places: &Places, input: &Input) {
        let names = |chair: usize| input.chairs.get(chair % SEATS).and_then(Chair::who).map_or_else(String::new, |w| says::clip(&w.name));
        let (head, id) = match &input.phase {
            Phase::Over { head, .. } => (head.clone(), 0),
            Phase::Hand if self.show.stage() == Stage::Said || self.show.winning() => {
                let Some(view) = input.view else { return };
                let me = self.seat_of_mine(input);
                // A win counts up: a big one under it where the keys are, any
                // other in its own words.
                let win = self.show.win().filter(|_| self.show.winning());
                let (shown, tier) = self.scene.count_reads().filter(|_| win.is_some()).unwrap_or((0, 0));
                let net = win.map_or_else(|| self.show.net(), |_| Some(shown.max(1) as i64));
                let Some(mut head) = says::headline(view, me, net, &names) else { return };
                if self.scene.number_up() || tier > 0 {
                    "You win".clone_into(&mut head.title);
                }
                (head, u64::from(view.hand))
            }
            _ => return,
        };
        let (tone, aside) = match head.tone {
            says::Tone::Win => (labels::Tone::Win, true),
            says::Tone::Lose => (labels::Tone::Lose, true),
            says::Tone::Calm => (labels::Tone::Lose, false),
            _ => (labels::Tone::Even, true),
        };
        let look = labels::Head::new(head.title, head.sub, tone);
        labels::headline(ui, places, &mut self.scene, self.game * 1000 + id, places.headline(), &look, aside);
    }
}

/// An empty place for a shared card.
fn slot(ui: &egui::Ui, places: &Places, rest: Rect) {
    let area = places.area(rest);
    let round = area.width() * 0.09;
    ui.painter().rect_filled(area, round, Color32::from_rgba_unmultiplied(0x0a, 0x14, 0x33, 0x55));
    let k = places.len(1.0);
    let line = [area.left_top(), area.right_top(), area.right_bottom(), area.left_bottom(), area.left_top()];
    ui.painter().extend(Shape::dashed_line(&line, Stroke::new((1.5 * k).max(1.0), Color32::from_rgb(0x3d, 0x4a, 0x7a)), 5.0 * k, 4.0 * k));
}

/// How wide the pot's number may be: on a tall table two seats' cards stand
/// beside it.
fn pot_room(places: &Places) -> f32 {
    if places.poker.is_some_and(|p| p.tall) { 188.0 } else { f32::MAX }
}
