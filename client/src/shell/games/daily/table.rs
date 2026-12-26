//! A hand of the day on Igloo 21's full table: solo's look and its flights, one
//! place, play chips, no side bets. The site decides every card. `Show` (solo's)
//! says what of the site's last answer lies on the screen; the score at the top
//! left is this mode's purse, and chips fly from it and back to it.

use super::{pieces, *};
use crate::shell::games::full_table::{
    self as ft, ice,
    labels,
    rack, sign, spot, Cover, Draggable, Dropped, Move, Nudge, Pile, Place, Places, Spot, Width,
};

/// What of the table is on screen, and what moves.
#[derive(Default)]
pub(super) struct Felt {
    pub(super) scene: ft::Scene,
    /// `None` until the table has looked at the answer.
    pub(super) show: Option<Show>,
    /// Which hand `show` is of.
    hand: u32,
    /// When the next step may be taken.
    ready_at: f64,
    /// Since when the result has stood.
    result_at: f64,
    /// When "Next hand" last cleared the table.
    cleared_at: f64,
    /// When the player last answered about insurance.
    answered: f64,
    /// Something was played since the table was opened.
    pub(super) played: bool,
}

/// The site's round as a table, for `Show` and its words. It holds what the
/// site sent and no more: until the hand is over, one card of the Walrus's.
pub(super) fn table_of(round: &Round) -> Table {
    let mut table = Table::default();
    table.round = Some(round.clone());
    table
}

/// The hand in play on the screen, left to right.
fn in_turn(show: &Show, table: &Table) -> Option<usize> {
    let round = table.current()?;
    let hands = show.hands_at(table.spot(table.at()));
    (!hands.is_empty()).then(|| (hands.start + round.active().unwrap_or(0)).min(hands.end - 1))
}

/// What the score shows: the answer's chips, less what is put down and not yet
/// taken by the table, and without what comes back until it has flown home.
/// `bet`: what lies in the ring while betting.
pub(super) fn chips_shown(answer: &Answer, table: Option<&Table>, show: Option<&Show>, bet: u32) -> u32 {
    let Some(table) = table else { return answer.chips.saturating_sub(bet) };
    let Some(show) = show else { return answer.chips };
    let more = show::chips_taken(table).saturating_sub(show.taken);
    let less = if show.stage < At::Counted { show::chips_back(table) } else { 0 };
    (u64::from(answer.chips) + more).saturating_sub(less).min(u32::MAX.into()) as u32
}

fn amount(n: u64) -> String {
    thousands(u32::try_from(n).unwrap_or(u32::MAX))
}

/// The most that may be bet with `chips`, in the site's steps.
pub(super) fn most_of(chips: u32) -> u32 {
    let most = chips.min(MAX_BET) / BET_STEP * BET_STEP;
    if most < MIN_BET { 0 } else { most }
}

/// The chips put down for the next hand, and how they got there.
#[derive(Default)]
pub(super) struct Bet {
    pub n: u32,
    before: Vec<u32>,
    /// What the last hand was dealt for: Repeat puts it back.
    last: u32,
}

impl Bet {
    #[cfg(test)]
    pub(super) fn of(n: u32) -> Bet {
        Bet { n, before: Vec::new(), last: 0 }
    }

    fn set(&mut self, n: u32) {
        if n != self.n {
            self.before.push(self.n);
            self.n = n;
        }
    }

    /// Take back the last click; with nothing left to remember, the smallest
    /// chip that lies there.
    fn undo(&mut self) {
        self.n = match self.before.pop() {
            Some(before) => before,
            None => self.n - smallest(self.n),
        };
    }

    fn can_undo(&self) -> bool {
        self.n > 0 || !self.before.is_empty()
    }

    /// A bet from last time may be more than there is now.
    fn keep_within(&mut self, most: u32) {
        self.n = self.n.min(most);
    }
}

/// The smallest chip of a bet of `n` laid with the largest chips first.
fn smallest(n: u32) -> u32 {
    let (mut left, mut last) = (n, 0);
    for value in CHIPS.into_iter().rev() {
        if left >= value {
            (left, last) = (left % value, value);
        }
    }
    if left > 0 { left } else { last }
}

