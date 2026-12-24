//! The cards as they lie on the old calm table: which have been laid, and the
//! table drawn from them. The hands of the day play on it; Igloo 21's own table
//! is `solo`.

use super::*;

/// How many cards lie on the table so far.
#[derive(Clone, PartialEq, Debug, Default)]
struct Laid {
    hands: Vec<usize>,
    dealer: usize,
    /// The dealer's second card lies open.
    open: bool,
}

/// A card's place: whose (`None` = the dealer's) and which.
type Place = (Option<usize>, usize);

/// What `Laid::next` did.
#[derive(PartialEq, Debug)]
enum Step {
    Card(Place),
    /// The dealer's hidden card was turned over.
    Turn,
    /// Everything lies there already.
    Nothing,
}

impl Laid {
    fn all(round: &Round) -> Laid {
        Laid { hands: round.hands.iter().map(|h| h.cards.len()).collect(), dealer: if round.over() { round.dealer.len() } else { 2 }, open: round.over() }
    }

    /// Hand `i` was split: one card of the pair to each side.
    fn split(&mut self, i: usize) {
        if i < self.hands.len() {
            self.hands[i] = 1;
            self.hands.insert(i + 1, 1);
        }
    }

    /// Lay the next card, or open the dealer's.
    fn next(&mut self, round: &Round) -> Step {
        let goal = Laid::all(round);
        self.hands.resize(goal.hands.len(), 1);
        if goal == *self {
            return Step::Nothing;
        }
        // The deal goes around: player, dealer, player, dealer.
        let mine = self.hands[0];
        let whose = if round.hands.len() == 1 && mine < 2 && self.dealer >= mine {
            Some(0)
        } else if self.dealer < 2 {
            None
        } else if let Some(i) = (0..goal.hands.len()).find(|i| self.hands[*i] < goal.hands[*i]) {
            Some(i)
        } else if !self.open {
            self.open = true;
            return Step::Turn;
        } else {
            None
        };
        let lies = whose.map_or(&mut self.dealer, |i| &mut self.hands[i]);
        *lies += 1;
        Step::Card((whose, *lies - 1))
    }
}

/// The cards as they lie on the table: solo's and the hands of the day's.
#[derive(Default)]
pub(in crate::shell::games) struct Felt {
    laid: Laid,
    /// The card on its way, or the last one that was.
    newest: Option<Place>,
    /// When the last card was laid.
    at: f64,
    /// The page knows what lies on the table (not right after it opens).
    looked: bool,
}

impl Felt {
    /// Lay the next card when its time has come and everything is saved.
    pub(in crate::shell::games) fn lay(&mut self, ui: &egui::Ui, round: Option<&Round>, settled: bool, moves: bool, time: f64) {
        let Some(round) = round else { return };
        if !std::mem::replace(&mut self.looked, true) || !moves && settled {
            // What was there before, or no movement wanted: all at once.
            self.laid = Laid::all(round);
            return;
        }
        if !settled {
            ui.ctx().request_repaint_after(Duration::from_millis(10));
            return;
        }
        if self.laid != Laid::all(round) {
            let walrus = self.laid.hands == Laid::all(round).hands && self.laid.dealer >= 2;
            if time - self.at >= if walrus { WALRUS_BEAT } else { BEAT } {
                self.newest = match self.laid.next(round) {
                    Step::Card(place) => Some(place),
                    // Turning a card over moves nothing.
                    Step::Turn | Step::Nothing => None,
                };
                self.at = time;
            }
            ui.ctx().request_repaint();
        } else if time - self.at < f64::from(SLIDE + RESULT) {
            ui.ctx().request_repaint();
        }
    }

    /// The walrus's second card lies open.
    pub(in crate::shell::games) fn turned(&self) -> bool {
        self.laid.open
    }

    /// How many cards of the hand being played lie there.
    pub(in crate::shell::games) fn laid_in_play(&self, round: &Round) -> usize {
        let h = round.active().unwrap_or(round.hands.len().saturating_sub(1));
        self.laid.hands.get(h).copied().unwrap_or(0)
    }

