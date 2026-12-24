//! Igloo 21: the table with Mr. Walrus. The rules and the money are in
//! `games::blackjack`, which decides a whole action at once; this page lays
//! the cards down one by one, and only once they are safely on disk, so
//! quitting never takes a card back.

use banada_core::shells::Shells;
use std::time::Duration;

pub(super) mod board;

use banada_core::blackjack::{Side, SideKind, SIDE_MAX, STAR_KINGS};
use super::{
    tabletop::{self, action_button, Action, Ledge, Shade, Stage, Top, TopRow, Type},
    *,
};
use crate::{
    games::{
        blackjack::{self as rules, Gain, Outcome, Round, Stake, MAX_BET, MIN_BET},
        economy::{walrus, walrus_would_help, WALRUS_TO},
        stats,
    },
    shell::buddy::tale,
};
use igloo_art::Walrus;

/// Seconds between two cards.
pub(super) const BEAT: f64 = 0.32;
/// The same while the walrus turns its card over and draws: slow enough to
/// follow.
pub(super) const WALRUS_BEAT: f64 = 0.6;
/// How long a card slides.
pub(super) const SLIDE: f32 = 0.22;
/// How long the result takes to appear.
const RESULT: f32 = 0.25;
/// A new button comes up where another was: a click too many must not press it.
pub(super) const REST: f64 = 0.7;
/// How long a result stands before the table clears by itself, longer after a
/// split, and how soon a press may hurry it.
pub(super) const STANDS: f64 = 2.5;
pub(super) const SPLIT_STANDS: f64 = 4.0;
pub(super) const SKIP_AFTER: f64 = 0.35;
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
pub(super) struct Felt {
    laid: Laid,
    /// The card on its way, or the last one that was.
    newest: Option<Place>,
    /// When the last card was laid.
    at: f64,
    /// The page knows what lies on the table (not right after it opens).
    looked: bool,
}

/// Which Igloo 21 is on screen.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Mode {
    #[default]
    Solo,
    Friends,
    Today,
}

pub struct Cards {
    /// Shells to bet, or a treat.
    bet: Bet,
    sides: SideBets,
    treat: Option<Treat>,
    felt: Felt,
    daily: daily::Daily,
    /// The friends' table; its shells are settled on every page (`poll_table`).
    pub(super) table: friends_table::FriendsTable,
    mode: Mode,
    /// When the player last answered about insurance.
    answered: f64,
    /// What the purse shows until the hand is over: no peeking at the result.
    purse: Option<IglooSave>,
    /// "On the house", just now.
    helped: bool,
    problem: Option<&'static str>,
    /// Something was played since the page opened.
    played: bool,
    /// The last move isn't on disk yet: nothing of it shows. Other saves (the
    /// village earns all the time) don't touch the table.
    unsaved: bool,
    /// The rules lie over the table.
    rules: bool,
    /// What Mr. Walrus has for this visit of the story, once solo showed.
    story: Option<Story>,
    /// Since when the finished hand's result has stood.
    stood: Option<f64>,
    /// It has had its moment: the table is clear for the next bet.
    cleared: Option<f64>,
}

/// His lines for one visit (none most of the time), and which is showing.
struct Story {
    lines: Vec<String>,
    at: usize,
    since: f64,
}

impl Default for Cards {
    fn default() -> Self {
        Cards { bet: Bet::of(25), sides: Default::default(), treat: None, felt: Felt::default(), daily: Default::default(), table: Default::default(), mode: Mode::Solo, answered: -REST, purse: None, helped: false, problem: None, played: false, unsaved: false, story: None, rules: false, stood: None, cleared: None }
    }
}

impl Felt {
    /// Lay the next card when its time has come and everything is saved.
    pub(super) fn lay(&mut self, ui: &egui::Ui, round: Option<&Round>, settled: bool, moves: bool, time: f64) {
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
    pub(super) fn turned(&self) -> bool {
        self.laid.open
    }

    /// How many cards of the hand being played lie there.
    pub(super) fn laid_in_play(&self, round: &Round) -> usize {
        let h = round.active().unwrap_or(round.hands.len().saturating_sub(1));
        self.laid.hands.get(h).copied().unwrap_or(0)
    }

    /// The total of the hand being played, as its cards lie there.
    pub(super) fn laid_total(&self, round: &Round) -> u32 {
        let h = round.active().unwrap_or(round.hands.len().saturating_sub(1));
        let laid = self.laid.hands.get(h).copied().unwrap_or(0);
        round.hands.get(h).map_or(0, |hand| rules::total(&hand.cards[..laid.min(hand.cards.len())]).0)
    }

    /// How far the result has come up, 0 to 1.
    fn result_shown(&self, time: f64, moves: bool) -> f32 {
        if moves { (((time - self.at) as f32 - SLIDE) / RESULT).clamp(0.0, 1.0) } else { 1.0 }
    }

    pub(super) fn busy(&self, round: Option<&Round>, settled: bool) -> bool {
        !settled || round.is_some_and(|r| self.looked && self.laid != Laid::all(r))
    }

    /// An empty table, ready for the first card of a new hand.
    fn clear(&mut self, time: f64) {
        (self.laid, self.newest, self.at) = (Laid { hands: vec![0], ..Laid::default() }, None, time - BEAT);
    }

    /// A hand of the day was just dealt: lay it card by card.
    pub(super) fn dealt(&mut self, time: f64) {
        self.clear(time);
        self.looked = true;
    }

    /// Long enough since the last card for a new button to take a press.
    pub(super) fn rested(&self, ui: &egui::Ui, time: f64) -> bool {
        let left = REST - (time - self.at);
        if left > 0.0 {
            ui.ctx().request_repaint_after(Duration::from_secs_f64(left));
        }
        left <= 0.0
    }

    /// Hand `i` was split.
    pub(super) fn split(&mut self, i: usize) {
        self.laid.split(i);
    }
}

/// What the table shows.
pub(super) struct View<'a> {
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

/// What a chip is worth at this table.
#[derive(Clone, Copy, Debug)]
pub(super) struct Money {
    /// Shells a chip.
    pub unit: Shells,
    /// A hand of the day: play chips, never shells.
    pub play: bool,
}

impl Money {
    pub(super) const PLAY: Money = Money { unit: Shells::ZERO, play: true };

    fn of(self, n: u32) -> Shells {
        rules::in_shells(n.into(), if self.play { Shells::ZERO } else { self.unit })
    }

    /// "1.8B", "25".
    pub(super) fn short(self, n: u32) -> String {
        if self.play { thousands(n) } else { self.of(n).short() }
    }

    fn noun(self, n: u32) -> &'static str {
        match (self.play, self.of(n) == 1) {
            (true, true) => "chip",
            (true, false) => "chips",
            (false, true) => "shell",
            (false, false) => "shells",
        }
    }

    /// "1.8B shells", "1 chip".
    pub(super) fn named(self, n: u32) -> String {
        format!("{} {}", self.short(n), self.noun(n))
    }

}

/// What one hand of `stake` brings or costs if it ends so: the rules' own sum.
fn if_it_ends(stake: Stake, outcome: Outcome) -> Gain {
    let hand = rules::Hand { cards: vec![], doubled: false, done: true, outcome: Some(outcome) };
    Round { stake, dealer: vec![], hands: vec![hand], asks: false, insured: 0, sides: Vec::new() }.gain()
}

/// What insurance of `cost` brings if the walrus has its blackjack.
fn insurance_pays(stake: Stake, cost: u32) -> u32 {
    let dealer = vec![rules::Card(0), rules::Card(12)];
    Round { stake, dealer, hands: vec![], asks: false, insured: cost, sides: Vec::new() }.gain().shells.unsigned_abs() as u32
}

/// "+1.8B", "-25", "+1 salmon".
fn signed(gain: Gain, money: Money) -> String {
    if gain.shells != 0 {
        let sign = if gain.shells < 0 { "-" } else { "+" };
        return format!("{sign}{}", money.short(gain.shells.unsigned_abs() as u32));
    }
    change(gain, money.unit)
}

/// The same without the sign, with its noun: "1.8B shells", "1 sardine".
fn amount_of(gain: Gain, money: Money) -> String {
    if gain.shells != 0 {
        return money.named(gain.shells.unsigned_abs() as u32);
    }
    let part = |n: i64, one: &str, many: &str| (n != 0).then(|| format!("{} {}", n.unsigned_abs(), if n.abs() == 1 { one } else { many }));
    [part(gain.sardines, "sardine", "sardines"), part(gain.salmon, "salmon", "salmon")].into_iter().flatten().collect::<Vec<_>>().join(" and ")
}

/// "1.8B", "2 sardines": `times` stakes.
fn stake_short(stake: Stake, times: u32, money: Money) -> String {
    match stake {
        Stake::Shells(n) => money.short(n * times),
        Stake::Sardine => kit::plural(times as usize, "sardine"),
        Stake::Salmon => format!("{times} salmon"),
    }
}

/// How many stakes lie on the table.
fn stakes(round: &Round) -> u32 {
    round.hands.iter().map(|h| 1 + u32::from(h.doubled)).sum()
}

/// The chips a bet of `n` is laid with, largest first; what is over goes last.
fn pieces(n: u32, values: [u32; 3]) -> Vec<u32> {
    let (mut left, mut out) = (n, Vec::new());
    for value in values.into_iter().rev() {
        while left >= value {
            left -= value;
            out.push(value);
        }
    }
    if left > 0 {
        out.push(left);
    }
    out
}

/// The chips put down for the next hand, and how they got there.
#[derive(Clone, Default)]
pub(super) struct Bet {
    pub n: u32,
    before: Vec<u32>,
    /// The shells the player chose: what a chip is worth grows with the
    /// village, and the bet must not grow with it.
    meant: Option<Shells>,
    /// Shells a chip when `n` was last looked at.
    unit: Shells,
}

impl Bet {
    pub(super) fn of(n: u32) -> Bet {
        Bet { n, ..Bet::default() }
    }

    pub(super) fn set(&mut self, n: u32) {
        if n != self.n {
            self.before.push(self.n);
            self.n = n;
        }
    }