/// What is pressed while betting.
#[derive(Clone, Copy)]
pub(super) enum Press {
    Chip(usize),
    Ring,
    Undo,
    Clear,
    Double,
    Max,
}

impl Felt {
    /// Is the answer's round still on its way onto the table?
    pub(super) fn busy(&self, answer: &Answer) -> bool {
        let Some(round) = &answer.round else { return false };
        self.show.as_ref().is_some_and(|s| self.hand == answer.hand && s.stage < At::Result && s.next(&table_of(round)).is_some())
    }

    /// A hand was just dealt: lay it step by step.
    pub(super) fn dealt(&mut self, hand: u32) {
        (self.show, self.hand) = (Some(Show::default()), hand);
        (self.ready_at, self.result_at) = (0.0, 0.0);
        self.scene.flights.clear();
    }

    /// Look at a round for the first time: what is there lies there.
    fn look(&mut self, table: &Table, hand: u32, time: f64) {
        let mut show = Show::default();
        (self.hand, self.ready_at) = (hand, time);
        if table.over() && !self.played {
            // A hand that was over when the table opened has had its moment.
            show.forward(table, Some(Step::Clear));
            self.result_at = time - REST;
        } else {
            show.forward(table, Some(Step::Home));
            if table.over() {
                self.result_at = time;
                self.ready_at = time + if show.hands.len() > 1 { SPLIT_STANDS } else { STANDS };
            }
        }
        self.show = Some(show);
        self.scene.settle();
    }

    /// Take the steps whose time has come. The table never clears itself:
    /// "Next hand" does.
    fn advance(&mut self, ui: &egui::Ui, table: &Table, hand: u32, moves: bool, time: f64) {
        if self.show.as_ref().is_none_or(|s| self.hand != hand || !s.fits(table)) {
            self.look(table, hand, time);
        }
        // (More steps than any table asks for.)
        for _ in 0..200 {
            let Some(show) = &mut self.show else { return };
            let Some(step) = show.next(table).filter(|s| *s != Step::Clear) else { return };
            if !fly::due(step, time, self.ready_at, moves) {
                break;
            }
            let before = show.clone();
            show.apply(step, table);
            let wait = show.wait(step, table);
            fly::send(&mut self.scene, step, &before, show, table, banada_core::shells::Shells::ZERO);
            if step == Step::Result {
                self.result_at = time;
            }
            fly::after(&mut self.ready_at, step, wait, time, moves, show.hands.len() > 1);
        }
        ui.ctx().request_repaint_after(Duration::from_secs_f64((self.ready_at - time).max(0.0)));
    }

    /// The hand is done with: the bet is put back from the score.
    fn next_hand(&mut self, table: &Table, bet: u32, time: f64) {
        self.scene.flights.clear();
        self.show = Some(Show::cleared(table));
        self.cleared_at = time;
        if bet > 0 {
            fly::back(&mut self.scene, Place::Middle, bet);
        }
    }
}

impl Daily {
    /// The whole table, under the top row, and what is pressed on it.
    pub(super) fn table_page(&mut self, ui: &mut egui::Ui, desk: &mut Desk, answer: &Answer, time: f64) {
        let page = ui.max_rect();
        let mut places = Places::long(page);
        places.chips = CHIPS.len();
        let stage = Stage::new(ui.ctx(), page);
        let round = self.round().cloned();
        let table = round.as_ref().map(table_of);
        self.felt.scene.look = desk.card_look();
        self.felt.scene.begin(time, desk.moves, &CHIPS.map(u64::from));
        if let Some(table) = &table {
            self.felt.advance(ui, table, answer.hand, desk.moves, time);
        } else {
            self.bet.keep_within(most_of(answer.chips));
        }
        ice::wall(ui.painter(), &places);
        self.felt.scene.walrus(ui.painter(), &places);
        ice::table(ui.painter(), &places);
        full_table::felt_toys(ui, &places, &mut self.felt.scene, false);
        self.felt.scene.shoe(ui.painter(), &places);
        if self.felt.show.as_ref().is_none_or(|s| s.stage < At::Result && s.hands_at(1).len() < 3) {
            ice::board(ui, &places, false, 1.0);
        }
        match self.hands.problem() {
            // What went wrong is said where he speaks.
            Some(problem) => self.trouble_here(ui, &places, problem),
            None => {
                let says = self.felt.scene.poked().map_or_else(|| ft::insure::said(ui.ctx(), self.walrus_says(answer, table.as_ref())), str::to_owned);
                labels::bubble(ui, &places, &mut self.felt.scene, &says);
            }
        }
        self.me(ui, &places, desk, table.as_ref(), time);
        places.purse = self.score(ui, &places, &stage, answer, table.as_ref());
        match &table {
            Some(table) => self.on_table(ui, &places, answer, table, time),
            None => self.bet_screen(ui, &places, answer, time),
        }
        self.felt.scene.finish(ui, &places, &amount);
    }