    /// The total of the hand being played, as its cards lie there.
    pub(in crate::shell::games) fn laid_total(&self, round: &Round) -> u32 {
        let h = round.active().unwrap_or(round.hands.len().saturating_sub(1));
        let laid = self.laid.hands.get(h).copied().unwrap_or(0);
        round.hands.get(h).map_or(0, |hand| rules::total(&hand.cards[..laid.min(hand.cards.len())]).0)
    }

    /// How far the result has come up, 0 to 1.
    fn result_shown(&self, time: f64, moves: bool) -> f32 {
        if moves { (((time - self.at) as f32 - SLIDE) / RESULT).clamp(0.0, 1.0) } else { 1.0 }
    }

    pub(in crate::shell::games) fn busy(&self, round: Option<&Round>, settled: bool) -> bool {
        !settled || round.is_some_and(|r| self.looked && self.laid != Laid::all(r))
    }

    /// An empty table, ready for the first card of a new hand.
    fn clear(&mut self, time: f64) {
        (self.laid, self.newest, self.at) = (Laid { hands: vec![0], ..Laid::default() }, None, time - BEAT);
    }

    /// A hand of the day was just dealt: lay it card by card.
    pub(in crate::shell::games) fn dealt(&mut self, time: f64) {
        self.clear(time);
        self.looked = true;
    }

    /// Long enough since the last card for a new button to take a press.
    pub(in crate::shell::games) fn rested(&self, ui: &egui::Ui, time: f64) -> bool {
        let left = REST - (time - self.at);
        if left > 0.0 {
            ui.ctx().request_repaint_after(Duration::from_secs_f64(left));
        }
        left <= 0.0
    }

    /// Hand `i` was split.
    pub(in crate::shell::games) fn split(&mut self, i: usize) {
        self.laid.split(i);
    }
}

/// What the table shows.
pub(in crate::shell::games) struct View<'a> {
    pub round: Option<&'a Round>,
    pub moves: bool,
    /// The aurora card backs.
    pub aurora: bool,
    pub buddy: Dressed,
    /// The walrus has just topped up an empty purse.
    pub helped: bool,
    pub money: Money,
    /// What the walrus says while the table is empty, if not its greeting.
    pub greeting: Option<&'static str>,
    /// Something of the story, said in place of any of those.
    pub aside: Option<&'a str>,
}

impl Felt {
    pub(in crate::shell::games) fn table(&self, ui: &egui::Ui, stage: &Stage, view: &View, time: f64, busy: bool) {
        let round = view.round;
        // How it ended, once everybody can see it.
        let ended = round.filter(|r| r.over() && !busy);
        let outcomes: Vec<Outcome> = ended.iter().flat_map(|r| &r.hands).filter_map(|h| h.outcome).collect();
        let won = ended.is_some_and(|r| came_out_ahead(r.gain()));

        let face = if won && outcomes.contains(&Outcome::Blackjack) {
            Walrus::Surprised
        } else if won {
            Walrus::Groaning
        } else if view.helped {
            Walrus::Pleased
        } else if outcomes.iter().any(|o| matches!(o, Outcome::Lose | Outcome::Bust)) {
            Walrus::Winking
        } else if busy && self.laid.open {
            Walrus::Thinking
        } else if busy {
            Walrus::Dealing
        } else {
            Walrus::Calm
        };
        let line = view.aside.or(view.greeting.filter(|_| round.is_none())).map_or_else(|| self.walrus_says(round, &outcomes, view.helped, busy), str::to_owned);
        tabletop::ledge(ui, stage, &board::solo_ledge(stage), face, Some(&line), view.moves);

        let mut mine = 0;
        if let Some(round) = round {
            self.walrus_cards(ui, stage, view, round, time, busy);
            mine = if round.hands.len() == 1 { self.one_hand(ui, stage, view, round, time, busy) } else { self.hands_apart(ui, stage, view, round, time, busy) };
            if let Some(ended) = ended {
                let (title, sentence) = headline_words(ended, view.money);
                let ending = ending_of(ended, view.money);
                board::result_words(ui, stage, &title, &sentence, ending.color, self.result_shown(time, view.moves));
                // Both totals, for a screen reader.
                tabletop::named(ui, stage.centred(0.0, stage.pick(350.0, 232.0), 1.0, 1.0), &ending.totals);
            }
            if !sides_taken(stage, Some(round)) {
                self.at_stake(ui, stage, view, round, busy);
            }
        }
        self.player(ui, stage, view, time, mine, &outcomes, busy);
    }

