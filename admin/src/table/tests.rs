use std::{cell::RefCell, collections::VecDeque, fs};

use banada_core::{
    blackjack::{Card, Outcome},
    fair::{check, dealt_in, replay, Promise},
    table::parse_answer,
    update::to_hex,
};

use super::*;
use banada_core::blackjack::SideKind;

thread_local! {
    static RIGGED: RefCell<VecDeque<u64>> = RefCell::default();
    static NEXT: RefCell<u64> = const { RefCell::new(1) };
}

/// What `rig` left, else numbers nobody would mistake for anything.
fn dice() -> u64 {
    RIGGED.with(|r| r.borrow_mut().pop_front()).unwrap_or_else(|| {
        NEXT.with(|n| {
            let mut n = n.borrow_mut();
            *n += 1;
            7_000_000_000_000 + *n * 0x9e37_79b9
        })
    })
}

/// A seed whose shoe starts with cards of these values (1 an ace).
fn seed(values: &[u32]) -> u64 {
    (1..).find(|s| {
        let mut shoe = Table::shuffled(*s);
        values.iter().all(|v| shoe.draw().value() == *v)
    })
    .unwrap_or(1)
}

/// The next deal's shoes: one that gives nobody a blackjack, and the
/// Walrus's (the open card first). Lay other cards with `Night::lay`.
fn rig(walrus: &[u32]) {
    let dull = (1..).find(|s| {
        let mut shoe = Table::shuffled(*s);
        (0..SEATS).all(|_| !rules::natural(&[shoe.draw(), shoe.draw()]))
    });
    let both = [dull.unwrap_or(1), seed(walrus)];
    RIGGED.with(|r| *r.borrow_mut() = both.into_iter().collect());
}

/// Cards of these values.
fn cards(values: &[u32]) -> Vec<Card> {
    values.iter().map(|v| Card(*v as u8 - 1)).collect()
}

const T: u64 = 1_800_000_000_000;

struct Night {
    game: Game,
    now: u64,
}

impl Night {
    /// These friends may sit; nobody has yet.
    fn of(keys: &[&str]) -> Night {
        let mut game = Game::new(Owed::new(), 1, dice, || None);
        game.set_friends(keys.iter().map(|k| ((*k).to_owned(), format!("key-{k}"))).collect());
        Night { game, now: T }
    }

    /// These friends, in seats 0, 1, ... and nobody else.
    fn seated(keys: &[&str]) -> Night {
        let mut night = Night::of(keys);
        // All at once, before anyone's buddy can fill a seat for show.
        for (i, key) in keys.iter().enumerate() {
            night.game.act(key, Ask::Sit { seat: Some(i) }, night.now);
        }
        night.game.tick(night.now);
        night
    }

    /// Swap the cards just dealt to a seat.
    fn lay(&mut self, seat: usize, values: &[u32]) {
        let round = self.game.places[seat].spot.as_mut().unwrap().table.round.as_mut().unwrap();
        round.hands[0].cards = cards(values);
    }

    /// What the seats draw next.
    fn next(&mut self, values: &[u32]) {
        self.game.shoe = Table::shuffled(seed(values));
    }

    fn ask(&mut self, key: &str, ask: Ask) -> Answer {
        self.game.tick(self.now);
        self.game.seen(key, key, self.now);
        self.game.act(key, ask, self.now);
        self.game.tick(self.now);
        self.game.answer(key, self.now)
    }

    fn look(&mut self, key: &str) -> Answer {
        self.ask(key, Ask::Look)
    }

    /// Time passes, with these still asking every few seconds.
    fn wait(&mut self, ms: u64, here: &[&str]) {
        let end = self.now + ms;
        while self.now < end {
            self.now = end.min(self.now + 5000);
            for key in here {
                self.look(key);
            }
        }
    }

    fn bet_as(&mut self, key: &str, amount: u32, fun: bool) -> Answer {
        let round = self.look(key).round;
        self.ask(key, Ask::Bet { round, amount, fun, salt: 0, unit: Default::default(), sides: [0; 3], third: None, halves: false })
    }

    fn bet(&mut self, key: &str, amount: u32) -> Answer {
        self.bet_as(key, amount, false)
    }

    fn pick(&mut self, key: &str, play: Play) -> Answer {
        let now = self.look(key);
        self.ask(key, Ask::Pick { round: now.round, beat: now.beat, play })
    }

    /// Everyone stands (and declines) until the round is over.
    fn finish(&mut self, keys: &[&str]) -> Answer {
        for _ in 0..50 {
            let now = self.look(keys[0]);
            if now.phase == Phase::Betting {
                return now;
            }
            for key in keys {
                let play = if self.look(key).phase == Phase::Asking { Play::Decline } else { Play::Stand };
                self.pick(key, play);
            }
        }
        panic!("the round goes on");
    }
}

fn values(cards: &[Card]) -> Vec<u32> {
    cards.iter().map(|c| c.value()).collect()
}

fn mine(answer: &Answer) -> &Chair {
    answer.mine().unwrap()
}

fn hand(chair: &Chair, i: usize) -> Vec<u32> {
    values(&chair.hands[i].cards)
}

fn owed(answer: &Answer) -> Vec<(u32, u32, bool)> {
    answer.owed.iter().map(|s| (s.staked, s.back, s.bonus)).collect()
}

