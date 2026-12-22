//! Cold Bluff: liar's dice for two to six. Every cup is hidden until somebody
//! calls "Bluff!", and each player's buddy, who can see under it, sometimes
//! gives a stretch away.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    buddy::Temper,
    gamenight_result::NightGame,
    pot::Pot,
    rooms::{BotStyle, Dice, Rules, Told},
};

const TURN: u32 = 25;
/// How long the cups stay up before the next roll.
pub const REVEAL_MS: u64 = 6000;

/// Dice each at the start.
pub fn dice_each(seats: usize) -> usize {
    match seats {
        0..=2 => 5,
        3 | 4 => 4,
        _ => 3,
    }
}

/// "At least `count` dice on the whole table show `face`."
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bid {
    pub seat: usize,
    pub count: u8,
    pub face: u8,
    /// The bidder's buddy could not keep a straight face (or, for some, is
    /// having you on): the temper whose tell everyone sees.
    pub tell: Option<Temper>,
    /// Made after more than ten seconds' thought.
    pub slow: bool,
}

/// The cups, lifted.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reveal {
    /// Every seat's dice as they were.
    pub dice: Vec<Vec<u8>>,
    pub bid: Bid,
    pub caller: usize,
    /// How many showed the face bid.
    pub found: u8,
    pub loser: usize,
}

#[derive(Serialize, Deserialize)]
pub struct ColdBluff {
    /// Each seat's dice this round; empty once out.
    cups: Vec<Vec<u8>>,
    turn: usize,
    /// This round's bids, the last one standing.
    bids: Vec<Bid>,
    /// Rounds finished.
    rounds: u32,
    reveal: Option<Reveal>,
    /// When the next round is rolled.
    next: Option<u64>,
    /// When the seat now to play began to be.
    since: u64,
    /// The odds hint is on for everyone.
    odds: bool,
    forfeit: Option<usize>,
    /// Who ran out of dice, the first one first.
    out: Vec<usize>,
}

/// One seat's picture of the table.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct View {
    /// The viewer's own dice.
    pub mine: Vec<u8>,
    /// How many dice each seat has left.
    pub left: Vec<u8>,
    pub turn: usize,
    pub bids: Vec<Bid>,
    /// Rounds finished.
    pub round: u32,
    /// Only between a call and the next roll (and at the end).
    pub reveal: Option<Reveal>,
    pub odds: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Move {
    Bid {
        count: u8,
        face: u8,
        /// The bidder's buddy, which the rules are not told otherwise.
        #[serde(default)]
        temper: Option<Temper>,
    },
    Bluff,
}

/// May `count` x `face` follow `last` with `total` dice on the table?
pub fn legal(last: Option<&Bid>, count: u8, face: u8, total: u8) -> bool {
    (1..=6).contains(&face) && (1..=total).contains(&count) && last.is_none_or(|b| count > b.count || (count == b.count && face > b.face))
}

/// The smallest count that `face` may be bid at.
fn lowest(last: Option<&Bid>, face: u8) -> u8 {
    last.map_or(1, |b| if face > b.face { b.count } else { b.count.saturating_add(1) })
}

/// The chance that at least `need` of `hidden` dice show one given face.
pub fn chance(hidden: u8, need: u8) -> f64 {
    let n = i32::from(hidden);
    let mut term = (5.0f64 / 6.0).powi(n);
    let mut below = 0.0;
    for k in 0..i32::from(need).min(n + 1) {
        below += term;
        term *= f64::from(n - k) / f64::from(k + 1) / 5.0;
    }
    (1.0 - below).clamp(0.0, 1.0)
}

/// The chance a bid is true, from `view`'s seat.
pub fn odds(view: &View, count: u8, face: u8) -> f64 {
    let total: u8 = view.left.iter().sum();
    let hidden = total.saturating_sub(view.mine.len() as u8);
    let held = view.mine.iter().filter(|&&d| d == face).count() as u8;
    chance(hidden, count.saturating_sub(held))
}

/// The odds in a word.
pub fn odds_word(p: f64) -> &'static str {
    if p >= 0.6 {
        "Likely"
    } else if p < 0.3 {
        "Long shot"
    } else {
        "Coin flip"
    }
}

/// Needs more from the others than plain luck would give, by two dice or so.
fn stretch(cup: &[u8], total: usize, count: u8, face: u8) -> bool {
    let held = cup.iter().filter(|&&d| d == face).count();
    let need = usize::from(count).saturating_sub(held);
    need * 6 > total - cup.len() + 6
}