    /// Take back the last chip.
    pub(super) fn undo(&mut self, values: [u32; 3]) {
        self.n = match self.before.pop() {
            Some(before) => before,
            None => self.n - pieces(self.n, values).last().copied().unwrap_or(0),
        };
    }

    pub(super) fn can_undo(&self) -> bool {
        self.n > 0 || !self.before.is_empty()
    }

    /// A bet from last time may be more than there is now.
    pub(super) fn keep_within(&mut self, most: u32) {
        self.n = self.n.min(most);
    }

    /// A chip is now worth `unit`: keep as near as can be to the same shells.
    pub(super) fn at(&mut self, unit: Shells, most: u32) {
        if self.unit != unit {
            if let Some(meant) = self.meant {
                self.n = nearest_bet(meant, unit, most);
                self.before.clear();
            }
            self.unit = unit;
        }
    }

    /// The player has chosen what lies there now.
    pub(super) fn chose(&mut self) {
        self.meant = Some(rules::in_shells(self.n.into(), self.unit));
    }

    /// The last hand's bet, from the save, unless one was chosen since.
    pub(super) fn remember(&mut self, n: u32, unit: Shells) {
        if self.meant.is_none() {
            (self.n, self.unit) = (n, unit);
            self.chose();
        }
    }
}

/// The side bets chosen, kept from hand to hand like the bet: chips each.
#[derive(Default)]
pub(super) struct SideBets([Bet; 3]);

/// What a side bet goes up by, press after press, before it comes off.
const SIDE_STEPS: [u32; 3] = [5, 10, SIDE_MAX];

impl SideBets {
    pub(super) fn chips(&self) -> [u32; 3] {
        [self.0[0].n, self.0[1].n, self.0[2].n]
    }

    pub(super) fn total(&self) -> u32 {
        self.chips().iter().sum()
    }

    /// What side `i` comes to with a press, where all three may come to `room`.
    fn after(&self, i: usize, room: u32) -> u32 {
        let now = self.0[i].n;
        let others = self.total() - now;
        SIDE_STEPS.into_iter().find(|step| *step > now && others + step <= room).unwrap_or(0)
    }

    pub(super) fn press(&mut self, i: usize, room: u32) {
        self.0[i].n = self.after(i, room);
        self.0[i].chose();
    }

    pub(super) fn clear(&mut self) {
        for side in &mut self.0 {
            side.n = 0;
            side.chose();
        }
    }

    /// A chip is now worth `unit`: keep as near as can be to the same shells.
    pub(super) fn at(&mut self, unit: Shells) {
        for side in &mut self.0 {
            side.at(unit, SIDE_MAX);
        }
    }

    pub(super) fn remember(&mut self, chips: [u32; 3], unit: Shells) {
        for (side, n) in self.0.iter_mut().zip(chips) {
            side.remember(n, unit);
        }
    }

    /// Only what still goes into `room` chips stays.
    pub(super) fn keep_within(&mut self, room: u32) {
        for i in (0..3).rev() {
            if self.total() > room {
                self.0[i].n = 0;
            }
        }
    }

    /// The three small buttons. `show`: chips as they are written; `room`:
    /// what all three may come to, or `None` while they are not to be had.
    pub(super) fn pills(&self, room: Option<u32>, show: &dyn Fn(u32) -> String) -> [board::Pill; 3] {
        std::array::from_fn(|i| {
            let n = room.map_or(0, |_| self.0[i].n);
            let enabled = room.is_some_and(|room| n > 0 || self.after(i, room) > 0);
            board::Pill { kind: SideKind::ALL[i], on: if n > 0 { show(n) } else { String::new() }, enabled }
        })
    }
}

/// The side bets of a round as they were put down.
pub(super) fn side_chips(sides: &[Side]) -> [u32; 3] {
    SideKind::ALL.map(|kind| sides.iter().find(|s| s.kind == kind).map_or(0, |s| s.chips))
}

/// What a side bet pays as it may be said: before the round is over, nothing
/// that would tell the Walrus's hidden card.
fn pays_said(side: &Side, over: bool) -> u32 {
    if !over && side.kind == SideKind::Bounty {
        side.pays.min(STAR_KINGS)
    } else {
        side.pays
    }
}

/// A line for each side bet, under "Your bet".
pub(super) fn side_lines(sides: &[Side], over: bool, amount: &dyn Fn(u32) -> String) -> Vec<(String, Color32)> {
    sides
        .iter()
        .map(|side| match pays_said(side, over) {
            0 => (format!("{} · lost", side.kind.name()), kit::pal::muted()),
            pays => (format!("{} · won {}", side.kind.name(), amount(side.chips * pays)), kit::pal::mint()),
        })
        .collect()
}

/// The best side bet that came in, for the badge under your total.
pub(super) fn side_won(sides: &[Side], over: bool, amount: &dyn Fn(u32) -> String) -> Option<String> {
    let best = sides.iter().max_by_key(|s| u64::from(s.chips) * u64::from(pays_said(s, over)))?;
    let pays = pays_said(best, over);
    let what = match best.kind {
        SideKind::Pairs => "Pairs".to_owned(),
        SideKind::Poker => format!("21+3 {}", best.kind.called(pays)),
        SideKind::Bounty => format!("Bounty {pays} to 1"),
    };
    (pays > 0).then(|| format!("{what} · +{}", amount(best.chips * pays)))
}

/// Where the page goes on under the top row.
pub(super) fn under_row(rect: Rect, stage: &Stage) -> Rect {
    rect.with_min_y(stage.raised(rect.top()).at(0.0, stage.pick(96.0, 50.0)).y)
}

/// Three or four hands on a small stage take the sides too.
fn sides_taken(stage: &Stage, round: Option<&Round>) -> bool {
    stage.small && round.is_some_and(|r| r.hands.len() > 2)
}

/// Words at `dx` from the middle and `y`, centred, in `room` units.
#[allow(clippy::too_many_arguments)]
fn say(ui: &egui::Ui, stage: &Stage, dx: f32, y: f32, room: f32, words: &str, style: &Type, color: Color32) -> Rect {
    tabletop::words(ui.painter(), stage.mid(dx, y), Align2::CENTER_TOP, stage.len(room), words, style, color)
}

impl Felt {
    pub(super) fn table(&self, ui: &egui::Ui, stage: &Stage, view: &View, time: f64, busy: bool) {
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

/// `times` stakes' worth of `gain`.
fn scaled(gain: Gain, times: u32) -> Gain {
    let t = i64::from(times);
    Gain { shells: gain.shells * t, sardines: gain.sardines * t, salmon: gain.salmon * t }
}

// ----------------------------------------------------------- Betting ---

fn chip_values(play: bool) -> [u32; 3] {
    if play { daily::CHIPS } else { [5, 25, 100] }
}

/// What the betting screen's buttons do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Press {
    Chip(u32),
    Max,
    Undo,
    Clear,
    Side(usize),
}

/// The multiple of 5 chips of `unit` shells that comes nearest to `meant`
/// shells, within the table's bets and `most`.
pub(super) fn nearest_bet(meant: Shells, unit: Shells, most: u32) -> u32 {
    if meant == Shells::ZERO {
        return 0;
    }
    let low = rules::chips_in(meant, unit).min(MAX_BET) / 5 * 5;
    let worth = |n: u32| rules::in_shells(n.into(), unit);
    let up = worth(low + 5).saturating_sub(meant) < meant.saturating_sub(worth(low));
    (if up { low + 5 } else { low }).max(MIN_BET).min(most.min(MAX_BET) / 5 * 5)
}

// ------------------------------------------------------------- Moves ---

/// A move on a hand.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Turn {
    Double,
    Hit,
    Stand,
    Split,
    Surrender,
}

/// The hand being played, for its buttons.
pub(super) struct Moving<'a> {
    pub round: &'a Round,
    pub money: Money,
    /// Double, split and surrender are allowed (and affordable).
    pub can: [bool; 3],
    /// The stake could be put down once more.
    pub affords: bool,
    /// How many cards of the hand being played lie there.
    pub cards: usize,
    /// A press is taken.
    pub ready: bool,
    /// Cards are on their way.
    pub busy: bool,
}

/// What each button says it does, and whether it is drawn: Double, Hit,
/// Stand, Split, Surrender. While cards move only what lies there is looked
/// at, so that nothing shows early.
fn move_lines(m: &Moving, total: u32) -> [(String, bool); 5] {
    let round = m.round;
    let split = round.hands.len() > 1;
    let shells = matches!(round.stake, Stake::Shells(_));
    let [can_double, can_split, can_give_up] = match m.busy {
        true => [m.cards <= 2 && m.affords, false, m.cards <= 2 && !split && shells],
        false => [m.can[0], m.can[1], m.can[2] && shells],
    };
    let double = if split { format!("{} more, one last card", stake_short(round.stake, 1, m.money)) } else { format!("bet {}, one last card", stake_short(round.stake, 2, m.money)) };
    let apart = format!("two hands, {} more", stake_short(round.stake, 1, m.money));
    let give_up = match round.stake {
        // What the rules take, taken from the bet.
        Stake::Shells(n) => format!("give up, get {} back", m.money.short(n - if_it_ends(round.stake, Outcome::Surrender).shells.unsigned_abs() as u32)),
        _ => String::new(),
    };
    [(double, can_double), ("take a card".to_owned(), true), (format!("stay on {total}"), true), (apart, can_split), (give_up, can_give_up)]
}

/// The moves that can be made, under the cards.
pub(super) fn moves_row(ui: &mut egui::Ui, stage: &Stage, m: &Moving, total: u32, moves: bool) -> Option<Turn> {
    let lines = move_lines(m, total);
    let all = [
        (Turn::Double, "Double", kit::pal::amber()),
        (Turn::Hit, "Hit", kit::pal::mint()),
        (Turn::Stand, "Stand", kit::pal::coral()),
        (Turn::Split, "Split", kit::pal::violet()),
        (Turn::Surrender, "Surrender", kit::pal::cyan()),
    ];
    let mut pressed = None;
    for (((turn, name, color), (line, shown)), rect) in all.into_iter().zip(&lines).zip(board::move_places(stage)) {
        if !shown {
            continue;
        }
        let mut action = Action::new(name, line, color);
        action = match turn {
            Turn::Hit | Turn::Stand => action.main(),
            Turn::Split => action.loud(),
            Turn::Double | Turn::Surrender => action.colored(),
        };
        if ui.add_enabled_ui(m.ready, |ui| action_button(ui, stage, rect, &action, moves)).inner {
            pressed = Some(turn);
        }
    }
    pressed
}