    /// Where a card lies on its way to `to`, or there.
    fn slid(&self, stage: &Stage, to: Rect, flying: bool, time: f64, moves: bool) -> Rect {
        if !flying || !moves {
            return to;
        }
        let t = (((time - self.at) as f32) / SLIDE).clamp(0.0, 1.0);
        let from = stage.mid(0.0, stage.pick(210.0, 118.0));
        Rect::from_min_size(from.lerp(to.min, 1.0 - (1.0 - t).powi(3)), to.size())
    }

    fn walrus_cards(&self, ui: &egui::Ui, stage: &Stage, view: &View, round: &Round, time: f64, busy: bool) {
        let painter = ui.painter();
        // While a hand of the day is played only the open card is known: a
        // back lies where the other one is.
        let cards_there = if round.over() { round.dealer.len() } else { round.dealer.len().max(2) };
        let shown = self.laid.dealer.min(cards_there);
        let slid = (((time - self.at) as f32) / SLIDE).clamp(0.0, 1.0);
        // The hidden card turns over: narrow to its edge, then wide again.
        let turning = view.moves && self.laid.open && shown == 2 && slid < 1.0;
        let shade = if !busy && round.over() && came_out_ahead(round.gain()) { Shade::Dim } else { Shade::Plain };
        for i in 0..shown {
            let to = board::walrus_card(stage, shown, i, false);
            let c = round.dealer.get(i).copied();
            if i == 1 && turning {
                let slid = 1.0 - (1.0 - slid).powi(3);
                let thin = Rect::from_center_size(to.center(), vec2(to.width() * (1.0 - 2.0 * slid).abs().max(0.04), to.height()));
                tabletop::card(painter, thin, c.filter(|_| slid > 0.5).map(|c| (c.face(), c.suit())), Shade::Plain, view.aurora);
                continue;
            }
            let seen = c.filter(|_| i != 1 || self.laid.open);
            let rect = self.slid(stage, to, self.newest == Some((None, i)), time, view.moves);
            tabletop::card(painter, rect, seen.map(|c| (c.face(), c.suit())), shade, view.aurora);
        }
        if shown >= 2 {
            let sees: Vec<_> = round.dealer.iter().take(if self.laid.open { shown } else { 1 }).copied().collect();
            let label = if self.laid.open { "Walrus has" } else { "Walrus shows" };
            board::walrus_total(ui, stage, label, &total_words(&sees), false);
        }
    }

    /// The player's one hand. Returns its total.
    fn one_hand(&self, ui: &egui::Ui, stage: &Stage, view: &View, round: &Round, time: f64, busy: bool) -> u32 {
        let Some(hand) = round.hands.first() else { return 0 };
        let laid = self.laid.hands.first().copied().unwrap_or(0).min(hand.cards.len());
        if laid == 0 {
            return 0;
        }
        let ended = round.over() && !busy;
        let gain = round.hand_gain();
        let (won, lost) = (ended && came_out_ahead(gain), ended && !came_out_ahead(gain) && gain != Gain::default());
        let shade = if won { Shade::Lit } else if lost { Shade::Dim } else { Shade::Plain };
        for (i, c) in hand.cards.iter().take(laid).enumerate() {
            let to = board::my_card(stage, laid, i);
            let rect = self.slid(stage, to, self.newest == Some((Some(0), i)), time, view.moves);
            tabletop::card(ui.painter(), rect, Some((c.face(), c.suit())), shade, view.aurora);
        }
        let cards = &hand.cards[..laid];
        let number = if won { kit::pal::mint() } else if lost { kit::pal::muted() } else { kit::pal::warm_white() };
        board::my_total(ui, stage, &total_words(cards), kit::pal::cyan(), number);
        if let Some(words) = side_won(&round.sides, ended, &|chips| view.money.short(chips)).filter(|_| laid >= 2) {
            board::side_badge(ui, stage, &words);
        }
        rules::total(cards).0
    }

