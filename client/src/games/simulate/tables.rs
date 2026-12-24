//! Friends at the pot tables: the site's own rooms and Hold'em engine play,
//! and the app's own functions move the shells. Also two questions about the
//! tables: how often enough friends are on to fill one, and how fast shells
//! can be passed from one friend to another.

use banada_core::{
    blackjack::{self, total},
    buddy::Temper,
    gamenight_result::NightGame,
    hands::Play,
    holdem::{self, Deck, Game, Rng, Shown, Who, SEATS},
    pot::{self, Buy, Due},
    rooms::{self, igloo21, BotStyle, Room},
    shells::Shells,
};

use super::report::{Chart, Finding, Section, Series, Shape, Table, Weight};
use crate::games::{
    economy::{
        self,
        pot::{Owes, Whose},
    },
    save::IglooSave,
};

/// The evening: from 18:00 for six hours, in minutes.
const EVENING: u64 = 6 * 60;
/// Assumed: how likely an active friend is on at all on a weekday evening,
/// and on a weekend evening.
const ON_WEEKDAY: u32 = 50;
const ON_WEEKEND: u32 = 65;
/// Evenings drawn for the odds.
const EVENINGS: u32 = 20_000;
/// Assumed: how long one game thrown on purpose takes by hand, open to paid.
/// Worth a look: less than this share of evenings ever has two on together.
const LOOK_PAIR_PERCENT: u32 = 50;

/// A number under `n` (`n` is at least 1).
pub(super) fn below(rng: &mut Rng, n: u64) -> u64 {
    rng.next_u64() % n.max(1)
}

/// True `percent` times in a hundred.
pub(super) fn chance(rng: &mut Rng, percent: u32) -> bool {
    below(rng, 100) < u64::from(percent)
}

/// Who sits down: a key, and how well they play (0 to 100).
pub(super) struct Sitter {
    pub key: String,
    pub skill: u32,
}

/// The seats from the winner down, tied ones together.
pub(super) type Places = Vec<Vec<usize>>;

fn places_of(dues: &[Due]) -> Places {
    let mut places: Vec<(u8, usize)> = dues.iter().enumerate().map(|(i, d)| (d.place, i)).collect();
    places.sort_unstable();
    places
        .chunk_by(|a, b| a.0 == b.0)
        .map(|group| group.iter().map(|p| p.1).collect())
        .collect()
}

/// A plain good play of Igloo 21 for a hand.
fn sound(hand: &blackjack::Hand, up: blackjack::Card) -> Play {
    let (sum, soft) = total(&hand.cards);
    let up = if up.rank() == 1 { 11 } else { up.value() };
    let two = hand.cards.len() == 2;
    match () {
        _ if soft && sum >= 19 => Play::Stand,
        _ if soft => Play::Hit,
        _ if two && (sum == 10 || sum == 11) && up < sum => Play::Double,
        _ if sum >= 17 || (sum >= 13 && up <= 6) || (sum == 12 && (4..=6).contains(&up)) => {
            Play::Stand
        }
        _ => Play::Hit,
    }
}

/// An Igloo 21 pot game in the site's own room, to its end. `skill` is how
/// often a seat finds the good play; else it guesses between hit and stand.
pub(super) fn igloo21(
    seats: &[Sitter],
    stake: u32,
    room_id: u64,
    now: u64,
    rng: &mut Rng,
) -> Vec<Due> {
    let kind = rooms::kind(NightGame::Igloo21).expect("Igloo 21 is a game");
    let buy = |i: usize| Buy {
        stake,
        ticket: room_id * 10 + i as u64 + 1,
    };
    let mut now = now * 1_000;
    let mut seed = Rng::new(rng.next_u64());
    let mut dice = move |n: u32| seed.below(n);
    let mut room = Room::open_with(
        room_id,
        kind,
        &seats[0].key,
        vec![],
        serde_json::Value::Null,
        Some(buy(0)),
        now,
    )
    .expect("a pot room");
    for (i, seat) in seats.iter().enumerate().skip(1) {
        assert!(room.sit_with(&seat.key, Some(buy(i)), now));
    }
    assert!(room.start(&seats[0].key, &[], seats.len(), now, &mut dice));
    for _ in 0..2_000 {
        if room.over() {
            break;
        }
        let mut moved = false;
        for (i, seat) in seats.iter().enumerate() {
            let shown = room.shown(&seat.key, now);
            let Some(view) = shown
                .view
                .and_then(|v| serde_json::from_value::<igloo21::View>(v).ok())
            else {
                continue;
            };
            let (Some(mine), Some(&up)) = (view.seats.get(i), view.walrus.first()) else {
                continue;
            };
            if !shown.turn.contains(&i) {
                continue;
            }
            let hand = mine.hands.iter().find(|h| !h.done);
            let play = match hand {
                _ if mine.asks => Play::Decline,
                Some(hand) if chance(rng, seat.skill) => sound(hand, up),
                _ if chance(rng, 50) => Play::Hit,
                _ => Play::Stand,
            };
            for play in [play, Play::Stand, Play::Decline] {
                let said = serde_json::to_value(play).expect("a play");
                if room.play(&seat.key, &said, now, &mut dice) {
                    moved = true;
                    break;
                }
            }
        }
        if !moved {
            now = room.next_due().unwrap_or(now + 1_000).max(now);
            room.tick(now, &mut dice);
        }
    }
    assert!(room.over(), "the game ends");
    let dues = room.dues(now / 1_000);
    dues.into_iter().map(|d| d.1).collect()
}

