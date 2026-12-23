//! Igloo 21: the table with Mr. Walrus. The rules and the money are in
//! `games::blackjack`, which decides a whole action at once; this page lays
//! the cards down one by one, and only once they are safely on disk, so
//! quitting never takes a card back.

use banada_core::shells::Shells;
use std::time::Duration;

use super::{
    tabletop::{self, action_button, Action, Ledge, Number, Ring, Shade, Stage, Top, TopRow, Type},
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
/// "Deal again" comes up where STAND was: a click too many must not bet.
pub(super) const REST: f64 = 0.7;
/// A card's width for its height.
pub(super) const CARD_SHAPE: f32 = igloo_art::CARD.x / igloo_art::CARD.y;
/// The friends' tables are drawn on this grid (`table_place`).
#[allow(dead_code)]
const TABLE: Vec2 = Vec2::new(900.0, 440.0);
/// The page's top margin, and the gap and the row of buttons under the table.
#[allow(dead_code)]
const UNDER: f32 = kit::PAGE_MARGIN_TOP + 132.0;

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
    /// The rules lie over the table.
    rules: bool,
    /// What Mr. Walrus has for this visit of the story, once solo showed.
    story: Option<Story>,
}

/// His lines for one visit (none most of the time), and which is showing.
struct Story {
    lines: Vec<String>,
    at: usize,
    since: f64,
}

impl Default for Cards {
    fn default() -> Self {
        Cards { bet: Bet::of(25), treat: None, felt: Felt::default(), daily: Default::default(), table: Default::default(), mode: Mode::Solo, answered: -REST, purse: None, helped: false, problem: None, played: false, story: None, rules: false }
    }
}

/// How far a table grows over the size it was drawn at.
#[allow(dead_code)]
pub(super) const GROWS: f32 = 2.6;

/// A place for the table, in the middle: as wide as the page, but no taller
/// than leaves the buttons under it in sight. `more`: what they need beyond
/// one row.
#[allow(dead_code)]
pub(super) fn table_place(ui: &mut egui::Ui, more: f32) -> Rect {
    let used = ui.next_widget_position().y - ui.min_rect().top();
    let room = ui.clip_rect().height() - used - UNDER - more;
    let width = ui.available_width().min(room.max(200.0) * TABLE.x / TABLE.y).min(TABLE.x * GROWS);
    let size = vec2(width, width * TABLE.y / TABLE.x);
    // The whole row is taken, so the table stands in the middle of the page,
    // over its buttons.
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), size.y), Sense::hover());
    Rect::from_min_size(pos2(row.center().x - size.x / 2.0, row.top()), size)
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
    /// "Tonight: up 50 shells", under what the walrus's cards say.
    pub tonight: Option<&'a str>,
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

    /// "1,800,000,000 shells": every digit.
    fn digits(self, n: u32) -> String {
        format!("{} {}", grouped(self.of(n)), self.noun(n))
    }

    /// "1.8 billion shells", for where the digits don't go.
    fn words(self, n: u32) -> String {
        format!("{} {}", self.of(n).words(), self.noun(n))
    }
}

/// Every digit, in threes.
fn grouped(n: Shells) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(d);
    }
    out
}

/// What one hand of `stake` brings or costs if it ends so: the rules' own sum.
fn if_it_ends(stake: Stake, outcome: Outcome) -> Gain {
    let hand = rules::Hand { cards: vec![], doubled: false, done: true, outcome: Some(outcome) };
    Round { stake, dealer: vec![], hands: vec![hand], asks: false, insured: 0 }.gain()
}

