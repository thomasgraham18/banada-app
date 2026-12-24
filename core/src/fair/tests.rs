use super::*;
use crate::table::Chair;

const ROUND: u64 = 77;
const BYTES: [u8; 32] = [7; 32];

/// A round as the site would play it: seats 0 and 3 friends, seat 4 a buddy
/// there for show, hitting below 17, the friends below 15.
fn played(round: u64, bytes: [u8; 32]) -> (Promise, Proof, Answer) {
    let seated = vec![Seated { seat: 0, bet: 20, salt: Some(11), bust: false }, Seated { seat: 3, bet: 50, salt: Some(u64::MAX), bust: false }, Seated { seat: 4, bet: MIN, salt: None, bust: false }];
    let secret = Secret::new(bytes);
    let (a, b) = secret.seeds(round, &seated);
    let (mut shoe, walrus) = (Table::shuffled(a), Table::shuffled(b));
    let mut spots: [Option<Spot>; SEATS] = Default::default();
    for s in seated.iter().rev() {
        spots[usize::from(s.seat)] = Spot::deal(s.bet, &mut shoe, &walrus);
    }
    let mut plays = Vec::new();
    for beat in 0..40 {
        for (seat, spot) in (0u8..5).zip(&mut spots).rev() {
            let Some(spot) = spot.as_mut().filter(|s| s.playing() && s.asks() == (beat == 0)) else { continue };
            let play = match () {
                _ if beat == 0 => Play::Decline,
                _ if seat == 4 => spot.buddy_play(),
                _ if spot.total() < 15 => Play::Hit,
                _ => Play::Stand,
            };
            plays.push(Played { beat, seat, play });
            spot.play(&mut shoe, play);
        }
    }
    let seal = secret.seal(round);
    let proof = Proof { round, seal, secret: to_hex(&secret.open()), seats: seated, plays };
    let replayed = replay(&proof).expect("an honest round replays");
    let seats = replayed.seats.iter().map(|r| Chair { hands: r.as_ref().map_or_else(Vec::new, |r| r.hands.clone()), ..Chair::default() }).collect();
    let table = Answer { seats, walrus: replayed.walrus, over: true, ..Answer::default() };
    let promise = Promise { round, seal, seat: 3, bet: 50, salt: u64::MAX };
    (promise, proof, table)
}

const MIN: u32 = crate::table::MIN_BET;

#[test]
fn the_seal_is_of_the_round_and_the_secret_and_every_salt_steers_the_shoes() {
    let secret = Secret::new(BYTES);
    let mut hash = Sha256::new();
    hash.update(b"banada-21-seal-v1");
    hash.update(ROUND.to_le_bytes());
    hash.update(BYTES);
    assert_eq!(secret.seal(ROUND).to_string(), to_hex(&hash.finalize()));
    assert_ne!(secret.seal(ROUND), secret.seal(ROUND + 1));
    assert_ne!(secret.seal(ROUND), Secret::new([8; 32]).seal(ROUND));

    let seat = |seat, salt| Seated { seat, bet: 10, salt, bust: false };
    let seeds = |s: &[Seated]| secret.seeds(ROUND, s);
    let two = [seat(1, Some(5)), seat(2, Some(6))];
    // Seat 0 first, however they are listed; a buddy for show has no say.
    assert_eq!(seeds(&two), seeds(&[seat(4, None), two[1], two[0]]));
    for other in [vec![seat(1, Some(5)), seat(2, Some(7))], vec![seat(1, Some(5))], vec![seat(1, Some(6)), seat(2, Some(5))], vec![seat(0, Some(5)), seat(2, Some(6))]] {
        assert_ne!(seeds(&two), seeds(&other), "{other:?}");
    }
    assert_ne!(seeds(&two).0, seeds(&two).1);
}

#[test]
fn an_honest_round_holds() {
    for byte in 0..200 {
        let (promise, proof, table) = played(ROUND, [byte; 32]);
        assert_eq!(check(&promise, &proof, &table), Ok(()), "{byte}");
        let wire = serde_json::to_string(&proof).unwrap();
        assert_eq!(serde_json::from_str::<Proof>(&wire).unwrap(), proof);
    }
}