    /// Which hand it is, the chips and the hands so far, at the top left.
    /// Returns where chips to and from it go, in the table's units.
    fn score(&mut self, ui: &egui::Ui, places: &Places, stage: &Stage, answer: &Answer, table: Option<&Table>) -> Pos2 {
        let dealt = table.is_some();
        let over = table.is_some_and(Table::over);
        let number = if dealt { answer.hand } else { answer.hand + 1 }.clamp(1, HANDS as u32);
        let said = self.felt.show.as_ref().is_some_and(|s| s.stage >= At::Result);
        // A hand whose cards are still coming has no square yet.
        let done = &answer.past[..answer.past.len().saturating_sub(usize::from(over && !said))];
        let chips = chips_shown(answer, table, self.felt.show.as_ref(), self.bet.n);
        // It counts up as the drawing's purse does.
        let chips = if self.felt.scene.moves() {
            let counting = ui.ctx().animate_value_with_time(egui::Id::unique("daily-chips"), chips as f32, 0.5);
            counting.round() as u32
        } else {
            chips
        };
        let painter = ui.painter();
        let left = places.rect.left() + places.len(places.pick(40.0, 16.0));
        // As drawn, and never up into the top row.
        let under_row = stage.raised(ui.max_rect().top()).at(0.0, stage.pick(72.0, 44.0)).y;
        let top = places.at(pos2(0.0, places.pick(92.0, 58.0))).y.max(under_row);
        let room = places.len(places.pick(260.0, 180.0));
        let style = |font: egui::FontId, spacing: f32, caps: bool| Type { font, spacing, floor: tabletop::LEAST_LABEL, glow: false, caps };
        let label = style(kit::mono_bold(places.label(places.pick(16.0, 13.0))), 0.08, true);
        let hand = format!("Hand {number} of {HANDS}");
        let at = tabletop::words(painter, pos2(left, top), Align2::LEFT_TOP, room, &hand, &label, ft::ink::MUTED);
        tabletop::named(ui, at, &hand);
        let big = style(kit::mono_bold(places.font(places.pick(36.0, 23.0))), 0.0, false);
        let count = format!("{} chips", thousands(chips));
        let number_at = tabletop::words(painter, pos2(left, at.bottom() + places.len(places.pick(8.0, 5.0))), Align2::LEFT_TOP, room, &count, &big, ft::ink::WARM);
        tabletop::named(ui, number_at, &count);
        let side = places.len(places.pick(20.0, 14.0)).max(9.0);
        let step = side + places.len(places.pick(7.0, 4.0));
        let row = number_at.bottom() + places.len(places.pick(10.0, 7.0)) + side / 2.0;
        for i in 0..HANDS {
            let at = pos2(left + side / 2.0 + step * i as f32, row);
            pieces::mark(painter, at, side, places.len(places.pick(5.0, 4.0)), done.get(i).map(|p| p.gain));
        }
        let all = Rect::from_min_size(pos2(left, row - side / 2.0), vec2(step * HANDS as f32, side));
        tabletop::named(ui, all, &format!("{} of {HANDS} hands played", done.len()));
        ((number_at.center() - places.rect.min) / places.s).to_pos2()
    }