/// The walrus shows an ace.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Reply {
    Decline,
    EvenMoney,
    Insure,
}

/// Insurance or even money: the question in the gap, and two buttons where
/// Hit and Stand are. `can_insure`: it can be paid for.
pub(super) fn question_row(ui: &mut egui::Ui, stage: &Stage, round: &Round, money: Money, can_insure: bool, ready: bool, moves: bool) -> Option<Reply> {
    let even = round.even_money();
    let cost = round.insurance().unwrap_or(0);
    let (title, sentence, no, yes, name, shows) = if even {
        let now = amount_of(if_it_ends(round.stake, Outcome::EvenMoney), money);
        let wait = amount_of(if_it_ends(round.stake, Outcome::Blackjack), money);
        ("Even money?", format!("He shows an ace. Take {now} now, or wait: {wait}, unless he has one too."), "wait for his card", format!("take {now}"), "Even money".to_owned(), "Even money")
    } else {
        let pays = money.named(insurance_pays(round.stake, cost));
        let short = if can_insure { String::new() } else { format!(" You have {}.", too_dear(round.stake, money)) };
        ("Insurance?", format!("It costs {} and pays {pays} if he has blackjack.{short}", money.short(cost)), "play on without it", format!("costs {}", money.short(cost)), format!("Insurance · {}", money.short(cost)), "Insurance")
    };
    board::question(ui, stage, title, &sentence);
    let [_, first, second, _, _] = board::move_places(stage);
    let decline = Action::new("No thanks", no, kit::pal::cyan()).main();
    let offer = Action::new(&name, &yes, kit::pal::amber()).main().shows(shows);
    let mut pressed = None;
    ui.add_enabled_ui(ready, |ui| {
        if action_button(ui, stage, first, &decline, moves) {
            pressed = Some(Reply::Decline);
        }
        if (even || can_insure) && action_button(ui, stage, second, &offer, moves) {
            pressed = Some(if even { Reply::EvenMoney } else { Reply::Insure });
        }
    });
    pressed
}

/// What a double, a split or insurance would be short of.
fn too_dear(stake: Stake, money: Money) -> &'static str {
    match stake {
        Stake::Shells(_) if money.play => "not enough chips",
        Stake::Shells(_) => "not enough shells",
        Stake::Sardine => "no sardine to add",
        Stake::Salmon => "no salmon to add",
    }
}

impl Cards {
    pub fn left(&mut self) {
        // The bet stays for the next visit, and the way it was played.
        let mut daily = std::mem::take(&mut self.daily);
        daily.left();
        let mut table = std::mem::take(&mut self.table);
        table.left();
        *self = Cards { bet: std::mem::take(&mut self.bet), sides: std::mem::take(&mut self.sides), treat: self.treat, daily, table, mode: self.mode, ..Cards::default() };
    }

    /// Debug builds: `hand`, `lost`, `pushed`, `bust`, `blackjack`, `split` or
    /// `both` (split, and over), `four` (hands), `insurance`, `even` or
    /// `surrendered` on the table.
    #[cfg(debug_assertions)]
    pub fn preview(&mut self, words: &[&str], igloo: &mut Igloo, settings: &mut SettingsStore, friends: &mut crate::services::friends::Friends) {
        for word in words {
            if let Some(state) = word.strip_prefix("hands-") {
                self.show_hands(state, settings, friends);
            }
            if let Some(state) = word.strip_prefix("table-") {
                self.show_table(state, igloo, settings, friends);
            }
            // Something on Pairs and 21+3.
            if *word == "beside" {
                self.sides.0[0].n = 10;
                self.sides.0[1].n = 5;
                self.sides.0.iter_mut().for_each(Bet::chose);
            }
            igloo.update(|s| match *word {
                // The same hand with side bets: its flush wins 21+3.
                "sides" => {
                    rules::set_up(s, Stake::Shells(50), &[8, 24], &[&[9, 3]]);
                    rules::set_sides(s, [5, 10, 5]);
                }
                // A ten and a king, to split.
                "pair" => {
                    rules::set_up(s, Stake::Shells(50), &[8, 24], &[&[9, 25]]);
                    rules::set_sides(s, [5, 10, 5]);
                }
                // A ten and a four against a nine.
                "hand" => rules::set_up(s, Stake::Shells(50), &[8, 24], &[&[9, 29]]),
                // Eighteen against nineteen.
                "lost" => {
                    rules::set_up(s, Stake::Shells(25), &[8, 25], &[&[9, 33]]);
                    rules::stand(s);
                }
                "pushed" => {
                    rules::set_up(s, Stake::Sardine, &[7, 25], &[&[9, 33]]);
                    rules::stand(s);
                }
                "both" => {
                    rules::set_up(s, Stake::Shells(100), &[8, 25], &[&[7, 28, 50], &[20, 2, 48]]);
                    rules::stand(s);
                    rules::stand(s);
                }
                "four" => rules::set_up(s, Stake::Shells(25), &[5, 24], &[&[7, 28, 14, 16], &[20, 2, 40], &[33, 0], &[7, 17]]),
                "insurance" | "even" => {
                    let mine: &[u8] = if *word == "even" { &[13, 11] } else { &[9, 33] };
                    rules::set_up(s, Stake::Shells(25), &[0, 24], &[mine]);
                    if let Some(round) = &mut s.table.round {
                        round.asks = true;
                    }
                }
                "surrendered" => {
                    rules::set_up(s, Stake::Shells(25), &[8, 25], &[&[9, 31]]);
                    rules::surrender(s);
                }
                "bust" => {
                    rules::set_up(s, Stake::Shells(50), &[8, 24], &[&[9, 29, 50]]);
                    rules::stand(s);
                }
                "blackjack" => {
                    rules::set_up(s, Stake::Shells(100), &[8, 24], &[&[13, 11]]);
                    rules::stand(s);
                }
                "split" => rules::set_up(s, Stake::Salmon, &[5, 24], &[&[7, 28], &[20, 2, 40]]),
                _ => {}
            });
        }
        // What was just set up is seen with its result.
        if igloo.get().table.round.as_ref().is_some_and(Round::over) {
            self.played = true;
        }
    }

    /// UI testing and debug pictures: the hands of the day in one of the fake
    /// site's states (`services::hands::fake`), or `picked` (the board with
    /// another hand chosen), `signed-out` or `live` (the real site again).
    #[cfg(any(debug_assertions, feature = "ui-testing"))]
    pub fn show_hands(&mut self, state: &str, settings: &mut SettingsStore, friends: &mut crate::services::friends::Friends) {
        self.mode = Mode::Today;
        self.daily.preview(state, settings, friends);
    }

    /// UI testing and debug pictures: the friends' table in one of the fake
    /// site's states (`services::table::fake`), or `live`.
    #[cfg(any(debug_assertions, feature = "ui-testing"))]
    pub fn show_table(&mut self, state: &str, igloo: &mut Igloo, settings: &mut SettingsStore, friends: &mut crate::services::friends::Friends) {
        self.mode = Mode::Friends;
        self.table.preview(state, igloo, settings, friends);
    }

    /// UI testing: solo, with what comes next lying there at once.
    #[cfg(feature = "ui-testing")]
    pub(super) fn test_solo(&mut self) {
        self.solo();
        (self.felt, self.purse) = (Felt::default(), None);
    }

    pub(super) fn solo(&mut self) {
        if self.mode != Mode::Solo {
            self.mode = Mode::Solo;
            self.daily.left();
            self.table.left();
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, desk: &mut Desk, friends: &[Friend], crown: bool) -> Option<Nav> {
        // Until signing in is set up, only solo shows.
        let offered = crate::shell::sign_in::offered(desk.settings.get());
        let mode = if offered { self.mode } else { Mode::Solo };
        let time = ui.input(|i| i.time);
        self.lay(ui, desk, time);
        let busy = self.busy(desk);
        if !busy {
            self.purse = None;
        }
        self.result_stands(ui, desk, busy, time);
        // Its shells are paid and its answers taken on the solo side too.
        self.daily.poll(ui, desk, time);
        if mode == Mode::Friends {
            self.table.lay(ui, desk, time);
        }
        if self.rules && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.rules = false;
        }
        let mut nav = None;
        egui::CentralPanel::default().frame(page_frame()).show(ui, |ui| {
            let page = ui.max_rect();
            ui.allocate_rect(page, Sense::hover());
            let stage = Stage::new(ui.ctx(), page);
            nav = self.top(ui, &stage, desk, mode, offered, busy);
            let under = under_row(page, &stage);
            match mode {
                Mode::Solo => self.solo_stage(ui, &stage, desk, busy, time),
                Mode::Friends => {
                    let mut below = ui.new_child(egui::UiBuilder::new().id_salt("friends").max_rect(under));
                    if let Some(go) = self.table.show(&mut below, desk, friends, crown, time) {
                        nav = Some(go);
                    }
                }
                Mode::Today => {
                    if let Some(go) = self.daily.show(ui, desk, friends, time) {
                        nav = Some(go);
                    }
                }
            }
            if mode == Mode::Solo && !self.rules && self.stood.is_some_and(|since| time - since >= SKIP_AFTER) && self.cleared.is_none() && hurried(ui, under) {
                self.cleared = Some(time);
                ui.ctx().request_repaint();
            }
            if self.rules {
                self.rules_panel(ui, under, mode);
            }
        });
        nav
    }

