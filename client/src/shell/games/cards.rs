//! Igloo 21: the table with Mr. Walrus. The rules and the money are in
//! `games::blackjack`, which decides a whole action at once; this page lays
//! the cards down one by one, and only once they are safely on disk, so
//! quitting never takes a card back.

use crate::services::voices;
use banada_core::shells::Shells;
use std::time::Duration;

mod bets;
mod book;
pub(super) mod practice;
pub(in crate::shell::games) mod rare;
pub(in crate::shell::games) mod review;
pub(super) mod solo;
pub(super) mod tonight;

use banada_core::blackjack::SideKind;
use super::full_table::{endcard::Part, labels::Tone};
use super::{
    tabletop::{self, Stage, Top, TopRow},
    *,
};
use crate::{
    games::{
        blackjack::{self as rules, Gain, Outcome, Round, Stake, MAX_BET, MIN_BET},
        economy::{walrus, walrus_would_help, WALRUS_TO},
        stats,
    },
    shell::{buddy::tale, presence::Scene},
};

/// The week's third side bet, by this PC's clock (the friends' table goes by
/// the site's). Tests always get King's Bounty.
pub(super) fn third_now() -> SideKind {
    if cfg!(test) {
        return SideKind::Bounty;
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    SideKind::third_at(now)
}

/// A side bet's whole name, what it is for, and the most it pays in a few
/// words.
pub(super) fn side_words_of(kind: SideKind) -> (&'static str, &'static str, &'static str) {
    match kind {
        SideKind::Pairs => ("Pairs", "Your first two cards are a pair.", "8 or 25 to 1"),
        SideKind::Poker => ("21+3", "Your two cards and the Walrus's open one, as a poker hand.", "up to 100 to 1"),
        SideKind::Bounty => ("King's Bounty", "Your first two cards are both worth 10.", "up to 500 to 1"),
        SideKind::Bust => ("Bust", "The Walrus goes over 21: the more cards it takes him, the more it pays. Decided when the round ends.", "up to 250 to 1"),
        SideKind::Lucky => ("Lucky Three", "Your two cards and the Walrus's open one make 19, 20 or 21.", "up to 500 to 1"),
        SideKind::Match => ("Match the Walrus", "Your cards of the same rank as his open one. Two matches add up.", "up to 28 to 1"),
        SideKind::Suited => ("Suited", "Your first two cards share a suit.", "up to 25 to 1"),
    }
}

/// The whole rule of a side bet and every payout.
pub(super) fn side_rule(kind: SideKind) -> String {
    let pays: Vec<String> = kind.table().iter().map(|(what, times)| format!("{what}: {times} to 1")).collect();
    format!("{} {}.", side_words_of(kind).1, pays.join(", "))
}

/// A new button comes up where another was: a click too many must not press it.
pub(super) const REST: f64 = 0.7;
/// How long a result stands before the table clears by itself, longer after a
/// split, and how soon a press may hurry it.
pub(super) const STANDS: f64 = 2.5;
pub(super) const SPLIT_STANDS: f64 = 2.5;
pub(super) const SKIP_AFTER: f64 = 0.35;
/// A side bet's win stays up this much longer, while the game goes on under it
/// (Thomas: it was so easy to miss).
pub(super) const SIDE_LINGERS: f64 = 1.75;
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
    /// The little book of rare hands lies over it.
    book: bool,
    /// What Mr. Walrus has for this visit of the story, once solo showed.
    story: Option<Story>,
    /// The hands and moves since you sat down.
    tonight: tonight::Tonight,
    /// What they came to, once you are up.
    pub(super) slip: Option<tonight::Slip>,
    /// The tour's rigged practice hand, while it is out.
    practice: Option<Box<practice::Hand>>,
}