    /// The site can't be heard: its words and a button, in the bubble's place.
    pub(super) fn trouble_here(&mut self, ui: &mut egui::Ui, places: &Places, problem: Problem) {
        let (corner, _) = places.bubble();
        let wide = (places.vw - corner.x - 12.0).min(places.pick(320.0, 270.0));
        let style = Type { font: kit::text_medium(places.font(places.pick(15.0, 13.0))), spacing: 0.0, floor: tabletop::LEAST_WORDS, glow: false, caps: false };
        let at = places.at(corner);
        let lines = [(words_of(problem), kit::pal::text()), ("Solo works as always.", kit::pal::muted())];
        let mut y = at.y;
        for (words, color) in lines {
            let r = tabletop::paragraph(ui.painter(), pos2(at.x, y), Align2::LEFT_TOP, places.len(wide), 4, words, &style, color);
            tabletop::named(ui, r, words);
            y = r.bottom() + places.len(4.0);
        }
        let top = (y - places.rect.top()) / places.s + 4.0;
        let button = Rect::from_min_size(pos2(corner.x, top), vec2(places.pick(150.0, 130.0), places.pick(38.0, 30.0)));
        if rack::out_button(ui, places, button, "Try again", "Try again", !self.hands.busy()) {
            self.hands.ask(None, repaint(ui.ctx()));
        }
    }

    fn walrus_says(&self, answer: &Answer, table: Option<&Table>) -> String {
        let Some((table, show)) = table.zip(self.felt.show.as_ref()) else {
            return match answer.hand as usize {
                0 => "Evening. How much are you in for?",
                h if h + 1 == HANDS => "Last one. They all had these cards.",
                _ => "Next one. How much?",
            }
            .into();
        };
        let dealing = show.dealer < 2 || show.hands.iter().any(|h| h.cards.len() < 2);
        let Some(round) = &table.round else { return String::new() };
        let tenth = answer.hand == HANDS as u32;
        if show.stage >= At::Result {
            let net = table.gain().shells;
            if tenth && answer.finished {
                return if net > 0 { "That's all ten. Off you go, champion." } else { "That's all ten. The board is up." }.into();
            }
            let one = |o: rules::Outcome| round.hands.len() == 1 && round.hands[0].outcome == Some(o);
            return match () {
                _ if net > 0 => "Well played. That's yours.",
                _ if one(rules::Outcome::Surrender) => "Wise. Half of it goes home with you.",
                _ if net < 0 && one(rules::Outcome::Bust) => "One too many. Happens to me all the time.",
                _ if net < 0 => "Mine, this time.",
                _ => "Nobody's. Keep it.",
            }
            .into();
        }
        if show.stage > At::Play || dealing {
            return "Let me see...".into();
        }
        if round.asks {
            return if round.even_money() { "A blackjack! But I have an ace. Even money?".into() } else { "An ace. Would you like insurance?".into() };
        }
        let Some(hand) = in_turn(show, table).and_then(|h| show.hands.get(h)) else { return "Let me see...".into() };
        if show.hands.len() == 1 && hand.cards.len() == 2 && round.insured > 0 && !table.over() {
            return "No blackjack here. I keep the insurance, we play on.".into();
        }
        if tenth {
            return "Last one. They all had these cards.".into();
        }
        let cards: Vec<_> = hand.cards.iter().map(|c| c.1).collect();
        match rules::total(&cards).0 {
            0..=11 => "One more can't hurt you.",
            12..=16 => "A tricky one. No hurry.",
            _ => "Looks fine from here.",
        }
        .into()
    }