/// What insurance of `cost` brings if the walrus has its blackjack.
fn insurance_pays(stake: Stake, cost: u32) -> u32 {
    let dealer = vec![rules::Card(0), rules::Card(12)];
    Round { stake, dealer, hands: vec![], asks: false, insured: cost }.gain().shells.unsigned_abs() as u32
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

/// Each chip's colour and words.
fn ring_chips(n: u32, values: [u32; 3], money: Money) -> Vec<(Color32, String)> {
    pieces(n, values).into_iter().map(|v| (chip_color(v), money.short(v))).collect()
}

/// The chips put down for the next hand, and how they got there.
#[derive(Clone, Default)]
pub(super) struct Bet {
    pub n: u32,
    before: Vec<u32>,
}

impl Bet {
    pub(super) fn of(n: u32) -> Bet {
        Bet { n, before: Vec::new() }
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
}

/// Where the page goes on under the top row.
pub(super) fn under_row(rect: Rect, stage: &Stage) -> Rect {
    rect.with_min_y(stage.raised(rect.top()).at(0.0, stage.pick(96.0, 50.0)).y)
}

/// Where a small stage's middle is from: its own places are given from the
/// left, as drawn.
const SMALL_MIDDLE: f32 = 350.0;

/// How far from the middle the buddy and the bet stand on a big stage.
fn side(stage: &Stage) -> f32 {
    stage.side().max(420.0)
}

/// Three or four hands on a small stage take the sides too.
fn sides_taken(stage: &Stage, round: Option<&Round>) -> bool {
    stage.small && round.is_some_and(|r| r.hands.len() > 2)
}

/// The step between `n` things `wide` from `from`, none past `limit`.
fn step(n: usize, from: f32, wide: f32, most: f32, limit: f32) -> f32 {
    most.min((limit - from - wide) / n.saturating_sub(1).max(1) as f32)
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
        tabletop::ledge(ui, stage, &Ledge::across(stage), face, Some(&line), view.moves);

        let mut mine = 0;
        if let Some(round) = round {
            self.walrus_cards(ui, stage, view, round, time, busy);
            mine = if round.hands.len() == 1 { self.one_hand(ui, stage, view, round, time, busy) } else { self.hands_apart(ui, stage, view, round, time, busy) };
            if let Some(ended) = ended {
                let ending = ending_of(ended, view.money);
                let words = plate_words(ended, &ending, view.money);
                let rect = stage.pick(stage.centred(0.0, 424.0, 660.0, 64.0), stage.centred(0.0, 241.0, 440.0, 40.0));
                tabletop::result_plate(ui, stage, rect, &words, ending.color, self.result_shown(time, view.moves));
                // Both totals, for a screen reader.
                tabletop::named(ui, stage.centred(0.0, rect.bottom(), 1.0, 1.0), &ending.totals);
            }
            if !sides_taken(stage, Some(round)) && ended.is_none() {
                self.at_stake(ui, stage, view, round);
            }
        }
        self.player(ui, stage, view, time, mine, &outcomes, busy);
    }

    /// Where card `i` of the walrus's lies, or of hand `h`, on its way or not.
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
        let (from, y, w, most, limit) = stage.pick((-112.0, 264.0, 106.0, 118.0, 390.0), (-64.0, 150.0, 60.0, 68.0, 150.0));
        let apart = step(shown, from, w, most, limit);
        let slid = (((time - self.at) as f32) / SLIDE).clamp(0.0, 1.0);
        // The hidden card turns over: narrow to its edge, then wide again.
        let turning = view.moves && self.laid.open && shown == 2 && slid < 1.0;
        let shade = if !busy && round.over() && came_out_ahead(round.gain()) { Shade::Dim } else { Shade::Plain };
        for i in 0..shown {
            let to = stage.mid_area(from + apart * i as f32, y, w, w * tabletop::CARD_TALL);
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
            let at = from - stage.pick(28.0, 12.0);
            let violet = kit::pal::violet();
            tabletop::words(painter, stage.mid(at, y + stage.pick(20.0, 0.0)), Align2::RIGHT_TOP, stage.len(200.0), label, &Type::label(stage, stage.pick(16.0, 12.0)), violet);
            let big = Type::number(stage, stage.pick(84.0, 46.0)).glowing();
            tabletop::words(painter, stage.mid(at, y + stage.pick(46.0, 18.0)), Align2::RIGHT_TOP, stage.len(200.0), &total_words(&sees), &big, kit::pal::warm_white());
        }

        // Beside the cards: what they mean.
        let right = from + apart * shown.saturating_sub(1) as f32 + w;
        let x = stage.pick(140.0f32, 80.0).max(right + 16.0);
        let room = stage.pick(360.0, (330.0 - x).max(60.0));
        let mut y = stage.pick(300.0, 170.0);
        let mut line = |words: &str, style: &Type, color: Color32| {
            let at = tabletop::paragraph(ui.painter(), stage.mid(x, y), Align2::LEFT_TOP, stage.len(room), 3, words, style, color);
            tabletop::named(ui, at, words);
            y += at.height() / stage.u + stage.pick(8.0, 4.0);
        };
        let small = Type::body(stage, stage.pick(17.0, 12.0));
        if round.over() && !busy {
            let style = Type::body(stage, stage.pick(20.0, 14.0));
            for words in result_lines(round, view.money) {
                line(&words, &style, kit::pal::warm_white());
            }
        } else if !self.laid.open && !round.asks && shown == 2 {
            line("His second card stays face down until you stand.", &small, kit::pal::muted());
        }
        if let Some(tonight) = view.tonight.filter(|_| !busy) {
            line(tonight, &small, kit::pal::muted());
        }
    }

    /// The player's one hand, and the ladder to 21 while it is played. Returns
    /// its total.
    fn one_hand(&self, ui: &egui::Ui, stage: &Stage, view: &View, round: &Round, time: f64, busy: bool) -> u32 {
        let Some(hand) = round.hands.first() else { return 0 };
        let laid = self.laid.hands.first().copied().unwrap_or(0).min(hand.cards.len());
        if laid == 0 {
            return 0;
        }
        let ended = round.over() && !busy;
        let gain = round.gain();
        let (won, lost) = (ended && came_out_ahead(gain), ended && !came_out_ahead(gain) && gain != Gain::default());
        let shade = if won { Shade::Lit } else if lost { Shade::Dim } else { Shade::Plain };
        let (from, y, w, most) = stage.pick((-144.0, 500.0, 138.0, 150.0), (-72.0, 306.0, 80.0, 86.0));
        let limit = stage.pick(side(stage) - 150.0, 150.0);
        let apart = step(laid, from, w, most, limit);
        for (i, c) in hand.cards.iter().take(laid).enumerate() {
            let to = stage.mid_area(from + apart * i as f32, y, w, w * tabletop::CARD_TALL);
            let rect = self.slid(stage, to, self.newest == Some((Some(0), i)), time, view.moves);
            tabletop::card(ui.painter(), rect, Some((c.face(), c.suit())), shade, view.aurora);
        }
        let cards = &hand.cards[..laid];
        let color = if won { kit::pal::mint() } else { kit::pal::cyan() };
        let at = from - stage.pick(28.0, 12.0);
        let room = stage.len(stage.pick(240.0, 130.0));
        tabletop::words(ui.painter(), stage.mid(at, y + stage.pick(14.0, 8.0)), Align2::RIGHT_TOP, room, "You have", &Type::label(stage, stage.pick(16.0, 12.0)), color);
        let big = Type::number(stage, stage.pick(130.0, 72.0)).glowing();
        let number = if won { kit::pal::mint() } else { kit::pal::warm_white() };
        let shown = tabletop::words(ui.painter(), stage.mid(at, y + stage.pick(42.0, 28.0)), Align2::RIGHT_TOP, room, &total_words(cards), &big, number);
        tabletop::named(ui, shown, &format!("You have {}", total_words(cards)));
        let total = rules::total(cards).0;
        if !ended {
            tabletop::ladder(ui, stage, stage.pick(440.0, 260.0), total);
        }
        total
    }

    /// Split: each hand in its own box, the one being played framed. Returns
    /// the total of that one.
    fn hands_apart(&self, ui: &egui::Ui, stage: &Stage, view: &View, round: &Round, time: f64, busy: bool) -> u32 {
        let n = round.hands.len();
        let ended = round.over() && !busy;
        // The room between the buddy and the bet, or all of it.
        let half = match (stage.small, n > 2) {
            (false, _) => side(stage) - 130.0,
            (true, false) => 190.0,
            (true, true) => 334.0,
        };
        let gap = stage.pick(28.0, 8.0);
        let wide = ((2.0 * half - gap * (n - 1) as f32) / n as f32).min(380.0);
        let left = -(wide * n as f32 + gap * (n - 1) as f32) / 2.0;
        let (top, tall) = stage.pick((492.0, 204.0), (290.0, 128.0));
        let rows = wide >= 320.0;
        let mut mine = 0;
        for (h, hand) in round.hands.iter().enumerate() {
            let x = left + (wide + gap) * h as f32;
            let active = !busy && round.active() == Some(h);
            let rect = stage.mid_area(x, top, wide, tall);
            if active {
                kit::paint::neon_rect(ui.painter(), rect, 2.5, kit::pal::cyan(), 0.7);
            } else {
                ui.painter().rect_stroke(rect, kit::radius::CARD, Stroke::new(1.5, kit::look().line), egui::StrokeKind::Inside);
            }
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
            // Wide boxes: cards at the left, words at the right. Narrow: words
            // over cards.
            let (card_w, card_x, card_y) = match (rows, stage.small) {
                (true, _) => (86.0f32, x + 16.0, top + 16.0),
                (false, false) => (58.0, x + 10.0, top + 74.0),
                (false, true) => (36.0, x + 8.0, top + 48.0),
            };
            let limit = if rows { x + wide - 120.0 } else { x + wide - card_w.min(8.0) };
            let apart = step(laid, card_x, card_w, card_w + 6.0, limit);
            for (i, c) in hand.cards.iter().take(laid).enumerate() {
                let to = stage.mid_area(card_x + apart * i as f32, card_y, card_w, card_w * tabletop::CARD_TALL);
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
            let cx = if rows { x + wide - 66.0 } else { x + wide / 2.0 };
            let room = if rows { 110.0 } else { wide - 8.0 };
            let (label_y, total_y, bet_y) = match (rows, stage.small) {
                (true, _) => (20.0, 44.0, 156.0),
                (false, false) => (10.0, 30.0, 170.0),
                (false, true) => (6.0, 20.0, 108.0),
            };
            say(ui, stage, cx, top + label_y, room, state, &Type::label(stage, stage.pick(15.0, 11.0)), color);
            let size = if rows { 64.0 } else { stage.pick(38.0, 24.0) };
            let number = if active { kit::pal::warm_white() } else { kit::pal::text() };
            let total = Type::number(stage, size);
            say(ui, stage, cx, top + total_y, room, &total_words(cards), &total, number);
            let at = if rows { x + wide / 2.0 } else { cx };
            let bet = format!("bet {}", stake_short(round.stake, 1 + u32::from(hand.doubled), view.money));
            say(ui, stage, at, top + bet_y, wide - 8.0, &bet, &Type::body(stage, stage.pick(18.0, 12.0)), kit::pal::amber());
            tabletop::named(ui, rect, &format!("Hand {}: {}, {state}, {bet}", h + 1, total_words(cards)));
        }
        if !ended {
            let each = stake_short(round.stake, 1, view.money);
            let words = format!("You split: {n} hands, {each} on each.");
            say(ui, stage, 0.0, stage.pick(440.0, 252.0), 600.0, &words, &Type::body(stage, stage.pick(20.0, 14.0)), kit::pal::warm_white());
        }
        mine
    }

    /// The bet of the hand on the table, at the right.
    fn at_stake(&self, ui: &egui::Ui, stage: &Stage, view: &View, round: &Round) {
        // A split or a double is shown once its cards lie there.
        if self.laid.hands.len() != round.hands.len() {
            return;
        }
        let times = stakes(round);
        let amount = stake_short(round.stake, times, view.money);
        let chips = match round.stake {
            Stake::Shells(n) => ring_chips(n * times, chip_values(view.money.play), view.money),
            _ => Vec::new(),
        };
        let under = match round.hands.len() {
            1 => format!("Win: {}", signed(scaled(if_it_ends(round.stake, Outcome::Win), times), view.money)),
            2 => "on both hands together".to_owned(),
            n => format!("on all {n} hands together"),
        };
        let dx = stage.pick(side(stage) - 20.0, 590.0 - SMALL_MIDDLE);
        let y = stage.pick(500.0, 306.0);
        let treat = (!matches!(round.stake, Stake::Shells(_))).then(|| food(if round.stake == Stake::Salmon { Treat::Salmon } else { Treat::Sardine }));
        side_bet(ui, stage, dx, y, "Your bet", &amount, &chips, treat, (!stage.small).then_some(under.as_str()));
    }

    /// The buddy sits on the player's side and feels every card.
    #[allow(clippy::too_many_arguments)]
    fn player(&self, ui: &egui::Ui, stage: &Stage, view: &View, time: f64, mine: u32, outcomes: &[Outcome], busy: bool) {
        let round = view.round;
        if sides_taken(stage, round) {
            return;
        }
        let ended = round.is_some_and(|r| r.over() && !busy);
        let (dx, foot_y, tall) = match (stage.small, round.is_none(), ended) {
            (false, true, _) => (60.0 - side(stage), 672.0, 210.0),
            (false, false, false) => (-side(stage), 692.0, 190.0),
            (false, false, true) => (-side(stage), 672.0, 190.0),
            (true, true, _) => (110.0 - SMALL_MIDDLE, 406.0, 140.0),
            (true, false, _) => (84.0 - SMALL_MIDDLE, 414.0, 112.0),
        };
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
        let word = match () {
            _ if cheers => "Hooray!",
            _ if bust => "Can't look",
            _ if lost => "Next time",
            _ if outcomes.contains(&Outcome::Push) => "Phew",
            _ if outcomes.contains(&Outcome::Surrender) => "Fair enough",
            _ if nervous => "Hmm...",
            _ => return,
        };
        let color = if cheers { kit::pal::mint() } else { kit::pal::text_body() };
        let over = pos2(stage.mid(dx, 0.0).x, foot.y - size - stage.len(6.0));
        tabletop::words(painter, over, Align2::CENTER_BOTTOM, stage.len(160.0), word, &Type::body(stage, stage.pick(18.0, 13.0)), color);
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

/// A bet at the right of the cards: its label, amount, chips or treat, and a
/// line under them.
#[allow(clippy::too_many_arguments)]
fn side_bet(ui: &egui::Ui, stage: &Stage, dx: f32, y: f32, label: &str, amount: &str, chips: &[(Color32, String)], treat: Option<Food>, under: Option<&str>) {
    let amber = kit::pal::amber();
    let room = stage.pick(300.0, 170.0);
    let top = say(ui, stage, dx, y, room, label, &Type::label(stage, stage.pick(16.0, 12.0)), amber);
    let big = Type::number(stage, stage.pick(54.0, 32.0)).glowing();
    let shown = say(ui, stage, dx, y + stage.pick(24.0, 18.0), room, amount, &big, kit::pal::warm_white());
    tabletop::named(ui, top.union(shown), &format!("{label} {amount}"));
    let at = y + stage.pick(130.0, 81.0);
    if let Some(food) = treat {
        igloo_art::paint_food(ui.painter(), Rect::from_center_size(stage.mid(dx, at), Vec2::splat(stage.len(stage.pick(76.0, 44.0)))), food, true);
    } else {
        let (d, apart) = stage.pick((76.0, 62.0), (46.0, 38.0));
        // Closer together when there are many.
        let apart = f32::min(apart, stage.pick(250.0, 120.0) / chips.len().saturating_sub(1).max(1) as f32);
        let from = dx - apart * chips.len().saturating_sub(1) as f32 / 2.0;
        for (i, (color, value)) in chips.iter().enumerate() {
            tabletop::chip(ui.painter(), stage.mid(from + apart * i as f32, at), stage.len(d), *color, value, false);
        }
    }
    if let Some(under) = under {
        let color = if under.starts_with("Win:") { kit::pal::mint() } else { kit::pal::text() };
        say(ui, stage, dx, y + stage.pick(180.0, 112.0), room, under, &Type::body(stage, stage.pick(19.0, 13.0)), color);
    }
}

// ----------------------------------------------------------- Betting ---

/// The bet as it is being put down.
pub(super) struct Putting {
    /// What would be bet: chips or a treat. None: nothing yet.
    pub stake: Option<Stake>,
    pub money: Money,
    /// Chips that would be left, in words.
    pub left: Option<String>,
}

/// Nothing was dealt yet: the ring with the bet, what is left, and what it
/// would bring. `gift`: the walrus has something for an empty purse, and it
/// takes the place of that. Returns true when the gift was taken.
pub(super) fn bet_screen(ui: &mut egui::Ui, stage: &Stage, putting: &Putting, gift: Option<&str>, moves: bool) -> bool {
    let money = putting.money;
    let (amount, digits, name, chips) = match putting.stake {
        Some(Stake::Shells(n)) => (money.short(n), money.digits(n), money.words(n), ring_chips(n, chip_values(money.play), money)),
        Some(t) => {
            let what = if t == Stake::Salmon { "salmon" } else { "sardine" };
            ("1".to_owned(), what.to_owned(), what.to_owned(), Vec::new())
        }
        None => ("0".to_owned(), "nothing on yet".to_owned(), "nothing on yet".to_owned(), Vec::new()),
    };
    let chips: Vec<(Color32, &str)> = chips.iter().map(|(c, v)| (*c, v.as_str())).collect();
    let rect = stage.pick(stage.centred(0.0, 280.0, 392.0, 392.0), stage.centred(0.0, 154.0, 252.0, 252.0));
    let ring = Ring { label: "Your bet", amount: &amount, digits: &digits, name: &name, chips: &chips, color: kit::pal::amber() };
    tabletop::bet_ring(ui, stage, rect, &ring);
    if let Some(t @ (Stake::Sardine | Stake::Salmon)) = putting.stake {
        let treat = if t == Stake::Salmon { Treat::Salmon } else { Treat::Sardine };
        let d = rect.width();
        let at = Rect::from_center_size(rect.center() + vec2(0.0, d * 0.19), Vec2::splat(d * 0.3));
        igloo_art::paint_food(ui.painter(), at, food(treat), true);
    }

    if let Some(left) = &putting.left {
        let dx = stage.pick(60.0 - side(stage), 110.0 - SMALL_MIDDLE);
        let room = stage.len(stage.pick(300.0, 170.0));
        let number = Number { label: "You have left", amount: left, label_color: kit::pal::muted(), color: kit::pal::warm_white(), size: stage.pick(48.0, 30.0), glow: false };
        tabletop::number(ui, stage, stage.mid(dx, stage.pick(330.0, 170.0)), egui::Align::Center, room, &number);
    }

    let dx = stage.pick(side(stage) - 40.0, 590.0 - SMALL_MIDDLE);
    let room = stage.pick(330.0, 190.0);
    let label = Type::label(stage, stage.pick(16.0, 12.0));
    if let Some(gift) = gift {
        return gift_offer(ui, stage, dx, stage.pick(400.0, 200.0), gift, moves);
    }
    let Some(stake) = putting.stake else {
        let range = format!("Put {} to {} on the table{}.", money.short(MIN_BET), money.named(MAX_BET), if money.play { "" } else { ", or a treat" });
        if !money.play {
            let at = tabletop::paragraph(ui.painter(), stage.mid(dx, stage.pick(420.0, 230.0)), Align2::CENTER_TOP, stage.len(room), 4, &range, &Type::body(stage, stage.pick(19.0, 13.0)), kit::pal::text());
            tabletop::named(ui, at, &range);
        }
        return false;
    };
    let (mint, coral) = (kit::pal::mint(), kit::pal::coral());
    let if_so = [
        ("If you win", Outcome::Win, stage.pick((316.0, 344.0, 56.0), (170.0, 190.0, 32.0)), mint),
        ("With a blackjack", Outcome::Blackjack, stage.pick((424.0, 450.0, 38.0), (244.0, 264.0, 24.0)), mint),
        ("If you lose", Outcome::Lose, stage.pick((550.0, 576.0, 38.0), (312.0, 332.0, 24.0)), coral),
    ];
    for (words, outcome, (y, under, size), color) in if_so {
        let amount = signed(if_it_ends(stake, outcome), money);
        let top = say(ui, stage, dx, y, room, words, &label, color);
        let mut style = Type::number(stage, size);
        style.glow = y < stage.pick(320.0, 180.0);
        let shown = say(ui, stage, dx, under, room, &amount, &style, color);
        tabletop::named(ui, top.union(shown), &format!("{words} {amount}"));
    }
    if !stage.small {
        let how = if stake == Stake::Sardine { "your sardine becomes a salmon" } else { "ace and a ten in your first two cards" };
        say(ui, stage, dx, 494.0, room, how, &Type::body(stage, 17.0), kit::pal::muted());
    }
    false
}

fn gift_offer(ui: &mut egui::Ui, stage: &Stage, dx: f32, y: f32, gift: &str, moves: bool) -> bool {
    let words = "Mr. Walrus noticed your empty purse.";
    let at = tabletop::paragraph(ui.painter(), stage.mid(dx, y - stage.pick(12.0, 6.0)), Align2::CENTER_BOTTOM, stage.len(stage.pick(300.0, 170.0)), 3, words, &Type::body(stage, stage.pick(19.0, 13.0)), kit::pal::text());
    tabletop::named(ui, at, words);
    let rect = stage.centred(dx, y, stage.pick(300.0, 170.0), stage.pick(64.0, 44.0));
    let name = format!("Take {gift} shells");
    action_button(ui, stage, rect, &Action::new(&name, "", kit::pal::mint()), moves)
}

/// The next hand's bet, beside a finished one.
pub(super) fn next_bet(ui: &mut egui::Ui, stage: &Stage, putting: &Putting, round: &Round, gift: Option<&str>, moves: bool) -> bool {
    if sides_taken(stage, Some(round)) && gift.is_none() {
        return false;
    }
    let dx = stage.pick(side(stage) + 20.0, 620.0 - SMALL_MIDDLE);
    if let Some(gift) = gift {
        return gift_offer(ui, stage, dx, stage.pick(560.0, 340.0), gift, moves);
    }
    let money = putting.money;
    let (amount, chips, treat) = match putting.stake {
        Some(Stake::Shells(n)) => (money.short(n), ring_chips(n, chip_values(money.play), money), None),
        Some(Stake::Sardine) => ("1 sardine".into(), Vec::new(), Some(food(Treat::Sardine))),
        Some(Stake::Salmon) => ("1 salmon".into(), Vec::new(), Some(food(Treat::Salmon))),
        None => ("0".into(), Vec::new(), None),
    };
    let under = if putting.stake.is_some() { "stays on for the next hand" } else { "click a chip to bet" };
    if stage.small {
        side_bet(ui, stage, dx, 310.0, "Next bet", &amount, &[], None, None);
        say(ui, stage, dx, 372.0, 150.0, under, &Type::body(stage, 12.0), kit::pal::muted());
    } else {
        side_bet(ui, stage, dx, 478.0, "Next bet", &amount, &chips, treat, Some(under));
    }
    false
}

fn chip_values(play: bool) -> [u32; 3] {
    if play { daily::CHIPS } else { [5, 25, 100] }
}

/// What the tray's buttons do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Press {
    Chip(u32),
    Max,
    Undo,
    Clear,
    Treat(Treat),
    Deal,
}

/// The chips, the treats and Deal, under the amber line.
pub(super) struct Tray<'a> {
    pub money: Money,
    pub bet: &'a Bet,
    /// The most that may be bet, in chips.
    pub most: u32,
    /// The treat that is bet, and how many of each there are. None: no treats
    /// here.
    pub treats: Option<(Option<Treat>, [u32; 2])>,
    /// "Deal" or "Deal again".
    pub deal: &'a str,
    pub line: &'a str,
    /// Why nothing can be dealt.
    pub cant: Option<&'a str>,
    /// Long enough since the last card for Deal to take a press.
    pub rested: bool,
}

/// An amber line, where the tray begins.
fn tray_line(ui: &egui::Ui, stage: &Stage) {
    let (half, y) = (stage.span() / 2.0, stage.pick(700.0, 420.0));
    kit::paint::neon_line(ui.painter(), vec![stage.mid(-half, y), stage.mid(half, y)], stage.len(3.0).max(2.0), kit::pal::amber());
}

/// The big lit button of the tray.
fn lit_button(ui: &mut egui::Ui, stage: &Stage, name: &str, line: &str, cant: Option<&str>, treats: bool, moves: bool) -> bool {
    let left = -stage.span() / 2.0;
    let rect = if stage.small {
        stage.centred(-16.0, 530.0, 380.0, 80.0)
    } else {
        // Without treats it may stand further in.
        let from = left + if treats { (stage.span() - 430.0).max(970.0) } else { stage.span() - 430.0 };
        stage.mid_area(from, 740.0, -left - from, 124.0)
    };
    let mut action = Action::new(name, line, kit::pal::coral()).lit().sizes(stage.pick(if name.len() > 5 { 40.0 } else { 52.0 }, 30.0), stage.pick(21.0, 15.0));
    if let Some(why) = cant {
        action = action.cant(why);
    }
    action_button(ui, stage, rect, &action, moves)
}

/// A hand of the day is over: on to the next, where Deal is.
pub(super) fn next_hand(ui: &mut egui::Ui, stage: &Stage, name: &str, line: &str, moves: bool) -> bool {
    tray_line(ui, stage);
    lit_button(ui, stage, name, line, None, false, moves)
}

pub(super) fn tray(ui: &mut egui::Ui, stage: &Stage, tray: &Tray, moves: bool) -> Option<Press> {
    let mut press = None;
    let money = tray.money;
    let left = -stage.span() / 2.0;
    tray_line(ui, stage);
    let amber = kit::pal::amber();
    let label = Type::label(stage, stage.pick(15.0, 11.5));
    let words = stage.pick("Click a chip to add it to your bet", "Click a chip to add it");
    tabletop::words(ui.painter(), stage.mid(left, stage.pick(718.0, 429.0)), Align2::LEFT_TOP, stage.len(stage.pick(540.0, 400.0)), words, &label, amber);
    let treat_bet = tray.treats.is_some_and(|(t, _)| t.is_some());
    let (d, apart, y) = stage.pick((118.0, 132.0, 748.0), (68.0, 76.0, 449.0));
    for (i, value) in chip_values(money.play).into_iter().enumerate() {
        let c = stage.mid(left + apart * i as f32 + d / 2.0, y + d / 2.0);
        let name = format!("Add {} {} to the bet", money.short(value), if money.play { "chips" } else { "shells" });
        let fits = treat_bet && value <= tray.most || !treat_bet && tray.bet.n + value <= tray.most;
        if tabletop::chip_choice(ui, c, stage.len(d), chip_color(value), &money.short(value), &name, fits, moves) {
            press = Some(Press::Chip(value));
        }
    }

    let cyan = kit::pal::cyan();
    let max = stage.pick(stage.mid_area(left + 410.0, 752.0, 130.0, 108.0), stage.mid_area(left + 236.0, 450.0, 86.0, 66.0));
    let most = money.short(tray.most);
    let mut action = Action::new("Max", &most, cyan).sizes(stage.pick(24.0, 16.0), stage.pick(20.0, 13.0));
    if tray.most < MIN_BET {
        action = action.cant("none left");
    }
    let full = !treat_bet && tray.bet.n == tray.most;
    if ui.add_enabled_ui(!full, |ui| action_button(ui, stage, max, &action, moves)).inner {
        press = Some(Press::Max);
    }
    let small = stage.pick([stage.mid_area(left + 554.0, 752.0, 124.0, 50.0), stage.mid_area(left + 554.0, 810.0, 124.0, 50.0)], [stage.mid_area(left + 330.0, 450.0, 76.0, 30.0), stage.mid_area(left + 330.0, 486.0, 76.0, 30.0)]);
    for (rect, name, on, what) in [(small[0], "Undo", tray.bet.can_undo() || treat_bet, Press::Undo), (small[1], "Clear", tray.bet.n > 0 || treat_bet, Press::Clear)] {
        let action = Action::new(name, "", cyan).sizes(stage.pick(16.0, 12.0), 12.0);
        if ui.add_enabled_ui(on, |ui| action_button(ui, stage, rect, &action, moves)).inner {
            press = Some(what);
        }
    }

    if let Some((chosen, have)) = tray.treats {
        let x = left + stage.pick(720.0, 430.0);
        let dim = kit::pal::muted();
        tabletop::words(ui.painter(), stage.mid(x, stage.pick(718.0, 429.0)), Align2::LEFT_TOP, stage.len(230.0), "Or bet a treat", &label, dim);
        for (i, treat) in [Treat::Sardine, Treat::Salmon].into_iter().enumerate() {
            let rect = stage.pick(stage.mid_area(x + 116.0 * i as f32, 752.0, 104.0, 108.0), stage.mid_area(x + 121.0 * i as f32, 450.0, 113.0, 66.0));
            if treat_box(ui, stage, rect, treat, have[i], chosen == Some(treat), moves) {
                press = Some(Press::Treat(treat));
            }
        }
    }

    let pressed = ui.add_enabled_ui(tray.rested, |ui| lit_button(ui, stage, tray.deal, tray.line, tray.cant, tray.treats.is_some(), moves)).inner;
    if pressed {
        press = Some(Press::Deal);
    }
    press
}

/// A treat that can be bet instead of chips.
fn treat_box(ui: &mut egui::Ui, stage: &Stage, rect: Rect, treat: Treat, have: u32, on: bool, moves: bool) -> bool {
    let name = treat.label();
    let enabled = have > 0 && ui.is_enabled();
    let response = ui.interact(rect, ui.scope_id().with(("treat", name)), if enabled { Sense::click() } else { Sense::hover() });
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, on, name));
    let rect = if moves { rect.translate(vec2(0.0, kit::bounce(ui, &response))) } else { rect };
    let color = if treat == Treat::Salmon { kit::pal::coral() } else { kit::pal::cyan() };
    let color = if have > 0 { color } else { kit::look().line };
    let painter = ui.painter();
    let round = f32::from(kit::radius::CARD);
    painter.rect_filled(rect, round, kit::look().ground);
    if on {
        painter.rect_filled(rect, round, color.gamma_multiply(0.18));
        kit::paint::neon_rect(painter, rect, 3.0, color, 1.0);
    } else {
        let hot = enabled && response.hovered();
        kit::paint::neon_rect(painter, rect, 1.5, color, if hot { 0.8 } else if enabled { 0.25 } else { 0.0 });
    }
    if response.has_focus() {
        painter.rect_stroke(rect.expand(3.0), round, Stroke::new(1.5, kit::look().accent_hover), egui::StrokeKind::Outside);
    }
    let h = rect.height();
    let icon = Rect::from_center_size(pos2(rect.center().x, rect.top() + h * stage.pick(0.3, 0.34)), Vec2::splat(h * stage.pick(0.42, 0.52)));
    igloo_art::paint_food(painter, icon, food(treat), have > 0);
    let text_color = if have > 0 { kit::pal::warm_white() } else { kit::pal::muted() };
    let room = rect.width() - 8.0;
    if stage.small {
        let words = format!("{name} ×{have}");
        tabletop::words(painter, pos2(rect.center().x, rect.bottom() - 6.0), Align2::CENTER_BOTTOM, room, &words, &Type::body(stage, 14.0), text_color);
    } else {
        tabletop::words(painter, pos2(rect.center().x, rect.top() + h * 0.54), Align2::CENTER_TOP, room, name, &Type::body(stage, 17.0), text_color);
        let you = format!("you have {have}");
        tabletop::words(painter, pos2(rect.center().x, rect.top() + h * 0.75), Align2::CENTER_TOP, room, &you, &Type::body(stage, 15.0), kit::pal::muted());
    }
    let hint = if have > 0 { format!("Bet one {}", name.to_lowercase()) } else { format!("No {} in the Pantry", name.to_lowercase()) };
    let response = if enabled { response.on_hover_cursor(CursorIcon::PointingHand) } else { response };
    response.on_hover_text(hint).clicked() && enabled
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
    /// A press is taken.
    pub ready: bool,
    /// Cards are on their way.
    pub busy: bool,
}