#[test]
fn a_round_of_two_from_the_bets_to_the_money() {
    let mut night = Night::seated(&["a", "b"]);
    let before = night.look("a");
    assert_eq!((before.phase, before.left_ms, before.me, before.over), (Phase::Betting, 0, Some(0), false));
    let first = night.bet("a", 20);
    assert_eq!((first.phase, first.left_ms, mine(&first).bet, first.round), (Phase::Betting, BET_SECS * 1000, 20, before.round));
    // The last bet closes it at once. Seat 1 is dealt first.
    rig(&[10, 7]);
    night.bet("b", 50);
    night.lay(1, &[10, 9]);
    night.lay(0, &[10, 8]);
    let dealt = night.look("b");
    assert_eq!((dealt.phase, dealt.beat, dealt.over, dealt.round), (Phase::Picking, 1, false, before.round));
    assert_eq!((hand(&dealt.seats[1], 0), hand(&dealt.seats[0], 0)), (vec![10, 9], vec![10, 8]));
    // Six cards to lay, and the hidden one isn't told.
    assert_eq!(dealt.left_ms, PICK_SECS * 1000 + 6 * CARD_MS);
    assert_eq!(values(&dealt.walrus), [10]);
    let picked = night.pick("a", Play::Stand);
    assert!(picked.seats[0].ready && !picked.seats[1].ready);
    let other = night.look("b");
    let text = serde_json::to_string(&other).unwrap();
    assert!(!text.contains("stand") && !text.contains("outcome\":\"") && other.seats[0].ready, "{text}");
    // The same again, and another pick, change nothing.
    let rev = picked.rev;
    assert_eq!(night.pick("a", Play::Stand).rev, rev);
    assert_eq!(night.pick("a", Play::Hit).rev, rev);
    let done = night.pick("b", Play::Stand);
    assert_eq!((done.phase, done.over, values(&done.walrus), done.left_ms), (Phase::Betting, true, vec![10, 7], 0));
    assert_ne!(done.round, before.round);
    assert_eq!((done.seats[0].gain, done.seats[1].gain), (Some(20), Some(50)));
    assert_eq!((done.seats[0].past_bet, done.seats[0].bet, done.bonus), (20, 0, true));
    assert_eq!(owed(&done), [(50, 100, true)]);
    assert_eq!(done.owed[0].round, before.round);
    let a = night.look("a");
    assert_eq!(owed(&a), [(20, 40, true)]);
    assert!(night.ask("a", Ask::Got { round: before.round }).owed.is_empty());
    assert_eq!(owed(&night.look("b")).len(), 1, "mine only");
    // The next clock waits for the Walrus's two cards to be laid and the
    // result to be seen, however quick the first bet.
    assert_eq!(night.bet("a", 5).left_ms, BET_SECS * 1000 + 2 * WALRUS_MS + RESULT_MS);
}

#[test]
fn no_seed_is_ever_told_and_five_see_the_same_walrus() {
    let keys = ["a", "b", "c", "d", "e"];
    let mut night = Night::seated(&keys);
    let shoe = 6_111_222_333_444_555;
    let walrus = 6_999_888_777_666_555;
    for key in &keys[..4] {
        night.bet(key, 10);
    }
    RIGGED.with(|r| *r.borrow_mut() = [shoe, walrus].into_iter().collect());
    let mut now = night.bet("e", 10);
    // Seat 4 gets the shoe's first cards, then 3, and so on.
    let mut order = Table::shuffled(shoe);
    for seat in now.seats.iter().rev() {
        assert_eq!(seat.hands[0].cards, [order.draw(), order.draw()]);
    }
    let up = Table::shuffled(walrus).draw();
    for _ in 0..30 {
        let text = serde_json::to_string(&now).unwrap();
        assert!(!text.contains(&shoe.to_string()) && !text.contains(&walrus.to_string()), "{text}");
        assert_eq!(parse_answer(text.as_bytes()).unwrap(), now);
        if now.over {
            break;
        }
        assert_eq!(now.walrus, [up]);
        assert!(now.seats.iter().all(|c| c.gain.is_none() && c.hands.iter().all(|h| matches!(h.outcome, None | Some(Outcome::Bust)))));
        for key in keys {
            let play = if now.phase == Phase::Asking { Play::Decline } else { Play::Hit };
            now = night.pick(key, play);
        }
    }
    assert!(now.over);
    // The Walrus's cards are his shoe's, in order.
    let mut his = Table::shuffled(walrus);
    assert!(now.walrus.iter().all(|c| *c == his.draw()));
    for key in keys {
        assert_eq!(night.look(key).walrus, now.walrus);
    }
    // Every seat was played against those very cards.
    for place in &night.game.places {
        let dealer = &place.spot.as_ref().unwrap().table.round.as_ref().unwrap().dealer;
        assert_eq!(dealer[..], now.walrus[..dealer.len()]);
    }
}

#[test]
fn no_answer_in_time_takes_the_default_and_three_rounds_without_a_bet_the_seat() {
    let mut night = Night::seated(&["a", "b", "c"]);
    night.bet("a", 10);
    night.wait(BET_SECS * 1000 - 1, &["a", "b", "c"]);
    assert_eq!(night.look("a").phase, Phase::Betting);
    // Eleven hits, whoever didn't bet sits this one out.
    rig(&[10, 7]);
    night.wait(1, &["a"]);
    night.lay(0, &[5, 6]);
    night.next(&[2]);
    let now = night.look("b");
    assert_eq!((now.phase, hand(&now.seats[0], 0), now.seats[1].hands.len()), (Phase::Picking, vec![5, 6], 0));
    night.wait(now.left_ms, &["a", "b", "c"]);
    let now = night.look("a");
    assert_eq!((now.phase, now.beat, hand(mine(&now), 0)), (Phase::Picking, 2, vec![5, 6, 2]));
    // Thirteen stands. The hit's card is given time.
    night.wait(now.left_ms, &["a", "b", "c"]);
    let done = night.look("a");
    assert_eq!((done.phase, done.over, hand(mine(&done), 0)), (Phase::Betting, true, vec![5, 6, 2]));
    for round in 2..=3 {
        assert_eq!(night.look("b").me, Some(1), "{round}");
        night.bet("a", 10);
        night.wait(BET_SECS * 1000 + 2 * WALRUS_MS + RESULT_MS + 1000, &["a", "b", "c"]);
        night.finish(&["a"]);
    }
    assert_eq!((night.look("b").me, night.look("c").me), (None, None));
    // Their buddies are still there, for show.
    assert!(night.look("a").seats[1..3].iter().all(|c| c.show));
}

