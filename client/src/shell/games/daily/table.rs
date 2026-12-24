//! A hand of the day on Igloo 21's full table: solo's look and its flights, one
//! place, play chips, no side bets. The site decides every card. `Show` (solo's)
//! says what of the site's last answer lies on the screen; the score at the top
//! left is this mode's purse, and chips fly from it and back to it.

use super::*;
use crate::shell::games::full_table::{
    self as ft, ice,
    labels::{self, Tone},
    rack, spot, Move, Nudge, Pile, Place, Places, Spot, Width,
};

/// What of the table is on screen, and what moves.
#[derive(Default)]
pub(super) struct Felt {
    scene: ft::Scene,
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
pub(super) fn chips_shown(
    answer: &Answer,
    table: Option<&Table>,
    show: Option<&Show>,
    bet: u32,
) -> u32 {
    let Some(table) = table else {
        return answer.chips.saturating_sub(bet);
    };
    let Some(show) = show else {
        return answer.chips;
    };
    let more = show::chips_taken(table).saturating_sub(show.taken);
    let less = if show.stage < At::Counted {
        show::chips_back(table)
    } else {
        0
    };
    (u64::from(answer.chips) + more)
        .saturating_sub(less)
        .min(u32::MAX.into()) as u32
}

fn amount(n: u64) -> String {
    thousands(u32::try_from(n).unwrap_or(u32::MAX))
}

/// The most that may be bet with `chips`, in the site's steps.
pub(super) fn most_of(chips: u32) -> u32 {
    let most = chips.min(MAX_BET) / BET_STEP * BET_STEP;
    if most < MIN_BET {
        0
    } else {
        most
    }
}

/// The chips put down for the next hand, and how they got there.
#[derive(Default)]
pub(super) struct Bet {
    pub n: u32,
    before: Vec<u32>,
}

impl Bet {
    pub(super) fn of(n: u32) -> Bet {
        Bet {
            n,
            before: Vec::new(),
        }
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
    if left > 0 {
        left
    } else {
        last
    }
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
        let Some(round) = &answer.round else {
            return false;
        };
        self.show.as_ref().is_some_and(|s| {
            self.hand == answer.hand && s.stage < At::Result && s.next(&table_of(round)).is_some()
        })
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
                self.ready_at = time
                    + if show.hands.len() > 1 {
                        SPLIT_STANDS
                    } else {
                        STANDS
                    };
            }
        }
        self.show = Some(show);
        self.scene.settle();
    }

    /// Take the steps whose time has come. The table never clears itself:
    /// "Next hand" does.
    fn advance(&mut self, ui: &egui::Ui, table: &Table, hand: u32, moves: bool, time: f64) {
        if self
            .show
            .as_ref()
            .is_none_or(|s| self.hand != hand || !s.fits(table))
        {
            self.look(table, hand, time);
        }
        // (More steps than any table asks for.)
        for _ in 0..200 {
            let Some(show) = &mut self.show else { return };
            let Some(step) = show.next(table).filter(|s| *s != Step::Clear) else {
                return;
            };
            if !fly::due(step, time, self.ready_at, moves) {
                break;
            }
            let before = show.clone();
            show.apply(step, table);
            let wait = show.wait(step, table);
            fly::send(&mut self.scene, step, &before, show, table);
            if step == Step::Result {
                self.result_at = time;
            }
            fly::after(
                &mut self.ready_at,
                step,
                wait,
                time,
                moves,
                show.hands.len() > 1,
            );
        }
        ui.ctx()
            .request_repaint_after(Duration::from_secs_f64((self.ready_at - time).max(0.0)));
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
    pub(super) fn table_page(
        &mut self,
        ui: &mut egui::Ui,
        desk: &mut Desk,
        answer: &Answer,
        time: f64,
    ) {
        let page = ui.max_rect();
        let mut places = Places::new(page);
        let stage = Stage::new(ui.ctx(), page);
        let round = self.round().cloned();
        let table = round.as_ref().map(table_of);
        self.felt.scene.aurora = desk.igloo.get().uses(Item::CardBacks);
        self.felt
            .scene
            .begin(time, desk.moves, CHIPS.map(u64::from));
        if let Some(table) = &table {
            self.felt.advance(ui, table, answer.hand, desk.moves, time);
        } else {
            self.bet.keep_within(most_of(answer.chips));
        }
        ice::wall(ui.painter(), &places);
        self.felt.scene.walrus(ui.painter(), &places);
        ice::table(ui.painter(), &places, table.is_none());
        match self.hands.problem() {
            // What went wrong is said where he speaks.
            Some(problem) => self.trouble_here(ui, &places, problem),
            None => {
                let says = self.walrus_says(answer, table.as_ref());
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
    fn score(
        &mut self,
        ui: &egui::Ui,
        places: &Places,
        stage: &Stage,
        answer: &Answer,
        table: Option<&Table>,
    ) -> Pos2 {
        let dealt = table.is_some();
        let over = table.is_some_and(Table::over);
        let number = if dealt { answer.hand } else { answer.hand + 1 }.clamp(1, HANDS as u32);
        let said = self
            .felt
            .show
            .as_ref()
            .is_some_and(|s| s.stage >= At::Result);
        // A hand whose cards are still coming has no square yet.
        let done = &answer.past[..answer.past.len().saturating_sub(usize::from(over && !said))];
        let chips = chips_shown(answer, table, self.felt.show.as_ref(), self.bet.n);
        // It counts up as the drawing's purse does.
        let chips = if self.felt.scene.moves() {
            let counting = ui.ctx().animate_value_with_time(
                egui::Id::unique("daily-chips"),
                chips as f32,
                0.5,
            );
            counting.round() as u32
        } else {
            chips
        };
        let painter = ui.painter();
        let left = places.rect.left() + places.len(places.pick(40.0, 16.0));
        let top = stage
            .raised(ui.max_rect().top())
            .at(0.0, stage.pick(82.0, 44.0))
            .y;
        let room = places.len(places.pick(260.0, 180.0));
        let style = |font: egui::FontId, spacing: f32, caps: bool| Type {
            font,
            spacing,
            floor: tabletop::LEAST_LABEL,
            glow: false,
            caps,
        };
        let label = style(
            kit::mono_bold(places.label(places.pick(14.0, 12.0))),
            0.08,
            true,
        );
        let hand = format!("Hand {number} of {HANDS}");
        let at = tabletop::words(
            painter,
            pos2(left, top),
            Align2::LEFT_TOP,
            room,
            &hand,
            &label,
            kit::pal::muted(),
        );
        tabletop::named(ui, at, &hand);
        let big = style(
            kit::mono_bold(places.font(places.pick(32.0, 22.0))),
            0.0,
            false,
        );
        let count = format!("{} chips", thousands(chips));
        let number_at = tabletop::words(
            painter,
            pos2(left, at.bottom() + places.len(6.0)),
            Align2::LEFT_TOP,
            room,
            &count,
            &big,
            kit::pal::warm_white(),
        );
        tabletop::named(ui, number_at, &count);
        let step = places.len(places.pick(20.0, 15.0)).max(11.0);
        let row = number_at.bottom() + places.len(8.0) + step / 2.0;
        for i in 0..HANDS {
            let at = pos2(left + step * (i as f32 + 0.5), row);
            match done.get(i) {
                Some(played) => square(painter, at, step * 0.66, played.gain),
                None => {
                    painter.circle_filled(
                        at,
                        places.len(2.0).max(1.0),
                        kit::pal::muted().gamma_multiply(0.6),
                    );
                }
            }
        }
        let all = Rect::from_min_size(
            pos2(left, row - step / 2.0),
            vec2(step * HANDS as f32, step),
        );
        tabletop::named(ui, all, &format!("{} of {HANDS} hands played", done.len()));
        ((number_at.center() - places.rect.min) / places.s).to_pos2()
    }

    /// The site can't be heard: its words and a button, in the bubble's place.
    fn trouble_here(&mut self, ui: &mut egui::Ui, places: &Places, problem: Problem) {
        let (corner, _) = places.bubble();
        let wide = (places.vw - corner.x - 12.0).min(places.pick(320.0, 270.0));
        let style = Type {
            font: kit::text_medium(places.font(places.pick(15.0, 13.0))),
            spacing: 0.0,
            floor: tabletop::LEAST_WORDS,
            glow: false,
            caps: false,
        };
        let at = places.at(corner);
        let lines = [
            (words_of(problem), kit::pal::text()),
            ("Solo works as always.", kit::pal::muted()),
        ];
        let mut y = at.y;
        for (words, color) in lines {
            let r = tabletop::paragraph(
                ui.painter(),
                pos2(at.x, y),
                Align2::LEFT_TOP,
                places.len(wide),
                4,
                words,
                &style,
                color,
            );
            tabletop::named(ui, r, words);
            y = r.bottom() + places.len(4.0);
        }
        let top = (y - places.rect.top()) / places.s + 4.0;
        let button = Rect::from_min_size(
            pos2(corner.x, top),
            vec2(places.pick(150.0, 130.0), places.pick(38.0, 30.0)),
        );
        if rack::out_button(
            ui,
            places,
            button,
            "Try again",
            "Try again",
            !self.hands.busy(),
        ) {
            self.hands.ask(None, repaint(ui.ctx()));
        }
    }

    fn walrus_says(&self, answer: &Answer, table: Option<&Table>) -> String {
        let Some((table, show)) = table.zip(self.felt.show.as_ref()) else {
            return if answer.hand > 0 {
                "Next one. How much?".into()
            } else {
                "Evening. How much are you in for?".into()
            };
        };
        let dealing = show.dealer < 2 || show.hands.iter().any(|h| h.cards.len() < 2);
        let Some(round) = &table.round else {
            return String::new();
        };
        if show.stage >= At::Result {
            let net = table.gain().shells;
            let one =
                |o: rules::Outcome| round.hands.len() == 1 && round.hands[0].outcome == Some(o);
            return match () {
                _ if net > 0 => "Well played. That's yours.",
                _ if one(rules::Outcome::Surrender) => "Wise. Half of it goes home with you.",
                _ if net < 0 && one(rules::Outcome::Bust) => {
                    "One too many. Happens to me all the time."
                }
                _ if net < 0 => "Mine, this time.",
                _ => "Nobody's. Keep it.",
            }
            .into();
        }
        if show.stage > At::Play || dealing {
            return "Let me see...".into();
        }
        if round.asks {
            return if round.even_money() {
                "A blackjack! But I have an ace. Even money?".into()
            } else {
                "An ace. Would you like insurance?".into()
            };
        }
        let Some(hand) = in_turn(show, table).and_then(|h| show.hands.get(h)) else {
            return "Let me see...".into();
        };
        if show.hands.len() == 1 && hand.cards.len() == 2 && round.insured > 0 && !table.over() {
            return "No blackjack here. I keep the insurance, we play on.".into();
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
        let Some((foot, size)) = places.me(show.map_or(1, |s| s.hands.len().max(1))) else {
            return;
        };
        let d = desk.dressed();
        let size = places.len(size) * (0.5 + 0.5 * d.relative_size().min(1.0));
        let mut foot = places.at(foot);
        let mut pose = kit::sprite::Pose::default();
        let ended = table.filter(|_| show.is_some_and(|s| s.stage >= At::Result));
        let outcomes: Vec<_> = ended
            .iter()
            .filter_map(|t| t.round.as_ref())
            .flat_map(|r| &r.hands)
            .filter_map(|h| h.outcome)
            .collect();
        let cheers = ended.is_some_and(|t| t.gain().shells > 0);
        let bust = !outcomes.is_empty() && outcomes.iter().all(|o| *o == rules::Outcome::Bust);
        let lost = !cheers
            && !bust
            && outcomes
                .iter()
                .any(|o| matches!(o, rules::Outcome::Lose | rules::Outcome::Bust));
        let mine = show
            .zip(table)
            .filter(|_| ended.is_none())
            .and_then(|(s, t)| {
                let cards: Vec<_> = s
                    .hands
                    .get(in_turn(s, t)?)?
                    .cards
                    .iter()
                    .map(|c| c.1)
                    .collect();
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
        let stands = buddy::standing(&d, foot, size);
        art::paint_buddy(ui.painter(), &d, stands, size, pose);
        if bust || mine.is_some_and(|t| t > 21) {
            let (eyes, reach) = art::eyes(&d);
            let at = pos2(
                stands.x + (eyes.x - 0.5) * size,
                stands.y - (1.0 - eyes.y) * size,
            );
            igloo_art::paint_paws(
                ui.painter(),
                at,
                reach * size * 1.15,
                art::glow_color(d.buddy.glow),
            );
        }
    }

    // ----------------------------------------------------------- Betting ---

    fn bet_screen(&mut self, ui: &mut egui::Ui, places: &Places, answer: &Answer, time: f64) {
        let most = most_of(answer.chips);
        let n = self.bet.n;
        let open = !self.hands.busy();
        let mut pressed = None;
        labels::title(ui, places, "Place your bet");
        let faces = CHIPS.map(|v| (thousands(v), format!("{v} chip")));
        let chips: [rack::RackChip; 3] = std::array::from_fn(|i| rack::RackChip {
            label: &faces[i].0,
            name: &faces[i].1,
        });
        if let Some(i) = rack::rack(ui, places, &mut self.felt.scene, &chips, self.chip, open) {
            pressed = Some(Press::Chip(i));
        }
        let max_name = format!("The most: {}", thousands(most));
        let look = rack::RackButtons {
            enabled: [
                self.bet.can_undo(),
                n > 0,
                n > 0 && n <= most.saturating_sub(n),
                n < most,
            ]
            .map(|on| on && open),
            double_name: "Double your bet",
            max_name: &max_name,
        };
        if let Some(i) = rack::rack_buttons(ui, places, &look) {
            pressed = Some([Press::Undo, Press::Clear, Press::Double, Press::Max][i]);
        }
        let name = if n > 0 {
            format!("Your bet {}", thousands(n))
        } else {
            "Your bet".to_owned()
        };
        let ring = spot::PlaceLook {
            name: &name,
            empty: n == 0,
            tabs: None,
            names_inside: false,
            enabled: open,
        };
        if spot::place(ui, places, &mut self.felt.scene, Place::Middle, &ring).is_some() {
            pressed = Some(Press::Ring);
        }
        self.felt.scene.pile(
            ui.painter(),
            places,
            Pile::Bet(Place::Middle),
            n.into(),
            Spot::Bet(Place::Middle),
            Width::BET,
            &amount,
            false,
        );

        let same = answer
            .round
            .as_ref()
            .is_some_and(|r| r.stake == rules::Stake::Shells(n));
        let under = match n {
            0 => "click a chip first".to_owned(),
            _ if same => format!("same as last time · win +{}", thousands(n)),
            _ => format!("win {} more", thousands(n)),
        };
        let words = if n == 0 {
            "Deal".to_owned()
        } else {
            format!("Deal {}", thousands(n))
        };
        // A click too many on "Next hand" must not deal.
        let wait = REST - (time - self.felt.cleared_at);
        if wait > 0.0 {
            ui.ctx()
                .request_repaint_after(Duration::from_secs_f64(wait));
        }
        if rack::coral(
            ui,
            places,
            &words,
            &under,
            open && wait <= 0.0 && n > 0 && answer.can(Play::Deal(n)),
        ) {
            self.play(ui, Play::Deal(n));
        } else if let Some(press) = pressed {
            self.press(press, most);
            ui.ctx().request_repaint();
        }
    }

    /// A press while betting: change the bet and send the chips that moved.
    pub(super) fn press(&mut self, press: Press, most: u32) {
        let was = self.bet.n;
        let room = most.saturating_sub(was);
        match press {
            // A chip that is clicked is picked; with no bet yet, or when it is
            // picked already, it goes into the ring by itself.
            Press::Chip(i) => {
                let again = i == self.chip || was == 0;
                self.chip = i.min(2);
                if again {
                    self.press(Press::Ring, most);
                }
                return;
            }
            Press::Ring => match CHIPS[self.chip].min(room) {
                0 => self.felt.scene.nudge(if was > 0 {
                    Nudge::Pile(Pile::Bet(Place::Middle))
                } else {
                    Nudge::Ring(Place::Middle)
                }),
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
        let now = self.felt.scene.now();
        let ring = Spot::Bet(Place::Middle);
        fly::moved(
            &mut self.felt.scene,
            now,
            Pile::Bet(Place::Middle),
            (from, width),
            (ring, Width::BET),
            self.bet.n,
            was,
        );
    }

    // ------------------------------------------------------------ A hand ---

    fn on_table(
        &mut self,
        ui: &mut egui::Ui,
        places: &Places,
        answer: &Answer,
        table: &Table,
        time: f64,
    ) {
        let Some(show) = self.felt.show.clone() else {
            return;
        };
        let Some(round) = &table.round else { return };
        let of = show.hands.len();
        let id = answer.hand;
        let scene = &mut self.felt.scene;

        // Mr. Walrus's cards: a back lies where the card not yet sent is.
        let n = show.dealer.max(2);
        for i in 0..show.dealer {
            let face = round
                .dealer
                .get(i)
                .copied()
                .filter(|_| i != 1 || show.open());
            scene.card(
                ui.painter(),
                places,
                (id, 0u32, i),
                places.dealer_card(n, i),
                face,
                false,
            );
        }
        if show.dealer > 0 {
            let seen = if show.open() { show.dealer } else { 1 };
            let sees: Vec<_> = round.dealer.iter().take(seen).copied().collect();
            labels::dealer_total(
                ui,
                places,
                n,
                if show.open() {
                    "Walrus has"
                } else {
                    "Walrus shows"
                },
                &cards::total_words(&sees),
            );
        }

        // Yours, the largest thing on the table.
        let playing = show.stage == At::Play && show.next(table).is_none() && table.playing();
        let turn = in_turn(&show, table);
        for (h, hand) in show.hands.iter().enumerate() {
            let dim = of > 1
                && show.stage == At::Play
                && table.playing()
                && show.dealer >= 2
                && show.hands.iter().all(|h| h.cards.len() >= 2)
                && turn != Some(h);
            let count = hand.cards.len();
            for (i, (serial, card)) in hand.cards.iter().enumerate() {
                scene.card(
                    ui.painter(),
                    places,
                    (id, *serial, 9usize),
                    places.card(h, of, count, i),
                    Some(*card),
                    dim,
                );
            }
            if count > 0 {
                let mine: Vec<_> = hand.cards.iter().map(|c| c.1).collect();
                let total = cards::total_words(&mine);
                let color = labels::total_color(rules::total(&mine).0);
                if of == 1 {
                    labels::my_total(ui, places, count, "You have", &total, color);
                } else {
                    labels::hand_total(ui, places, h, of, &total, color, dim);
                    // For a screen reader: which hand, and where it is.
                    let state = if turn == Some(h) && table.playing() {
                        "in play"
                    } else {
                        "waiting"
                    };
                    tabletop::named(
                        ui,
                        places.area(places.card(h, of, count, 0)),
                        &format!("Hand {}: {total}, {state}", h + 1),
                    );
                }
            }
            let at = Spot::Hand {
                hand: h as u8,
                of: of as u8,
            };
            scene.pile(
                ui.painter(),
                places,
                Pile::Hand(hand.key),
                hand.bet.into(),
                at,
                Width::hand(of),
                &amount,
                false,
            );
        }

        // What he holds as insurance.
        let insured: u32 = show.insured.iter().sum();
        if insured > 0 && show.stage < At::Result {
            let words = format!("insurance {}", thousands(insured));
            let at = places.at(pos2(
                places.dealer_card(n, 0).left() - 14.0,
                places.dealer_y + places.dealer_w * 1.4 - 6.0,
            ));
            let style = Type {
                font: kit::mono_bold(places.label(places.pick(13.0, 11.0))),
                spacing: 0.0,
                floor: tabletop::LEAST_LABEL,
                glow: false,
                caps: false,
            };
            let r = tabletop::words(
                ui.painter(),
                at,
                Align2::RIGHT_CENTER,
                places.len(200.0),
                &words,
                &style,
                kit::pal::muted(),
            );
            tabletop::named(ui, r, &words);
        }

        if show.stage >= At::Result {
            let (title, sentence, tone): (String, String, Tone) = result_of(table, Money::PLAY);
            labels::headline(
                ui,
                places,
                scene,
                u64::from(id) * 2 + 1,
                &title,
                &sentence,
                tone,
            );
            // It comes up after the result has stood a moment where nothing
            // was: a click too many on Stand must not skip.
            let left = REST - (time - self.felt.result_at);
            if left > 0.0 {
                ui.ctx()
                    .request_repaint_after(Duration::from_secs_f64(left));
            }
            let (label, line) = if answer.finished {
                ("See the board", "how everyone did".to_owned())
            } else {
                ("Next hand", format!("on to hand {}", answer.hand + 1))
            };
            if rack::coral(ui, places, label, &line, left <= 0.0) {
                self.moved = answer.hand;
                self.bet.keep_within(most_of(answer.chips));
                self.felt
                    .next_hand(table, if answer.finished { 0 } else { self.bet.n }, time);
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
            ui.ctx()
                .request_repaint_after(Duration::from_secs_f64(left));
        }
        let ready = !self.hands.busy() && left <= 0.0;
        let Some(round) = table.current() else { return };
        if round.asks {
            self.question(ui, places, answer, round, ready, time);
        } else if let Some(h) = turn {
            self.moves(ui, places, answer, &show, round, h, ready);
        }
    }

    /// Insurance or even money: the question in the headline's place, the
    /// answers where Hit and Stand are.
    fn question(
        &mut self,
        ui: &mut egui::Ui,
        places: &Places,
        answer: &Answer,
        round: &Round,
        ready: bool,
        time: f64,
    ) {
        let can_insure = answer.can(Play::Insure);
        let q = cards::question_words(round, Money::PLAY, can_insure);
        labels::headline(
            ui,
            places,
            &mut self.felt.scene,
            u64::from(answer.hand) * 2 + u64::from(u32::MAX),
            q.title,
            &q.sentence,
            Tone::Even,
        );
        let rects = places.moves(&[Move::Hit, Move::Stand]);
        let mut reply = None;
        if rack::answer_button(
            ui,
            places,
            rects[0],
            Move::Surrender,
            "No thanks",
            q.no,
            ready,
        ) {
            reply = Some(Play::Decline);
        }
        if (round.even_money() || can_insure)
            && rack::answer_button(ui, places, rects[1], Move::Double, q.shows, &q.yes, ready)
        {
            reply = Some(if round.even_money() {
                Play::EvenMoney
            } else {
                Play::Insure
            });
        }
        if let Some(reply) = reply {
            self.felt.answered = time;
            self.play(ui, reply);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn moves(
        &mut self,
        ui: &mut egui::Ui,
        places: &Places,
        answer: &Answer,
        show: &Show,
        round: &Round,
        h: usize,
        ready: bool,
    ) {
        let Some(hand) = show.hands.get(h) else {
            return;
        };
        let mine: Vec<_> = hand.cards.iter().map(|c| c.1).collect();
        let [double, split, give_up] = move_words(round.stake, Money::PLAY);
        let stay = format!("stay on {}", cards::total_words(&mine));
        let mut can: Vec<(Play, Move, &str, &str)> = Vec::new();
        if answer.can(Play::Double) {
            can.push((Play::Double, Move::Double, "Double", &double));
        }
        can.push((Play::Hit, Move::Hit, "Hit", "take a card"));
        can.push((Play::Stand, Move::Stand, "Stand", &stay));
        if answer.can(Play::Split) {
            can.push((Play::Split, Move::Split, "Split", &split));
        }
        if answer.can(Play::Surrender) {
            can.push((Play::Surrender, Move::Surrender, "Surrender", &give_up));
        }
        let kinds: Vec<Move> = can.iter().map(|c| c.1).collect();
        let mut pressed = None;
        for ((play, which, name, under), rect) in can.into_iter().zip(places.moves(&kinds)) {
            if rack::move_button(ui, places, rect, which, name, under, ready) {
                pressed = Some(play);
            }
        }
        if let Some(play) = pressed {
            self.play(ui, play);
        }
    }
}