/// A Hold'em sit-and-go by the real engine and the real buddies' heads. The
/// friend's skill is the buddy's. Gives the seats, the winner first.
pub(super) fn holdem(seats: &[Sitter], rng: &mut Rng) -> Vec<usize> {
    let who: [Option<Who>; SEATS] = std::array::from_fn(|i| {
        seats.get(i).map(|s| {
            let temper = if i % 2 == 0 {
                Temper::Chatty
            } else {
                Temper::Sleepy
            };
            Who {
                key: s.key.clone(),
                real: true,
                temper,
                skill: (s.skill * 4 / 101).min(3) as u8,
            }
        })
    });
    let styles: Vec<Option<holdem::Style>> = who
        .iter()
        .map(|w| w.as_ref().map(holdem::Style::of))
        .collect();
    let mut dice = Rng::new(rng.next_u64());
    let mut game = Game::new(who, below(rng, seats.len() as u64) as usize).expect("two or more");
    while !game.over() && game.hand_no() < 200 {
        let deck = Deck::shuffled(&mut |n| Some(dice.below(n))).expect("a deck");
        assert!(game.next_hand(deck));
        loop {
            let hand = game.hand().expect("dealt");
            if hand.is_over() {
                break;
            }
            match hand.turn() {
                Some(seat) => {
                    let view = holdem::table(hand, game.hand_no(), &Shown::default());
                    let mine = holdem::mine(hand, seat);
                    let style = styles[seat].as_ref().expect("somebody");
                    let play = holdem::decide(&view, &mine, style, &mut dice).play;
                    game.play(seat, play).expect("a legal move");
                }
                None => assert!(game.hand_mut().expect("in play").next_street()),
            }
        }
        game.settle();
    }
    game.end_by_stack();
    let mut result = game.result().expect("over");
    result.sort_by_key(|f| f.place);
    result.iter().map(|f| f.seat).collect()
}

/// What one finished pot came to for one seat, through the app's own
/// functions: the buy-in (`economy::pot::buy`) and the settling.
pub(super) fn move_shells<D: Owes>(
    save: &mut IglooSave,
    whose: Whose,
    game: u64,
    due: &D,
    now: u64,
) -> bool {
    if !economy::pot::buy(save, whose, due.ticket(), game, due.stake(), now) {
        return false;
    }
    let heard = economy::pot::settle(save, whose, game, std::slice::from_ref(due), &[], true, now);
    heard.got == [due.ticket()]
}

/// Play one pot game for the friends at `seats` and pay everyone on their own
/// igloos. Gives what each got back and the seats from the winner down.
pub(super) fn pot_game(
    holdem_game: bool,
    seats: &[Sitter],
    saves: &mut [&mut IglooSave],
    stake: u32,
    id: u64,
    now: u64,
    rng: &mut Rng,
) -> (Vec<u32>, Places) {
    if holdem_game {
        let order = holdem(seats, rng);
        let n = seats.len();
        let shares = pot::shares(stake, n);
        let mut pays = vec![0; n];
        for (place, &seat) in order.iter().enumerate() {
            let due = holdem::Due {
                ticket: id * 10 + seat as u64 + 1,
                game: id,
                kind: holdem::Kind::Shells(stake),
                stake,
                pay: shares[place],
                place: place as u8 + 1,
                of: n as u8,
                real: n as u8,
                knockouts: 0,
                marks: vec![],
                at: now,
            };
            pays[seat] = due.pay;
            assert!(
                move_shells(saves[seat], Whose::Holdem, id, &due, now),
                "a seat is bought and paid"
            );
        }
        (pays, order.into_iter().map(|s| vec![s]).collect())
    } else {
        let dues = igloo21(seats, stake, id, now, rng);
        for (save, due) in saves.iter_mut().zip(&dues) {
            assert!(
                move_shells(save, Whose::Room, id, due, now),
                "a seat is bought and paid"
            );
        }
        (dues.iter().map(|d| d.pay).collect(), places_of(&dues))
    }
}