#[test]
fn someone_away_is_not_waited_for_and_loses_the_seat_after_the_round() {
    let mut night = Night::seated(&["a", "b"]);
    night.bet("a", 10);
    rig(&[10, 7]);
    let dealt = night.bet("b", 10);
    night.lay(1, &[10, 10]);
    night.lay(0, &[5, 6]);
    night.pick("a", Play::Stand);
    // `b` is quiet: at 45 seconds the clock isn't theirs to run out.
    assert_eq!(night.look("a").beat, 1);
    night.wait(dealt.left_ms, &["a"]);
    let now = night.look("a");
    assert_eq!(hand(&now.seats[1], 0), [10, 10]);
    night.finish(&["a"]);
    night.wait(AWAY_SECS * 1000, &["a"]);
    let now = night.look("a");
    assert!(now.seats[1].gone && now.seats[1].away && now.seats[1].key == "key-b", "{:?}", now.seats[1]);
    // Back: the result is waiting, the seat isn't held.
    let back = night.look("b");
    assert_eq!((back.me, owed(&back)), (None, vec![(10, 20, false)]));

    // Leaving in a round: by default, at once, and the seat goes after it.
    let mut night = Night::seated(&["a", "b"]);
    night.bet("a", 10);
    rig(&[10, 7]);
    night.bet("b", 10);
    night.lay(1, &[10, 2]);
    night.lay(0, &[2, 3]);
    let left = night.ask("b", Ask::Leave);
    assert!(left.beat == 1 && left.seats[1].away && !left.seats[1].ready);
    // `a` is the last one waited for.
    night.next(&[2]);
    let now = night.pick("a", Play::Hit);
    assert!(now.beat == 2 && now.seats[1].hands[0].done, "{now:?}");
    let done = night.finish(&["a"]);
    assert!(done.seats[1].gone);
    // Without a bet, the seat is free at once.
    let mut night = Night::seated(&["a", "b"]);
    night.bet("a", 10);
    let now = night.ask("b", Ask::Leave);
    // Their buddy stays on, for show.
    assert!((now.phase != Phase::Betting || now.over) && now.me.is_none(), "{now:?}");
    assert!(now.seats.iter().any(|c| c.show && c.key == "key-b"));
}

#[test]
fn stale_and_repeated_bets_and_picks_change_nothing() {
    let mut night = Night::seated(&["a", "b"]);
    let round = night.look("a").round;
    let rev = night.look("a").rev;
    for bad in [
        Ask::Bet { round: round + 1, amount: 10, fun: false, salt: 0, unit: Default::default(), sides: [0; 3], third: None, halves: false },
        Ask::Bet { round, amount: 4, fun: false, salt: 0, unit: Default::default(), sides: [0; 3], third: None, halves: false },
        Ask::Bet { round, amount: 201, fun: true, salt: 0, unit: Default::default(), sides: [0; 3], third: None, halves: false },
        Ask::Pick { round, beat: 0, play: Play::Hit },
        Ask::Got { round },
        Ask::Sit { seat: Some(3) },
    ] {
        assert_eq!(night.ask("a", bad).rev, rev, "{bad:?}");
    }
    let bet = night.ask("a", Ask::Bet { round, amount: 10, fun: false, salt: 0, unit: Default::default(), sides: [0; 3], third: None, halves: false });
    let again = night.ask("a", Ask::Bet { round, amount: 200, fun: true, salt: 0, unit: Default::default(), sides: [0; 3], third: None, halves: false });
    assert_eq!((again.rev, mine(&again).bet, mine(&again).fun), (bet.rev, 10, false));
    rig(&[10, 7]);
    let dealt = night.bet("b", 10);
    night.lay(1, &[10, 2]);
    night.lay(0, &[10, 2]);
    for bad in [
        Ask::Pick { round: round + 1, beat: 1, play: Play::Hit },
        Ask::Pick { round, beat: 2, play: Play::Hit },
        Ask::Pick { round, beat: 1, play: Play::Deal(10) },
        Ask::Pick { round, beat: 1, play: Play::Split },
        Ask::Pick { round, beat: 1, play: Play::Insure },
        Ask::Bet { round, amount: 10, fun: false, salt: 0, unit: Default::default(), sides: [0; 3], third: None, halves: false },
    ] {
        assert_eq!(night.ask("a", bad).rev, dealt.rev, "{bad:?}");
    }
    let hit = Ask::Pick { round, beat: 1, play: Play::Hit };
    night.ask("a", hit);
    night.next(&[3, 3]);
    night.ask("b", hit);
    // Beat 1's hit, late, isn't beat 2's.
    let late = night.ask("a", hit);
    assert_eq!((late.beat, mine(&late).hands[0].cards.len(), mine(&late).ready), (2, 3, false));
}

#[test]
fn side_bets_are_taken_with_the_bet_settled_once_and_only_their_own_to_see() {
    rig(&[10, 7]);
    let mut night = Night::seated(&["a", "b"]);
    let round = night.look("a").round;
    let third = Some(SideKind::third_at(night.now / 1000));
    let ask = |sides, fun| Ask::Bet { round, amount: 10, fun, salt: 0, unit: Default::default(), sides, third, halves: false };
    // Outside 5 to 25 chips nothing is put down at all.
    assert_eq!(mine(&night.ask("a", ask([4, 0, 0], false))).bet, 0);
    assert_eq!(mine(&night.ask("a", ask([0, 26, 0], false))).bet, 0);
    let down = night.ask("a", ask([5, 0, 25], false));
    assert!(down.side_bets);
    assert_eq!(mine(&down).sides.iter().map(|s| (s.chips, s.pays)).collect::<Vec<_>>(), vec![(5, 0), (25, 0)]);
    // Nobody else hears of them, and a bet for fun has none.
    let other = night.ask("b", ask([5, 5, 5], true));
    assert!(mine(&other).sides.is_empty());
    assert!(other.seats.iter().filter(|c| !c.you).all(|c| c.sides.is_empty()));
    let over = night.finish(&["a", "b"]);
    let a = night.look("a");
    let settled = a.owed.iter().find(|s| s.round == round).unwrap();
    let sides = &mine(&a).sides;
    assert_eq!(settled.staked, 10 + 30, "{over:?}");
    let beside: u32 = sides.iter().filter(|s| s.pays > 0).map(|s| s.chips * (s.pays + 1)).sum();
    assert!(settled.back >= beside);
    assert_eq!(mine(&a).gain, Some(i64::from(settled.back) - i64::from(settled.staked)));
}