    /// Your buddy, at your side of the table, feeling every card.
    fn me(&self, ui: &egui::Ui, places: &Places, desk: &Desk, table: Option<&Table>, time: f64) {
        let show = table.and(self.felt.show.as_ref());
        let (foot, size) = places.me(false);
        let d = desk.dressed();
        let size = places.len(size) * (0.5 + 0.5 * d.relative_size().min(1.0));
        let mut foot = places.at(foot);
        let mut pose = kit::sprite::Pose::default();
        let ended = table.filter(|_| show.is_some_and(|s| s.stage >= At::Result));
        let outcomes: Vec<_> = ended.iter().filter_map(|t| t.round.as_ref()).flat_map(|r| &r.hands).filter_map(|h| h.outcome).collect();
        let cheers = ended.is_some_and(|t| t.gain().shells > 0);
        let bust = !outcomes.is_empty() && outcomes.iter().all(|o| *o == rules::Outcome::Bust);
        let lost = !cheers && !bust && outcomes.iter().any(|o| matches!(o, rules::Outcome::Lose | rules::Outcome::Bust));
        let mine = show.zip(table).filter(|_| ended.is_none()).and_then(|(s, t)| {
            let cards: Vec<_> = s.hands.get(in_turn(s, t)?)?.cards.iter().map(|c| c.1).collect();
            Some(rules::total(&cards).0)
        });
        let nervous = mine.is_some_and(|t| (12..=16).contains(&t));
        if desk.moves {
            let since = (time - self.felt.result_at) as f32;
            if cheers && since < 3.0 {
                foot.y -= places.len(20.0) * (since * 7.0).sin().abs() * (1.0 - since / 3.0);
                ui.ctx().request_repaint();
            } else if nervous {
                foot.x += (time as f32 * 26.0).sin() * places.len(1.1);
                ui.ctx().request_repaint_after(Duration::from_millis(33));
            }
        }
        if nervous {
            // Drawn in a little.
            pose.scale = vec2(1.03, 0.95);
        } else if lost {
            // A sigh, no more: it is only a game.
            pose.scale = vec2(1.04, 0.92);
        }
        if let Some((up, since)) = self.felt.scene.hop() {
            foot.y -= places.len(up);
            if since > 0.0 || pose.play.is_none() {
                pose.play = Some((kit::sprite::Play::Happy, since));
            }
        }
        let stands = buddy::standing(&d, foot, size);
        art::paint_buddy(ui.painter(), &d, stands, size, pose);
        if bust || mine.is_some_and(|t| t > 21) {
            let (eyes, reach) = art::eyes(&d);
            let at = pos2(stands.x + (eyes.x - 0.5) * size, stands.y - (1.0 - eyes.y) * size);
            igloo_art::paint_paws(ui.painter(), at, reach * size * 1.15, art::glow_color(d.buddy.glow));
        }
    }

    // ----------------------------------------------------------- Betting ---

    fn bet_screen(&mut self, ui: &mut egui::Ui, places: &Places, answer: &Answer, time: f64) {
        let most = most_of(answer.chips);
        let n = self.bet.n;
        let open = !self.hands.busy();
        let mut pressed = None;
        labels::title(ui, places, "Place your bet");
        sign::total(ui, places, self.felt.scene.moves(), &thousands(n), n as f32 / CHIPS[0] as f32);
        let faces = CHIPS.map(|v| (thousands(v), format!("{v} chip")));
        let chips: [rack::RackChip; CHIPS.len()] = std::array::from_fn(|i| rack::RackChip { label: &faces[i].0, name: &faces[i].1, near: rack::near(u64::from(answer.chips).saturating_sub(n.into()), CHIPS[i]) });
        if let Some(rack::Racked::Pick(i) | rack::Racked::Again(i)) = rack::rack(ui, places, &mut self.felt.scene, &chips, if self.up { self.chip } else { usize::MAX }, open) {
            pressed = Some(Press::Chip(i));
        }
        let max_name = format!("The most: {}", thousands(most));
        let why_double = match () {
            _ if n == 0 => "",
            _ if n * 2 > MAX_BET => "at the top",
            _ if n > most.saturating_sub(n) => "too few",
            _ => "",
        };
        let look = rack::RackButtons {
            enabled: [self.bet.can_undo(), n > 0, n > 0 && n <= most.saturating_sub(n), n < most].map(|on| on && open),
            double_name: "Double your bet",
            max_name: &max_name,
            whys: [why_double, if n < most { "" } else { "at the top" }],
        };
        if let Some(i) = rack::rack_buttons(ui, places, &look) {
            pressed = Some([Press::Undo, Press::Clear, Press::Double, Press::Max][i]);
        }
        let name = if n > 0 { format!("Your bet {}", thousands(n)) } else { "Your bet".to_owned() };
        let ring = spot::PlaceLook { name: &name, empty: n == 0, tabs: None, enabled: open };
        if spot::place(ui, places, &mut self.felt.scene, Place::Middle, &ring).is_some() {
            pressed = Some(Press::Ring);
        }
        // Dragging: a chip from the rack to the ring, or the bet off it.
        let spots = [(Place::Middle, spot::At::Ring)];
        let takes = |_| if n < most { spots.to_vec() } else { Vec::new() };
        let labels: Vec<&str> = faces.iter().map(|f| f.0.as_str()).collect();
        let lies = [(Place::Middle, spot::At::Ring, u64::from(n))];
        let look = Draggable { open, labels: &labels, bets: &lies, takes: &takes, spots: &spots, tips: false };
        let dropped = self.felt.scene.drag(ui, places, &look);
        if self.felt.scene.clicked_away(ui, places, CHIPS.len(), &spots) {
            self.up = false;
        }
        self.felt.scene.pile(ui.painter(), places, Pile::Bet(Place::Middle), n.into(), Spot::Bet(Place::Middle), Width::BET, &amount, false);

        // A click too many on "Next hand" must not deal.
        let wait = REST - (time - self.felt.cleared_at);
        if wait > 0.0 {
            ui.ctx().request_repaint_after(Duration::from_secs_f64(wait));
        }
        // Nothing down: Repeat stands where Deal goes.
        let again = self.bet.last;
        if n == 0 && again > 0 {
            let enough = again <= most;
            let under = if enough { "" } else { "not enough chips" };
            if rack::go(ui, places, "Repeat", under, self.up, open && wait <= 0.0 && enough) {
                self.bet.set(again);
                let now = self.felt.scene.now();
                fly::moved(&mut self.felt.scene, now, Pile::Bet(Place::Middle), (Spot::RackMiddle, Width::both(60.0)), (Spot::Bet(Place::Middle), Width::BET), again, 0);
                ui.ctx().request_repaint();
                return;
            }
        }
        if (n > 0 || again == 0) && rack::go(ui, places, "Deal", "", self.up, open && wait <= 0.0 && n > 0 && answer.can(Play::Deal(n))) {
            self.play(ui, Play::Deal(n));
            return;
        }
        if let Some(dropped) = dropped {
            self.dropped(dropped, most);
            ui.ctx().request_repaint();
        } else if let Some(press) = pressed {
            self.press(press, most);
            ui.ctx().request_repaint();
        }
    }