impl Cards {
    /// Which Igloo 21 is on screen, for Discord.
    pub(super) fn scene(&self) -> Scene {
        match self.mode {
            Mode::Solo => Scene::Igloo,
            Mode::Today => Scene::Daily,
            Mode::Friends => {
                let (friends, taken) = self.table.company();
                Scene::IglooFriends { friends, taken, seats: banada_core::table::SEATS }
            }
        }
    }
}

/// His lines for one visit (none most of the time), and which is showing.
struct Story {
    lines: Vec<String>,
    at: usize,
    since: f64,
}

impl Default for Cards {
    fn default() -> Self {
        Cards { solo: Default::default(), daily: Default::default(), table: Default::default(), mode: Mode::Solo, story: None, rules: false, book: false, tonight: Default::default(), slip: None, practice: None }
    }
}

/// What a chip is worth at this table.
#[derive(Clone, Copy, Debug)]
pub(in crate::shell::games) struct Money {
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

    /// `short` with every digit kept, "277.5M": what is about to be bet is
    /// said to the shell it adds up to.
    pub(super) fn whole(self, n: u32) -> String {
        let short = self.short(n);
        let name = short.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ',');
        if self.play || name.is_empty() {
            return short;
        }
        let digits = self.of(n).to_string();
        let lead = digits.len() - (digits.len() - 1) / 3 * 3;
        let rest = digits[lead..].trim_end_matches('0');
        let point = if rest.is_empty() { "" } else { "." };
        format!("{}{point}{rest}{name}", &digits[..lead])
    }

    /// How much a round came to, up or down, half chips and all.
    pub(super) fn change(self, gain: Gain) -> String {
        if self.play { thousands(gain.shells.unsigned_abs() as u32) } else { gain.at(self.unit).1.short() }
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

/// What made up a round's total, for the card in the middle: each hand (or the
/// main bet), insurance, each side bet that won and, together, those that
/// lost. They add up to the total. Nothing where there is only the one thing to
/// say, and nothing for a treat.
pub(in crate::shell::games) fn parts_of(rounds: &[Round], money: Money) -> Vec<Part> {
    if rounds.iter().any(|r| !matches!(r.stake, Stake::Shells(_))) {
        return Vec::new();
    }
    let part = |label: String, gain: Gain, side: bool| {
        let (won, by) = gain.at(money.unit);
        let (sign, tone) = match () {
            _ if by == Shells::ZERO => ("", Tone::Even),
            _ if won => ("+", Tone::Win),
            _ => ("\u{2212}", Tone::Lose),
        };
        let amount = if tone == Tone::Even { "0".to_owned() } else { format!("{sign}{}", money.change(gain)) };
        Part { label, amount, tone, side }
    };
    let alone = |r: &Round, hands: Vec<rules::Hand>, insured: u32| Round { hands, insured, sides: Vec::new(), ..r.clone() }.hand_gain();
    let hands: Vec<(&Round, &rules::Hand)> = rounds.iter().flat_map(|r| r.hands.iter().map(move |h| (r, h))).collect();
    let mut parts = Vec::new();
    let gain_of = |(r, h): &(&Round, &rules::Hand)| alone(r, vec![(*h).clone()], 0);
    match &hands[..] {
        [one] => {
            let natural = one.1.outcome == Some(Outcome::Blackjack);
            parts.push(part(if natural { "Blackjack" } else { "Main bet" }.to_owned(), gain_of(one), false));
        }
        // More than a line can name, told together.
        many if many.len() > 4 => parts.push(part("Hands".to_owned(), many.iter().map(gain_of).sum(), false)),
        many => parts.extend(many.iter().enumerate().map(|(i, h)| part(format!("Hand {}", i + 1), gain_of(h), false))),
    }
    if rounds.iter().any(|r| r.insured > 0) {
        let gain = rounds.iter().filter(|r| r.insured > 0).map(|r| alone(r, Vec::new(), r.insured)).sum();
        parts.push(part("Insurance".to_owned(), gain, false));
    }
    let mut won: Vec<(SideKind, i64)> = Vec::new();
    let mut lost = 0;
    for side in rounds.iter().flat_map(|r| &r.sides) {
        if side.pays == 0 {
            lost += side.gain();
            continue;
        }
        match won.iter_mut().find(|w| w.0 == side.kind) {
            Some(w) => w.1 += side.gain(),
            None => won.push((side.kind, side.gain())),
        }
    }
    parts.extend(won.into_iter().map(|(kind, chips)| part(kind.name().to_owned(), Gain { shells: chips, ..Gain::default() }, true)));
    if lost != 0 {
        parts.push(part("Side bets".to_owned(), Gain { shells: lost, ..Gain::default() }, false));
    }
    if parts.len() < 2 && parts.first().is_none_or(|p| p.label != "Blackjack") {
        parts.clear();
    }
    parts
}

/// What one hand of `stake` brings or costs if it ends so: the rules' own sum.
fn if_it_ends(stake: Stake, outcome: Outcome) -> Gain {
    let hand = rules::Hand { cards: vec![], doubled: false, done: true, outcome: Some(outcome) };
    Round { stake, dealer: vec![], hands: vec![hand], asks: false, insured: 0, sides: Vec::new(), half: false }.gain()
}

/// The same without the sign, with its noun: "1.8B shells", "1 sardine".
fn amount_of(gain: Gain, money: Money) -> String {
    if gain.shells != 0 {
        return money.named(gain.shells.unsigned_abs() as u32);
    }
    let part = |n: i64, one: &str, many: &str| (n != 0).then(|| format!("{} {}", n.unsigned_abs(), if n.abs() == 1 { one } else { many }));
    [part(gain.sardines, "sardine", "sardines"), part(gain.salmon, "salmon", "salmon")].into_iter().flatten().collect::<Vec<_>>().join(" and ")
}

/// Where the page goes on under the top row.
pub(super) fn under_row(rect: Rect, stage: &Stage) -> Rect {
    rect.with_min_y(stage.raised(rect.top()).at(0.0, stage.pick(96.0, 50.0)).y)
}

// ----------------------------------------------------------- Betting ---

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

/// The walrus shows an ace.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Reply {
    Decline,
    EvenMoney,
    Insure,
}