/// The time in the week `weeks` after the first King's Bounty.
fn week(weeks: u64) -> u64 {
    (rules::FIRST_WEEK + weeks * 7 * 86_400 + 3600) * 1000
}

#[test]
fn chips_for_another_weeks_bet_take_nothing() {
    let mut night = Night::seated(&["a"]);
    night.now = week(1);
    let now = night.look("a");
    assert_eq!(now.third, Some(SideKind::Bust));
    let ask = |sides, third| Ask::Bet { round: now.round, amount: 10, fun: false, salt: 0, unit: Default::default(), sides, third, halves: false };
    // An app from before the weeks, and one that showed last week's.
    assert_eq!(mine(&night.ask("a", ask([0, 0, 5], None))).bet, 0);
    assert_eq!(mine(&night.ask("a", ask([0, 0, 5], Some(SideKind::Bounty)))).bet, 0);
    assert_eq!(mine(&night.ask("a", ask([5, 0, 5], Some(SideKind::Bust)))).bet, 10);
}

#[test]
fn a_bust_bet_says_nothing_of_his_hand_while_others_still_play() {
    // He has a 16 and draws a ten.
    rig(&[10, 6, 10]);
    let mut night = Night::seated(&["a", "b"]);
    night.now = week(1);
    let round = night.look("a").round;
    let ask = |sides| Ask::Bet { round, amount: 10, fun: false, salt: 0, unit: Default::default(), sides, third: Some(SideKind::Bust), halves: false };
    night.next(&[5, 5, 9, 9]);
    night.ask("a", ask([0, 0, 5]));
    night.ask("b", ask([0; 3]));
    night.wait(BET_SECS * 1000, &["a", "b"]);
    let now = night.pick("a", Play::Stand);
    let after = if now.phase == Phase::Picking { night.wait(now.left_ms.min(1), &["a", "b"]); night.look("a") } else { now };
    assert!(!after.over, "b is still playing");
    assert_eq!(mine(&after).sides[0].pays, 0);
}

#[test]
fn a_bust_bet_replays_and_the_walrus_draws_it_out() {
    rig(&[10, 6, 10]);
    let mut night = Night::seated(&["a"]);
    night.game = Game::new(Owed::new(), 1, dice, drawn);
    night.game.set_friends([("a".to_owned(), "key-a".to_owned())].into());
    night.now = week(1);
    let before = night.ask("a", Ask::Sit { seat: Some(0) });
    let ask = Ask::Bet { round: before.round, amount: 10, fun: false, salt: 0, unit: Default::default(), sides: [0, 0, 5], third: Some(SideKind::Bust), halves: false };
    let bet = night.ask("a", ask);
    let done = if bet.over { bet } else { night.finish(&["a"]) };
    // An app from before sees no proof, not one it would call wrong.
    assert_eq!(done.proof, None);
    let proof = done.opened().cloned().unwrap();
    assert!(proof.seats.iter().any(|s| s.bust), "{proof:?}");
    let promise = Promise { round: before.round, seal: before.seal.unwrap(), seat: 0, bet: 10, salt: 0 };
    assert_eq!(check(&promise, &proof, &done), Ok(()));
    let settled = done.owed.iter().find(|s| s.round == before.round).unwrap();
    let side = mine(&done).sides[0];
    let dealer = &done.walrus;
    assert!(rules::total(dealer).0 >= 17, "{dealer:?}");
    assert_eq!(side.pays, SideKind::Bust.pays([dealer[0]; 2], dealer));
    assert_eq!(settled.staked, 15);
}

#[test]
fn insurance_and_even_money_are_answered_before_anything_shows() {
    let mut night = Night::seated(&["a", "b"]);
    night.bet("a", 20);
    // `b` has a blackjack, `a` 19, and the Walrus has one too.
    rig(&[1, 10]);
    night.bet("b", 10);
    night.lay(1, &[1, 10]);
    night.lay(0, &[10, 9]);
    let dealt = night.look("a");
    assert_eq!((dealt.phase, dealt.beat, dealt.left_ms), (Phase::Asking, 0, ASK_SECS * 1000 + 6 * CARD_MS));
    assert!(dealt.seats.iter().take(2).all(|c| c.asks && c.hands.iter().all(|h| !h.done && h.outcome.is_none())));
    let b = night.look("b");
    assert!(mine(&b).asks && b.can(Play::EvenMoney, 0) && !b.can(Play::Insure, 100));
    assert!(dealt.can(Play::Insure, 10) && !dealt.can(Play::Insure, 9));
    let one = night.pick("a", Play::Insure);
    assert!(one.phase == Phase::Asking && mine(&one).ready && mine(&one).insured == 0 && !one.seats[0].hands[0].done);
    let done = night.pick("b", Play::EvenMoney);
    assert_eq!((done.phase, values(&done.walrus)), (Phase::Betting, vec![1, 10]));
    assert_eq!((done.seats[0].insured, done.seats[0].gain, done.seats[1].gain), (10, Some(0), Some(10)));
    assert_eq!(owed(&night.look("a")), [(30, 30, false)]);
    assert_eq!(owed(&night.look("b")), [(10, 20, false)]);

    // No blackjack under it: declined by default, and then they pick.
    let mut night = Night::seated(&["a"]);
    rig(&[1, 7]);
    let dealt = night.bet("a", 20);
    assert_eq!(dealt.phase, Phase::Asking);
    night.wait(dealt.left_ms, &["a"]);
    let now = night.look("a");
    assert_eq!((now.phase, now.beat, mine(&now).asks, mine(&now).insured), (Phase::Picking, 1, false, 0));
}