// -------------------------------------------------- Is anybody there? ---

/// The share of evenings, in percent, on which at least 2, 3 and 4 friends
/// are on at the same moment.
fn overlap(friends: u32, minutes: u64, on: u32, seed: u64) -> [u32; 3] {
    let mut rng = Rng::new(seed);
    let mut hit = [0u32; 3];
    let mut changes: Vec<(u64, i32)> = Vec::new();
    for _ in 0..EVENINGS {
        changes.clear();
        for _ in 0..friends {
            if chance(&mut rng, on) {
                let start = below(&mut rng, EVENING - minutes + 1);
                changes.extend([(start, 1), (start + minutes, -1)]);
            }
        }
        // Leaving before arriving at the same minute.
        changes.sort_unstable();
        let (mut now, mut most) = (0, 0);
        for &(_, by) in &changes {
            now += by;
            most = most.max(now);
        }
        for (i, hit) in hit.iter_mut().enumerate() {
            *hit += u32::from(most >= i as i32 + 2);
        }
    }
    hit.map(|h| (u64::from(h) * 100 / u64::from(EVENINGS)) as u32)
}

fn overlap_section() -> Section {
    let mut table = Table {
        title: "Share of evenings with that many friends on at the same moment".into(),
        head: [
            "Friends",
            "Each stays",
            "Evening",
            "2 on together",
            "3 on together",
            "4 on together",
        ]
        .map(String::from)
        .to_vec(),
        rows: vec![],
    };
    let mut series = Vec::new();
    let (mut findings, mut thin) = (Vec::new(), Vec::new());
    for minutes in [20u64, 45] {
        for (day, on) in [("weekday", ON_WEEKDAY), ("weekend", ON_WEEKEND)] {
            let mut points = Vec::new();
            for friends in [4u32, 8, 12] {
                let odds = overlap(
                    friends,
                    minutes,
                    on,
                    u64::from(friends) * 1_000 + minutes + u64::from(on),
                );
                table.rows.push(vec![
                    friends.to_string(),
                    format!("{minutes} minutes"),
                    day.into(),
                    format!("{}%", odds[0]),
                    format!("{}%", odds[1]),
                    format!("{}%", odds[2]),
                ]);
                points.push((f64::from(friends), f64::from(odds[0])));
                if odds[0] < LOOK_PAIR_PERCENT {
                    thin.push((friends, odds[0]));
                }
            }
            series.push(Series {
                name: format!("{minutes} minutes, {day}"),
                points,
            });
        }
    }
    if let Some(&(friends, odds)) = thin.iter().min_by_key(|t| t.1) {
        findings.push(Finding { weight: Weight::Look, words: format!("With few friends a table rarely fills: {friends} of them are two at once on as few as {odds}% of evenings.") });
    }
    if findings.is_empty() {
        findings.push(Finding {
            weight: Weight::Fine,
            words: "A table for two comes up on most evenings in every case tried.".into(),
        });
    }
    Section {
        id: "who-is-on",
        title: "Will the tables ever fill?".into(),
        lead: format!("Friends come on at a random time between 18:00 and midnight. This assumes each one shows up on {ON_WEEKDAY} of 100 weekday evenings and {ON_WEEKEND} of 100 weekend evenings, which is a guess, not something measured."),
        findings,
        charts: vec![Chart { title: "Evenings where two friends are on together".into(), note: "Percent of evenings.".into(), shape: Shape::Bars, x: "Active friends".into(), y: "Percent".into(), log: false, series }],
        tables: vec![table],
    }
}

// ------------------------------------------------- Passing shells on ---