/// What answers him when the Walrus shows an ace.
pub(super) struct Question {
    /// Under "Even money".
    pub yes: String,
    /// The other answer's name: its accessible one, and what is written on it.
    pub shows: &'static str,
}

pub(super) fn question_words(round: &Round, money: Money) -> Question {
    let cost = Gain { shells: round.insurance().unwrap_or(0).into(), halves: round.insurance_halves().into(), ..Gain::default() };
    if round.even_money() {
        let now = amount_of(if_it_ends(round.stake, Outcome::EvenMoney), money);
        Question { yes: format!("take {now} now"), shows: "Even money" }
    } else {
        Question { yes: format!("{} more", money.change(cost)), shows: "Insurance" }
    }
}

impl Cards {
    pub fn left(&mut self) {
        // The bet stays for the next visit, and the way it was played.
        let mut daily = std::mem::take(&mut self.daily);
        daily.left();
        let mut table = std::mem::take(&mut self.table);
        self.hear_the_friends(&mut table);
        table.left();
        let slip = self.tonight.get_up();
        let practice = self.practice.take();
        *self = Cards { solo: self.solo.kept(), daily, table, mode: self.mode, slip, practice, ..Cards::default() };
    }

    /// What the friends' table saw of your evening since it was last asked.
    fn hear_the_friends(&mut self, table: &mut friends_table::FriendsTable) {
        for seen in table.seen.drain(..) {
            match seen {
                friends_table::Seen::Pick(key, judged) => self.tonight.pick(key, judged),
                friends_table::Seen::Hands(hands) => self.tonight.hands(&hands),
                friends_table::Seen::Money(before, after) => self.tonight.money(before, after),
            }
        }
    }