    /// Split: each hand in its own column, the one being played marked.
    /// Returns the total of that one.
    fn hands_apart(&self, ui: &egui::Ui, stage: &Stage, view: &View, round: &Round, time: f64, busy: bool) -> u32 {
        let n = round.hands.len();
        let ended = round.over() && !busy;
        let p = board::split_places(stage, n);
        let board::Split { left, wide, gap, card_w, label_y, cards_y, total_y } = p;
        let mut mine = 0;
        for (h, hand) in round.hands.iter().enumerate() {
            let x = left + (wide + gap) * h as f32;
            let middle = x + wide / 2.0;
            let active = !busy && round.active() == Some(h);
            let laid = self.laid.hands.get(h).copied().unwrap_or(0).min(hand.cards.len());
            if laid == 0 {
                continue;
            }
            let outcome = hand.outcome.filter(|_| ended);
            let shade = match outcome {
                Some(Outcome::Win | Outcome::Blackjack) => Shade::Lit,
                Some(Outcome::Lose | Outcome::Bust) => Shade::Dim,
                Some(_) => Shade::Plain,
                None if active || round.over() => Shade::Plain,
                None => Shade::Dim,
            };
            let step = if laid > 1 { (card_w + 4.0).min((wide - card_w) / (laid - 1) as f32) } else { 0.0 };
            let start = middle - (card_w + step * (laid - 1) as f32) / 2.0;
            for (i, c) in hand.cards.iter().take(laid).enumerate() {
                let to = stage.mid_area(start + step * i as f32, cards_y, card_w, card_w * tabletop::CARD_TALL);
                let to = self.slid(stage, to, self.newest == Some((Some(h), i)), time, view.moves);
                tabletop::card(ui.painter(), to, Some((c.face(), c.suit())), shade, view.aurora);
            }
            let cards = &hand.cards[..laid];
            if active || n == 1 {
                mine = rules::total(cards).0;
            }
            let (state, color) = match outcome {
                Some(Outcome::Win | Outcome::Blackjack | Outcome::EvenMoney) => ("You win", kit::pal::mint()),
                Some(Outcome::Push) => ("Push", kit::pal::warm_white()),
                Some(Outcome::Lose | Outcome::Surrender) => ("Lost", kit::pal::amber()),
                Some(Outcome::Bust) => ("Over 21", kit::pal::amber()),
                None if active => ("This hand", kit::pal::cyan()),
                None if hand.done => ("Played", kit::pal::muted()),
                None => ("Next", kit::pal::muted()),
            };
            say(ui, stage, middle, label_y, wide, state, &Type::label(stage, stage.pick(14.0, 11.0)), color);
            let number = if active { kit::pal::warm_white() } else { kit::pal::text() };
            let total = say(ui, stage, middle, total_y, wide, &total_words(cards), &Type::number(stage, stage.pick(34.0, 22.0)), number);
            if active {
                ui.painter().hline(total.x_range().expand(stage.len(14.0)), total.bottom(), Stroke::new(2.0, kit::pal::cyan()));
            }
            let bet = format!("bet {}", stake_short(round.stake, 1 + u32::from(hand.doubled), view.money));
            say(ui, stage, middle, total_y + stage.pick(48.0, 32.0), wide, &bet, &Type::body(stage, stage.pick(15.0, 12.0)), kit::pal::muted());
            let rect = stage.mid_area(x, label_y, wide, total_y + stage.pick(68.0, 46.0) - label_y);
            tabletop::named(ui, rect, &format!("Hand {}: {}, {state}, {bet}", h + 1, total_words(cards)));
        }
        mine
    }

    /// The bet of the hand on the table, at the right.
    fn at_stake(&self, ui: &egui::Ui, stage: &Stage, view: &View, round: &Round, busy: bool) {
        // A split or a double is shown once its cards lie there.
        if self.laid.hands.len() != round.hands.len() {
            return;
        }
        let times = stakes(round);
        let amount = stake_short(round.stake, times, view.money);
        let mut under = Vec::new();
        if round.over() && !busy {
            let gain = round.hand_gain();
            under.push(match () {
                _ if came_out_ahead(gain) => ("won".to_owned(), kit::pal::mint()),
                _ if gain == Gain::default() => ("bet back".to_owned(), kit::pal::muted()),
                _ => ("lost".to_owned(), kit::pal::coral()),
            });
        } else {
            under.push(match round.hands.len() {
                1 => (format!("win {}", signed(scaled(if_it_ends(round.stake, Outcome::Win), times), view.money)), kit::pal::mint()),
                2 => ("on both hands".to_owned(), kit::pal::muted()),
                n => (format!("on all {n} hands"), kit::pal::muted()),
            });
            if round.insured > 0 {
                under.push((format!("insurance {}", view.money.short(round.insured)), kit::pal::muted()));
            }
        }
        if self.laid.hands.first().is_some_and(|n| *n >= 2) {
            under.extend(side_lines(&round.sides, round.over() && !busy, &|chips| view.money.short(chips)));
        }
        let cards = match &self.laid.hands[..] {
            [one] => Some(*one),
            _ => None,
        };
        board::bet_column(ui, stage, &amount, &under, cards);
    }