    /// The top row, for all three ways to play.
    fn top(&mut self, ui: &mut egui::Ui, stage: &Stage, desk: &mut Desk, mode: Mode, offered: bool, busy: bool) -> Option<Nav> {
        let mut shown = self.purse.as_ref().unwrap_or(desk.igloo.get()).clone();
        if let Some(shells) = self.table.purse().filter(|_| mode == Mode::Friends) {
            shown.shells = shells;
        }
        let note: Option<(String, Color32)> = match mode {
            Mode::Solo => shown.table.round.as_ref().filter(|r| r.over() && !busy && self.cleared.is_none()).and_then(|r| {
                let ending = result(r, shown.table_unit);
                let money = Money { unit: shown.table_unit, play: false };
                let gain = r.gain();
                let words = match gain.shells {
                    0 => ending.change,
                    _ => signed(gain, money),
                };
                // Small: the note takes "Your shells"'s place, so it says whose.
                let words = match stage.small {
                    true if gain.shells < 0 => format!("You lost {}", money.named(gain.shells.unsigned_abs() as u32)),
                    true if !words.is_empty() => format!("You got {words}"),
                    _ => words,
                };
                (!words.is_empty()).then_some((words, ending.color))
            }),
            Mode::Friends => None,
            Mode::Today => self.daily.at_table().then(|| ("play chips here".to_owned(), kit::pal::muted())),
        };
        let modes = [Mode::Solo, Mode::Friends, Mode::Today];
        let names: &[(&str, &str)] = if offered { &[("Solo", "Solo"), ("Friends' table", "Friends"), ("Hands of the day", "Daily")] } else { &[] };
        let row = TopRow {
            title: "Igloo 21",
            modes: names,
            chosen: modes.iter().position(|m| *m == mode).unwrap_or(0),
            right: Some("Rules"),
            save: &shown,
            note: note.as_ref().map(|(words, color)| (words.as_str(), *color)),
        };
        match tabletop::top_row(ui, stage, &row, desk.moves) {
            Some(Top::AllGames) => return Some(Nav::Go(Page::GameNight)),
            Some(Top::Mode(i)) => {
                (self.mode, self.rules) = (modes[i.min(2)], false);
                // Ask again when it is opened.
                self.daily.left();
                self.table.left();
                ui.ctx().request_repaint();
            }
            Some(Top::Right) => {
                self.rules = !self.rules;
                ui.ctx().request_repaint();
            }
            None => {}
        }
        None
    }

    /// The finished hand's result stands for its moment. A hand that was
    /// already over when the page opened has had it.
    fn result_stands(&mut self, ui: &egui::Ui, desk: &mut Desk, busy: bool, time: f64) {
        let round = desk.igloo.get().table.round.as_ref();
        let Some(round) = round.filter(|r| r.over() && !busy) else {
            (self.stood, self.cleared) = (None, None);
            return;
        };
        if self.cleared.is_some() {
            return;
        }
        if !self.played {
            self.cleared = Some(f64::MIN);
            return;
        }
        let lasts = if round.hands.len() > 1 { SPLIT_STANDS } else { STANDS };
        let left = lasts - (time - *self.stood.get_or_insert(time));
        if left <= 0.0 {
            self.cleared = Some(time);
            ui.ctx().request_repaint();
        } else {
            ui.ctx().request_repaint_after(Duration::from_secs_f64(left));
        }
    }

    /// Solo's table under the top row.
    fn solo_stage(&mut self, ui: &mut egui::Ui, stage: &Stage, desk: &mut Desk, busy: bool, time: f64) {
        let aside = self.aside(ui, desk, busy, time);
        let save = desk.igloo.get();
        // Once the result has had its moment the hand is off the table.
        let round = save.table.round.clone().filter(|_| self.cleared.is_none());
        let again = save.table.round.is_some();
        let money = Money { unit: save.table_unit, play: false };
        let view = View {
            round: round.as_ref(),
            moves: desk.moves,
            aurora: save.uses(Item::CardBacks),
            buddy: desk.dressed(),
            helped: self.helped,
            money,
            greeting: again.then_some("Another one?"),
            aside: aside.as_deref(),
        };
        self.felt.table(ui, stage, &view, time, busy);
        match &round {
            Some(round) if !round.over() || busy => self.playing(ui, stage, desk, round, busy, time),
            // The result: nothing to press.
            Some(_) => {}
            None => self.betting(ui, stage, desk, time),
        }
    }

    /// Solo's line of the story: a hint instead of the greeting until the
    /// first move, or his name, three lines one after another.
    fn aside(&mut self, ui: &egui::Ui, desk: &mut Desk, busy: bool, time: f64) -> Option<String> {
        if !buddy::has_buddy(desk.settings.get()) {
            return None;
        }
        let story = self.story.get_or_insert_with(|| {
            let dressed = desk.dressed();
            let name = desk.name();
            let mut memories = desk.settings.get().buddy.memories.clone();
            let save = desk.igloo.get();
            let enveloped = save.rank.is_master() && save.envelope.is_some();
            let lines = tale::sits_down(&mut memories, dressed.buddy.species, dressed.stage, &name, enveloped, &crate::services::local_date());
            desk.settings.update(|s| s.buddy.memories = memories);
            Story { lines, at: 0, since: time }
        });
        let asked = desk.igloo.get().table.round.as_ref().is_some_and(|r| r.asks);
        let line = story.lines.get(story.at)?;
        if story.lines.len() == 1 {
            let greeting = !self.played && !self.helped && !busy && desk.igloo.get().table.round.as_ref().is_none_or(Round::over);
            return greeting.then(|| line.clone());
        }
        // His name: it goes on by itself, also over a hand being played.
        let left = tale::reading(line) - (time - story.since);
        if left <= 0.0 {
            story.at += 1;
            story.since = time;
            ui.ctx().request_repaint();
        } else {
            ui.ctx().request_repaint_after(Duration::from_secs_f64(left));
        }
        let line = story.lines.get(story.at)?.clone();
        if story.at + 1 == story.lines.len() && !desk.settings.get().buddy.memories.walrus.named {
            desk.settings.update(|s| s.buddy.memories.walrus.named = true);
        }
        (!asked && !self.helped).then_some(line)
    }

    fn lay(&mut self, ui: &egui::Ui, desk: &mut Desk, time: f64) {
        self.unsaved &= !desk.igloo.settled();
        self.felt.lay(ui, desk.igloo.get().table.round.as_ref(), !self.unsaved, desk.moves, time);
    }

    /// Cards are still on their way.
    fn busy(&self, desk: &Desk) -> bool {
        self.felt.busy(desk.igloo.get().table.round.as_ref(), !self.unsaved)
    }

    /// Do something at the table, and keep the purse as it was before what
    /// comes of it. `stake`: this costs another stake.
    fn act(&mut self, desk: &mut Desk, stake: Option<Stake>, change: impl FnOnce(&mut IglooSave)) {
        let mut before = desk.igloo.get().clone();
        if !before.table.playing() {
            before.table_unit = economy::bet_unit(&before);
        }
        if let Some(stake) = stake.filter(|s| s.affordable(&before)) {
            stake.take(&mut before);
        }
        desk.igloo.update(|s| {
            let table = s.table.clone();
            change(s);
            stats::solo21(s, &table);
        });
        self.purse = Some(before);
        (self.helped, self.played, self.unsaved) = (false, true, true);
        (self.stood, self.cleared) = (None, None);
    }

    // --------------------------------------------------------- Controls ---

    fn playing(&mut self, ui: &mut egui::Ui, stage: &Stage, desk: &mut Desk, round: &Round, busy: bool, time: f64) {
        let moves = desk.moves;
        let save = desk.igloo.get();
        let money = Money { unit: save.table_unit, play: false };
        // While the walrus turns its card and draws there is nothing to press.
        if busy && round.over() && self.felt.turned() {
            return;
        }
        // After an answer the other buttons come up in the same place.
        let rested = time - self.answered >= REST;
        if !rested {
            ui.ctx().request_repaint_after(Duration::from_secs_f64((REST - (time - self.answered)).max(0.0)));
        }
        if round.asks && !busy {
            let reply = question_row(ui, stage, round, money, rules::can_insure(save), rested, moves);
            let cost = round.insurance().unwrap_or(0);
            match reply {
                Some(Reply::Decline) => self.act(desk, None, rules::decline),
                Some(Reply::EvenMoney) => self.act(desk, None, rules::even_money),
                Some(Reply::Insure) => self.act(desk, Some(Stake::Shells(cost)), rules::insure),
                None => return,
            }
            self.answered = time;
            ui.ctx().request_repaint();
            return;
        }
        let ready = !busy && !round.over() && rested;
        let active = round.active().unwrap_or(0);
        let total = self.felt.laid_total(round);
        let can = [rules::can_double(save), rules::can_split(save), rules::can_surrender(save)];
        let moving = Moving { round, money, can, affords: round.stake.affordable(save), cards: self.felt.laid_in_play(round), ready, busy };
        let stake = Some(round.stake);
        match moves_row(ui, stage, &moving, total, moves) {
            Some(Turn::Double) => self.act(desk, stake, rules::double),
            Some(Turn::Hit) => self.act(desk, None, rules::hit),
            Some(Turn::Stand) => self.act(desk, None, rules::stand),
            Some(Turn::Split) => {
                self.act(desk, stake, rules::split);
                self.felt.split(active);
            }
            Some(Turn::Surrender) => self.act(desk, None, rules::surrender),
            None => return,
        }
        ui.ctx().request_repaint();
    }