/// Out of 100: how often the buddy shows its tell, on a stretch and otherwise.
fn tell_chance(temper: Temper) -> (u32, u32) {
    match temper {
        Temper::Sleepy => (15, 15),
        Temper::Brave => (25, 0),
        Temper::Nosy => (30, 0),
        Temper::Gremlin => (35, 20),
        Temper::Chatty => (45, 0),
    }
}

/// A buddy's move, from what its seat sees.
fn choose(view: &View, style: BotStyle, dice: &mut Dice) -> Move {
    let temper = style.temper;
    let total: u8 = view.left.iter().sum();
    let hidden = total.saturating_sub(view.mine.len() as u8);
    let held = |f: u8| view.mine.iter().filter(|&&d| d == f).count() as u8;
    let last = view.bids.last();
    let open = |f: u8| lowest(last, f) <= total;
    let best = (1..=6).filter(|&f| open(f)).max_by_key(|&f| (held(f), f));
    let Some(best) = best else { return Move::Bluff };

    if let Some(bid) = last {
        // The young misjudge the odds.
        let slack = u32::from(3 - style.skill.min(3)) * 6;
        let p = odds(view, bid.count, bid.face) + (f64::from(dice(slack * 2 + 1)) - f64::from(slack)) / 100.0;
        let call = match temper {
            Temper::Sleepy => p < 0.3,
            Temper::Nosy => p < if bid.slow { 0.6 } else { 0.3 },
            Temper::Brave => view.bids.len() > 1 && p < 0.3 && (dice(2) == 0 || p < 0.1),
            Temper::Chatty => p < 0.6,
            Temper::Gremlin => p < 0.45,
        };
        if call {
            return Move::Bluff;
        }
    }

    let face = match temper {
        Temper::Nosy => last.map(|b| b.face).filter(|&f| held(f) > 0 && open(f)).unwrap_or(best),
        // It bids into what the others have shown an interest in.
        Temper::Gremlin => (1..=6)
            .filter(|&f| open(f))
            .max_by_key(|&f| (u32::from(held(f)) * 2 + u32::from(view.bids.iter().any(|b| b.face == f && b.seat != view.turn)), f))
            .unwrap_or(best),
        _ => best,
    };
    let least = lowest(last, face);
    let luck = held(face) + hidden / 6;
    let stretches = match temper {
        Temper::Sleepy => 0,
        Temper::Nosy => 20,
        Temper::Brave => 40,
        Temper::Chatty => 25,
        Temper::Gremlin => 35,
    };
    let count = if dice(100) < stretches {
        luck.saturating_add(2)
    } else {
        match temper {
            Temper::Sleepy | Temper::Nosy => least,
            Temper::Brave if held(face) >= 2 => last.map_or(held(face), |b| b.count.saturating_add(2)),
            Temper::Brave => least,
            Temper::Chatty | Temper::Gremlin => luck,
        }
    };
    let count = count.clamp(least, total);
    // Nothing believable left to say.
    if last.is_some() && !matches!(temper, Temper::Sleepy | Temper::Brave) && odds(view, count, face) < 0.12 {
        return Move::Bluff;
    }
    Move::Bid { count, face, temper: Some(temper) }
}

fn roll(left: &[usize], dice: &mut Dice) -> Vec<Vec<u8>> {
    left.iter().map(|&n| (0..n).map(|_| 1 + (dice(6) % 6) as u8).collect()).collect()
}

impl ColdBluff {
    fn total(&self) -> usize {
        self.cups.iter().map(Vec::len).sum()
    }

    fn alive(&self) -> usize {
        self.cups.iter().filter(|c| !c.is_empty()).count()
    }

    /// The first seat still in, from `seat` on.
    fn from(&self, seat: usize) -> usize {
        let n = self.cups.len();
        (0..n).map(|k| (seat + k) % n).find(|&s| !self.cups[s].is_empty()).unwrap_or(seat)
    }

    fn call(&mut self, caller: usize, now: u64) -> bool {
        let Some(&bid) = self.bids.last() else { return false };
        let found = self.cups.iter().flatten().filter(|&&d| d == bid.face).count() as u8;
        let loser = if found >= bid.count { caller } else { bid.seat };
        self.reveal = Some(Reveal { dice: self.cups.clone(), bid, caller, found, loser });
        self.cups[loser].pop();
        if self.cups[loser].is_empty() {
            self.out.push(loser);
        }
        self.rounds += 1;
        self.turn = self.from(loser);
        self.next = (self.alive() > 1).then(|| now + REVEAL_MS);
        true
    }
}