#[test]
fn a_split_seat_plays_its_hands_one_beat_at_a_time() {
    let mut night = Night::seated(&["a", "b"]);
    night.bet("a", 10);
    // `b` (seat 1, first): ten and nine. `a`: two eights, then a two and a
    // three on the split, and the double draws a ten.
    rig(&[10, 7]);
    night.bet("b", 10);
    night.lay(1, &[10, 9]);
    night.lay(0, &[8, 8]);
    night.next(&[2, 3]);
    let dealt = night.look("b");
    assert!(dealt.seats[0].hands.len() == 1 && night.look("a").can(Play::Split, 10));
    night.pick("b", Play::Stand);
    let split = night.pick("a", Play::Split);
    assert_eq!((split.beat, hand(mine(&split), 0), hand(mine(&split), 1), mine(&split).active()), (2, vec![8, 2], vec![8, 3], Some(0)));
    night.next(&[10]);
    let doubled = night.pick("a", Play::Double);
    assert_eq!((doubled.beat, hand(mine(&doubled), 0), mine(&doubled).active()), (3, vec![8, 2, 10], Some(1)));
    let done = night.pick("a", Play::Stand);
    assert_eq!((done.phase, mine(&done).gain), (Phase::Betting, Some(10)));
    assert_eq!(owed(&done), [(30, 40, true)]);
}

#[test]
fn the_bonus_wants_two_who_bet_and_both_ahead() {
    // One friend alone, ahead.
    let mut night = Night::seated(&["a"]);
    rig(&[10, 7]);
    night.bet("a", 10);
    night.lay(0, &[10, 9]);
    let done = night.finish(&["a"]);
    assert!(!done.bonus && owed(&done) == [(10, 20, false)]);
    // Two ahead, one for fun: chips get the bonus and nothing else.
    let mut night = Night::seated(&["a", "b"]);
    night.bet("a", 10);
    rig(&[10, 7]);
    night.bet_as("b", 100, true);
    night.lay(1, &[10, 9]);
    night.lay(0, &[10, 9]);
    let done = night.finish(&["a", "b"]);
    assert!(done.bonus);
    assert_eq!(owed(&night.look("a")), [(10, 20, true)]);
    assert_eq!(owed(&night.look("b")), [(0, 0, true)]);
    // One of them only draws level.
    let mut night = Night::seated(&["a", "b"]);
    night.bet("a", 10);
    rig(&[10, 7]);
    night.bet_as("b", 100, true);
    night.lay(1, &[10, 7]);
    night.lay(0, &[10, 9]);
    let done = night.finish(&["a", "b"]);
    assert!(!done.bonus && night.look("b").owed.is_empty() && owed(&night.look("a")) == [(10, 20, false)]);
}

#[test]
fn buddies_there_for_show_play_to_seventeen_and_make_way() {
    let mut night = Night::of(&["a", "b", "c", "d", "e", "f"]);
    let watching = night.look("a");
    assert!(watching.me.is_none() && watching.seats.iter().all(|c| c.show && c.bet == 0));
    assert!(watching.seats.iter().all(|c| c.you == (c.key == "key-a")));
    // Their own buddy's seat is theirs.
    let own = watching.seats.iter().position(|c| c.key == "key-a").unwrap_or(0);
    let sat = night.ask("a", Ask::Sit { seat: None });
    assert_eq!((sat.me, sat.seats.iter().filter(|c| c.key == "key-a").count()), (Some(own), 1));
    let sat = night.ask("f", Ask::Sit { seat: None });
    let f = sat.me.unwrap();
    assert!(f != own && !sat.seats[f].show);
    // A friend's seat is not to be had.
    let rev = night.look("b").rev;
    assert_eq!(night.ask("b", Ask::Sit { seat: Some(own) }).rev, rev);
    // A show seat is neither waited for, asked, nor counted.
    night.bet("a", 10);
    rig(&[10, 7]);
    let dealt = night.bet("f", 10);
    assert_ne!(dealt.phase, Phase::Betting);
    assert!(dealt.seats.iter().all(|c| !c.hands.is_empty()));
    let done = night.finish(&["a", "f"]);
    for chair in done.seats.iter().filter(|c| c.show) {
        let total = chair.hands[0].total();
        assert!(total >= 17 || chair.hands[0].outcome == Some(Outcome::Lose), "{total}");
        assert!(chair.gain.is_none() && chair.past_bet == 0);
    }
    // Mid-round too, the seat is given up at once.
    let mut night = Night::of(&["a", "b", "c", "d", "e", "f"]);
    night.ask("a", Ask::Sit { seat: None });
    rig(&[10, 7]);
    assert_eq!(night.bet("a", 10).phase, Phase::Picking);
    let now = night.ask("f", Ask::Sit { seat: None });
    assert!(now.me.is_some() && now.seats[now.me.unwrap()].hands.is_empty() && !now.seats[now.me.unwrap()].show);
}

#[test]
fn only_friends_with_a_card_and_those_who_stop_being_one_lose_the_seat() {
    let mut night = Night::seated(&["a", "b"]);
    let stranger = night.ask("x", Ask::Sit { seat: None });
    assert_eq!(stranger, Answer { word: Word::NoCard, ..Answer::default() });
    night.bet("a", 10);
    rig(&[10, 7]);
    night.bet("b", 10);
    // `b` is blocked: the round goes on for them by default.
    night.game.set_friends([("a".to_owned(), "key-a".to_owned())].into());
    night.pick("a", Play::Stand);
    let done = night.finish(&["a"]);
    assert!(done.over && done.seats[1].gone && done.seats[1].key.is_empty(), "{:?}", done.seats[1]);
    assert_eq!(night.look("b").word, Word::NoCard);
}

#[test]
fn reactions_wait_their_turn_and_fade() {
    let mut night = Night::seated(&["a"]);
    let cheer = night.ask("a", Ask::React { what: Emote::Cheer });
    let n = mine(&cheer).reaction.unwrap().n;
    assert_eq!(night.ask("a", Ask::React { what: Emote::Gasp }).rev, cheer.rev);
    night.now += REACT_EVERY_MS;
    let gasp = night.ask("a", Ask::React { what: Emote::Gasp });
    assert_eq!(mine(&gasp).reaction, Some(Reaction { what: Emote::Gasp, n: n + 1 }));
    night.now += REACT_SHOW_MS;
    assert_eq!(mine(&night.look("a")).reaction, None);
}

