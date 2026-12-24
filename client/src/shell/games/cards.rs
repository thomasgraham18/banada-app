//! Igloo 21: the table with Mr. Walrus. The rules and the money are in
//! `games::blackjack`, which decides a whole action at once; this page lays
//! the cards down one by one, and only once they are safely on disk, so
//! quitting never takes a card back.

use banada_core::shells::Shells;
use std::time::Duration;

pub(super) mod board;
mod bets;
mod felt;
mod solo;

pub(super) use felt::{Felt, View};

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
/// Which Igloo 21 is on screen.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Mode {
    #[default]
    Solo,
    Friends,
    Today,
}

pub struct Cards {
    /// Solo's table (`solo`).
    solo: solo::Solo,
    daily: daily::Daily,
    /// The friends' table; its shells are settled on every page (`poll_table`).
    pub(super) table: friends_table::FriendsTable,
    mode: Mode,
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
        Cards { solo: Default::default(), daily: Default::default(), table: Default::default(), mode: Mode::Solo, story: None, rules: false }
    }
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

/// `times` stakes' worth of `gain`.
fn scaled(gain: Gain, times: u32) -> Gain {
    let t = i64::from(times);
    Gain { shells: gain.shells * t, sardines: gain.sardines * t, salmon: gain.salmon * t }
}

// ----------------------------------------------------------- Betting ---

#[allow(dead_code)]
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

/// The question when the Walrus shows an ace, and what answers it.
pub(super) struct Question {
    pub title: &'static str,
    pub sentence: String,
    /// Under "No thanks".
    pub no: &'static str,
    /// Under the other answer.
    pub yes: String,
    /// The other answer's accessible name, and what is written on it.
    pub name: String,
    pub shows: &'static str,
}

pub(super) fn question_words(round: &Round, money: Money, can_insure: bool) -> Question {
    let cost = round.insurance().unwrap_or(0);
    if round.even_money() {
        let now = amount_of(if_it_ends(round.stake, Outcome::EvenMoney), money);
        let wait = amount_of(if_it_ends(round.stake, Outcome::Blackjack), money);
        Question { title: "Even money?", sentence: format!("He shows an ace. Take {now} now, or wait: {wait}, unless he has one too."), no: "wait for his card", yes: format!("take {now}"), name: "Even money".to_owned(), shows: "Even money" }
    } else {
        let pays = money.named(insurance_pays(round.stake, cost));
        let short = if can_insure { String::new() } else { format!(" You have {}.", too_dear(round.stake, money)) };
        Question { title: "Insurance?", sentence: format!("It costs {} and pays {pays} if he has blackjack.{short}", money.short(cost)), no: "play on without it", yes: format!("costs {}", money.short(cost)), name: format!("Insurance · {}", money.short(cost)), shows: "Insurance" }
    }
}

/// Insurance or even money: the question in the gap, and two buttons where
/// Hit and Stand are. `can_insure`: it can be paid for.
pub(super) fn question_row(ui: &mut egui::Ui, stage: &Stage, round: &Round, money: Money, can_insure: bool, ready: bool, moves: bool) -> Option<Reply> {
    let even = round.even_money();
    let q = question_words(round, money, can_insure);
    board::question(ui, stage, q.title, &q.sentence);
    let [_, first, second, _, _] = board::move_places(stage);
    let decline = Action::new("No thanks", q.no, kit::pal::cyan()).main();
    let offer = Action::new(&q.name, &q.yes, kit::pal::amber()).main().shows(q.shows);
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
        *self = Cards { solo: self.solo.kept(), daily, table, mode: self.mode, ..Cards::default() };
    }

    /// Debug builds: `hand`, `lost`, `pushed`, `bust`, `blackjack`, `split` or
    /// `both` (split, and over), `four` (hands), `insurance`, `even` or
    /// `surrendered` on the table; with several places `places` (mid hand),
    /// `places-over`, `bets` (not dealt yet).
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
                let on = &mut self.solo.bets.on[1];
                (on.main, on.sides) = (on.main.max(25), [10, 5, 0]);
                let unit = economy::bet_unit(igloo.get());
                self.solo.bets.keep(unit);
            }
            if matches!(*word, "places" | "places-over" | "bets") {
                self.preview_places(word, igloo);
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
        if igloo.get().table.over() {
            self.solo.played = true;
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
        self.solo.leave();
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
            let under = under_row(page, &stage);
            match mode {
                Mode::Solo => nav = self.solo_page(ui, &stage, desk, offered, time),
                Mode::Friends | Mode::Today => {
                    let mut shown = desk.igloo.get().clone();
                    if let Some(shells) = self.table.purse().filter(|_| mode == Mode::Friends) {
                        shown.shells = shells;
                    }
                    nav = self.top(ui, &stage, desk, mode, offered, shown);
                    if mode == Mode::Friends {
                        let mut below = ui.new_child(egui::UiBuilder::new().id_salt("friends").max_rect(under));
                        if let Some(go) = self.table.show(&mut below, desk, friends, crown, time) {
                            nav = Some(go);
                        }
                    } else if let Some(go) = self.daily.show(ui, desk, friends, time) {
                        nav = Some(go);
                    }
                }
            }
            if self.rules {
                self.rules_panel(ui, under, mode, desk.settings);
            }
        });
        nav
    }

    /// The top row, for all three ways to play. `shown`: the purse as it is to
    /// be seen.
    fn top(&mut self, ui: &mut egui::Ui, stage: &Stage, desk: &mut Desk, mode: Mode, offered: bool, shown: IglooSave) -> Option<Nav> {
        let note: Option<(String, Color32)> = match mode {
            Mode::Solo => self.solo.note(&shown, stage.small),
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
        // Solo's table draws its own room.
        let pressed = match mode {
            Mode::Solo => tabletop::top_row_bare(ui, stage, &row, desk.moves),
            _ => tabletop::top_row(ui, stage, &row, desk.moves),
        };
        match pressed {
            Some(Top::AllGames) => return Some(Nav::Go(Page::GameNight)),
            Some(Top::Mode(i)) => {
                (self.mode, self.rules) = (modes[i.min(2)], false);
                // Ask again when it is opened.
                self.daily.left();
                self.table.left();
                self.solo.leave();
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
        let asked = desk.igloo.get().table.asking();
        let line = story.lines.get(story.at)?;
        if story.lines.len() == 1 {
            let greeting = !self.solo.played && !self.solo.helped && !busy && !desk.igloo.get().table.playing();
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
        (!asked && !self.solo.helped).then_some(line)
    }

    /// Igloo 21's rules, over the table until "Rules" or Escape again.
    fn rules_panel(&self, ui: &mut egui::Ui, under: Rect, mode: Mode, settings: &mut SettingsStore) {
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
            let mut high = place.height() - 40.0;
            // The hands of the day have no such line: everybody would play alike.
            if mode != Mode::Today {
                let mut on = !settings.get().skip_book;
                let top = ui.cursor().top();
                let switch = ui.checkbox(&mut on, "By the book line").on_hover_text("The best move by the odds, over your hand.");
                if switch.changed() {
                    settings.update(|s| s.skip_book = !on);
                }
                ui.add_space(space::S);
                high -= ui.cursor().top() - top;
            }
            egui::ScrollArea::vertical().max_height(high).show(ui, |ui| house_rules(ui, &page, mode, &friends));
        });
    }
}

#[allow(dead_code)]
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

#[allow(dead_code)]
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
        Mode::Solo => vec!["You can play up to three hands at once. They share the most that may be bet, and each takes its own side bets."],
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
#[path = "cards/tests.rs"]
mod tests;