impl Rules for ColdBluff {
    const GAME: NightGame = NightGame::Dice;
    const NAME: &'static str = "Cold Bluff";
    const MIN_SEATS: usize = 2;
    const MAX_SEATS: usize = 6;
    const SOLO_BUDDIES: usize = 3;
    const TURN_SECS: Option<u32> = Some(TURN);
    const POT: Pot = Pot::May;

    type Move = Move;
    type View = View;

    fn new(seats: usize, options: &Value, now: u64, dice: &mut Dice) -> Self {
        let cups = roll(&vec![dice_each(seats); seats], dice);
        let turn = dice(seats as u32) as usize % seats.max(1);
        let odds = options.get("odds").and_then(Value::as_bool).unwrap_or(false);
        ColdBluff { cups, turn, bids: Vec::new(), rounds: 0, reveal: None, next: None, since: now, odds, forfeit: None, out: Vec::new() }
    }

    /// With two, leaving loses; with more, the buddy plays on.
    fn gives_up(&self) -> bool {
        self.cups.len() == 2
    }

    fn turn(&self) -> Vec<usize> {
        if self.winners().is_some() || self.next.is_some() {
            Vec::new()
        } else {
            vec![self.turn]
        }
    }

    fn play(&mut self, seat: usize, m: Move, now: u64, dice: &mut Dice) -> bool {
        if seat != self.turn || self.next.is_some() || self.winners().is_some() {
            return false;
        }
        match m {
            Move::Bluff => self.call(seat, now),
            Move::Bid { count, face, temper } => {
                let waited = now.saturating_sub(self.since);
                let total = self.total();
                if !legal(self.bids.last(), count, face, total as u8) {
                    return false;
                }
                let tell = temper.filter(|&t| {
                    let (stretched, honest) = tell_chance(t);
                    dice(100) < if stretch(&self.cups[seat], total, count, face) { stretched } else { honest }
                });
                self.bids.push(Bid { seat, count, face, tell, slow: waited > 10_000 });
                self.turn = self.from(seat + 1);
                self.since = now;
                true
            }
        }
    }

    fn view(&self, seat: Option<usize>) -> View {
        // Cups up, a seat still sees the dice it had, not fewer.
        let cups = self.reveal.as_ref().map_or(&self.cups, |r| &r.dice);
        View {
            mine: seat.and_then(|s| cups.get(s)).cloned().unwrap_or_default(),
            left: self.cups.iter().map(|c| c.len() as u8).collect(),
            turn: self.turn,
            bids: self.bids.clone(),
            round: self.rounds,
            reveal: self.reveal.clone(),
            odds: self.odds,
        }
    }

    fn winners(&self) -> Option<Vec<usize>> {
        if let Some(gone) = self.forfeit {
            return Some(vec![1 - gone.min(1)]);
        }
        (self.alive() <= 1).then(|| (0..self.cups.len()).filter(|&s| !self.cups[s].is_empty()).collect())
    }

    /// The longer a seat kept dice, the better.
    fn places(&self, _: usize) -> Vec<Vec<usize>> {
        let last: Vec<usize> = (0..self.cups.len()).filter(|s| !self.out.contains(s)).collect();
        std::iter::once(last).chain(self.out.iter().rev().map(|&s| vec![s])).collect()
    }

    fn counts(&self) -> bool {
        self.forfeit.is_none() || self.rounds >= 2
    }

    fn moment(&self) -> Option<Told> {
        let r = self.reveal.as_ref().filter(|r| self.forfeit.is_none() && self.alive() <= 1 && r.loser == r.caller)?;
        Some(Told { word: "called_wrong", about: r.caller, by: Some(r.bid.seat), n: u32::from(r.bid.count) })
    }

    fn bot(&self, seat: usize, style: BotStyle, dice: &mut Dice) -> Move {
        choose(&self.view(Some(seat)), style, dice)
    }

    fn quit(&mut self, seat: usize) {
        if self.winners().is_none() && seat < 2 {
            self.forfeit = Some(seat);
            self.next = None;
        }
    }