    /// Debug builds: `hand`, `lost`, `pushed`, `bust`, `blackjack`, `split` or
    /// `both` (split, and over), `four` (hands), `six` and `crowd`
    /// (every place, split), `insurance`, `even` or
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
            if matches!(*word, "places" | "places-over" | "bets" | "reshuffle") {
                self.preview_places(word, igloo);
            }
            if word.starts_with("win-") {
                self.preview_win(word, igloo);
            }
            igloo.update(|s| match *word {
                // The same hand with side bets: its flush wins 21+3.
                "sides" => {
                    rules::set_up(s, Stake::Shells(50), &[8, 24], &[&[9, 3]]);
                    rules::set_sides(s, [5, 10, 5], third_now());
                }
                // A ten and a king, to split.
                "pair" => {
                    rules::set_up(s, Stake::Shells(50), &[8, 24], &[&[9, 25]]);
                    rules::set_sides(s, [5, 10, 5], third_now());
                }
                // A ten and a four against a nine.
                "hand" => rules::set_up(s, Stake::Shells(50), &[8, 24], &[&[9, 29]]),
                // Eighteen against nineteen.
                "lost" => {
                    rules::set_up(s, Stake::Shells(25), &[8, 25], &[&[9, 33]]);
                    rules::stand(s);
                }
                "pushed" => {
                    rules::set_up(s, Stake::Shells(25), &[7, 25], &[&[9, 33]]);
                    rules::stand(s);
                }
                "both" => {
                    rules::set_up(s, Stake::Shells(100), &[8, 25], &[&[7, 28, 50], &[20, 2, 48]]);
                    rules::stand(s);
                    rules::stand(s);
                }
                "four" => rules::set_up(s, Stake::Shells(25), &[5, 24], &[&[7, 28, 14, 16], &[20, 2, 40], &[33, 0], &[7, 17]]),
                // Three places with every side bet on: two hands each, or four
                // in the middle and one on either side.
                "six" | "crowd" => {
                    let hands: &[&[u8]] = if *word == "six" { &[&[7, 28, 14, 16], &[20, 2, 40]] } else { &[&[7, 28, 14, 16], &[20, 2, 40, 14], &[33, 0, 16], &[7, 17, 1]] };
                    let mut place = |hands: &[&[u8]]| {
                        rules::set_up(s, Stake::Shells(25), &[5, 24], hands);
                        rules::set_sides(s, [5, 10, 25], third_now());
                        s.table.round.clone()
                    };
                    let side = place(if *word == "six" { hands } else { &[&[9, 29, 15]] });
                    let _ = place(hands);
                    s.table.beside = side.iter().chain(&side).cloned().collect();
                    s.table.spots = vec![1, 2, 0];
                }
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
                "split" => rules::set_up(s, Stake::Shells(25), &[5, 24], &[&[7, 28], &[20, 2, 40]]),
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

    /// UI testing: the little book, over whichever table has one.
    #[cfg(feature = "ui-testing")]
    pub(super) fn test_book(&mut self) {
        if self.mode == Mode::Today {
            self.solo();
        }
        (self.book, self.rules) = (true, false);
    }

    /// While the book is open no key reaches the table: Escape, Space and
    /// Enter close it, the others do nothing (Ctrl's stay the app's).
    fn book_keys(&mut self, ui: &egui::Ui) {
        if !self.book {
            return;
        }
        let close = ui.input_mut(|i| {
            let close = [egui::Key::Escape, egui::Key::Space, egui::Key::Enter].map(|key| i.consume_key(egui::Modifiers::NONE, key)).contains(&true);
            i.events.retain(|e| !matches!(e, egui::Event::Key { modifiers, .. } if !modifiers.command) && !matches!(e, egui::Event::Text(_)));
            close
        });
        self.book = !close;
    }

    /// The hands of the day are what shows next.
    pub(super) fn hands_of_the_day(&mut self) {
        if self.mode != Mode::Today {
            (self.mode, self.rules, self.book) = (Mode::Today, false, false);
            self.solo.leave();
            self.table.left();
        }
    }

    /// Home's line about them (`Daily::home_line`).
    pub(super) fn hands_line(&mut self, ctx: &egui::Context, settings: &Settings, friends: &[Friend]) -> Option<super::daily::Line> {
        self.daily.home_line(ctx, settings, friends)
    }

    /// Mr. Walrus lays out his practice hand.
    pub(super) fn practise(&mut self) {
        self.practice = Some(Box::new(practice::Hand::new()));
    }

    /// And clears it away: the next hand is real.
    pub(super) fn practised(&mut self) {
        self.practice = None;
    }

    pub(super) fn practising(&self) -> Option<practice::Practice> {
        self.practice.as_ref().map(|p| p.phase())
    }

    /// Solo's page with the practice hand's table and save in place of the
    /// player's own.
    fn practice_page(&mut self, ui: &mut egui::Ui, stage: &Stage, desk: &mut Desk, offered: bool, time: f64) -> Option<Nav> {
        let mut hand = self.practice.take()?;
        hand.update(time, desk.moves);
        std::mem::swap(&mut self.solo, &mut hand.solo);
        let mut his = Desk { igloo: &mut hand.igloo, settings: &mut *desk.settings, notes: &mut *desk.notes, moves: desk.moves, village: &mut *desk.village };
        let dealt = his.igloo.get().table.round.is_some();
        let nav = self.solo_page(ui, stage, &mut his, offered, time);
        std::mem::swap(&mut self.solo, &mut hand.solo);
        // Deal was pressed: the rigged cards go down.
        if !dealt && std::mem::take(&mut hand.solo.deal_pressed) {
            hand.deal();
        }
        ui.ctx().request_repaint_after(Duration::from_millis(100));
        self.practice = Some(hand);
        nav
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
        // Sat down again: last time's card is done with.
        self.slip = None;
        let mut table = std::mem::take(&mut self.table);
        self.hear_the_friends(&mut table);
        self.table = table;
        voices::card_table(crate::services::local_hour(), time);
        // Its shells are paid and its answers taken on the solo side too.
        self.daily.poll(ui, desk);
        if mode == Mode::Friends {
            self.table.lay(ui, desk, time);
        }
        if self.rules && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.rules = false;
        }
        if (self.solo.review.is_open() || self.table.review.is_open()) && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.solo.review.close();
            self.table.review.close();
        }
        self.book_keys(ui);
        // While the rules, the book or the emote wheel is open, keys play nothing.
        let reviewing = self.solo.review.is_open() || self.table.review.is_open();
        crate::shell::games::full_table::rack::keys_off(ui.ctx(), self.rules || reviewing || self.book || self.solo.emotes.is_open());
        let mut nav = None;
        egui::CentralPanel::default().frame(page_frame()).show(ui, |ui| {
            let page = ui.max_rect();
            ui.allocate_rect(page, Sense::hover());
            let stage = Stage::new(ui.ctx(), page);
            match mode {
                Mode::Solo if self.practice.is_some() => nav = self.practice_page(ui, &stage, desk, offered, time),
                Mode::Solo => nav = self.solo_page(ui, &stage, desk, offered, time),
                // The full table of the hands of the day, the top row over it.
                Mode::Today if self.daily.on_ice(desk.settings.get()) => {
                    let go = self.daily.show(ui, desk, friends, time);
                    nav = self.top(ui, &stage, desk, mode, offered, desk.igloo.get().clone()).or(go);
                }
                Mode::Friends | Mode::Today => {
                    let save = desk.igloo.get();
                    let shown = if mode == Mode::Friends { self.table.shown(save) } else { save.clone() };
                    if mode == Mode::Friends {
                        // The full table, the top row over it.
                        let mut whole = ui.new_child(egui::UiBuilder::new().id_salt("friends").max_rect(page));
                        let go = self.table.show(&mut whole, desk, friends, crown, time);
                        nav = self.top(ui, &stage, desk, mode, offered, shown).or(go);
                    } else {
                        nav = self.top(ui, &stage, desk, mode, offered, shown);
                        if let Some(go) = self.daily.show(ui, desk, friends, time) {
                            nav = Some(go);
                        }
                    }
                }
            }
            match mode {
                Mode::Solo => self.solo.review.sheet(ui, page),
                Mode::Friends => self.table.review.sheet(ui, page),
                Mode::Today => {}
            }
            if self.rules && self.rules_panel(ui, page, mode, desk) {
                nav = Some(Nav::Go(Page::Fair));
            }
        });
        if self.book {
            // The same held-back counts as the key that opened it.
            let save = match mode {
                Mode::Solo => self.solo.purse(desk.igloo.get()),
                Mode::Friends => self.table.shown(desk.igloo.get()),
                Mode::Today => desk.igloo.get().clone(),
            };
            if book::show(ui.ctx(), &save) {
                self.book = false;
                ui.ctx().request_repaint();
            }
        }
        nav
    }