    /// No hand is on: the bet, the chips and Deal.
    fn betting(&mut self, ui: &mut egui::Ui, stage: &Stage, desk: &mut Desk, time: f64) {
        let moves = desk.moves;
        let save = desk.igloo.get();
        let unit = economy::bet_unit(save);
        let money = Money { unit, play: false };
        let most = most_bet(save.shells, unit);
        let last = save.table.round.as_ref().map(|r| (r.stake, save.table_unit));
        if let Some((Stake::Shells(n), then)) = last {
            self.bet.remember(n, then);
        }
        self.bet.at(unit, most);
        // A bet from last time may be more than there is now.
        self.bet.keep_within(most);
        if let Some(r) = &save.table.round {
            self.sides.remember(side_chips(&r.sides), save.table_unit);
        }
        self.sides.at(unit);
        let affords = rules::chips_in(save.shells, unit);
        self.sides.keep_within(affords.saturating_sub(self.bet.n));
        self.treat = self.treat.filter(|t| t.count(save) > 0);
        let stake = match self.treat {
            Some(Treat::Salmon) => Some(Stake::Salmon),
            Some(_) => Some(Stake::Sardine),
            None => (self.bet.n > 0).then_some(Stake::Shells(self.bet.n)),
        };
        let have = [Treat::Sardine, Treat::Salmon].map(|t| t.count(save));
        let gift = walrus_would_help(save).then(|| Shells::from(WALRUS_TO).saturating_sub(save.total()).short());
        let empty = save.total() == 0;
        // Only if the shells are really the same.
        let same = last.zip(stake).is_some_and(|((was, then), now)| match (was, now) {
            (Stake::Shells(a), Stake::Shells(b)) => rules::in_shells(a.into(), then) == rules::in_shells(b.into(), unit),
            (a, b) => a == b,
        });
        let untouched = save.table.untouched();

        let treat_bet = self.treat.is_some();
        let amount = stake.map_or_else(|| "0".to_owned(), |s| stake_short(s, 1, money));
        let line = match stake {
            _ if untouched => FIRST_HAND.to_owned(),
            None if gift.is_some() => GIFT.to_owned(),
            None => "click a chip to add it to your bet".to_owned(),
            Some(s) => {
                let win = format!("win {}", signed(if_it_ends(s, Outcome::Win), money));
                if same { format!("same as last time · {win}") } else { win }
            }
        };
        let chips = chip_values(false).map(|value| board::Chip {
            value,
            face: money.short(value),
            name: format!("Add {} shells to the bet", money.short(value)),
            fits: if treat_bet { value <= most } else { self.bet.n + value <= most.min(affords.saturating_sub(self.sides.total())) },
        });
        // Max leaves the side bets their shells.
        let max = most.min(affords.saturating_sub(if treat_bet { 0 } else { self.sides.total() }));
        let chips = board::Chips { list: chips, max: money.short(max), max_on: max >= MIN_BET && (treat_bet || self.bet.n != max), undo: self.bet.can_undo() || treat_bet, clear: self.bet.n > 0 || treat_bet || self.sides.total() > 0 };
        // Side bets are for shells, beside a bet of shells.
        let beside = if treat_bet { [0; 3] } else { self.sides.chips() };
        let room = (!treat_bet).then(|| affords.saturating_sub(self.bet.n));
        let sides = self.sides.pills(room, &|n| money.short(n));
        let table = board::Board { several: false, title: "Place your bet", amount: &amount, line: &line, chips: Some(chips), sides: Some(sides) };
        let press = board::board(ui, stage, &table, moves);
        let treat = board::treats(ui, stage, self.treat, have, moves);

        let bet = stake.map(|s| stake_short(s, 1, money)).unwrap_or_default();
        let on_side: u32 = beside.iter().sum();
        let said = match on_side {
            0 => format!("bet {bet}"),
            n => format!("bet {bet} + {} on the side", money.short(n)),
        };
        let under = self.problem.map_or(said, str::to_owned);
        let cant = match stake {
            None if empty => Some("your purse is empty".to_owned()),
            None => Some("click a chip or pick a treat".to_owned()),
            Some(Stake::Shells(n)) if n < MIN_BET => Some(format!("bet {} or more", money.named(MIN_BET))),
            _ => None,
        };
        // A click too many on the result, or on Stand, must not deal.
        let rest = (REST - (time - self.felt.at)).max(SKIP_AFTER - (time - self.cleared.unwrap_or(f64::MIN)));
        let rested = !self.played || rest <= 0.0;
        if !rested {
            ui.ctx().request_repaint_after(Duration::from_secs_f64(rest));
        }
        let mut took = false;
        let mut deal = false;
        match &gift {
            // Nothing to deal with: the gift is what there is to press.
            Some(gift) if stake.is_none() => took = board::low_coral(ui, stage, false, &format!("Take {gift} shells"), "on the house", None, moves),
            _ => {
                deal = ui.add_enabled_ui(rested, |ui| board::low_coral(ui, stage, false, "Deal", &under, cant.as_deref(), moves)).inner;
                if let Some(gift) = &gift {
                    let beside = board::low_place(ui, stage, false);
                    let rect = Rect::from_min_size(pos2(beside.right() + stage.len(14.0), beside.center().y - stage.len(24.0)), vec2(stage.len(stage.pick(180.0, 130.0)), stage.len(48.0)));
                    took = action_button(ui, stage, rect, &Action::new(&format!("Take {gift} shells"), "", kit::pal::mint()), moves);
                }
            }
        }
        if took {
            self.helped = desk.igloo.update(walrus);
            self.problem = None;
            ui.ctx().request_repaint();
            return;
        }
        if deal {
            if let Some(stake) = stake {
                self.bet.chose();
                self.deal(desk, stake, beside, rules::fresh_seed, time);
            }
            ui.ctx().request_repaint();
            return;
        }
        if let Some(treat) = treat {
            self.treat = (self.treat != Some(treat)).then_some(treat);
        } else {
            let Some(press) = press else { return };
            match press {
                Press::Chip(chip) => {
                    // A chip after a treat starts the bet anew.
                    let to = if self.treat.take().is_some() { chip } else { self.bet.n + chip };
                    self.bet.set(to);
                }
                Press::Max => {
                    self.treat = None;
                    self.bet.set(max);
                }
                Press::Undo if self.treat.is_some() => self.treat = None,
                Press::Undo => self.bet.undo(chip_values(false)),
                Press::Clear => {
                    self.treat = None;
                    self.bet.set(0);
                    self.sides.clear();
                }
                Press::Side(i) => {
                    self.treat = None;
                    self.sides.press(i, affords.saturating_sub(self.bet.n));
                }
            }
            self.bet.chose();
        }
        self.problem = None;
        // What is drawn above goes by the bet.
        ui.ctx().request_repaint();
    }

    fn deal(&mut self, desk: &mut Desk, stake: Stake, sides: [u32; 3], seed: impl FnOnce() -> u64, time: f64) {
        let mut problem = None;
        // All of it leaves the purse at once.
        let all = match stake {
            Stake::Shells(n) => Stake::Shells(n + sides.iter().sum::<u32>()),
            treat => treat,
        };
        self.act(desk, Some(all), |s| problem = rules::deal_at_home(s, stake, sides, seed).err());
        self.problem = problem;
        if problem.is_none() {
            self.felt.clear(time);
        } else {
            self.purse = None;
        }
    }

    /// Igloo 21's rules, over the table until "Rules" or Escape again.
    fn rules_panel(&self, ui: &mut egui::Ui, under: Rect, mode: Mode) {
        // Nothing under it takes a press.
        ui.interact(under, ui.scope_id().with("rules-behind"), Sense::click_and_drag());
        ui.painter().rect_filled(under, 0, kit::look().ground.gamma_multiply(0.85));
        let page = Stage::page(ui.ctx(), under, tabletop::PAGE);
        let wide = under.width().min(page.len(680.0)) - 24.0;
        let place = Rect::from_min_size(pos2(under.center().x - wide / 2.0, under.top() + 8.0), vec2(wide, under.height() - 16.0));
        let mut over = ui.new_child(egui::UiBuilder::new().id_salt("rules").max_rect(place));
        egui::Frame::new().fill(kit::look().ground).stroke(Stroke::new(1.5, kit::pal::cyan())).corner_radius(kit::radius::CARD).inner_margin(18).show(&mut over, |ui| {
            ui.set_width(ui.available_width());
            let friends = if mode == Mode::Friends { self.table.rules_words() } else { Vec::new() };
            egui::ScrollArea::vertical().max_height(place.height() - 40.0).show(ui, |ui| house_rules(ui, &page, mode, &friends));
        });
    }
}

/// The most that may be put down: what the table allows and the purse holds.
fn most_bet(purse: Shells, unit: Shells) -> u32 {
    MAX_BET.min(rules::chips_in(purse, unit))
}

const FIRST_HAND: &str = "Get closer to 21 than the Walrus without going over";
const GIFT: &str = "Mr. Walrus noticed your empty purse.";

/// A press that hurries a result away: a click on the table, Space or Enter.
pub(super) fn hurried(ui: &egui::Ui, table: Rect) -> bool {
    let key = |key| ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key));
    let click = ui.input(|i| i.pointer.primary_clicked() && i.pointer.interact_pos().is_some_and(|p| table.contains(p)));
    click || key(egui::Key::Space) || key(egui::Key::Enter)
}

/// What is printed on the table.
const TABLE_RULES: [&str; 2] = [
    "8 decks · Walrus stops at 17 · blackjack pays 3 to 2",
    "Insurance pays 2 to 1 · split up to 4 hands · surrender gets half back",
];

/// The round as a whole left the player with more than before it. A sardine
/// for a salmon is more.
fn came_out_ahead(gain: Gain) -> bool {
    gain.shells > 0 || gain.salmon > 0 || (gain.shells == 0 && gain.sardines > 0)
}

/// How a round ended, in words.
struct Ending {
    /// "+25 shells"; empty if nothing changed.
    change: String,
    totals: String,
    color: Color32,
}

fn result(round: &Round, unit: Shells) -> Ending {
    ending(round, change(round.hand_gain(), unit), unit)
}

/// The same for a hand of the day, which is played for chips.
fn result_in_chips(round: &Round) -> Ending {
    let n = round.hand_gain().shells;
    let words = if n == 0 { String::new() } else { format!("{n:+} {}", if n.abs() == 1 { "chip" } else { "chips" }) };
    ending(round, words, Shells::from(1u32))
}

fn ending_of(round: &Round, money: Money) -> Ending {
    if money.play { result_in_chips(round) } else { result(round, money.unit) }
}