    /// The buddy sits on the player's side and feels every card.
    #[allow(clippy::too_many_arguments)]
    fn player(&self, ui: &egui::Ui, stage: &Stage, view: &View, time: f64, mine: u32, outcomes: &[Outcome], busy: bool) {
        let round = view.round;
        if sides_taken(stage, round) {
            return;
        }
        let (dx, foot_y, tall) = if round.is_none() { board::buddy_bet_place(stage, false) } else { board::buddy_place(stage) };
        let d = view.buddy;
        let size = stage.len(tall) * (0.5 + 0.5 * d.relative_size().min(1.0));
        let t = time as f32;
        let mut foot = stage.mid(dx, foot_y);
        let mut pose = kit::sprite::Pose::default();
        // Only for going home with more: a split can win a hand and lose shells.
        let cheers = !busy && round.is_some_and(|r| r.over() && came_out_ahead(r.gain()));
        let bust = !busy && !outcomes.is_empty() && outcomes.iter().all(|o| *o == Outcome::Bust) || busy && mine > 21;
        let playing = round.is_some_and(|r| !r.over());
        let lost = !cheers && !bust && outcomes.iter().any(|o| matches!(o, Outcome::Lose | Outcome::Bust));
        let nervous = !cheers && !bust && playing && (12..=16).contains(&mine);
        if view.moves {
            let since = (time - self.at) as f32;
            if cheers && since < 3.0 {
                foot.y -= stage.len(20.0) * (since * 7.0).sin().abs() * (1.0 - since / 3.0);
                ui.ctx().request_repaint();
            } else if nervous {
                foot.x += (t * 26.0).sin() * stage.len(1.1);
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
        let painter = ui.painter();
        let stands = buddy::standing(&d, foot, size);
        art::paint_buddy(painter, &d, stands, size, pose);
        if bust {
            let (eyes, reach) = art::eyes(&d);
            let at = pos2(stands.x + (eyes.x - 0.5) * size, stands.y - (1.0 - eyes.y) * size);
            igloo_art::paint_paws(painter, at, reach * size * 1.15, art::glow_color(d.buddy.glow));
        }
    }

    fn walrus_says(&self, round: Option<&Round>, outcomes: &[Outcome], helped: bool, busy: bool) -> String {
        if helped {
            return format!("Topped up to {WALRUS_TO}, on the house. Everybody has nights like that.");
        }
        let Some(round) = round else { return "Evening. How much are you in for?".into() };
        if busy {
            return if self.laid.open && self.laid.hands == Laid::all(round).hands { "Let me see...".into() } else { "Mind the cold ones.".into() };
        }
        if round.asks {
            return if round.even_money() { "A blackjack! But I have an ace. Even money?".into() } else { "An ace. Would you like insurance?".into() };
        }
        if !round.over() && round.insured > 0 && round.hands.len() == 1 && round.hands[0].cards.len() == 2 {
            return "No blackjack here. I keep the insurance, we play on.".into();
        }
        if !round.over() {
            return match rules::total(&round.hands[round.active().unwrap_or(0)].cards).0 {
                0..=11 => "One more can't hurt you.".into(),
                12..=16 => "A tricky one. No hurry.".into(),
                _ => "Looks fine from here.".into(),
            };
        }
        let dealer = rules::total(&round.dealer).0;
        if outcomes.len() > 1 && !came_out_ahead(round.gain()) {
            return format!("{dealer} for me. Another one?");
        }
        match outcomes.first() {
            Some(Outcome::Lose) if rules::natural(&round.dealer) => "An ace and a ten. Sorry about that.".into(),
            Some(Outcome::Blackjack) => "Well, I'll be. A blackjack!".into(),
            Some(Outcome::EvenMoney) => "A sure thing. Can't blame you.".into(),
            Some(Outcome::Surrender) => "Wise. Half of it goes home with you.".into(),
            Some(Outcome::Win) if dealer > 21 => format!("{dealer}. My flippers slipped."),
            Some(Outcome::Win) => "Well played. That's yours.".into(),
            Some(Outcome::Push) => format!("{dealer} each. Nobody wins, nobody loses."),
            Some(Outcome::Bust) => "One too many. Happens to me all the time.".into(),
            _ => format!("{dealer} for me. Another one?"),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    fn deal(seed: u64) -> IglooSave {
        let mut save = IglooSave { shells: 5000u32.into(), ..Default::default() };
        rules::deal(&mut save, Stake::Shells(5), || seed).unwrap();
        save
    }

    #[test]
    fn cards_are_laid_one_by_one_until_all_lie_there() {
        for seed in 1..300 {
            let mut save = deal(seed);
            let mut laid = Laid { hands: vec![0], ..Laid::default() };
            let lay = |save: &IglooSave, laid: &mut Laid| {
                let round = save.table.round.as_ref().unwrap();
                let mut steps = 0;
                loop {
                    match laid.next(round) {
                        Step::Nothing => break,
                        Step::Turn => assert!(laid.open),
                        // Whatever is on its way is a card that exists.
                        Step::Card((whose, i)) => assert!(i < whose.map_or(round.dealer.len(), |h| round.hands[h].cards.len())),
                    }
                    steps += 1;
                    assert!(steps < 30, "seed {seed}");
                }
                assert_eq!(*laid, Laid::all(round));
                steps
            };
            let over = !save.table.playing();
            let steps = lay(&save, &mut laid);
            // Two each, and the dealer's opened if that was all.
            assert_eq!(steps, 4 + usize::from(over), "seed {seed}");
            if save.table.round.as_ref().unwrap().asks {
                rules::decline(&mut save);
                lay(&save, &mut laid);
            }
            while rules::can_split(&save) {
                laid.split(save.table.round.as_ref().unwrap().active().unwrap());
                rules::split(&mut save);
                // Two cards, one to each side (and the walrus's, after aces).
                assert!(lay(&save, &mut laid) >= 2);
            }
            while save.table.playing() {
                let hole_hidden = !laid.open;
                assert!(hole_hidden, "the walrus shows its card too early");
                if save.table.round.as_ref().unwrap().hands.iter().any(|h| !h.done && h.total() < 15) {
                    rules::hit(&mut save);
                } else {
                    rules::stand(&mut save);
                }
                lay(&save, &mut laid);
            }
            assert!(laid.open);
        }
    }

    #[test]
    fn the_walrus_hidden_card_has_its_place_before_the_app_knows_it() {
        let save = (1..).map(deal).find(|s| s.table.playing() && !s.table.round.as_ref().unwrap().asks).unwrap();
        let mut round = save.table.round.clone().unwrap();
        // As the site sends a hand of the day: only the open card.
        round.dealer.truncate(1);
        assert_eq!(Laid::all(&round), Laid { hands: vec![2], dealer: 2, open: false });
        let mut laid = Laid { hands: vec![0], ..Laid::default() };
        let steps: Vec<Step> = std::iter::repeat_with(|| laid.next(&round)).take_while(|s| *s != Step::Nothing).collect();
        assert_eq!(steps, [Step::Card((Some(0), 0)), Step::Card((None, 0)), Step::Card((Some(0), 1)), Step::Card((None, 1))]);
    }

    #[test]
    fn a_split_moves_the_hands_after_it() {
        let mut laid = Laid { hands: vec![3, 2, 2], dealer: 2, open: false };
        laid.split(1);
        assert_eq!(laid.hands, [3, 1, 1, 2]);
    }

    #[test]
    fn the_deal_goes_around() {
        let save = (1..).map(deal).find(|s| s.table.playing()).unwrap();
        let round = save.table.round.as_ref().unwrap();
        let mut laid = Laid { hands: vec![0], ..Laid::default() };
        let mut order = vec![];
        while let Step::Card(place) = laid.next(round) {
            order.push(place);
        }
        assert_eq!(order, [(Some(0), 0), (None, 0), (Some(0), 1), (None, 1)]);
    }
}
