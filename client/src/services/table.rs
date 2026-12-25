//! Igloo 21's friends' table, asked of the site (`POST /table` and the held
//! `GET /table`, `banada_core::table`), by the rules of `live`. What the
//! shells make of an answer is `games::economy`'s; what is drawn is
//! `shell::games::friends_table`'s.

use std::sync::Arc;

#[cfg(any(test, debug_assertions, feature = "ui-testing"))]
use std::{thread, time::Duration};
#[cfg(test)]
use std::time::Instant;

use banada_core::{
    hands::Word,
    table::{parse_answer, Answer, Ask},
};

use super::{account, hands, live, log};

pub use super::hands::Problem;

pub fn read_answer(status: u16, body: &[u8]) -> Result<Answer, Problem> {
    match status {
        200 => match parse_answer(body) {
            Some(answer) if answer.word == Word::Ok => Ok(answer),
            Some(answer) if answer.word == Word::NoCard => Err(Problem::NoCard),
            _ => Err(Problem::Trouble),
        },
        _ => Err(hands::problem(status)),
    }
}

type Question = live::Question<Ask>;

fn site(question: Question) -> Result<Answer, Problem> {
    let (server, turn) = account::social_server().map_err(|_| Problem::SiteOff)?;
    let heard = match question {
        Ok(had) => server.wait_for_table(had),
        Err(ask) => server.post_answer("/table", &serde_json::to_value(ask).map_err(|_| Problem::Trouble)?),
    };
    match heard {
        Ok((status, answer)) => {
            account::heard(status, turn);
            read_answer(status, &answer)
        }
        Err(e) => {
            log::info(format!("friends' table: no answer: {e}"));
            Err(Problem::SiteOff)
        }
    }
}

impl live::Table for Answer {
    type Ask = Ask;

    fn rev(&self) -> u64 {
        self.rev
    }

    fn later(&self) -> bool {
        self.later
    }

    fn left_ms(&self) -> u64 {
        self.left_ms
    }

    fn holds(ask: &Ask) -> bool {
        matches!(ask, Ask::Bet { .. })
    }

    fn quiet(ask: &Ask) -> bool {
        matches!(ask, Ask::Got { .. } | Ask::React { .. })
    }

    fn site() -> live::Site<Self> {
        Arc::new(site)
    }
}

pub type Service = live::Service<Answer>;

/// A made-up site for pictures and for trying the page out. The table is set
/// up as wanted and takes what the player says; no rules are played.
#[cfg(any(debug_assertions, feature = "ui-testing"))]
pub mod fake {
    use std::sync::Mutex;

    use banada_core::{
        blackjack::{Card, Hand, Outcome, Side, SideKind},
        fair::Secret,
        table::{Chair, Emote, Phase, Reaction, Settled, ASK_SECS, BET_SECS, PICK_SECS, SEATS},
    };

    use super::*;

    /// The states there is a picture of.
    #[cfg(feature = "ui-testing")]
    pub const STATES: [&str; 17] = ["empty", "seated", "betting", "asking", "picking", "ready", "split", "over", "bonus", "full", "off", "rich", "rich-betting", "win-huge", "win-flip", "win-rare", "win-blackjack"];

    /// What `Service::fake` asks.
    pub type Site = live::Site<Answer>;

    /// The round on the table, or about to be.
    pub const ROUND: u64 = 100;
    /// The one that is over, in `over` and `bonus`.
    pub const DONE: u64 = 99;
    /// What the player has bet where a state has a bet.
    pub const BET: u32 = 50;
    /// Shells a chip in `rich` and `rich-betting`, where 150 chips are 1.8B.
    pub const RICH_UNIT: u32 = 12_000_000;

    fn hand(cards: &[u8], outcome: Option<Outcome>) -> Hand {
        Hand { cards: cards.iter().copied().map(Card).collect(), doubled: false, done: outcome.is_some(), outcome }
    }