/// How it ended: the headline, and one short sentence under it.
fn headline_words(round: &Round, money: Money) -> (String, String) {
    let gain = round.hand_gain();
    let only = if round.hands.len() == 1 { round.hands[0].outcome } else { None };
    let what = match gain.shells {
        0 => amount_of(gain, money),
        n => money.short(n.unsigned_abs() as u32),
    };
    let mut sentence = result_lines(round, money).join(" ");
    if only == Some(Outcome::Surrender) {
        if let Stake::Shells(n) = round.stake {
            sentence = format!("You get {} back.", money.short(n - gain.shells.unsigned_abs() as u32));
        }
        return ("Surrendered".to_owned(), sentence);
    }
    let blackjack = only == Some(Outcome::Blackjack);
    // A sardine that came out a salmon.
    if gain.sardines < 0 && gain.salmon > 0 {
        return (if blackjack { "Blackjack!" } else { "You win" }.to_owned(), "Your sardine becomes a salmon.".to_owned());
    }
    let net = gain.shells + gain.sardines + gain.salmon;
    let title = match () {
        _ if net > 0 && blackjack => format!("Blackjack! You win {what}"),
        _ if net > 0 => format!("You win {what}"),
        _ if net < 0 => "Walrus wins".to_owned(),
        _ if only == Some(Outcome::Push) => {
            sentence.push_str(" Your bet comes back.");
            "Push".to_owned()
        }
        _ => "Even".to_owned(),
    };
    (title, sentence)
}

/// The two totals against each other, and the insurance, in a sentence each.
pub(super) fn result_lines(round: &Round, money: Money) -> Vec<String> {
    let dealer = rules::total(&round.dealer).0;
    let mut out = Vec::new();
    match round.hands.as_slice() {
        [hand] => {
            let mine = hand.total();
            out.push(match hand.outcome {
                Some(Outcome::Win) if dealer > 21 => format!("He went over with {dealer}."),
                Some(Outcome::Win) => format!("Your {mine} beats his {dealer}."),
                Some(Outcome::Lose) if rules::natural(&round.dealer) => "His ace and ten: blackjack.".to_owned(),
                Some(Outcome::Lose) => format!("His {dealer} beats your {mine}."),
                Some(Outcome::Push) => format!("{mine} each."),
                Some(Outcome::Bust) => format!("Your {mine} went over 21."),
                Some(Outcome::Blackjack) if dealer > 21 => format!("Your ace and ten: blackjack. He went over with {dealer}."),
                Some(Outcome::Blackjack) => format!("Your ace and ten beat his {dealer}."),
                Some(Outcome::EvenMoney) => "Paid before he looked.".to_owned(),
                Some(Outcome::Surrender) => "Half of your bet comes back.".to_owned(),
                None => return out,
            });
        }
        _ => out.push(format!("He has {dealer}.")),
    }
    if round.insured > 0 {
        out.push(match rules::natural(&round.dealer) {
            true => format!("Insurance paid {}.", money.named(insurance_pays(round.stake, round.insured))),
            false => format!("Insurance lost {}.", money.named(round.insured)),
        });
    }
    out
}

fn ending(round: &Round, change: String, unit: Shells) -> Ending {
    let gain = round.gain();
    let total = gain.shells + gain.sardines + gain.salmon;
    let dealer = rules::total(&round.dealer).0;
    let only = if round.hands.len() == 1 { round.hands[0].outcome } else { None };
    let color = match only {
        Some(Outcome::Blackjack | Outcome::EvenMoney) => kit::pal::mint(),
        Some(Outcome::Lose) if rules::natural(&round.dealer) && round.insured > 0 => kit::pal::warm_white(),
        Some(Outcome::Lose | Outcome::Bust) => kit::pal::amber(),
        Some(Outcome::Surrender | Outcome::Push) => kit::pal::warm_white(),
        _ if total > 0 => kit::pal::mint(),
        _ if total < 0 => kit::pal::amber(),
        _ => kit::pal::warm_white(),
    };
    let mine: Vec<String> = round.hands.iter().map(|h| h.total().to_string()).collect();
    let mine = match mine.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => mine.concat(),
    };
    let insurance = match round.insured {
        0 => String::new(),
        n if rules::natural(&round.dealer) => format!(" · insurance paid {}", rules::in_shells((2 * n).into(), unit).short()),
        n => format!(" · insurance lost {}", rules::in_shells(n.into(), unit).short()),
    };
    Ending { change, totals: format!("You {mine} · Walrus {dealer}{insurance}"), color }
}

fn change(gain: Gain, unit: Shells) -> String {
    let part = |n: i64, one: &str, many: &str| (n != 0).then(|| format!("{n:+} {}", if n.abs() == 1 { one } else { many }));
    let shells = (gain.shells != 0).then(|| signed_shells(gain.shells, unit));
    let parts = [shells, part(gain.sardines, "sardine", "sardines"), part(gain.salmon, "salmon", "salmon")];
    parts.into_iter().flatten().collect::<Vec<_>>().join(", ")
}

/// "+25 shells", "-1 shell": `n` chips of `unit` shells.
pub(super) fn signed_shells(n: i64, unit: Shells) -> String {
    let sign = if n < 0 { "-" } else { "+" };
    format!("{sign}{}", rules::in_shells(n.unsigned_abs(), unit).count())
}

/// A card's front: its rank and suit in the corner, the suit large.
pub(super) fn face_up(painter: &Painter, rect: Rect, card: rules::Card, dim: bool) {
    let color = igloo_art::suit_color(card.suit());
    let line = if dim { color.gamma_multiply(0.45) } else { color };
    painter.rect_filled(rect, 0, kit::look().ground);
    kit::paint::neon_rect(painter, rect, 1.5, line, if dim { 0.0 } else { 0.35 });
    let k = rect.width() / igloo_art::CARD.x;
    let rank = painter.layout_no_wrap(card.face().to_owned(), text_strong(24.0 * k), if dim { kit::pal::muted() } else { kit::pal::warm_white() });
    painter.galley(rect.min + vec2(9.0, 5.0) * k, rank, kit::pal::warm_white());
    let small = Rect::from_min_size(rect.min + vec2(9.0, 36.0) * k, Vec2::splat(15.0 * k));
    igloo_art::paint_suit(painter, small, card.suit());
    let large = Rect::from_center_size(rect.center() + vec2(9.0, 16.0) * k, Vec2::splat(42.0 * k));
    igloo_art::paint_suit(painter, large, card.suit());
}

/// "4/14" while an ace can be both.
pub(super) fn total_words(cards: &[rules::Card]) -> String {
    let (total, soft) = rules::total(cards);
    if soft && total != 21 { format!("{}/{total}", total - 10) } else { total.to_string() }
}

fn chip_color(chip: u32) -> Color32 {
    match chip {
        5 | 10 => kit::pal::mint(),
        25 | 50 => kit::pal::amber(),
        _ => kit::pal::violet(),
    }
}