/// Why a double or a split can't be paid for.
fn too_dear(stake: Stake, money: Money) -> &'static str {
    match stake {
        Stake::Shells(_) if money.play => "not enough chips",
        Stake::Shells(_) => "not enough shells",
        Stake::Sardine => "no sardine to add",
        Stake::Salmon => "no salmon to add",
    }
}

/// What each button says it does, or why it can't: Double, Hit, Stand, Split,
/// Surrender. While cards move only what each does, so that nothing shows
/// early.
fn move_lines(m: &Moving, total: u32) -> [(String, bool); 5] {
    let round = m.round;
    if m.busy {
        let stands = format!("stay on {total}");
        return ["one last card", "take a card", stands.as_str(), "two hands", "give up"].map(|w| (w.to_owned(), true));
    }
    let hand = &round.hands[round.active().unwrap_or(0)];
    let two = hand.cards.len() == 2;
    let split = round.hands.len() > 1;
    let [can_double, can_split, can_give_up] = m.can;
    let double = if can_double {
        let words = if split { format!("{} more, one last card", stake_short(round.stake, 1, m.money)) } else { format!("bet {}, one last card", stake_short(round.stake, 2, m.money)) };
        (words, true)
    } else {
        ((if two { too_dear(round.stake, m.money) } else { "only on two cards" }).to_owned(), false)
    };
    let pair = two && hand.cards[0].value() == hand.cards[1].value();
    let apart = if can_split {
        (format!("two hands, {} more", stake_short(round.stake, 1, m.money)), true)
    } else if !pair {
        ("needs two equal cards".to_owned(), false)
    } else if round.hands.len() >= rules::MAX_HANDS {
        ("four hands at most".to_owned(), false)
    } else {
        (too_dear(round.stake, m.money).to_owned(), false)
    };
    let give_up = match round.stake {
        Stake::Shells(n) if can_give_up => {
            // What the rules take, taken from the bet.
            let lost = if_it_ends(round.stake, Outcome::Surrender).shells.unsigned_abs() as u32;
            (format!("give up, get {} back", m.money.short(n - lost)), true)
        }
        Stake::Shells(_) => ("only on a first move".to_owned(), false),
        _ => ("only for shells".to_owned(), false),
    };
    [double, ("take a card".to_owned(), true), (format!("stay on {total}"), true), apart, give_up]
}