#[test]
fn every_kind_of_tampering_is_told_apart() {
    let (promise, proof, table) = played(ROUND, BYTES);
    let proof_with = |change: fn(&mut Proof)| {
        let mut p = proof.clone();
        change(&mut p);
        check(&promise, &p, &table)
    };
    // Another seal than promised, or the secret doesn't give it.
    assert_eq!(proof_with(|p| p.seal = Secret::new([8; 32]).seal(p.round)), Err(Broken::Seal));
    assert_eq!(proof_with(|p| p.secret = to_hex(&[8; 32])), Err(Broken::Seal));
    assert_eq!(proof_with(|p| p.secret = "nonsense".into()), Err(Broken::Seal));
    assert_eq!(proof_with(|p| p.round += 1), Err(Broken::Seal));
    // Both swapped for another pair that do match each other.
    let other = played(ROUND, [8; 32]);
    assert_eq!(check(&promise, &other.1, &other.2), Err(Broken::Seal));
    // My seat, bet or salt isn't there.
    assert_eq!(proof_with(|p| p.seats[1].salt = Some(1)), Err(Broken::Bet));
    assert_eq!(proof_with(|p| p.seats[1].salt = None), Err(Broken::Bet));
    assert_eq!(proof_with(|p| p.seats[1].bet = 45), Err(Broken::Bet));
    assert_eq!(proof_with(|p| p.seats[1].seat = 2), Err(Broken::Bet));
    assert_eq!(proof_with(|p| { p.seats.remove(1); }), Err(Broken::Bet));
    // The replay isn't what's on the table.
    assert_eq!(proof_with(|p| p.seats[0].salt = Some(12)), Err(Broken::Cards));
    assert_eq!(proof_with(|p| { p.plays.pop(); }), Err(Broken::Cards));
    assert_eq!(proof_with(|p| p.plays.reverse()), Err(Broken::Cards));
    assert_eq!(proof_with(|p| p.seats.push(p.seats[0])), Err(Broken::Cards));
    let table_with = |change: &dyn Fn(&mut Answer)| {
        let mut t = table.clone();
        change(&mut t);
        check(&promise, &proof, &t)
    };
    let swap = |c: &mut Card| c.0 = (c.0 + 1) % 52;
    for seat in [0, 3, 4] {
        assert_eq!(table_with(&|t| swap(&mut t.seats[seat].hands[0].cards[0])), Err(Broken::Cards));
        assert_eq!(table_with(&|t| t.seats[seat].hands[0].doubled ^= true), Err(Broken::Cards));
        assert_eq!(table_with(&|t| t.seats[seat].hands[0].outcome = None), Err(Broken::Cards));
    }
    // Cards at a seat that was never dealt in.
    assert_eq!(table_with(&|t| t.seats[1] = t.seats[0].clone()), Err(Broken::Cards));
    assert_eq!(table_with(&|t| swap(&mut t.walrus[1])), Err(Broken::Cards));
    assert_eq!(table_with(&|t| t.walrus.truncate(1)), Err(Broken::Cards));
    assert_eq!(table_with(&|t| t.walrus.push(Card(0))), Err(Broken::Cards));
    // A friend who had a say in the shuffle can't be a buddy for show, and one
    // whose cards are gone can't be compared.
    assert_eq!(table_with(&|t| t.seats[0].show = true), Err(Broken::Cards));
    assert_eq!(table_with(&|t| t.seats[0].hands.clear()), Err(Broken::Unseen));
    // A buddy's seat somebody has taken since shows nothing to compare.
    assert_eq!(table_with(&|t| t.seats[4].hands.clear()), Ok(()));
}

#[test]
fn a_buddy_for_show_plays_only_by_its_rule_and_every_beat() {
    let mut tried = [0; 3];
    for byte in 0..200 {
        let (promise, proof, table) = played(ROUND, [byte; 32]);
        let Some(at) = proof.plays.iter().position(|p| p.seat == 4 && p.beat > 0) else { continue };
        let mut p = proof.clone();
        p.plays[at].play = if p.plays[at].play == Play::Hit { Play::Stand } else { Play::Hit };
        assert_eq!(replay(&p), None, "{byte}: the other play");
        tried[0] += 1;
        // Left out while its cards are still there.
        let mut p = proof.clone();
        p.plays.retain(|p| p.seat != 4);
        assert_eq!(check(&promise, &p, &table), Err(Broken::Cards), "{byte}: no plays");
        tried[1] += 1;
        // A beat later than it was its turn.
        if let Some(friend) = proof.plays.iter().position(|p| p.seat == 3 && p.beat > 0) {
            let mut p = proof.clone();
            p.plays[friend].beat += 1;
            assert_eq!(replay(&p), None, "{byte}: late");
            tried[2] += 1;
        }
    }
    assert!(tried.iter().all(|n| *n > 20), "{tried:?}");
}

#[test]
fn junk_neither_panics_nor_runs_away() {
    let (_, proof, _) = played(ROUND, BYTES);
    let play = |beat, seat, play| Played { beat, seat, play };
    let junk: [fn(&mut Proof); 10] = [
        |p| p.secret.clear(),
        |p| p.secret = "é".repeat(32),
        |p| p.seats[0].seat = 5,
        |p| p.seats[0].seat = u8::MAX,
        |p| p.seats[0].bet = 0,
        |p| p.seats[0].bet = u32::MAX,
        |p| p.seats = vec![p.seats[0]; 100_000],
        |p| p.plays = vec![p.plays[0]; 100_000],
        |p| p.plays.push(Played { beat: u32::MAX, seat: 200, play: Play::Hit }),
        |p| p.plays.push(Played { beat: u32::MAX, seat: 2, play: Play::Hit }),
    ];
    for (i, change) in junk.iter().enumerate() {
        let mut p = proof.clone();
        change(&mut p);
        assert_eq!(replay(&p), None, "{i}");
    }
    // Every play, anywhere, in place of each real one.
    let all = [Play::Deal(u32::MAX), Play::Hit, Play::Stand, Play::Double, Play::Split, Play::Insure, Play::Decline, Play::EvenMoney, Play::Surrender];
    for byte in 0..40 {
        let (_, proof, _) = played(ROUND, [byte; 32]);
        for i in 0..proof.plays.len() {
            for what in all {
                let mut p = proof.clone();
                p.plays[i].play = what;
                let _ = replay(&p);
            }
        }
    }
    let mut p = proof;
    p.plays = (0..MAX_PLAYS as u32).map(|beat| play(beat, 0, Play::Hit)).collect();
    assert_eq!(replay(&p), None);
    p.seats.clear();
    p.plays.clear();
    assert!(replay(&p).is_some_and(|r| r.walrus.is_empty()));
}