    /// Chips dragged and let go: the same bet as a click, or the bet taken
    /// off.
    fn dropped(&mut self, dropped: Dropped, most: u32) {
        match dropped {
            Dropped::Put { chip, from, .. } => {
                (self.chip, self.up) = (chip, true);
                self.press_from(Press::Ring, most, Some(from));
            }
            Dropped::Refused { chip, .. } => {
                (self.chip, self.up) = (chip, true);
                let why = format!("{} chips is the most", thousands(most));
                self.felt.scene.refuse(Spot::Bet(Place::Middle), why);
            }
            Dropped::Peel { chip, .. } => {
                let was = self.bet.n;
                let left = was.saturating_sub(chip);
                self.bet.set(if left < CHIPS[0] { 0 } else { left });
                let (ring, now) = (Spot::Bet(Place::Middle), self.felt.scene.now());
                fly::moved(&mut self.felt.scene, now, Pile::Bet(Place::Middle), (ring, Width::BET), (ring, Width::BET), self.bet.n, was);
            }
            Dropped::Tip { .. } => {}
            Dropped::Off { from, .. } => {
                self.felt.scene.taken_from(Pile::Bet(Place::Middle), from, Width::BET, self.bet.n.into());
                self.bet.set(0);
            }
        }
    }

    /// A press while betting: change the bet and send the chips that moved.
    pub(super) fn press(&mut self, press: Press, most: u32) {
        self.press_from(press, most, None);
    }

    /// The same; `hand`: where a chip was let go, when it was dragged.
    fn press_from(&mut self, press: Press, most: u32, hand: Option<Spot>) {
        let was = self.bet.n;
        let room = most.saturating_sub(was);
        match press {
            // A click on a chip only picks it up.
            Press::Chip(i) => {
                (self.chip, self.up) = (i.min(2), true);
                return;
            }
            Press::Ring if !self.up => {
                self.felt.scene.refuse(Spot::Bet(Place::Middle), "Pick up a chip first".to_owned());
                return;
            }
            Press::Ring => match CHIPS[self.chip].min(room) {
                0 => self.felt.scene.nudge(if was > 0 { Nudge::Pile(Pile::Bet(Place::Middle)) } else { Nudge::Ring(Place::Middle) }),
                more => self.bet.set(was + more),
            },
            Press::Undo => {
                self.bet.undo();
                self.bet.keep_within(most);
            }
            Press::Clear => self.bet.set(0),
            Press::Double if was <= room => self.bet.set(was * 2),
            Press::Double => {}
            Press::Max => self.bet.set(most),
        }
        let (from, width) = match press {
            Press::Double => (Spot::Double, Width::both(40.0)),
            Press::Max => (Spot::Max, Width::both(40.0)),
            Press::Undo => (Spot::RackMiddle, Width::both(60.0)),
            _ => (Spot::Rack(self.chip as u8), Width::RACK),
        };
        let from = hand.unwrap_or(from);
        let now = self.felt.scene.now();
        let ring = Spot::Bet(Place::Middle);
        fly::moved(&mut self.felt.scene, now, Pile::Bet(Place::Middle), (from, width), (ring, Width::BET), self.bet.n, was);
    }