    /// Out of time: Bluff is called for them, or, to start a round, the
    /// lowest true bid from their own dice is made.
    fn timed_out(&mut self, seat: usize, now: u64, dice: &mut Dice) -> bool {
        let m = match self.cups.get(seat).and_then(|c| c.iter().min()) {
            _ if !self.bids.is_empty() => Move::Bluff,
            Some(&face) => Move::Bid { count: 1, face, temper: None },
            None => return false,
        };
        Rules::play(self, seat, m, now, dice)
    }

    fn next_due(&self) -> Option<u64> {
        self.next
    }

    fn tick(&mut self, now: u64, dice: &mut Dice) {
        if self.next.is_none_or(|t| now < t) {
            return;
        }
        let left: Vec<usize> = self.cups.iter().map(Vec::len).collect();
        self.cups = roll(&left, dice);
        self.bids.clear();
        self.reveal = None;
        self.next = None;
        self.since = now;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rng(mut n: u32) -> impl FnMut(u32) -> u32 {
        move |m| {
            n = n.wrapping_mul(1103515245).wrapping_add(12345);
            (n >> 16) % m
        }
    }

    fn game(cups: &[&[u8]]) -> ColdBluff {
        let mut g = ColdBluff::new(cups.len(), &Value::Null, 0, &mut |_| 0);
        g.cups = cups.iter().map(|c| c.to_vec()).collect();
        g
    }

    fn bid(count: u8, face: u8) -> Move {
        Move::Bid { count, face, temper: None }
    }

    fn play(g: &mut ColdBluff, seat: usize, m: Move) -> bool {
        Rules::play(g, seat, m, 0, &mut |_| 0)
    }

    #[test]
    fn dice_by_table_size() {
        for (seats, each) in [(2, 5), (3, 4), (4, 4), (5, 3), (6, 3)] {
            let g = ColdBluff::new(seats, &Value::Null, 0, &mut rng(1));
            assert!(g.cups.iter().all(|c| c.len() == each && c.iter().all(|d| (1..=6).contains(d))));
        }
    }

    #[test]
    fn only_raises_and_only_in_turn() {
        let mut g = game(&[&[1, 2], &[3, 4], &[5, 6]]);
        assert!(!play(&mut g, 1, bid(1, 2)));
        assert!(!play(&mut g, 0, Move::Bluff));
        assert!(play(&mut g, 0, bid(2, 3)));
        for m in [bid(2, 3), bid(2, 2), bid(1, 6), bid(7, 6), bid(3, 0), bid(3, 7)] {
            assert!(!play(&mut g, 1, m), "{m:?}");
        }
        assert!(play(&mut g, 1, bid(2, 5)));
        assert!(play(&mut g, 2, bid(3, 1)));
    }

    #[test]
    fn a_call_costs_whoever_was_wrong_a_die() {
        // A true bid: the caller pays, and starts.
        let mut g = game(&[&[3, 3], &[3, 4]]);
        assert!(play(&mut g, 0, bid(3, 3)));
        assert!(play(&mut g, 1, Move::Bluff));
        assert_eq!(g.view(None).left, [2, 1]);
        assert_eq!(g.view(Some(1)).mine, [3, 4]);
        assert!(g.turn().is_empty());
        assert!(!play(&mut g, 1, bid(1, 2)));
        g.tick(REVEAL_MS - 1, &mut rng(2));
        assert!(g.view(None).reveal.is_some());
        g.tick(REVEAL_MS, &mut rng(2));
        assert_eq!((g.turn(), g.view(None).reveal, g.view(Some(1)).mine.len()), (vec![1], None, 1));
        // A false one: the bidder pays.
        let mut g = game(&[&[3, 3], &[3, 4]]);
        assert!(play(&mut g, 0, bid(4, 3)));
        assert!(play(&mut g, 1, Move::Bluff));
        assert_eq!(g.view(None).left, [1, 2]);
    }

    #[test]
    fn the_last_call_ends_it_and_is_told() {
        let mut g = game(&[&[3], &[3]]);
        assert!(play(&mut g, 0, bid(2, 3)));
        assert!(play(&mut g, 1, Move::Bluff));
        assert_eq!(g.winners(), Some(vec![0]));
        assert!(g.view(None).reveal.is_some() && g.next_due().is_none());
        assert_eq!(g.moment(), Some(Told { word: "called_wrong", about: 1, by: Some(0), n: 2 }));
    }

    #[test]
    fn nobody_sees_anothers_dice_before_the_cups_lift() {
        let shown = |g: &ColdBluff, s: Option<usize>| serde_json::to_string(&g.view(s)).unwrap();
        let mut a = game(&[&[1, 1], &[2, 2], &[3, 3]]);
        assert!(play(&mut a, 0, bid(2, 1)));
        let mut b = game(&[&[1, 1], &[2, 2], &[3, 3]]);
        assert!(play(&mut b, 0, bid(2, 1)));
        for seat in [None, Some(0), Some(1), Some(2)] {
            b.cups = a.cups.clone();
            for (s, cup) in b.cups.iter_mut().enumerate() {
                if seat != Some(s) {
                    cup.iter_mut().for_each(|d| *d = 7 - *d);
                }
            }
            assert_eq!(shown(&a, seat), shown(&b, seat), "{seat:?}");
        }
    }

    #[test]
    fn a_stretch_may_show_and_an_honest_bid_of_most_does_not() {
        let tell = |temper, count, roll: u32| {
            let mut g = game(&[&[2, 2, 2, 2], &[1, 1, 1, 1], &[1, 1, 1, 1]]);
            let m = Move::Bid { count, face: 2, temper: Some(temper) };
            assert!(Rules::play(&mut g, 0, m, 0, &mut |_| roll));
            g.view(None).bids[0].tell
        };
        // Eight hidden dice: three from the others is a stretch, two is not.
        assert_eq!(tell(Temper::Chatty, 7, 44), Some(Temper::Chatty));
        assert_eq!(tell(Temper::Chatty, 7, 45), None);
        assert_eq!(tell(Temper::Chatty, 6, 0), None);
        assert_eq!(tell(Temper::Gremlin, 6, 19), Some(Temper::Gremlin));
        assert_eq!(tell(Temper::Gremlin, 6, 20), None);
    }

    #[test]
    fn a_friend_out_of_time_bids_low_then_calls() {
        let mut g = game(&[&[5, 2], &[3, 4]]);
        assert!(!g.timed_out(1, 0, &mut |_| 0));
        assert!(g.timed_out(0, 0, &mut |_| 0));
        assert_eq!(g.view(None).bids.last().map(|b| (b.count, b.face, b.tell)), Some((1, 2, None)));
        assert!(g.timed_out(1, 0, &mut |_| 0));
        assert_eq!(g.view(None).reveal.unwrap().caller, 1);
    }

    #[test]
    fn leaving_two_gives_up_and_early_does_not_count() {
        let mut g = game(&[&[1], &[2]]);
        assert!(g.gives_up());
        g.quit(0);
        assert_eq!(g.winners(), Some(vec![1]));
        assert!(!g.counts() && g.turn().is_empty());
        assert!(!game(&[&[1], &[2], &[3]]).gives_up());
    }

    #[test]
    fn odds_in_words() {
        assert_eq!(chance(10, 0), 1.0);
        assert_eq!(chance(5, 6), 0.0);
        assert!((chance(2, 1) - 11.0 / 36.0).abs() < 1e-9);
        assert_eq!([odds_word(0.6), odds_word(0.3), odds_word(0.29)], ["Likely", "Coin flip", "Long shot"]);
    }

    #[test]
    fn games_between_buddies_end_with_legal_moves() {
        let mut dice = rng(7);
        let tempers = [Temper::Sleepy, Temper::Nosy, Temper::Brave, Temper::Chatty, Temper::Gremlin];
        for n in 0..300 {
            let seats = 2 + n % 5;
            let mut g = ColdBluff::new(seats, &Value::Null, 0, &mut dice);
            let mut now = 0;
            while g.winners().is_none() {
                if let Some(due) = g.next_due() {
                    now = due;
                    g.tick(now, &mut dice);
                    continue;
                }
                let seat = g.turn;
                let style = BotStyle { temper: tempers[(n + seat) % 5], skill: (n % 4) as u8 };
                let m = g.bot(seat, style, &mut dice);
                assert!(Rules::play(&mut g, seat, m, now, &mut dice), "{m:?}");
            }
            assert_eq!(g.winners().unwrap().len(), 1);
            let places = g.places(seats);
            assert_eq!((places.len(), &places[0]), (seats, &g.winners().unwrap()));
            assert_eq!(places.last().unwrap(), &vec![g.out[0]]);
        }
    }
}