#[test]
fn what_is_owed_is_kept_a_week_twenty_at_most_and_moves_with_a_sign_in() {
    let settled = |round, at| Settled { round, staked: 5, back: 0, bonus: false, at, staked_halves: 0, back_halves: 0 };
    let owed: Owed = [("pc".to_owned(), (1..=19).map(|r| settled(r, T / 1000)).collect())].into();
    let mut game = Game::new(owed, 1, dice, || None);
    game.set_friends([("account".to_owned(), "key".to_owned())].into());
    game.seen("account", "pc", T);
    assert_eq!(game.answer("account", T).owed.len(), 19);
    // Two more rounds: the oldest goes.
    let mut night = Night { game, now: T };
    night.ask("account", Ask::Sit { seat: None });
    for _ in 0..2 {
        night.bet("account", 5);
        night.finish(&["account"]);
    }
    let kept = night.look("account").owed;
    assert_eq!((kept.len(), kept[0].round), (OWED_KEPT, 2));
    assert!(night.game.answer("account", T + OWED_DAYS * 86_400_000 + 3_600_000).owed.is_empty());
}

#[test]
fn what_is_owed_outlives_a_restart_and_a_damaged_file_is_set_aside() {
    let dir = std::env::temp_dir().join(format!("banada-friends-table-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let owed: Owed = [("a".to_owned(), vec![Settled { round: 4, staked: 5, back: 10, bonus: false, at: 9, staked_halves: 0, back_halves: 0 }])].into();
    save_owed(&dir, &owed).unwrap();
    assert_eq!(read_owed(&dir).unwrap(), owed);
    fs::write(dir.join(FILE), b"{nonsense").unwrap();
    assert_eq!(read_owed(&dir).unwrap(), Owed::new());
    assert!(fs::read_dir(&dir).unwrap().filter_map(Result::ok).any(|f| f.file_name().to_string_lossy().starts_with("friends-table.damaged-")));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn what_is_owed_is_not_written_over_while_it_cant_be_read() {
    let dir = std::env::temp_dir().join(format!("banada-friends-table-locked-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join(FILE)).unwrap();
    let live = Live::open(&dir, || 5);
    assert!(!live.readable());
    // Let go of: a change before it is read again writes nothing.
    fs::remove_dir(dir.join(FILE)).unwrap();
    let owed: Owed = [("a".to_owned(), vec![Settled { round: 4, staked: 5, back: 10, bonus: false, at: 9, staked_halves: 0, back_halves: 0 }])].into();
    save_owed(&dir, &owed).unwrap();
    live.with(&mut live.locked(), |game| game.unsaved = true);
    assert_eq!(read_owed(&dir).unwrap(), owed);
    assert!(live.readable());
    assert_eq!(live.locked().owed, owed);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_held_question_wakes_for_a_change() {
    let dir = std::env::temp_dir().join(format!("banada-friends-table-live-{}", std::process::id()));
    let live = Live::open(&dir, || 5);
    let friends: Friends = [("a".to_owned(), "key-a".to_owned())].into();
    let stopping = AtomicBool::new(false);
    let had = live.ask("a", "a", friends.clone(), Ask::Look).rev;
    let start = Instant::now();
    let rang = std::thread::scope(|s| {
        let held = s.spawn(|| live.watch("a", "a", friends.clone(), Some(had), &stopping));
        std::thread::sleep(Duration::from_millis(300));
        live.ask("a", "a", friends.clone(), Ask::Sit { seat: None });
        held.join().unwrap()
    });
    assert!(rang.rev > had && rang.me.is_some() && start.elapsed() < Duration::from_secs(3));
    // The site stopping doesn't wait for it.
    let start = Instant::now();
    std::thread::scope(|s| {
        let held = s.spawn(|| live.watch("a", "a", friends.clone(), Some(rang.rev), &stopping));
        std::thread::sleep(Duration::from_millis(300));
        stopping.store(true, Ordering::SeqCst);
        held.join().unwrap();
    });
    assert!(start.elapsed() < Duration::from_secs(3));
    let _ = fs::remove_dir_all(&dir);
}

// ------------------------------------------------------------- The proof ---

thread_local! {
    /// Every secret drawn on this thread, newest last.
    static DRAWN: RefCell<Vec<[u8; 32]>> = const { RefCell::new(Vec::new()) };
}

/// Secrets that can be told apart, and looked for in what is sent.
fn drawn() -> Option<[u8; 32]> {
    DRAWN.with(|d| {
        let mut all = d.borrow_mut();
        let mut bytes = [0xc3; 32];
        bytes[..8].copy_from_slice(&(all.len() as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15).to_le_bytes());
        all.push(bytes);
        Some(bytes)
    })
}

/// splitmix64, so that a failure comes back the same.
struct Luck(u64);

impl Luck {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z ^ (z >> 31)) % n
    }
}

/// Friends coming, going, betting and playing at random, with what each app
/// would keep, and every answer looked through.
struct Evening {
    night: Night,
    luck: Luck,
    keys: [&'static str; 7],
    promises: [Option<Promise>; 7],
    /// The last round that was checked over as a whole.
    opened: u64,
    rounds: u32,
    checked: u32,
    /// The revision last looked through.
    rev: u64,
    seen: BTreeMap<&'static str, u32>,
}

impl Evening {
    fn new() -> Evening {
        let keys = ["a", "b", "c", "d", "e", "f", "g"];
        let mut night = Night::of(&keys);
        night.game = Game::new(Owed::new(), 1, dice, drawn);
        night.game.set_friends(Evening::friends(&keys, None));
        night.now = week(1);
        Evening { night, luck: Luck(21), keys, promises: [None; 7], opened: 0, rounds: 0, checked: 0, rev: 0, seen: BTreeMap::new() }
    }

    fn friends(keys: &[&str], without: Option<&str>) -> Friends {
        keys.iter().filter(|k| without != Some(**k)).map(|k| ((*k).to_owned(), format!("key-{k}"))).collect()
    }

    fn saw(&mut self, what: &'static str) {
        *self.seen.entry(what).or_default() += 1;
    }

    /// Everyone's answer as it stands: the secret of the round being played is
    /// in none of them, nor is a salt of it, and a round just over holds for
    /// all who bet.
    fn look_through(&mut self) {
        // Nothing to see that wasn't there before.
        if std::mem::replace(&mut self.rev, self.night.game.rev) == self.night.game.rev {
            return;
        }
        let secret = to_hex(&DRAWN.with(|d| d.borrow().last().copied()).unwrap());
        let proof = self.night.game.proof.clone();
        let fresh = proof.as_ref().filter(|p| p.round != self.opened);
        for i in 0..self.keys.len() {
            let answer = self.night.game.answer(self.keys[i], self.night.now);
            let text = serde_json::to_string(&answer).unwrap();
            assert!(!text.contains(&secret), "{text}");
            if answer.word != Word::Ok {
                continue;
            }
            if fresh.is_some() {
                assert_eq!(parse_answer(text.as_bytes()).unwrap(), answer);
            }
            assert_eq!(answer.seal, Some(Secret::new(DRAWN.with(|d| *d.borrow().last().unwrap())).seal(answer.round)));
            assert!(answer.opened().is_none_or(|p| p.round != answer.round));
            for s in &self.night.game.seated {
                let salt = s.salt.filter(|salt| *salt > 1000);
                assert!(salt.is_none_or(|salt| !text.contains(&salt.to_string())), "{text}");
            }
            let Some(proof) = fresh else { continue };
            let Some(promise) = self.promises[i].filter(|p| p.round == proof.round) else { continue };
            assert!(answer.over);
            self.promises[i] = None;
            // Blocked before the deal, or the seat taken since: nothing of theirs.
            if !dealt_in(&promise, &answer) {
                continue;
            }
            assert_eq!(check(&promise, answer.opened().unwrap(), &answer), Ok(()), "{promise:?} {answer:?}");
            self.checked += 1;
        }
        let Some(proof) = fresh else { return };
        self.opened = proof.round;
        self.rounds += 1;
        // Card for card what the site has there, and the Walrus's with it.
        let replayed = replay(proof).expect("replays");
        let mut removed = false;
        for (place, round) in self.night.game.places.iter().zip(&replayed.seats) {
            match &place.spot {
                Some(spot) => assert_eq!(spot.table.round.as_ref(), round.as_ref()),
                None => removed |= round.is_some(),
            }
        }
        if !removed {
            assert_eq!(replayed.walrus, self.night.game.walrus);
        }
        assert_eq!(to_hex(&DRAWN.with(|d| d.borrow()[d.borrow().len() - 2])), proof.secret);
        if removed {
            self.saw("seat taken mid-round");
        }
        if proof.seats.iter().any(|s| s.salt.is_none()) {
            self.saw("buddy for show");
        }
        for round in replayed.seats.iter().flatten() {
            if round.hands.len() > 1 {
                self.saw("split");
            }
            if round.insured > 0 {
                self.saw("insured");
            }
            if round.hands.iter().any(|h| h.doubled) {
                self.saw("doubled");
            }
            if round.hands.iter().any(|h| h.outcome == Some(Outcome::Surrender)) {
                self.saw("surrendered");
            }
            if round.hands.iter().any(|h| h.outcome == Some(Outcome::EvenMoney)) {
                self.saw("even money");
            }
        }
    }

    fn step(&mut self) {
        let i = self.luck.below(self.keys.len() as u64) as usize;
        let key = self.keys[i];
        let now = self.night.look(key);
        self.look_through();
        let mine = now.mine().cloned();
        match (self.luck.below(100), mine) {
            // Time passes with some of them quiet.
            (0..=5, _) => {
                let here: Vec<&str> = self.keys.iter().copied().filter(|_| self.luck.below(3) > 0).collect();
                let ms = 1000 + self.luck.below(60_000);
                let end = self.night.now + ms;
                while self.night.now < end {
                    self.night.now = end.min(self.night.now + 5000);
                    for key in &here {
                        self.night.look(key);
                        self.look_through();
                    }
                }
                self.saw("quiet");
            }
            (6, _) => {
                self.night.ask(key, Ask::Leave);
            }
            // Somebody stops being a friend for a moment.
            (7, _) => {
                let keys = self.keys;
                self.night.game.set_friends(Evening::friends(&keys, Some(key)));
                self.night.game.tick(self.night.now);
                self.look_through();
                self.night.game.set_friends(Evening::friends(&keys, None));
            }
            (_, None) => {
                let seat = (self.luck.below(2) == 0).then(|| self.luck.below(SEATS as u64) as usize);
                self.night.ask(key, Ask::Sit { seat });
            }
            (_, Some(chair)) if now.phase == Phase::Betting => {
                if chair.bet == 0 {
                    let amount = MIN_BET + self.luck.below(u64::from(MAX_BET - MIN_BET) + 1) as u32;
                    let salt = 1_000_000_000 + self.luck.below(u64::MAX / 2);
                    let fun = self.luck.below(4) == 0;
                    let seat = now.me.unwrap() as u8;
                    self.promises[i] = Some(Promise { round: now.round, seal: now.seal.unwrap(), seat, bet: amount, salt });
                    let beside = if self.luck.below(3) == 0 { MIN_BET } else { 0 };
                    self.night.ask(key, Ask::Bet { round: now.round, amount, fun, salt, unit: Default::default(), sides: [0, 0, beside], third: now.third, halves: false });
                }
            }
            (_, Some(chair)) => {
                let all = [Play::Hit, Play::Stand, Play::Double, Play::Split, Play::Insure, Play::Decline, Play::EvenMoney, Play::Surrender];
                let can: Vec<Play> = all.into_iter().filter(|p| now.can(*p, u32::MAX)).collect();
                if !chair.ready && !can.is_empty() {
                    // The rare ones often, so that they are seen enough.
                    let rare = can.iter().copied().find(|p| matches!(p, Play::Split | Play::EvenMoney));
                    let play = rare.filter(|_| self.luck.below(3) > 0).unwrap_or_else(|| can[self.luck.below(can.len() as u64) as usize]);
                    self.night.ask(key, Ask::Pick { round: now.round, beat: now.beat, play });
                }
            }
        }
        self.look_through();
        self.night.now += self.luck.below(1500);
    }
}

#[test]
fn thousands_of_rounds_replay_and_no_secret_shows_before_its_round_ends() {
    DRAWN.with(|d| d.borrow_mut().clear());
    let mut evening = Evening::new();
    for _ in 0..200_000 {
        if evening.rounds >= 2000 {
            break;
        }
        evening.step();
    }
    assert!(evening.rounds >= 2000, "{}", evening.rounds);
    assert!(evening.checked >= 4000, "{}", evening.checked);
    for what in ["split", "insured", "doubled", "surrendered", "even money", "buddy for show", "seat taken mid-round", "quiet"] {
        assert!(evening.seen.get(what).is_some_and(|n| *n >= 5), "{what}: {:?}", evening.seen);
    }
}

#[test]
fn a_round_is_sealed_before_the_bets_and_the_next_one_is_sealed_anew() {
    let mut night = Night::seated(&["a"]);
    night.game = Game::new(Owed::new(), 1, dice, drawn);
    night.game.set_friends([("a".to_owned(), "key-a".to_owned())].into());
    let before = night.ask("a", Ask::Sit { seat: Some(0) });
    let seal = before.seal.unwrap();
    assert_eq!(before.proof, None);
    let bet = night.ask("a", Ask::Bet { round: before.round, amount: 10, fun: false, salt: 0, unit: Default::default(), sides: [0; 3], third: None, halves: false });
    // An app from before the proof sends no salt: 0, and it still holds.
    let done = if bet.over { bet } else { night.finish(&["a"]) };
    let proof = done.proof.clone().unwrap();
    assert_eq!((proof.round, proof.seal), (before.round, seal));
    let promise = Promise { round: before.round, seal, seat: 0, bet: 10, salt: 0 };
    assert_eq!(check(&promise, &proof, &done), Ok(()));
    assert!(done.round != before.round && done.seal.is_some_and(|s| s != seal));
}

#[test]
fn without_random_numbers_nothing_is_sealed_or_claimed() {
    let mut night = Night::seated(&["a"]);
    night.bet("a", 10);
    let done = night.finish(&["a"]);
    assert!(done.over && done.seal.is_none() && done.proof.is_none());
    let text = serde_json::to_string(&done).unwrap();
    assert!(!text.contains("seal") && !text.contains("proof"), "{text}");
}

/// One bet of 25 a seat: `a`'s app can be paid half chips, `b`'s is from before.
fn odd_bets(night: &mut Night) {
    let round = night.look("a").round;
    for (key, halves) in [("a", true), ("b", false)] {
        night.ask(key, Ask::Bet { round, amount: 25, fun: false, salt: 0, unit: 10u32.into(), sides: [0; 3], third: None, halves });
    }
}

/// What was put down and what came back, counted in half chips.
fn exactly(answer: &Answer) -> (u32, u32) {
    let s = &answer.owed[0];
    (2 * s.staked + s.staked_halves, 2 * s.back + s.back_halves)
}

#[test]
fn a_blackjack_on_an_odd_bet_pays_the_half_chip_to_an_app_that_can_take_it() {
    let mut night = Night::seated(&["a", "b"]);
    rig(&[1, 7]);
    odd_bets(&mut night);
    night.lay(0, &[1, 10]);
    night.lay(1, &[1, 10]);
    night.pick("a", Play::Decline);
    let done = night.pick("b", Play::Decline);
    assert_eq!(done.phase, Phase::Betting);
    assert_eq!((done.seats[0].gain, done.seats[0].gain_chips, done.seats[0].gain_halves, done.seats[0].half), (Some(37), Some(37), 1, true));
    assert_eq!((done.seats[1].gain, done.seats[1].gain_chips, done.seats[1].gain_halves, done.seats[1].half), (Some(37), None, 0, false));
    assert_eq!(exactly(&night.look("a")), (50, 125));
    assert_eq!(exactly(&night.look("b")), (50, 124));
}

#[test]
fn insurance_and_surrender_on_an_odd_bet_are_exact_too() {
    // Both insure, he has it: 2 to 1 on half the bet.
    let mut night = Night::seated(&["a", "b"]);
    rig(&[1, 10]);
    odd_bets(&mut night);
    night.lay(0, &[10, 9]);
    night.lay(1, &[10, 9]);
    night.pick("a", Play::Insure);
    let done = night.pick("b", Play::Insure);
    assert_eq!(done.phase, Phase::Betting);
    // 25 and 12½ down, 37½ back; before, 25 and 12 down, 36 back.
    assert_eq!(exactly(&night.look("a")), (75, 75));
    assert_eq!(exactly(&night.look("b")), (74, 72));
    assert_eq!((done.seats[0].gain, done.seats[0].gain_chips, done.seats[0].gain_halves), (Some(0), Some(-1), 2));
    assert_eq!((done.seats[1].gain, done.seats[1].gain_halves), (Some(-1), 0));
    // With chips of 11 shells each half paid for is 5, and what was paid comes
    // back: even, as said and as the purse moves.
    let seat = &done.seats[0];
    assert_eq!(seat.came().unwrap().at(11u32.into()), (true, Default::default()));
    let owed = &night.look("a").owed[0];
    assert_eq!(owed.staked_in(11u32.into()), owed.back_in(11u32.into()));

    let mut night = Night::seated(&["a", "b"]);
    rig(&[10, 7]);
    odd_bets(&mut night);
    night.lay(0, &[10, 6]);
    night.lay(1, &[10, 6]);
    night.pick("a", Play::Surrender);
    let done = night.pick("b", Play::Surrender);
    assert_eq!(exactly(&night.look("a")), (51, 26), "12½ of 25 back");
    assert_eq!(exactly(&night.look("b")), (50, 26), "as it was: the odd chip is theirs");
    assert_eq!((done.seats[0].gain, done.seats[0].gain_chips, done.seats[0].gain_halves), (Some(-12), Some(-12), -1));
    assert_eq!((done.seats[1].gain, done.seats[1].gain_halves), (Some(-12), 0));
}