/// The line that says whose turn it is, and the five moves under it.
pub(super) fn moves_row(ui: &mut egui::Ui, stage: &Stage, m: &Moving, total: u32, moves: bool) -> Option<Turn> {
    let y = stage.pick(718.0, 429.0);
    if m.busy {
        tabletop::turn_bar(ui, stage, y, "Dealing", 1.0, kit::pal::violet());
    } else {
        let active = m.round.active().unwrap_or(0);
        let words = match m.round.hands.len() {
            1 => "Your turn".to_owned(),
            2 => format!("Your turn, {} hand", ["left", "right"][active.min(1)]),
            n => format!("Your turn, hand {} of {n}", active + 1),
        };
        tabletop::turn_bar(ui, stage, y, &words, 1.0, kit::pal::cyan());
    }
    let lines = move_lines(m, total);
    let s = stage.span();
    let left = -s / 2.0;
    let rects: [Rect; 5] = if stage.small {
        let (half, third) = ((s - 10.0) / 2.0, (s - 20.0) / 3.0);
        let low = |i: f32| stage.mid_area(left + i * (third + 10.0), 548.0, third, 62.0);
        [low(0.0), stage.mid_area(left, 452.0, half, 86.0), stage.mid_area(left + half + 10.0, 452.0, half, 86.0), low(1.0), low(2.0)]
    } else {
        let g = 16.0;
        let b = ((s - 4.0 * g) * 0.235).min(330.0);
        let other = (s - 2.0 * b - 4.0 * g) / 3.0;
        let at = |x: f32, w: f32, y: f32, h: f32| stage.mid_area(left + x, y, w, h);
        [
            at(0.0, other, 756.0, 104.0),
            at(other + g, b, 748.0, 120.0),
            at(other + b + 2.0 * g, b, 748.0, 120.0),
            at(other + 2.0 * b + 3.0 * g, other, 756.0, 104.0),
            at(2.0 * other + 2.0 * b + 4.0 * g, other, 756.0, 104.0),
        ]
    };
    let all = [
        (Turn::Double, "Double", kit::pal::amber()),
        (Turn::Hit, "Hit", kit::pal::mint()),
        (Turn::Stand, "Stand", kit::pal::coral()),
        (Turn::Split, "Split", kit::pal::violet()),
        (Turn::Surrender, "Surrender", kit::pal::muted()),
    ];
    let mut pressed = None;
    for (((turn, name, color), (line, can)), rect) in all.into_iter().zip(&lines).zip(rects) {
        let main = matches!(turn, Turn::Hit | Turn::Stand);
        let mut action = Action::new(name, line, color);
        action = if main { action.main() } else { action.sizes(stage.pick(24.0, 18.0), stage.pick(17.0, 14.0)) };
        if !can {
            action = action.cant(line);
        }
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

/// Insurance or even money, where the moves are: two buttons alike.
/// `can_insure`: it can be paid for.
pub(super) fn question_row(ui: &mut egui::Ui, stage: &Stage, round: &Round, money: Money, can_insure: bool, ready: bool, moves: bool) -> Option<Reply> {
    let even = round.even_money();
    let title = if even { "He shows an ace: even money?" } else { "He shows an ace: insurance?" };
    tabletop::turn_bar(ui, stage, stage.pick(718.0, 429.0), title, 1.0, kit::pal::cyan());
    let cost = round.insurance().unwrap_or(0);
    let (no, yes, name, shows) = if even {
        let now = amount_of(if_it_ends(round.stake, Outcome::EvenMoney), money);
        let wait = amount_of(if_it_ends(round.stake, Outcome::Blackjack), money);
        (format!("wait: {wait}, unless he has one too"), format!("take {now} now, whatever he has"), "Even money".to_owned(), "Even money")
    } else {
        let pays = money.named(insurance_pays(round.stake, cost));
        ("play on without it".to_owned(), format!("costs {}, pays {pays} if he has blackjack", money.short(cost)), format!("Insurance · {}", money.short(cost)), "Insurance")
    };
    let (wide, y, tall, gap) = stage.pick((430.0, 748.0, 120.0, 16.0), ((stage.span() - 10.0) / 2.0, 452.0, 86.0, 10.0));
    let size = stage.pick((36.0, 19.0), (26.0, 14.0));
    let first = stage.mid_area(-wide - gap / 2.0, y, wide, tall);
    let second = stage.mid_area(gap / 2.0, y, wide, tall);
    let decline = Action::new("No thanks", &no, kit::pal::cyan()).main().sizes(size.0, size.1);
    let mut offer = Action::new(&name, &yes, kit::pal::amber()).main().sizes(size.0, size.1).shows(shows);
    let short = (!even && !can_insure).then(|| too_dear(round.stake, money));
    if let Some(why) = short {
        offer = offer.cant(why);
    }
    let mut pressed = None;
    ui.add_enabled_ui(ready, |ui| {
        if action_button(ui, stage, first, &decline, moves) {
            pressed = Some(Reply::Decline);
        }
        if action_button(ui, stage, second, &offer, moves) {
            pressed = Some(if even { Reply::EvenMoney } else { Reply::Insure });
        }
    });
    pressed
}

impl Cards {
    pub fn left(&mut self) {
        // The bet stays for the next visit, and the way it was played.
        let mut daily = std::mem::take(&mut self.daily);
        daily.left();
        let mut table = std::mem::take(&mut self.table);
        table.left();
        *self = Cards { bet: std::mem::take(&mut self.bet), treat: self.treat, daily, table, mode: self.mode, ..Cards::default() };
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
            igloo.update(|s| match *word {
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
            let stage = Stage::new(page);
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
            Mode::Solo => shown.table.round.as_ref().filter(|r| r.over() && !busy).and_then(|r| {
                let ending = result(r, shown.table_unit);
                let money = Money { unit: shown.table_unit, play: false };
                let gain = r.gain();
                let words = match gain.shells {
                    0 => ending.change,
                    n => format!("{}{}", if n < 0 { "-" } else { "+" }, money.named(n.unsigned_abs() as u32)),
                };
                // Small: the note takes "Your shells"'s place, so it says whose.
                let words = match stage.small {
                    true if gain.shells < 0 => format!("You lost {}", money.named(gain.shells.unsigned_abs() as u32)),
                    true if !words.is_empty() => format!("You got {words}"),
                    _ => words,
                };
                (!words.is_empty()).then_some((words, ending.color))
            }),
            Mode::Friends => tonight(desk.igloo.get()).map(|words| (words, kit::pal::muted())),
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

    /// Solo's table under the top row.
    fn solo_stage(&mut self, ui: &mut egui::Ui, stage: &Stage, desk: &mut Desk, busy: bool, time: f64) {
        let aside = self.aside(ui, desk, busy, time);
        let save = desk.igloo.get();
        let round = save.table.round.clone();
        let money = Money { unit: save.table_unit, play: false };
        let tonight = tonight(save);
        let view = View {
            round: round.as_ref(),
            moves: desk.moves,
            aurora: save.uses(Item::CardBacks),
            buddy: desk.dressed(),
            helped: self.helped,
            money,
            greeting: None,
            aside: aside.as_deref(),
            tonight: tonight.as_deref(),
        };
        self.felt.table(ui, stage, &view, time, busy);
        match &round {
            Some(round) if !round.over() || busy => self.playing(ui, stage, desk, round, busy, time),
            _ => self.betting(ui, stage, desk, round.as_ref(), time),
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
        let settled = desk.igloo.settled();
        self.felt.lay(ui, desk.igloo.get().table.round.as_ref(), settled, desk.moves, time);
    }

    /// Cards are still on their way.
    fn busy(&self, desk: &mut Desk) -> bool {
        let settled = desk.igloo.settled();
        self.felt.busy(desk.igloo.get().table.round.as_ref(), settled)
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
        (self.helped, self.played) = (false, true);
    }

    // --------------------------------------------------------- Controls ---

    fn playing(&mut self, ui: &mut egui::Ui, stage: &Stage, desk: &mut Desk, round: &Round, busy: bool, time: f64) {
        let moves = desk.moves;
        let save = desk.igloo.get();
        let money = Money { unit: save.table_unit, play: false };
        // While the walrus turns its card and draws there is nothing to press.
        if busy && round.over() && self.felt.turned() {
            tabletop::turn_bar(ui, stage, stage.pick(718.0, 429.0), "The Walrus plays", 1.0, kit::pal::violet());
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
        let moving = Moving { round, money, can: [rules::can_double(save), rules::can_split(save), rules::can_surrender(save)], ready, busy };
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

    /// No hand is on: the ring or the next bet, and the tray.
    fn betting(&mut self, ui: &mut egui::Ui, stage: &Stage, desk: &mut Desk, round: Option<&Round>, time: f64) {
        let moves = desk.moves;
        let save = desk.igloo.get();
        let unit = economy::bet_unit(save);
        let money = Money { unit, play: false };
        let most = most_bet(save.shells, unit);
        // A bet from last time may be more than there is now.
        self.bet.keep_within(most);
        self.treat = self.treat.filter(|t| t.count(save) > 0);
        let stake = match self.treat {
            Some(Treat::Salmon) => Some(Stake::Salmon),
            Some(_) => Some(Stake::Sardine),
            None => (self.bet.n > 0).then_some(Stake::Shells(self.bet.n)),
        };
        let have = [Treat::Sardine, Treat::Salmon].map(|t| t.count(save));
        let gift = walrus_would_help(save).then(|| Shells::from(WALRUS_TO).saturating_sub(save.total()).short());
        let left = save.shells.saturating_sub(match stake {
            Some(Stake::Shells(n)) => rules::in_shells(n.into(), unit),
            _ => Shells::ZERO,
        });
        let untouched = save.table.untouched();
        let tonight = tonight(save);
        let putting = Putting { stake, money, left: Some(left.short()) };
        let took = match round {
            None => {
                // What the game is, until the first hand.
                if untouched {
                    let rect = stage.pick((24.0 - stage.cx(), 130.0, 350.0), (-334.0, 74.0, 220.0));
                    let at = tabletop::paragraph(ui.painter(), stage.mid(rect.0 + stage.pick(30.0, 0.0), rect.1), Align2::LEFT_TOP, stage.len(rect.2), 3, FIRST_HAND, &Type::body(stage, stage.pick(19.0, 13.0)), kit::pal::warm_white());
                    tabletop::named(ui, at, FIRST_HAND);
                } else if let Some(words) = &tonight {
                    say(ui, stage, stage.pick(60.0 - side(stage), 110.0 - SMALL_MIDDLE), stage.pick(424.0, 228.0), 300.0, words, &Type::body(stage, stage.pick(17.0, 12.0)), kit::pal::muted());
                }
                bet_screen(ui, stage, &putting, gift.as_deref(), moves)
            }
            Some(round) => next_bet(ui, stage, &putting, round, gift.as_deref(), moves),
        };
        if took {
            self.helped = desk.igloo.update(walrus);
            ui.ctx().request_repaint();
        }

        let save = desk.igloo.get();
        let again = round.is_some();
        let same = round.is_some_and(|r| Some(r.stake) == stake);
        let bet = stake.map(|s| stake_short(s, 1, money)).unwrap_or_default();
        let line = match self.problem {
            Some(problem) => problem.to_owned(),
            None if same => format!("same bet, {bet}"),
            None => format!("bet {bet} and get your cards"),
        };
        let cant = match stake {
            None if save.total() == 0 => Some("your purse is empty".to_owned()),
            None => Some("click a chip or pick a treat".to_owned()),
            Some(Stake::Shells(n)) if n < MIN_BET => Some(format!("bet {} or more", money.named(MIN_BET))),
            _ => None,
        };
        let rested = !self.played || time - self.felt.at >= REST;
        if !rested {
            ui.ctx().request_repaint_after(Duration::from_secs_f64((REST - (time - self.felt.at)).max(0.0)));
        }
        let spec = Tray {
            money,
            bet: &self.bet,
            most,
            treats: Some((self.treat, have)),
            deal: if again { "Deal again" } else { "Deal" },
            line: &line,
            cant: cant.as_deref(),
            rested,
        };
        let press = tray(ui, stage, &spec, moves);
        let Some(press) = press else { return };
        match press {
            Press::Chip(chip) => {
                // A chip after a treat starts the bet anew.
                let to = if self.treat.take().is_some() { chip } else { self.bet.n + chip };
                self.bet.set(to);
            }
            Press::Max => {
                self.treat = None;
                self.bet.set(most);
            }
            Press::Undo if self.treat.is_some() => self.treat = None,
            Press::Undo => self.bet.undo(chip_values(false)),
            Press::Clear => {
                self.treat = None;
                self.bet.set(0);
            }
            Press::Treat(treat) => self.treat = (self.treat != Some(treat)).then_some(treat),
            Press::Deal => {
                if let Some(stake) = stake {
                    self.deal(desk, stake, rules::fresh_seed, time);
                }
                ui.ctx().request_repaint();
                return;
            }
        }
        self.problem = None;
        // What is drawn above goes by the bet.
        ui.ctx().request_repaint();
    }

    fn deal(&mut self, desk: &mut Desk, stake: Stake, seed: impl FnOnce() -> u64, time: f64) {
        let mut problem = None;
        self.act(desk, Some(stake), |s| problem = rules::deal_at_home(s, stake, seed).err());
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
        let wide = under.width().min(680.0) - 24.0;
        let place = Rect::from_min_size(pos2(under.center().x - wide / 2.0, under.top() + 8.0), vec2(wide, under.height() - 16.0));
        let mut over = ui.new_child(egui::UiBuilder::new().id_salt("rules").max_rect(place));
        egui::Frame::new().fill(kit::look().ground).stroke(Stroke::new(1.5, kit::pal::cyan())).corner_radius(kit::radius::CARD).inner_margin(18).show(&mut over, |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::vertical().max_height(place.height() - 40.0).show(ui, |ui| house_rules(ui, mode));
        });
    }
}

/// The most that may be put down: what the table allows and the purse holds.
fn most_bet(purse: Shells, unit: Shells) -> u32 {
    MAX_BET.min(rules::chips_in(purse, unit))
}

const FIRST_HAND: &str = "Get closer to 21 than the Walrus without going over";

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

/// "Tonight: up 50 shells", for whoever has played for shells today.
fn tonight(save: &IglooSave) -> Option<String> {
    let today = &save.today;
    // `table_net`: an evening from before the update, with no hand since.
    let (won, lost) = match today.table_net {
        Some(n) if n < 0 => (Shells::ZERO, Shells::from(n.unsigned_abs())),
        Some(n) => (Shells::from(n.unsigned_abs()), Shells::ZERO),
        None if today.table_played => (today.table_won, today.table_lost),
        None => return None,
    };
    Some(if won > lost {
        format!("Tonight: up {}", won.saturating_sub(lost).count())
    } else if lost > won {
        format!("Tonight: down {}", lost.saturating_sub(won).count())
    } else {
        "Tonight: even".to_owned()
    })
}

/// How a round ended, in words.
struct Ending {
    title: &'static str,
    /// Instead of the change, if there is none.
    even: &'static str,
    /// "+25 shells"; empty if nothing changed.
    change: String,
    totals: String,
    color: Color32,
}

fn result(round: &Round, unit: Shells) -> Ending {
    ending(round, change(round.gain(), unit), unit)
}

/// The same for a hand of the day, which is played for chips.
fn result_in_chips(round: &Round) -> Ending {
    let n = round.gain().shells;
    let words = if n == 0 { String::new() } else { format!("{n:+} {}", if n.abs() == 1 { "chip" } else { "chips" }) };
    ending(round, words, Shells::from(1u32))
}

fn ending_of(round: &Round, money: Money) -> Ending {
    if money.play { result_in_chips(round) } else { result(round, money.unit) }
}

/// The plate: how it ended, and what it brought or cost.
fn plate_words(round: &Round, ending: &Ending, money: Money) -> String {
    let gain = round.gain();
    let title = ending.title;
    let what = amount_of(gain, money);
    let only = if round.hands.len() == 1 { round.hands[0].outcome } else { None };
    if only == Some(Outcome::Surrender) {
        let back = match round.stake {
            Stake::Shells(n) => money.named(n - gain.shells.unsigned_abs() as u32),
            _ => String::new(),
        };
        return format!("{title}, you get {back} back");
    }
    // A sardine that came out a salmon.
    if gain.sardines < 0 && gain.salmon > 0 {
        return format!("{title} Your sardine becomes a salmon");
    }
    let net = gain.shells + gain.sardines + gain.salmon;
    if net == 0 {
        return match title {
            "Push" => "Push, your bet comes back".to_owned(),
            _ => format!("{title}, {}", ending.even),
        };
    }
    match title {
        "You win" => format!("You win {what}"),
        "Blackjack!" => format!("Blackjack! You win {what}"),
        "Over 21, the Walrus wins" => format!("Over 21, you lose {what}"),
        "Walrus is over, you win" => format!("{title} {what}"),
        _ if net > 0 => format!("{title}, you win {what}"),
        _ => format!("{title}, you lose {what}"),
    }
}

/// Beside the walrus's cards: the two totals against each other, and the
/// insurance.
fn result_lines(round: &Round, money: Money) -> Vec<String> {
    let dealer = rules::total(&round.dealer).0;
    let mut out = Vec::new();
    match round.hands.as_slice() {
        [hand] => {
            let mine = hand.total();
            out.push(match hand.outcome {
                Some(Outcome::Win) if dealer > 21 => format!("He went over with {dealer}."),
                Some(Outcome::Win) => format!("Your {mine} beats his {dealer}."),
                Some(Outcome::Lose) if rules::natural(&round.dealer) => "An ace and a ten: blackjack.".to_owned(),
                Some(Outcome::Lose) => format!("His {dealer} beats your {mine}."),
                Some(Outcome::Push) => format!("{mine} each."),
                Some(Outcome::Bust) => format!("Your {mine} went over 21."),
                Some(Outcome::Blackjack) => "An ace and a ten.".to_owned(),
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
    let (title, color) = match only {
        Some(Outcome::Blackjack) => ("Blackjack!", kit::pal::mint()),
        Some(Outcome::Bust) => ("Over 21, the Walrus wins", kit::pal::amber()),
        Some(Outcome::Lose) if rules::natural(&round.dealer) => ("Walrus has blackjack", if round.insured > 0 { kit::pal::warm_white() } else { kit::pal::amber() }),
        Some(Outcome::EvenMoney) => ("Even money", kit::pal::mint()),
        Some(Outcome::Surrender) => ("Surrendered", kit::pal::warm_white()),
        Some(Outcome::Win) if dealer > 21 => ("Walrus is over, you win", kit::pal::mint()),
        Some(Outcome::Push) => ("Push", kit::pal::warm_white()),
        _ if total > 0 => ("You win", kit::pal::mint()),
        _ if total < 0 => ("Walrus wins", kit::pal::amber()),
        _ => ("Even", kit::pal::warm_white()),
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
    let even = if round.insured > 0 { "insurance covers it" } else { "bet returned" };
    Ending { title, even, change, totals: format!("You {mine} · Walrus {dealer}{insurance}"), color }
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

/// `worth`: what the chip says. `unit`: "shells" or "chips".
pub(super) fn chip_button(ui: &mut egui::Ui, chip: u32, worth: Shells, unit: &str, enabled: bool) -> bool {
    let label = worth.short();
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(48.0), if enabled { Sense::click() } else { Sense::hover() });
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, format!("Add {label} {unit} to the bet")));
    let color = if enabled { chip_color(chip) } else { kit::pal::muted().gamma_multiply(0.5) };
    let painter = ui.painter();
    let c = rect.center();
    if enabled && response.hovered() {
        painter.circle_filled(c, 21.0, color.gamma_multiply(0.12));
    }
    kit::paint::neon_circle(painter, c, 21.0, 1.6, color);
    // A long amount takes the place of the two marks beside it.
    let long = label.len() > 4;
    for i in (0..8).filter(|i| !long || i % 4 != 0) {
        let dir = Vec2::angled(i as f32 * std::f32::consts::TAU / 8.0);
        painter.line_segment([c + dir * 16.5, c + dir * 20.0], Stroke::new(1.6, color));
    }
    painter.text(c, Align2::CENTER_CENTER, &label, mono(if label.len() > 4 { 10.0 } else { 13.0 }), if enabled { kit::pal::warm_white() } else { kit::pal::muted() });
    response.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(format!("Add {label} {unit} to the bet")).clicked() && enabled
}

/// Igloo 21's rules, one short line each, and how this way to play goes.
fn house_rules(ui: &mut egui::Ui, mode: Mode) {
    let words = |ui: &mut egui::Ui, words: &str, color: Color32| {
        ui.add(egui::Label::new(RichText::new(words).font(text(14.0)).color(color)).wrap());
    };
    kit::mono_label(ui, "House rules", 12.0, kit::pal::coral(), 0.15);
    words(ui, "Get closer to 21 than the Walrus without going over.", kit::pal::warm_white());
    for line in TABLE_RULES {
        words(ui, line, kit::pal::mint());
    }
    ui.add_space(space::XS);
    for (name, what) in [
        ("Blackjack", "An ace and a ten as your first two cards. Paid in whole shells."),
        ("Double", "On your first two cards: double your bet and get one more card."),
        ("Split", "Two cards of the same value make two hands, up to 4. Split aces get one card each."),
        ("Insurance", "Walrus shows an ace: costs half your bet, pays 2 to 1 if it has blackjack. Shells only."),
        ("Surrender", "Instead of your first move: give up and get half your bet back. Shells only."),
        ("Treats", "Win a treat bet and you get another. A blackjack turns a sardine into a salmon."),
    ] {
        ui.horizontal_top(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(86.0, 18.0), Sense::hover());
            ui.painter().text(rect.left_center(), egui::Align2::LEFT_CENTER, name, text_strong(14.0), kit::pal::warm_white());
            words(ui, what, kit::pal::text());
        });
    }
    words(ui, "Shells here are play money: they can't be bought or cashed in.", kit::pal::muted());
    let table: &[&str] = match mode {
        Mode::Solo => &[],
        Mode::Friends => &[
            "The cards go round right to left, then the Walrus.",
            "His part of the shuffle is locked in before anyone bets, and every player's PC adds its own. Afterwards your PC checks the cards.",
        ],
        Mode::Today => &["Hands of the day: the same ten hands for every friend, with play chips. One try a day; most chips wins. No treats."],
    };
    if !table.is_empty() {
        ui.add_space(space::S);
        kit::mono_label(ui, "At this table", 12.0, kit::pal::coral(), 0.15);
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
            rig.with(|cards, desk, time| cards.deal(desk, Stake::Shells(25), || seed, time));
            let words = rig.frames(3.0, moves);
            assert!(words.contains("STAND\n") && !words.contains("WALRUS WINS") && !words.contains("DEAL AGAIN"), "{words}");
            rig.with(|cards, desk, _| cards.act(desk, None, rules::stand));
            if moves {
                // Not a word before the walrus has turned its card over.
                assert!(!rig.frames(0.1, moves).contains("WALRUS WINS"));
            }
            let words = rig.frames(8.0, moves);
            for want in ["WALRUS WINS, YOU LOSE 25 SHELLS", "His ", "-25 shells", "975", "DEAL AGAIN"] {
                assert!(words.contains(want), "{want}: {words}");
            }
            assert!(!words.contains("STAND\n"), "only one coral button");
            // It stays until the next deal, which starts a new hand.
            assert!(rig.frames(5.0, moves).contains("WALRUS WINS"));
            rig.with(|cards, desk, time| cards.deal(desk, Stake::Shells(25), || 1, time));
            assert_eq!(rig.cards.problem, None);
            assert!(!rig.frames(0.1, true).contains("WALRUS WINS"));
        }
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
        assert!(words.contains("INSURANCE\n") && words.contains("costs 12, pays 24 shells if he has blackjack") && words.contains("NO THANKS") && !words.contains("STAND\n"), "{words}");
        assert!(!words.contains("HAS BLACKJACK") && !words.contains("an ace and a ten:"), "no hint of what is under the ace");
        rig.with(|cards, desk, _| cards.act(desk, Some(Stake::Shells(12)), rules::insure));
        let words = rig.frames(4.0, true);
        for want in ["WALRUS HAS BLACKJACK, YOU LOSE 1 SHELL", "Insurance paid 24 shells.", "999", "DEAL AGAIN"] {
            assert!(words.contains(want), "{want}: {words}");
        }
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
            let e = result(s.table.round.as_ref().unwrap(), Shells::ZERO);
            (e.title, e.change, e.even, e.totals)
        };
        let said = ending(&[0, 25], 50, 100, rules::stand);
        assert_eq!((said.0, said.1.as_str(), said.2), ("Walrus has blackjack", "", "insurance covers it"));
        assert_eq!(said.3, "You 17 · Walrus 21 · insurance paid 100");
        let said = ending(&[0, 7], 12, 25, rules::stand);
        assert_eq!((said.0, said.1.as_str(), said.3.as_str()), ("Walrus wins", "-37 shells", "You 17 · Walrus 19 · insurance lost 12"));
        let said = ending(&[9, 25], 0, 25, rules::surrender);
        assert_eq!((said.0, said.1.as_str()), ("Surrendered", "-12 shells"));
    }

    #[test]
    fn every_result_has_its_words() {
        let shells = Stake::Shells(25);
        for (stake, dealer, hands, title, change) in [
            (shells, vec![8, 25], vec![vec![9, 33]], "Walrus wins", "-25 shells"),
            (shells, vec![8, 24], vec![vec![9, 33, 50]], "Over 21, the Walrus wins", "-25 shells"),
            (shells, vec![0, 25], vec![vec![9, 33]], "Walrus has blackjack", "-25 shells"),
            (shells, vec![8, 3, 25], vec![vec![9, 33]], "Walrus is over, you win", "+25 shells"),
            (shells, vec![7, 25], vec![vec![9, 34]], "You win", "+25 shells"),
            (shells, vec![7, 25], vec![vec![9, 33]], "Push", ""),
            (shells, vec![7, 25], vec![vec![13, 11]], "Blackjack!", "+37 shells"),
            (Stake::Sardine, vec![7, 25], vec![vec![13, 11]], "Blackjack!", "-1 sardine, +1 salmon"),
            (Stake::Salmon, vec![7, 25], vec![vec![9, 34], vec![9, 34]], "You win", "+2 salmon"),
            (shells, vec![7, 25], vec![vec![9, 34], vec![9, 32]], "Even", ""),
        ] {
            let mut s = IglooSave { shells: 100u32.into(), sardines: 5, salmon: 5, ..Default::default() };
            let hands: Vec<&[u8]> = hands.iter().map(Vec::as_slice).collect();
            rules::set_up(&mut s, stake, &dealer, &hands);
            hands.iter().for_each(|_| rules::stand(&mut s));
            let ending = result(s.table.round.as_ref().unwrap(), Shells::ZERO);
            assert_eq!((ending.title, ending.change.as_str()), (title, change));
        }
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
        assert_eq!(money.digits(25), "300,000,000 shells");
        assert_eq!(money.words(25), "300 million shells");
        assert_eq!(insurance_pays(stake, 12), 24);
        let mut s = IglooSave { shells: 1_000_000_000u32.into(), table_unit: 12_000_000u32.into(), ..Default::default() };
        rules::set_up(&mut s, stake, &[8, 25], &[&[9, 31]]);
        let moving = Moving { round: s.table.round.as_ref().unwrap(), money, can: [true, false, true], ready: true, busy: false };
        let lines = move_lines(&moving, 16).map(|l| l.0);
        assert_eq!(lines[0], "bet 600M, one last card");
        assert_eq!(lines[4], "give up, get 156M back");
        // What the button says is what comes back.
        let before = s.shells;
        rules::surrender(&mut s);
        assert_eq!(s.shells, before + rules::in_shells(13, money.unit));
        let round = s.table.round.as_ref().unwrap();
        assert_eq!(plate_words(round, &ending_of(round, money), money), "Surrendered, you get 156M shells back");
        let treat = if_it_ends(Stake::Sardine, Outcome::Blackjack);
        assert_eq!(signed(treat, money), "-1 sardine, +1 salmon");
        assert_eq!(signed(if_it_ends(stake, Outcome::Blackjack), Money::PLAY), "+37");
    }

    #[test]
    fn every_result_has_its_plate() {
        for (stake, dealer, hand, want) in [
            (Stake::Shells(25), vec![8, 25], vec![9, 33], "Walrus wins, you lose 25 shells"),
            (Stake::Shells(25), vec![8, 24], vec![9, 33, 50], "Over 21, you lose 25 shells"),
            (Stake::Shells(25), vec![0, 25], vec![9, 33], "Walrus has blackjack, you lose 25 shells"),
            (Stake::Shells(25), vec![8, 3, 25], vec![9, 33], "Walrus is over, you win 25 shells"),
            (Stake::Shells(25), vec![7, 25], vec![9, 34], "You win 25 shells"),
            (Stake::Shells(25), vec![7, 25], vec![9, 33], "Push, your bet comes back"),
            (Stake::Shells(25), vec![7, 25], vec![13, 11], "Blackjack! You win 37 shells"),
            (Stake::Sardine, vec![7, 25], vec![13, 11], "Blackjack! Your sardine becomes a salmon"),
            (Stake::Salmon, vec![7, 25], vec![9, 34], "You win 1 salmon"),
        ] {
            let mut s = IglooSave { shells: 100u32.into(), sardines: 5, salmon: 5, ..Default::default() };
            rules::set_up(&mut s, stake, &dealer, &[&hand]);
            rules::stand(&mut s);
            let money = Money { unit: Shells::ZERO, play: false };
            let round = s.table.round.as_ref().unwrap();
            assert_eq!(plate_words(round, &ending_of(round, money), money), want);
        }
    }

    #[test]
    fn nothing_hints_at_the_result_before_the_cards_lie_there() {
        // One hand the player wins and one the walrus does, by standing.
        for (won, plate) in [(true, "YOU WIN"), (false, "YOU LOSE")] {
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
            rig.with(|cards, desk, time| cards.deal(desk, Stake::Shells(25), || seed, time));
            let early = [plate, "WALRUS HAS\n", "beats your", "He went over", "Tonight", "DEAL AGAIN", "NEXT BET", "1,025", "+25 shells", "-25 shells", "Hooray!", "Next time"];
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
                    for no in ["DEAL AGAIN", "1,025", "Hooray!", "Next time", "beats your"] {
                        assert!(!words.contains(no), "{no}: {words}");
                    }
                } else {
                    panic!("the result shows while the walrus plays: {words}");
                }
                frames += 1;
                assert!(frames < 200);
            }
            assert!(rig.frames(2.0, true).contains(plate));
        }
    }
}