/// Igloo 21's rules, one short line each, and how this way to play goes.
/// `friends`: what the friends' table says about its deal.
fn house_rules(ui: &mut egui::Ui, page: &Stage, mode: Mode, friends: &[String]) {
    let k = page.u;
    let words = |ui: &mut egui::Ui, words: &str, color: Color32| {
        ui.add(egui::Label::new(RichText::new(words).font(text(14.0 * k)).color(color)).wrap());
    };
    tabletop::heading(ui, page, "House rules", kit::pal::coral());
    words(ui, "Get closer to 21 than the Walrus without going over.", kit::pal::warm_white());
    for line in TABLE_RULES {
        words(ui, line, kit::pal::mint());
    }
    ui.add_space(space::XS * k);
    for (name, what) in [
        ("Blackjack", "An ace and a ten as your first two cards. Paid in whole shells."),
        ("Double", "On your first two cards: double your bet and get one more card."),
        ("Split", "Two cards of the same value make two hands, up to 4. Split aces get one card each."),
        ("Insurance", "Walrus shows an ace: costs half your bet, pays 2 to 1 if it has blackjack. Shells only."),
        ("Surrender", "Instead of your first move: give up and get half your bet back. Shells only."),
        ("Treats", "Win a treat bet and you get another. A blackjack turns a sardine into a salmon."),
        ("Side bets", "Optional, beside a bet of shells, 5 to 25 chips each. They are settled by your first two cards and paid when the hand is over."),
        ("Pairs", "Your first two cards are a pair: 8 to 1, or 25 to 1 if they match in suit."),
        ("21+3", "Your two cards and the Walrus's open one as a poker hand: flush 5, straight 10, three of a kind 30, straight flush 40, suited three of a kind 100 to 1."),
        ("Bounty", "King's Bounty, your first two cards make 20: any 20 5, two kings 10, suited 20 12, suited pair 25, suited kings 50, two star kings 100 (250 if the Walrus has blackjack), all to 1."),
    ] {
        ui.horizontal_top(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(86.0, 18.0) * k, Sense::hover());
            ui.painter().text(rect.left_center(), egui::Align2::LEFT_CENTER, name, text_strong(14.0 * k), kit::pal::warm_white());
            words(ui, what, kit::pal::text());
        });
    }
    words(ui, "Shells here are play money: they can't be bought or cashed in.", kit::pal::muted());
    let table: Vec<&str> = match mode {
        Mode::Solo => Vec::new(),
        Mode::Friends => friends.iter().map(String::as_str).collect(),
        Mode::Today => vec!["Hands of the day: the same ten hands for every friend, with play chips. One try a day; most chips wins. No treats."],
    };
    if !table.is_empty() {
        ui.add_space(space::S * k);
        tabletop::heading(ui, page, "At this table", kit::pal::coral());
        for line in table {
            words(ui, line, kit::pal::text());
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

    /// The page itself, frame by frame, without a window.
    struct Rig {
        ctx: egui::Context,
        cards: Cards,
        igloo: Igloo,
        settings: SettingsStore,
        notes: Notifications,
        time: f64,
    }

    impl Rig {
        /// Draw frames for `seconds`; what the last one says.
        fn frames(&mut self, seconds: f64, moves: bool) -> String {
            let mut words = String::new();
            let until = self.time + seconds;
            while self.time < until {
                self.time += 0.05;
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1500.0, 900.0))),
                    time: Some(self.time),
                    ..Default::default()
                };
                let mut desk = Desk { igloo: &mut self.igloo, settings: &mut self.settings, notes: &mut self.notes, moves, village: &mut Default::default() };
                let cards = &mut self.cards;
                let mut out = self.ctx.run_ui(input, |ui| {
                    cards.show(ui, &mut desk, &[], false);
                });
                out.textures_delta.clear();
                words.clear();
                out.shapes.iter().for_each(|s| read(&s.shape, &mut words));
            }
            words
        }

        fn with(&mut self, f: impl FnOnce(&mut Cards, &mut Desk, f64)) {
            let mut desk = Desk { igloo: &mut self.igloo, settings: &mut self.settings, notes: &mut self.notes, moves: true, village: &mut Default::default() };
            f(&mut self.cards, &mut desk, self.time);
        }
    }

    fn read(shape: &egui::Shape, words: &mut String) {
        match shape {
            egui::Shape::Text(t) => {
                words.push_str(t.galley.text());
                words.push('\n');
            }
            egui::Shape::Vec(all) => all.iter().for_each(|s| read(s, words)),
            _ => {}
        }
    }

    #[test]
    fn a_lost_round_says_so_and_the_next_can_be_dealt() {
        // A hand that the walrus wins if the player just stands.
        let lost = |seed: &u64| {
            let mut s = IglooSave { shells: 1000u32.into(), ..Default::default() };
            rules::deal(&mut s, Stake::Shells(25), || *seed).unwrap();
            let open = s.table.playing();
            rules::stand(&mut s);
            open && !s.table.playing() && s.shells == 975
        };
        let seed = (1..).find(lost).unwrap();
        for moves in [true, false] {
            let ctx = egui::Context::default();
            kit::setup(&ctx);
            let mut igloo = Igloo::open(None, "x");
            igloo.update(|s| s.shells = 1000u32.into());
            let mut rig = Rig { ctx, cards: Cards::default(), igloo, settings: super::super::tests::settings(), notes: Notifications::default(), time: 5.0 };
            assert!(rig.frames(0.1, moves).contains("DEAL\n"));
            rig.with(|cards, desk, time| cards.deal(desk, Stake::Shells(25), [0; 3], || seed, time));
            let words = rig.frames(3.0, moves);
            assert!(words.contains("STAND\n") && !words.contains("WALRUS WINS") && !words.contains("DEAL\n"), "{words}");
            rig.with(|cards, desk, _| cards.act(desk, None, rules::stand));
            if moves {
                // Not a word before the walrus has turned its card over.
                assert!(!rig.frames(0.1, moves).contains("WALRUS WINS"));
            }
            // Long enough for the cards and the result, not for it to go.
            let words = rig.frames(if moves { 2.4 } else { 0.5 }, moves);
            for want in ["WALRUS WINS", "His ", "-25", "975", "lost"] {
                assert!(words.contains(want), "{want}: {words}");
            }
            assert!(!words.contains("STAND\n") && !words.contains("DEAL\n"), "nothing to press: {words}");
            // It goes by itself, and the next bet can be put down.
            let words = rig.frames(3.0, moves);
            assert!(!words.contains("WALRUS WINS") && words.contains("DEAL\n") && words.contains("same as last time · win +25"), "{words}");
            rig.with(|cards, desk, time| cards.deal(desk, Stake::Shells(25), [0; 3], || 1, time));
            assert_eq!(rig.cards.problem, None);
            assert!(!rig.frames(0.1, true).contains("WALRUS WINS"));
        }
    }

    /// The village earns and saves while a finished hand's table is clear.
    #[test]
    fn a_save_from_elsewhere_doesnt_bring_the_result_back() {
        let folder = std::env::temp_dir().join(format!("banada-igloo21-clear-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let mut igloo = Igloo::open(Some(folder.clone()), "x");
        igloo.update(|s| s.shells = 1000u32.into());
        let mut rig = Rig { ctx, cards: Cards::default(), igloo, settings: super::super::tests::settings(), notes: Notifications::default(), time: 5.0 };
        rig.frames(0.1, true);
        rig.with(|cards, desk, _| cards.act(desk, Some(Stake::Shells(25)), |s| rules::deal(s, Stake::Shells(25), || 1).unwrap()));
        rig.with(|cards, desk, _| cards.act(desk, None, rules::stand));
        let saved = |rig: &mut Rig| {
            while !rig.igloo.settled() {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        };
        saved(&mut rig);
        assert!(rig.frames(12.0, true).contains("DEAL\n"));
        let mut unsettled = 0;
        for _ in 0..200 {
            rig.igloo.update(|s| s.shells += Shells::from(1u32));
            unsettled += u32::from(!rig.igloo.settled());
            let words = rig.frames(0.05, true);
            assert!(words.contains("PLACE YOUR BET") && words.contains("DEAL\n") && !words.contains("YOU HAVE"), "{words}");
        }
        assert!(unsettled > 0, "no frame was drawn while a save was on its way");
        saved(&mut rig);
        drop(rig);
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn insurance_is_asked_and_settled_on_the_page() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let mut igloo = Igloo::open(None, "x");
        igloo.update(|s| {
            s.shells = 975u32.into();
            rules::set_up(s, Stake::Shells(25), &[0, 24], &[&[9, 33]]);
            s.table.round.as_mut().unwrap().asks = true;
        });
        let mut rig = Rig { ctx, cards: Cards::default(), igloo, settings: super::super::tests::settings(), notes: Notifications::default(), time: 5.0 };
        let words = rig.frames(1.0, true);
        assert!(words.contains("INSURANCE\n") && words.contains("costs 12 and pays 24 shells if he has blackjack") && words.contains("NO THANKS") && !words.contains("STAND\n"), "{words}");
        assert!(!words.contains("HAS BLACKJACK") && !words.contains("an ace and a ten:"), "no hint of what is under the ace");
        rig.with(|cards, desk, _| cards.act(desk, Some(Stake::Shells(12)), rules::insure));
        let words = rig.frames(2.4, true);
        for want in ["WALRUS WINS", "blackjack. Insurance paid 24 shells."] {
            assert!(words.contains(want), "{want}: {words}");
        }
        // The purse's digits have rolled there.
        let words = rig.frames(1.6, true);
        assert!(words.contains("999"), "{words}");
    }

    #[test]
    fn a_split_moves_the_hands_after_it() {
        let mut laid = Laid { hands: vec![3, 2, 2], dealer: 2, open: false };
        laid.split(1);
        assert_eq!(laid.hands, [3, 1, 1, 2]);
    }

    #[test]
    fn insurance_and_surrender_have_their_words() {
        let ending = |dealer: &[u8], insured: u32, bet: u32, end: fn(&mut IglooSave)| {
            let mut s = IglooSave { shells: 500u32.into(), ..Default::default() };
            rules::set_up(&mut s, Stake::Shells(bet), dealer, &[&[9, 32]]);
            s.table.round.as_mut().unwrap().insured = insured;
            end(&mut s);
            let round = s.table.round.as_ref().unwrap();
            let money = Money { unit: Shells::ZERO, play: false };
            let e = result(round, Shells::ZERO);
            (headline_words(round, money), e.change, e.totals)
        };
        let said = ending(&[0, 25], 50, 100, rules::stand);
        assert_eq!((said.0 .0.as_str(), said.1.as_str()), ("Even", ""));
        assert_eq!(said.0 .1, "His ace and ten: blackjack. Insurance paid 100 shells.");
        assert_eq!(said.2, "You 17 · Walrus 21 · insurance paid 100");
        let said = ending(&[0, 7], 12, 25, rules::stand);
        assert_eq!((said.0 .0.as_str(), said.1.as_str(), said.2.as_str()), ("Walrus wins", "-37 shells", "You 17 · Walrus 19 · insurance lost 12"));
        let said = ending(&[9, 25], 0, 25, rules::surrender);
        assert_eq!((said.0, said.1.as_str()), (("Surrendered".to_owned(), "You get 13 back.".to_owned()), "-12 shells"));
    }

    #[test]
    fn every_result_has_its_words() {
        let shells = Stake::Shells(25);
        for (stake, dealer, hands, title, sentence, change) in [
            (shells, vec![8, 25], vec![vec![9, 33]], "Walrus wins", "His 19 beats your 18.", "-25 shells"),
            (shells, vec![8, 24], vec![vec![9, 33, 50]], "Walrus wins", "Your 28 went over 21.", "-25 shells"),
            (shells, vec![0, 25], vec![vec![9, 33]], "Walrus wins", "His ace and ten: blackjack.", "-25 shells"),
            (shells, vec![8, 3, 25], vec![vec![9, 33]], "You win 25", "He went over with 23.", "+25 shells"),
            (shells, vec![7, 25], vec![vec![9, 34]], "You win 25", "Your 19 beats his 18.", "+25 shells"),
            (shells, vec![7, 25], vec![vec![9, 33]], "Push", "18 each. Your bet comes back.", ""),
            (shells, vec![7, 25], vec![vec![13, 11]], "Blackjack! You win 37", "Your ace and ten beat his 18.", "+37 shells"),
            (Stake::Sardine, vec![7, 25], vec![vec![13, 11]], "Blackjack!", "Your sardine becomes a salmon.", "-1 sardine, +1 salmon"),
            (Stake::Salmon, vec![7, 25], vec![vec![9, 34], vec![9, 34]], "You win 2 salmon", "He has 18.", "+2 salmon"),
            (shells, vec![7, 25], vec![vec![9, 34], vec![9, 32]], "Even", "He has 18.", ""),
        ] {
            let mut s = IglooSave { shells: 100u32.into(), sardines: 5, salmon: 5, ..Default::default() };
            let hands: Vec<&[u8]> = hands.iter().map(Vec::as_slice).collect();
            rules::set_up(&mut s, stake, &dealer, &hands);
            hands.iter().for_each(|_| rules::stand(&mut s));
            let round = s.table.round.as_ref().unwrap();
            let money = Money { unit: Shells::ZERO, play: false };
            let got = headline_words(round, money);
            assert_eq!((got.0.as_str(), got.1.as_str(), result(round, Shells::ZERO).change.as_str()), (title, sentence, change));
        }
    }

    #[test]
    fn the_bet_keeps_its_shells_when_a_chip_grows() {
        let shells = |n: u32, unit: u32| Shells::from(n) .times(u64::from(unit));
        // 2.25M as 25 chips of 90,000; a chip then grows to 130,000.
        let mut bet = Bet::of(25);
        bet.at(90_000u32.into(), MAX_BET);
        bet.chose();
        bet.at(130_000u32.into(), MAX_BET);
        // 15 chips are 1.95M, 20 are 2.6M.
        assert_eq!(bet.n, 15);
        // Growing again is measured from what was chosen, not from the last.
        bet.at(450_000u32.into(), MAX_BET);
        assert_eq!((bet.n, shells(bet.n, 450_000)), (5, shells(5, 450_000)));
        bet.at(90_000u32.into(), MAX_BET);
        assert_eq!(bet.n, 25);
        // Never under the table's least, nor over what there is.
        assert_eq!(nearest_bet(100u32.into(), 1_000_000u32.into(), MAX_BET), MIN_BET);
        assert_eq!(nearest_bet(1_000_000u32.into(), 100u32.into(), 37), 35);
        assert_eq!(nearest_bet(1_000_000u32.into(), 100u32.into(), 3), 0);
        assert_eq!(nearest_bet(Shells::ZERO, 100u32.into(), MAX_BET), 0);
    }

    #[test]
    fn a_reopened_page_says_same_only_for_the_same_shells() {
        for (unit, same) in [(90_000u32, true), (130_000, false)] {
            let ctx = egui::Context::default();
            kit::setup(&ctx);
            let mut igloo = Igloo::open(None, "x");
            igloo.update(|s| {
                s.shells = 100_000_000u32.into();
                rules::set_up(s, Stake::Shells(25), &[8, 25], &[&[9, 33]]);
                rules::stand(s);
                s.table_unit = unit.into();
            });
            let mut rig = Rig { ctx, cards: Cards::default(), igloo, settings: super::super::tests::settings(), notes: Notifications::default(), time: 5.0 };
            // This village makes a chip worth less than either.
            let words = rig.frames(1.0, true);
            assert!(words.contains("DEAL\n") && !words.contains("WALRUS WINS"), "a finished hand goes straight to betting: {words}");
            let now = economy::bet_unit(rig.igloo.get());
            let chips = nearest_bet(rules::in_shells(25, unit.into()), now, most_bet(rig.igloo.get().shells, now));
            assert_eq!(rig.cards.bet.n, chips);
            let really = rules::in_shells(chips.into(), now) == rules::in_shells(25, unit.into());
            assert_eq!(words.contains("same as last time"), really, "{unit} {same}: {words}");
        }
    }

    #[test]
    fn a_press_hurries_the_result_but_not_at_once() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let mut igloo = Igloo::open(None, "x");
        igloo.update(|s| {
            s.shells = 975u32.into();
            rules::set_up(s, Stake::Shells(25), &[8, 25], &[&[9, 33]]);
        });
        let mut rig = Rig { ctx, cards: Cards::default(), igloo, settings: super::super::tests::settings(), notes: Notifications::default(), time: 5.0 };
        rig.frames(0.2, false);
        rig.with(|cards, desk, _| cards.act(desk, None, rules::stand));
        let space = |rig: &mut Rig| {
            rig.time += 0.05;
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1500.0, 900.0))),
                time: Some(rig.time),
                events: vec![egui::Event::Key { key: egui::Key::Space, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }],
                ..Default::default()
            };
            let mut desk = Desk { igloo: &mut rig.igloo, settings: &mut rig.settings, notes: &mut rig.notes, moves: false, village: &mut Default::default() };
            let cards = &mut rig.cards;
            let mut out = rig.ctx.run_ui(input, |ui| drop(cards.show(ui, &mut desk, &[], false)));
            out.textures_delta.clear();
        };
        assert!(rig.frames(0.1, false).contains("WALRUS WINS"));
        space(&mut rig);
        assert!(rig.frames(0.3, false).contains("WALRUS WINS"), "too soon to skip");
        space(&mut rig);
        let words = rig.frames(0.1, false);
        assert!(!words.contains("WALRUS WINS") && words.contains("PLACE YOUR BET"), "{words}");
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

    #[test]
    fn undo_takes_back_the_last_chip_and_max_all_that_may_be_bet() {
        let values = [5, 25, 100];
        let mut bet = Bet::of(25);
        bet.set(bet.n + 100);
        bet.set(bet.n + 5);
        bet.set(most_bet(10_000u32.into(), Shells::ZERO));
        assert_eq!(bet.n, MAX_BET);
        for want in [130, 125, 25] {
            bet.undo(values);
            assert_eq!(bet.n, want);
        }
        // Nothing left to remember: the smallest chip on the ring goes.
        bet.undo(values);
        assert_eq!((bet.n, bet.can_undo()), (0, false));
        // Clearing can be taken back, and a smaller purse isn't a step.
        bet.set(55);
        bet.set(0);
        bet.undo(values);
        assert_eq!(bet.n, 55);
        bet.keep_within(30);
        bet.undo(values);
        assert_eq!(bet.n, 0);
        // All that the purse holds, in whole chips, and never over the table's.
        let million = Shells::from(12_000_000u32);
        assert_eq!(most_bet(445_000_000u32.into(), million), 37);
        assert_eq!(most_bet(48_200_000_000u64.into(), million), MAX_BET);
        assert_eq!(most_bet(11_999_999u32.into(), million), 0);
        assert_eq!(pieces(37, values), [25, 5, 5, 2]);
    }

    #[test]
    fn the_amounts_shown_are_the_rules_own() {
        let money = Money { unit: 12_000_000u32.into(), play: false };
        // An odd number of chips: the half is rounded as the rules round it.
        let stake = Stake::Shells(25);
        assert_eq!(signed(if_it_ends(stake, Outcome::Win), money), "+300M");
        assert_eq!(signed(if_it_ends(stake, Outcome::Blackjack), money), "+444M");
        assert_eq!(signed(if_it_ends(stake, Outcome::Lose), money), "-300M");
        assert_eq!(insurance_pays(stake, 12), 24);
        let mut s = IglooSave { shells: 1_000_000_000u32.into(), table_unit: 12_000_000u32.into(), ..Default::default() };
        rules::set_up(&mut s, stake, &[8, 25], &[&[9, 31]]);
        let moving = Moving { round: s.table.round.as_ref().unwrap(), money, can: [true, false, true], affords: true, cards: 2, ready: true, busy: false };
        let lines = move_lines(&moving, 16).map(|l| l.0);
        assert_eq!(lines[0], "bet 600M, one last card");
        assert_eq!(lines[4], "give up, get 156M back");
        // What the button says is what comes back.
        let before = s.shells;
        rules::surrender(&mut s);
        assert_eq!(s.shells, before + rules::in_shells(13, money.unit));
        let round = s.table.round.as_ref().unwrap();
        assert_eq!(headline_words(round, money).1, "You get 156M back.");
        let treat = if_it_ends(Stake::Sardine, Outcome::Blackjack);
        assert_eq!(signed(treat, money), "-1 sardine, +1 salmon");
        assert_eq!(signed(if_it_ends(stake, Outcome::Blackjack), Money::PLAY), "+37");
    }

    #[test]
    fn nothing_hints_at_the_result_before_the_cards_lie_there() {
        // One hand the player wins and one the walrus does, by standing.
        for (won, plate) in [(true, "YOU WIN"), (false, "WALRUS WINS")] {
            let seed = (1..)
                .find(|seed| {
                    let mut s = IglooSave { shells: 1000u32.into(), ..Default::default() };
                    rules::deal(&mut s, Stake::Shells(25), || *seed).unwrap();
                    let open = s.table.playing() && !s.table.round.as_ref().unwrap().asks;
                    rules::stand(&mut s);
                    open && s.shells == if won { 1025u32 } else { 975 }
                })
                .unwrap();
            let ctx = egui::Context::default();
            kit::setup(&ctx);
            let mut igloo = Igloo::open(None, "x");
            igloo.update(|s| s.shells = 1000u32.into());
            let mut rig = Rig { ctx, cards: Cards::default(), igloo, settings: super::super::tests::settings(), notes: Notifications::default(), time: 5.0 };
            rig.frames(0.1, true);
            rig.with(|cards, desk, time| cards.deal(desk, Stake::Shells(25), [0; 3], || seed, time));
            let early = [plate, "WALRUS HAS\n", "beats your", "He went over", "DEAL\n", "won\n", "lost\n", "1,025", "+25 shells", "-25 shells", "\n+25\n", "\n-25\n"];
            let check = |words: &str| {
                for no in early {
                    assert!(!words.contains(no), "{no}: {words}");
                }
            };
            // The deal and the player's turn.
            for _ in 0..40 {
                check(&rig.frames(0.05, true));
            }
            rig.with(|cards, desk, _| cards.act(desk, None, rules::stand));
            // Until the walrus has drawn its last card.
            let mut frames = 0;
            loop {
                let words = rig.frames(0.05, true);
                let mut busy = true;
                rig.with(|cards, desk, _| busy = cards.busy(desk));
                if !busy {
                    break;
                }
                // The frame that lays the last card may show it all.
                if !words.contains(plate) {
                    for no in ["DEAL\n", "1,025", "beats your"] {
                        assert!(!words.contains(no), "{no}: {words}");
                    }
                } else {
                    panic!("the result shows while the walrus plays: {words}");
                }
                frames += 1;
                assert!(frames < 200);
            }
            assert!(rig.frames(1.0, true).contains(plate));
        }
    }

    #[test]
    fn solo_fits_every_window() {
        for (turn, state) in ["new", "hand", "lost", "blackjack", "four", "split", "insurance", "surrendered"].into_iter().enumerate() {
            let ctx = egui::Context::default();
            kit::setup(&ctx);
            let (mut cards, mut igloo) = (Cards::default(), Igloo::open(None, "x"));
            let (mut settings, mut friends, mut notes) = (super::super::tests::settings(), crate::services::friends::Friends::default(), Notifications::default());
            igloo.update(|s| {
                (s.shells, s.table_unit) = (banada_core::shells::Shells::pow10(10), 12_000_000u32.into());
            });
            cards.preview(&[state], &mut igloo, &mut settings, &mut friends);
            tabletop::sweep::sweep(&ctx, state, turn, false, |input| {
                let mut desk = Desk { igloo: &mut igloo, settings: &mut settings, notes: &mut notes, moves: false, village: &mut Default::default() };
                ctx.run_ui(input, |ui| {
                    cards.show(ui, &mut desk, &[], false);
                })
            });
        }
    }
}