/// `seats` friends, all but the first losing on purpose by getting up as soon
/// as the game starts, `games` times over. Gives what the first one gained and
/// how many games the app and the site let through.
fn thrown(seats: usize, games: u64) -> (u64, u64) {
    let kind = rooms::kind(NightGame::Igloo21).expect("Igloo 21 is a game");
    let mut saves: Vec<IglooSave> = (0..seats)
        .map(|_| IglooSave {
            shells: Shells::from(1_000_000u32),
            ..Default::default()
        })
        .collect();
    let before = saves[0].total();
    let mut dice = |_: u32| 0;
    let stake = pot::BUY_INS[pot::BUY_INS.len() - 1];
    let mut through = 0;
    for game in 1..=games {
        let now = game * 1_000;
        let key = |i: usize| format!("f{i}");
        let buy = |i: usize| Buy {
            stake,
            ticket: game * 10 + i as u64,
        };
        let Some(mut room) = Room::open_with(
            game,
            kind,
            &key(1),
            vec![],
            serde_json::Value::Null,
            Some(buy(1)),
            now,
        ) else {
            break;
        };
        // The one who wins sits last; the others get up in turn.
        let sat = (2..seats)
            .chain([0])
            .all(|i| room.sit_with(&key(i), Some(buy(i)), now));
        if !sat || !room.start(&key(1), &[], seats, now, &mut dice) {
            break;
        }
        for i in (1..seats).rev() {
            room.leave(
                &key(i),
                BotStyle {
                    temper: Temper::Sleepy,
                    skill: 0,
                },
                now,
            );
        }
        let dues = room.dues(now / 1_000);
        let paid = dues.iter().all(|(who, due)| {
            let i: usize = who[1..].parse().expect("a seat");
            move_shells(&mut saves[i], Whose::Room, game, due, now / 1_000)
        });
        if dues.len() != seats || !paid {
            break;
        }
        through += 1;
    }
    (
        saves[0]
            .total()
            .saturating_sub(before)
            .try_into()
            .unwrap_or(u64::MAX),
        through,
    )
}

/// How fast shells go from friend to friend. `work`: the village's shells a
/// day, for a typical friend on a few days of the group's life.
pub(super) fn passing_section(work: &[(u32, Shells)]) -> Section {
    const GAMES: u64 = 500;
    let cases = [
        (
            2,
            "One friend passes to another (or to their own second PC, not signed in)",
        ),
        (3, "Two pass to a third"),
        (5, "Four pass to a fifth"),
    ];
    let mut table = Table {
        title: "Losing on purpose by getting up, friends with no village".into(),
        head: ["Who", "Games let through in a day", "Winner gains that day"]
            .map(String::from)
            .to_vec(),
        rows: vec![],
    };
    let mut pair_a_day = 0;
    for (seats, who) in cases {
        let (gained, through) = thrown(seats, GAMES);
        if seats == 2 {
            pair_a_day = gained;
        }
        table.rows.push(vec![
            who.into(),
            format!("{through} of {GAMES}"),
            Shells::from(gained).words(),
        ]);
    }
    let mut against = Table {
        title: "Against an honest day of village work".into(),
        head: [
            "Day of the group",
            "A typical village makes in a day",
            "A day of passing, two friends",
        ]
        .map(String::from)
        .to_vec(),
        rows: vec![],
    };
    let mut bigger = Vec::new();
    for &(day, made) in work {
        let passed = Shells::from(pair_a_day);
        if passed > made {
            bigger.push(day);
        }
        against
            .rows
            .push(vec![day.to_string(), made.words(), passed.words()]);
    }
    let mut findings = vec![Finding { weight: Weight::Fine, words: "What one friend can win from the others stops at the day's limit (4 hours of their own village work, and never under 400 shells), however many games are thrown.".into() }];
    if let Some(last) = bigger.last() {
        findings.push(Finding { weight: Weight::Look, words: format!("Only in the first days: up to day {last} of the group, the 400-shell floor beats a typical village's whole day of work.") });
    }
    Section {
        id: "passing-shells",
        title: "Can friends pass shells to each other?".into(),
        lead: format!("Losing a pot on purpose pays a friend. This plays {GAMES} such games in one day for real."),
        findings,
        charts: vec![],
        tables: vec![table, against],
    }
}

pub(super) fn odds_section() -> Section {
    overlap_section()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thrown_pots_stop_at_the_days_limit() {
        assert_eq!(thrown(2, 20), (400, 20), "the day's limit");
        assert_eq!(thrown(3, 5), (400, 5));
    }

    #[test]
    fn more_friends_and_longer_evenings_overlap_more() {
        let [two, three, four] = overlap(8, 45, 50, 1);
        assert!(two >= three && three >= four && two > overlap(4, 20, 50, 1)[0]);
    }
}