    pub(super) fn table(state: &str, friends: &[String]) -> Answer {
        let key = |i: usize| friends.get(i).cloned().unwrap_or_default();
        let friend = |i: usize| Chair { key: key(i), ..Chair::default() };
        let show = |i: usize| Chair { show: true, ..friend(i) };
        let mut me = friend(9);
        me.key = "me".into();
        // Seat 0 on the left, as the player sees it.
        let mut seats = vec![show(3), friend(0), me, friend(1), show(2)];
        let mut answer = Answer { word: Word::Ok, rev: 1, round: ROUND, me: Some(2), side_bets: true, ..Answer::default() };
        answer.seal = Some(Secret::new([42; 32]).seal(ROUND));
        let cards = |seats: &mut Vec<Chair>, all: [&[u8]; 5]| {
            for (chair, cards) in seats.iter_mut().zip(all) {
                if !cards.is_empty() {
                    chair.hands = vec![hand(cards, None)];
                }
            }
        };
        let bets = |seats: &mut Vec<Chair>, all: [u32; 5]| seats.iter_mut().zip(all).for_each(|(c, b)| c.bet = b);
        match state {
            "empty" => {
                seats[1] = Chair::default();
                seats[2] = show(1);
                seats[3] = Chair::default();
                answer.me = None;
            }
            "betting" => {
                bets(&mut seats, [0, 0, 0, 100, 0]);
                answer.left_ms = (BET_SECS - 6) * 1000;
            }
            "asking" => {
                answer.phase = Phase::Asking;
                answer.left_ms = (ASK_SECS - 3) * 1000;
                answer.walrus = vec![Card(0)];
                bets(&mut seats, [0, 25, BET, 100, 0]);
                cards(&mut seats, [&[12, 5], &[6, 19], &[8, 14], &[9, 34], &[0, 30]]);
                seats.iter_mut().filter(|c| c.bet > 0).for_each(|c| c.asks = true);
                seats[3].ready = true;
            }
            "rich-betting" => answer.left_ms = (BET_SECS - 6) * 1000,
            "picking" | "ready" | "rich" => {
                answer.phase = Phase::Picking;
                (answer.left_ms, answer.beat) = ((PICK_SECS - 8) * 1000, 1);
                answer.walrus = vec![Card(8)];
                bets(&mut seats, [0, 25, BET, 100, 0]);
                cards(&mut seats, [&[12, 18], &[6, 19], &[8, 14], &[35, 8], &[13, 43]]);
                (seats[0].ready, seats[3].ready, seats[4].ready) = (true, true, true);
                if state == "ready" {
                    seats[2].ready = true;
                }
                seats[3].reaction = Some(Reaction { what: Emote::Laugh, n: 1 });
                if state == "rich" {
                    bets(&mut seats, [0, 25, 150, 100, 0]);
                    seats.iter_mut().for_each(|c| c.unit = RICH_UNIT.into());
                }
            }
            "split" => {
                answer.phase = Phase::Picking;
                (answer.left_ms, answer.beat) = ((PICK_SECS - 5) * 1000, 4);
                answer.walrus = vec![Card(5)];
                bets(&mut seats, [0, 25, BET, 100, 0]);
                cards(&mut seats, [&[12, 5], &[], &[], &[], &[9, 30]]);
                seats[1].hands = vec![hand(&[7, 22, 4], None), hand(&[20, 41], None)];
                seats[2].hands = vec![hand(&[6, 2, 1, 16], Some(Outcome::Push)), hand(&[19, 29], None), hand(&[32, 1, 3], None), hand(&[45, 38], None)];
                seats[2].hands[0].outcome = None;
                seats[2].hands[1].doubled = true;
                seats[3].hands = vec![hand(&[9, 34, 50], Some(Outcome::Bust))];
            }
            "over" | "bonus" => {
                let bonus = state == "bonus";
                answer.over = true;
                answer.bonus = bonus;
                answer.left_ms = if bonus { 0 } else { (BET_SECS - 3) * 1000 };
                // A nine and an eight; or a six that went over.
                answer.walrus = if bonus { vec![Card(5), Card(22), Card(48)] } else { vec![Card(8), Card(20)] };
                use Outcome::{Lose, Win};
                let mine = |cards: &[u8], o| vec![hand(cards, Some(o))];
                seats[0].hands = mine(&[12, 18], if bonus { Win } else { Lose });
                seats[1].hands = mine(&[6, 19, 16], if bonus { Win } else { Lose });
                seats[2].hands = mine(&[9, 8], Win);
                seats[3].hands = mine(&[35, 8], Win);
                seats[4].hands = mine(&[13, 43, 3], Win);
                for (i, bet) in [(1, 25), (2, BET), (3, 100)] {
                    let won = bonus || i != 1;
                    seats[i].past_bet = bet;
                    seats[i].gain = Some(if won { i64::from(bet) } else { -i64::from(bet) });
                }
                answer.owed = vec![Settled { round: DONE, staked: BET, back: 2 * BET, bonus, at: 0, staked_halves: 0, back_halves: 0 }];
            }
            // A big win, as his turn begins: nobody has bet on the next
            // round, so its clock isn't running.
            "win-huge" | "win-flip" | "win-rare" | "win-blackjack" => {
                use Outcome::{Blackjack, Lose, Win};
                answer.over = true;
                // His cards, and yours: each hand, whether doubled, and how
                // it ended.
                type Mine<'a> = &'a [(&'a [u8], bool, Outcome)];
                let (walrus, mine): (&[u8], Mine) = match state {
                    // Twelve hundred, and he goes over.
                    "win-huge" => (&[5, 12, 8], &[(&[4, 5, 21], true, Win), (&[20, 2, 22], true, Win), (&[6, 16, 37], true, Win)]),
                    // Six hundred riding, and he draws twice.
                    "win-flip" => (&[5, 2, 3, 17], &[(&[4, 18, 35], true, Win), (&[7, 34], false, Lose)]),
                    "win-blackjack" => (&[9, 34], &[(&[13, 12], false, Blackjack)]),
                    // Three sevens against nineteen.
                    _ => (&[9, 34], &[(&[6, 19, 45], false, Win)]),
                };
                answer.walrus = walrus.iter().copied().map(Card).collect();
                seats[0].hands = vec![hand(&[12, 18], Some(Lose))];
                seats[1].hands = vec![hand(&[6, 19, 16], Some(Win))];
                seats[2].hands = mine.iter().map(|&(cards, doubled, outcome)| Hand { doubled, ..hand(cards, Some(outcome)) }).collect();
                seats[3].hands = vec![hand(&[35, 8], Some(Win))];
                seats[4].hands = vec![hand(&[13, 43, 3], Some(Lose))];
                for (i, bet) in [(1, 25), (2, 200), (3, 100)] {
                    seats[i].past_bet = bet;
                    seats[i].gain = Some(i64::from(bet));
                }
                seats[2].gain = Some(mine.iter().map(|&(_, doubled, outcome)| if doubled { 400 } else { 200 } * match outcome {
                    Lose => -2,
                    Blackjack => 3,
                    _ => 2,
                } / 2).sum());
            }
            "full" => {
                seats = (0..SEATS).map(friend).collect();
                answer.me = None;
                answer.phase = Phase::Picking;
                (answer.left_ms, answer.beat) = ((PICK_SECS - 2) * 1000, 1);
                answer.walrus = vec![Card(9)];
                bets(&mut seats, [5, 25, 200, 100, 50]);
                cards(&mut seats, [&[12, 18], &[6, 19], &[8, 14], &[35, 8], &[13, 43]]);
                seats[1].fun = true;
                seats[4].away = true;
            }
            _ => {}
        }
        // The others' results come from their cards, so no picture of this
        // says "won" under a hand that didn't.
        if answer.over {
            let dealer = banada_core::blackjack::total(&answer.walrus).0;
            for (_, chair) in seats.iter_mut().enumerate().filter(|(i, c)| *i != 2 && !c.hands.is_empty()) {
                let mut way = 0;
                for hand in &mut chair.hands {
                    let mine = banada_core::blackjack::total(&hand.cards).0;
                    let (outcome, won) = match () {
                        _ if mine > 21 => (Outcome::Bust, -1),
                        _ if dealer > 21 || mine > dealer => (Outcome::Win, 1),
                        _ if mine == dealer => (Outcome::Push, 0),
                        _ => (Outcome::Lose, -1),
                    };
                    hand.outcome = Some(outcome);
                    way += won;
                }
                if chair.gain.is_some() {
                    chair.gain = Some(way * i64::from(chair.past_bet));
                }
            }
        }
        answer.seats = seats;
        // My side bets on the cards that lie there: 21+3 came in.
        if answer.phase == Phase::Picking || answer.over {
            if let Some(mine) = answer.seats.get_mut(2).filter(|c| !c.hands.is_empty()) {
                let cards = [mine.hands[0].cards[0], mine.hands[0].cards[1]];
                let dealer = [answer.walrus[0], answer.walrus.get(1).copied().unwrap_or(Card(9))];
                mine.sides = SideKind::slots(SideKind::Bounty).into_iter().zip([5, 10, 5]).map(|(kind, chips)| Side { kind, chips, pays: kind.pays(cards, &dealer) }).collect();
                // As the site counts it: the side bets are in what it says.
                let beside: i64 = mine.sides.iter().map(|s| s.gain()).sum();
                mine.gain = mine.gain.map(|gain| gain + beside);
            }
        }
        if state.starts_with("win-") {
            let mine = &answer.seats[2];
            let staked = mine.hands.iter().map(|h| if h.doubled { 400 } else { 200 }).sum::<u32>() + mine.sides.iter().map(|s| s.chips).sum::<u32>();
            let back = u32::try_from(i64::from(staked) + mine.gain.unwrap_or(0)).unwrap_or(0);
            answer.owed = vec![Settled { round: DONE, staked, back, bonus: false, at: 0, staked_halves: 0, back_halves: 0 }];
        }
        answer
    }

    /// The table in `state` (one of `STATES`), with these friends' keys.
    pub fn new(state: &str, friends: &[String]) -> Site {
        let off = state == "off";
        let site = Mutex::new(table(state, friends));
        Arc::new(move |question| {
            if off {
                return Err(Problem::SiteOff);
            }
            let mut table = site.lock().unwrap_or_else(|e| e.into_inner());
            match question {
                Ok(had) => {
                    if had == Some(table.rev) {
                        drop(table);
                        thread::sleep(Duration::from_millis(500));
                        table = site.lock().unwrap_or_else(|e| e.into_inner());
                    }
                }
                Err(ask) => {
                    say(&mut table, ask);
                    table.rev += 1;
                }
            }
            Ok(table.clone())
        })
    }

    fn say(table: &mut Answer, ask: Ask) {
        if let Ask::Sit { seat } = ask {
            let free = |c: &Chair| c.key.is_empty() || c.show;
            if let Some(i) = table.me {
                table.seats[i].away = false;
            } else if let Some(i) = seat.or_else(|| table.seats.iter().position(free)) {
                table.seats[i] = Chair { key: "me".into(), ..Chair::default() };
                table.me = Some(i);
            }
            return;
        }
        if let Ask::Got { round } = ask {
            table.owed.retain(|s| s.round != round);
        }
        let betting = table.phase == Phase::Betting;
        let now = table.round;
        let Some(chair) = table.me.and_then(|i| table.seats.get_mut(i)) else { return };
        match ask {
            Ask::Bet { round, amount, fun, .. } if betting && round == now && chair.bet == 0 => {
                (chair.bet, chair.fun) = (amount, fun);
                if table.left_ms == 0 {
                    table.left_ms = BET_SECS * 1000;
                }
            }
            Ask::Pick { round, .. } if !betting && round == now => chair.ready = true,
            Ask::Leave => chair.away = true,
            Ask::React { what } => chair.reaction = Some(Reaction { what, n: chair.reaction.map_or(1, |r| r.n + 1) }),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    fn rev(rev: u64) -> Answer {
        Answer { word: Word::Ok, rev, ..Answer::default() }
    }

    /// A picture of the fake site never says "won" under a hand that didn't.
    #[test]
    fn the_fake_sites_results_agree_with_its_cards() {
        use banada_core::blackjack::{natural, total, Outcome};
        let mut wrong = Vec::new();
        for state in ["over", "bonus", "win-huge", "win-flip", "win-rare", "win-blackjack"] {
            let answer = fake::table(state, &[]);
            if !answer.over {
                continue;
            }
            let dealer = total(&answer.walrus).0;
            for (seat, chair) in answer.seats.iter().enumerate() {
                for hand in &chair.hands {
                    let (mine, all) = (total(&hand.cards).0, hand.cards.len());
                    let due = match () {
                        _ if mine > 21 => Outcome::Bust,
                        _ if natural(&hand.cards) && chair.hands.len() == 1 && !natural(&answer.walrus) => Outcome::Blackjack,
                        _ if dealer > 21 || mine > dealer => Outcome::Win,
                        _ if mine == dealer => Outcome::Push,
                        _ => Outcome::Lose,
                    };
                    if hand.outcome != Some(due) {
                        wrong.push(format!("{state} seat {seat}: {mine} of {all} against {dealer} said {:?}", hand.outcome));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    fn settle(service: &mut Service) {
        for _ in 0..1000 {
            service.hear();
            if service.idle() {
                return;
            }
            thread::sleep(Duration::from_millis(5));
        }
        panic!("no answer");
    }

    #[test]
    fn the_sites_answers_are_read() {
        assert_eq!(read_answer(200, br#"{"word":"ok","rev":4}"#).map(|a| a.rev), Ok(4));
        assert_eq!(read_answer(200, br#"{"word":"no_card"}"#), Err(Problem::NoCard));
        assert_eq!(read_answer(200, b"nonsense"), Err(Problem::Trouble));
        assert_eq!(read_answer(404, b""), Err(Problem::TooOld));
        assert_eq!(read_answer(530, b""), Err(Problem::SiteOff));
    }

    #[test]
    fn the_newest_revision_wins() {
        let mut service = Service::with(Arc::new(|_| Err(Problem::Trouble)));
        service.accept(rev(5), 2);
        // An older question's older answer changes nothing.
        service.fresh = None;
        service.accept(rev(3), 1);
        assert_eq!((service.answer().map(|a| a.rev), service.take_fresh()), (Some(5), None));
        // A later question's does: the site started over.
        service.accept(rev(3), 3);
        assert_eq!(service.answer().map(|a| a.rev), Some(3));
    }

    #[test]
    fn a_lost_bet_is_only_missed_by_a_later_question() {
        let asked = Arc::new(Mutex::new(Vec::new()));
        let heard = asked.clone();
        let mut service = Service::with(Arc::new(move |question| {
            heard.lock().unwrap().push(question);
            match question {
                Err(_) => Err(Problem::SiteOff),
                Ok(_) => Ok(rev(1)),
            }
        }));
        let bet = Ask::Bet { round: 1, amount: 5, fun: false, salt: 0, unit: Default::default(), sides: [0; 3], third: None, halves: false };
        // A question out before the bet failed says nothing about it.
        service.asked = 1;
        service.send(bet);
        service.send(bet);
        assert!(service.posting());
        service.go(false, false, || {});
        settle(&mut service);
        assert_eq!(*asked.lock().unwrap(), [Err(bet)], "sent once");
        assert_eq!((service.problem(), service.posting()), (Some(Problem::SiteOff), false));
        service.accept(rev(1), 2);
        assert_eq!(service.take_fresh(), Some(false));
        service.accept(rev(1), 3);
        assert_eq!(service.take_fresh(), Some(true));
    }

    #[test]
    fn failures_back_off_and_a_held_table_is_looked_at_now_and_then() {
        let mut service = Service::with(Arc::new(|_| Err(Problem::SiteOff)));
        for wait in [2, 5, 15, 15] {
            service.next = Instant::now();
            service.go(false, true, || {});
            settle(&mut service);
            let pause = service.next.saturating_duration_since(Instant::now());
            assert!(pause > Duration::from_secs(wait - 1) && pause <= Duration::from_secs(wait), "{wait}: {pause:?}");
        }
        assert_eq!(service.go(false, false, || {}), None, "nothing held, nothing asked");
    }
}