    // ------------------------------------------------------------ A hand ---

    fn on_table(&mut self, ui: &mut egui::Ui, places: &Places, answer: &Answer, table: &Table, time: f64) {
        let Some(show) = self.felt.show.clone() else { return };
        let Some(round) = &table.round else { return };
        let of = show.hands.len();
        let id = answer.hand;
        let scene = &mut self.felt.scene;

        // The rings the hands stand on.
        let turn = in_turn(&show, table);
        let playing = show.stage == At::Play && show.next(table).is_none() && table.playing();
        for (h, hand) in show.hands.iter().enumerate() {
            let at = show.at(h);
            let name = format!("Bet circle {}", thousands(hand.bet));
            spot::hand_ring(ui, places, at, playing && turn == Some(h) && !round.asks, &name);
        }

        // Mr. Walrus's cards: a back lies where the card not yet sent is.
        let n = show.dealer.max(2);
        let fan = places.dealer_fan(n);
        let mut here = Vec::new();
        for i in 0..show.dealer {
            let face = round.dealer.get(i).copied().filter(|_| i != 1 || show.open());
            if scene.card_covered(ui.painter(), places, (id, 0u32, i), places.dealer_card(n, i), face, false, Cover::of(&fan, i)) {
                here.extend(face);
            }
        }
        if show.dealer > 0 {
            let live = !show.open() || rules::total(&here).0 < 17 && show.stage < At::Result;
            labels::total_badge(ui, places, &fan, &here, live, false, if show.open() { "Walrus has" } else { "Walrus shows" });
        }

        // Yours, the largest thing on the table.
        for (h, hand) in show.hands.iter().enumerate() {
            let at = show.at(h);
            let dim = of > 1 && show.stage == At::Play && table.playing() && show.dealer >= 2 && show.hands.iter().all(|h| h.cards.len() >= 2) && turn != Some(h);
            let count = hand.cards.len();
            let fan = places.hand_fan(at, count);
            let mut here = Vec::new();
            for (i, (serial, card)) in hand.cards.iter().enumerate() {
                if scene.card_covered(ui.painter(), places, (id, *serial, 9usize), places.card(at, count, i), Some(*card), dim, Cover::of(&fan, i)) {
                    here.push(*card);
                }
            }
            if count > 0 {
                let done = show.of(table, h).and_then(|(r, i)| r.hands.get(i)).is_none_or(|h| h.done);
                let name = if of == 1 { "You have".to_owned() } else { format!("Hand {}", h + 1) };
                labels::total_badge(ui, places, &fan, &here, show.stage == At::Play && !done, dim, &name);
            }
            scene.pile(ui.painter(), places, Pile::Hand(hand.key), hand.bet.into(), Spot::Hand(at), Width::BET, &amount, false);
        }

        // What he holds as insurance.
        let insured: u32 = show.insured.iter().sum();
        if insured > 0 && show.stage < At::Result {
            let words = format!("insurance {}", thousands(insured));
            let at = places.at(pos2(places.dealer_card(n, 0).left() - 14.0, places.dealer_y + places.dealer_w * 1.4 - 6.0));
            let style = Type { font: kit::mono_bold(places.label(places.pick(13.0, 11.0))), spacing: 0.0, floor: tabletop::LEAST_LABEL, glow: false, caps: false };
            let r = tabletop::words(ui.painter(), at, Align2::RIGHT_CENTER, places.len(200.0), &words, &style, kit::pal::muted());
            tabletop::named(ui, r, &words);
        }

        if show.stage >= At::Result {
            // Under the day's own count, which stands where the top left is.
            let at = places.headline();
            let at = pos2(at.x, places.pick(226.0, 156.0) + places.e);
            labels::headline(ui, places, scene, u64::from(id) * 2 + 1, at, &head_of(table, Money::PLAY), true);
            // It comes up after the result has stood a moment where nothing
            // was: a click too many on Stand must not skip.
            let left = REST - (time - self.felt.result_at);
            if left > 0.0 {
                ui.ctx().request_repaint_after(Duration::from_secs_f64(left));
            }
            let (label, line) = if answer.finished { ("See the board", "how everybody played them".to_owned()) } else { ("Next hand", format!("on to hand {}", answer.hand + 1)) };
            if rack::coral(ui, places, label, &line, left <= 0.0) {
                self.moved = answer.hand;
                // The next hand starts with nothing down.
                self.bet = Bet { last: if self.bet.n > 0 { self.bet.n } else { self.bet.last }, ..Bet::default() };
                self.felt.next_hand(table, 0, time);
                ui.ctx().request_repaint();
            }
            return;
        }
        if !playing {
            return;
        }
        // After an answer about insurance the other buttons come up in the
        // same place.
        let left = REST - (time - self.felt.answered);
        if left > 0.0 {
            ui.ctx().request_repaint_after(Duration::from_secs_f64(left));
        }
        let ready = !self.hands.busy() && left <= 0.0;
        let Some(round) = table.current() else { return };
        if round.asks {
            self.question(ui, places, answer, round, ready, time);
        } else if turn.is_some() {
            self.moves(ui, places, answer, ready);
        }
    }