    /// The top row, for all three ways to play. `shown`: the purse as it is to
    /// be seen.
    fn top(&mut self, ui: &mut egui::Ui, stage: &Stage, desk: &mut Desk, mode: Mode, offered: bool, shown: IglooSave) -> Option<Nav> {
        let note: Option<(String, Color32)> = match mode {
            Mode::Solo if self.solo.practice => Some((super::purse::PRACTICE.to_owned(), kit::pal::muted())),
            Mode::Solo => None,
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
            // The room's sound, where the build has it.
            also: tabletop::SOUND,
            extra: None,
            save: &shown,
            note: note.as_ref().map(|(words, color)| (words.as_str(), *color)),
            // The daily hands keep no book.
            short: false,
            book: (mode != Mode::Today).then(|| rare::have(&shown)),
        };
        // The full tables draw their own room, and the row goes over them: a
        // wall drawn now would lie across their felt.
        let line = stage.raised(ui.max_rect().top()).at(0.0, stage.pick(44.0, 23.0)).y;
        let door = crate::shell::games::full_table::ice::door_sides(&crate::shell::games::full_table::Places::long(ui.max_rect()), line, tabletop::row_foot(stage, ui.max_rect().top()));
        let pressed = match mode {
            Mode::Solo | Mode::Friends => tabletop::top_row_beside(ui, stage, &row, desk.moves, door),
            Mode::Today if self.daily.on_ice(desk.settings.get()) => tabletop::top_row_beside(ui, stage, &row, desk.moves, door),
            _ => tabletop::top_row(ui, stage, &row, desk.moves),
        };
        // This sitting's running total, level with what Mr. Walrus says.
        if mode != Mode::Today && !self.solo.practice {
            let settled = shown.shells == desk.igloo.get().shells;
            if let Some((put, back)) = self.tonight.running(settled) {
                let places = crate::shell::games::full_table::Places::long(ui.max_rect());
                crate::shell::games::full_table::labels::running(ui, &places, put, back);
            }
        }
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
            Some(Top::Also(_)) => {
                crate::shell::sound_panel::pressed(ui.ctx());
            }
            Some(Top::Extra) => {}
            Some(Top::Book) => {
                (self.book, self.rules) = (true, false);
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
        // A playtest's guest is told no story: it hints at what they can't see.
        if !buddy::has_buddy(desk.settings.get()) || crate::shell::playtest::guest(ui.ctx()) {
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
            // Cleaned out, what he says about that comes first.
            let greeting = !self.solo.played && !self.solo.helped && self.solo.cleaned.is_none() && !busy && !desk.igloo.get().table.playing();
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

    /// Igloo 21's rules in a pop-up under "Rules", until "Rules" again,
    /// Escape or a click beside it. True when the odds were asked for.
    fn rules_panel(&mut self, ui: &mut egui::Ui, page: Rect, mode: Mode, desk: &mut Desk) -> bool {
        let unit = economy::bet_unit(desk.igloo.get());
        let money = Money { unit, play: mode == Mode::Today };
        let mut lines: Vec<(String, String)> = vec![
            ("The game".into(), "Get closer to 21 than the Walrus without going over. He stands on 17.".into()),
            ("Blackjack".into(), "An ace and a ten as your first two cards. Pays 3 to 2.".into()),
        ];
        for kind in [SideKind::Pairs, SideKind::Poker, third_now()] {
            let rule = side_rule(kind);
            lines.push((kind.name().into(), rule));
        }
        let bets = match mode {
            Mode::Today => "One hand, with play chips. The same ten hands for every friend, one try a day.".to_owned(),
            Mode::Friends => format!("One hand, {} at most. Side bets up to {}. Right-click takes a chip back.", money.short(MAX_BET), money.short(rules::SIDE_MAX)),
            Mode::Solo => format!("Up to three hands, {} on each. Side bets up to {}. Right-click takes a chip back.", money.short(MAX_BET), money.short(rules::SIDE_MAX)),
        };
        lines.push(("Your bets".into(), bets));
        if mode == Mode::Friends {
            lines.extend(self.table.rules_words().into_iter().map(|words| (String::new(), words)));
        }
        if mode != Mode::Today {
            lines.extend(key_lines(mode, third_now().name()));
        }
        // (A playtest's guest has no Brick by Brick to be sent to.)
        if crate::shell::playtest::guest(ui.ctx()) {
            for line in &mut lines {
                line.1 = line.1.replace(TO_BRICKS, "");
            }
        }
        super::rules_sheet::show(ui, page, "Igloo 21", &lines, desk.settings.get(), &mut self.rules)
    }
}

const TO_BRICKS: &str = " B goes to Brick by Brick when you are out of shells.";

/// The Rules panel's list of the keys at the solo and friends' tables.
/// `third`: the week's third side bet.
fn key_lines(mode: Mode, third: &str) -> [(String, String); 3] {
    let hands = if mode == Mode::Solo { " Left and right arrows move between your hands." } else { "" };
    [
        ("Keys".into(), format!("1 to 5 pick up a chip, and the same number again bets it. With Shift, Ctrl or Alt it goes on Pairs, 21+3 or {third}.{hands}")),
        (String::new(), format!("Betting: Z undo, C clear, X ×2, F max, R repeat, Space or Enter to go.{TO_BRICKS}")),
        (String::new(), "Playing: W hit, S or Space stand, D double, A split, X surrender, E insurance or Ask Mr. Walrus, S no thanks.".into()),
    ]
}

const FIRST_HAND: &str = "Get closer to 21 than the Walrus without going over";
const GIFT: &str = "Mr. Walrus noticed your empty purse.";

/// A press that hurries a result away: a click on the table, Space or Enter.
pub(super) fn hurried(ui: &egui::Ui, table: Rect) -> bool {
    let key = |key| ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key));
    let click = ui.input(|i| i.pointer.primary_clicked()).then(|| ui.input(|i| i.pointer.interact_pos())).flatten();
    // Not a click on the book that lies over the table.
    let click = click.is_some_and(|p| table.contains(p) && ui.ctx().layer_id_at(p).is_none_or(|l| l == ui.layer_id()));
    click || key(egui::Key::Space) || key(egui::Key::Enter)
}


/// "4/14" while an ace can be both.
pub(super) fn total_words(cards: &[rules::Card]) -> String {
    let (total, soft) = rules::total(cards);
    if soft && total != 21 { format!("{}/{total}", total - 10) } else { total.to_string() }
}

#[cfg(test)]
#[path = "cards/tests.rs"]
mod tests;