    /// Insurance or even money: he asks in his own words, the answers stand
    /// where the upper keys do.
    fn question(&mut self, ui: &mut egui::Ui, places: &Places, answer: &Answer, round: &Round, ready: bool, time: f64) {
        let can_insure = answer.can(Play::Insure);
        let q = cards::question_words(round, Money::PLAY);
        let even = round.even_money();
        let [no, offer] = places.answers();
        rack::resting_keys(ui, places);
        // Turned off: it answers itself, once the cards are down.
        if ft::insure::get(ui.ctx()).skip {
            if ready {
                self.felt.answered = time;
                self.play(ui, Play::Decline);
            }
            return;
        }
        let mut reply = None;
        if rack::answer_button(ui, places, no, "No thanks", "", ready, false) {
            reply = Some(Play::Decline);
        }
        if rack::answer_button(ui, places, offer, q.shows, &q.yes, ready && (even || can_insure), true) {
            reply = Some(if even { Play::EvenMoney } else { Play::Insure });
        }
        if let Some(reply) = reply {
            ft::insure::answered(ui.ctx(), reply != Play::Decline);
        }
        if ft::insure::offers(ui.ctx()) && rack::stop_button(ui, places, ready) {
            ft::insure::switch(ui.ctx(), true);
            reply = Some(Play::Decline);
        }
        if let Some(reply) = reply {
            self.felt.answered = time;
            self.play(ui, reply);
        }
    }

    fn moves(&mut self, ui: &mut egui::Ui, places: &Places, answer: &Answer, ready: bool) {
        let mut can: Vec<(Play, Move, &str)> = Vec::new();
        if answer.can(Play::Double) {
            can.push((Play::Double, Move::Double, "Double"));
        }
        can.push((Play::Hit, Move::Hit, "Hit"));
        can.push((Play::Stand, Move::Stand, "Stand"));
        if answer.can(Play::Split) {
            can.push((Play::Split, Move::Split, "Split"));
        }
        if answer.can(Play::Surrender) {
            can.push((Play::Surrender, Move::Surrender, "Surrender"));
        }
        let kinds: Vec<Move> = can.iter().map(|c| c.1).collect();
        let mut pressed = None;
        for ((play, which, name), rect) in can.into_iter().zip(places.moves(&kinds)) {
            if rack::move_button(ui, places, rect, which, name, kinds.contains(&Move::Split), ready) {
                pressed = Some(play);
            }
        }
        if let Some(play) = pressed {
            self.play(ui, play);
        }
    }
}
